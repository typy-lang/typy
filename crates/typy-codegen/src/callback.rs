//! Emits the C function of each callback a program makes with a `CFUNCTYPE` class (FFI-06,
//! ADR-0165): it takes the values C passes with their C types, converts each as a C
//! function's result converts, calls the callback's hidden function, and converts its result
//! back. An exception the function raises is reported as CPython reports it, and C gets zero.

use inkwell::AddressSpace;
use inkwell::attributes::{Attribute, AttributeLoc};
use inkwell::builder::Builder;
use inkwell::module::Linkage;
use inkwell::types::{BasicMetadataTypeEnum, BasicType, FunctionType};
use inkwell::values::{BasicMetadataValueEnum, BasicValueEnum, FunctionValue, PointerValue};
use typy_tyir::{CType, TyirCallback};

use crate::error::CodegenError;
use crate::foreign::{c_type, runtime_call, typy_value};
use crate::function::Shared;

/// The runtime's function that reports an exception a callback raised.
const FAILED: &str = "typy_rt_ctypes_callback_failed";

/// Returns the address of the C function of the callback at `index`, emitting it the first
/// time it is used.
pub(crate) fn callback_address<'ctx>(
    shared: &mut Shared<'_, 'ctx>,
    index: u32,
) -> Result<PointerValue<'ctx>, CodegenError> {
    let name = format!("typy.callback.{index}");
    if let Some(function) = shared.module.get_function(&name) {
        return Ok(function.as_global_value().as_pointer_value());
    }
    let callback = shared
        .tyir
        .callbacks
        .get(index as usize)
        .ok_or_else(|| CodegenError(format!("callback#{index} does not exist")))?
        .clone();
    let function = shared.module.add_function(
        &name,
        c_function_type(shared, &callback),
        Some(Linkage::Internal),
    );
    // A C caller takes a narrow result widened by the callee, as clang widens one.
    if let Some(extension) = callback.result.and_then(extension) {
        let attribute = shared
            .context
            .create_enum_attribute(Attribute::get_named_enum_kind_id(extension), 0);
        function.add_attribute(AttributeLoc::Return, attribute);
    }
    let builder = shared.context.create_builder();
    builder.position_at_end(shared.context.append_basic_block(function, ""));
    body(shared, &builder, (function, &callback))?;
    Ok(function.as_global_value().as_pointer_value())
}

/// Returns the C type of the callback's function.
fn c_function_type<'ctx>(shared: &Shared<'_, 'ctx>, callback: &TyirCallback) -> FunctionType<'ctx> {
    let context = shared.context;
    let parameters: Vec<BasicMetadataTypeEnum<'ctx>> = callback
        .parameters
        .iter()
        .map(|ty| c_type(context, *ty).into())
        .collect();
    match callback.result {
        Some(result) => c_type(context, result).fn_type(&parameters, false),
        None => context.void_type().fn_type(&parameters, false),
    }
}

/// Returns the attribute that widens a narrow result of C type `ty`, or `None` for a wider
/// one.
fn extension(ty: CType) -> Option<&'static str> {
    match ty {
        CType::Int8 | CType::Int16 => Some("signext"),
        CType::UInt8 | CType::UInt16 | CType::Bool => Some("zeroext"),
        _ => None,
    }
}

/// Emits the body of `function`, the C function of `callback`.
fn body<'ctx>(
    shared: &mut Shared<'_, 'ctx>,
    builder: &Builder<'ctx>,
    (function, callback): (FunctionValue<'ctx>, &TyirCallback),
) -> Result<(), CodegenError> {
    let context = shared.context;
    let mut arguments: Vec<BasicMetadataValueEnum<'ctx>> = Vec::new();
    let mut converted = Vec::new();
    for (index, ty) in callback.parameters.iter().enumerate() {
        let index = u32::try_from(index).unwrap_or(u32::MAX);
        let parameter = function
            .get_nth_param(index)
            .ok_or_else(|| CodegenError(format!("a callback has no parameter {index}")))?;
        let value = typy_value(builder, shared, parameter, *ty)?;
        arguments.push(value.into());
        converted.push((value, *ty));
    }
    let callee = shared.functions[callback.function.0 as usize];
    let returned = builder
        .build_call(callee, &arguments, "")?
        .try_as_basic_value()
        .basic();
    // The hidden function borrows its arguments, which the conversions made.
    for (value, ty) in converted {
        release(shared, builder, value, ty)?;
    }
    let raising = shared.raising[callback.function.0 as usize];
    let result = match (raising, returned) {
        (true, Some(BasicValueEnum::StructValue(pair))) => {
            let exception = builder.build_extract_value(pair, 1, "")?;
            report_on_exception(shared, builder, (function, callback), exception)?;
            Some(builder.build_extract_value(pair, 0, "")?)
        }
        (true, Some(exception)) => {
            report_on_exception(shared, builder, (function, callback), exception)?;
            None
        }
        (_, returned) => returned,
    };
    match (callback.result, result) {
        (Some(ty), Some(value)) => {
            let value = c_result(shared, builder, value, ty)?;
            builder.build_return(Some(&value))?;
        }
        (Some(ty), None) => {
            builder.build_return(Some(&c_type(context, ty).const_zero()))?;
        }
        (None, _) => {
            builder.build_return(None)?;
        }
    }
    Ok(())
}

/// Releases a value a conversion of C type `ty` made: an object, or an `int` word that may be
/// a large integer; a number held by value has nothing to release.
fn release<'ctx>(
    shared: &mut Shared<'_, 'ctx>,
    builder: &Builder<'ctx>,
    value: BasicValueEnum<'ctx>,
    ty: CType,
) -> Result<(), CodegenError> {
    let context = shared.context;
    let void = context.void_type();
    let (name, parameter) = match ty {
        CType::Int64 | CType::UInt64 | CType::VoidPointer => {
            ("typy_rt_int_decrement", context.i64_type().into())
        }
        CType::CharPointer
        | CType::WideCharPointer
        | CType::Char
        | CType::WideChar
        | CType::Pointer(_) => (
            "typy_rt_decrement",
            context.ptr_type(AddressSpace::default()).into(),
        ),
        _ => return Ok(()),
    };
    let function = crate::class::runtime_symbol(shared, name, void.fn_type(&[parameter], false));
    builder.build_call(function, &[value.into()], "")?;
    Ok(())
}

/// Reports `exception` as CPython reports one a callback raised, and returns zero to C, when
/// it is not null; goes on in a new block when it is.
fn report_on_exception<'ctx>(
    shared: &mut Shared<'_, 'ctx>,
    builder: &Builder<'ctx>,
    (function, callback): (FunctionValue<'ctx>, &TyirCallback),
    exception: BasicValueEnum<'ctx>,
) -> Result<(), CodegenError> {
    let context = shared.context;
    let pointer = context.ptr_type(AddressSpace::default());
    let failed = context.append_basic_block(function, "");
    let succeeded = context.append_basic_block(function, "");
    let is_null = builder.build_is_null(exception.into_pointer_value(), "")?;
    builder.build_conditional_branch(is_null, succeeded, failed)?;
    builder.position_at_end(failed);
    let name = shared.statics.string(shared.module, &callback.name);
    let report = crate::class::runtime_symbol(
        shared,
        FAILED,
        context
            .void_type()
            .fn_type(&[pointer.into(), pointer.into(), pointer.into()], false),
    );
    builder.build_call(
        report,
        &[
            exception.into(),
            name.into(),
            function.as_global_value().as_pointer_value().into(),
        ],
        "",
    )?;
    match callback.result {
        Some(ty) => builder.build_return(Some(&c_type(context, ty).const_zero()))?,
        None => builder.build_return(None)?,
    };
    builder.position_at_end(succeeded);
    Ok(())
}

/// Returns `value`, the TyPy result of a callback's hidden function, as C type `ty` takes it:
/// an `int` wrapped to the type's width, a `float` narrowed for `c_float`, a `bool` as a byte,
/// and an `int` or `None` as the address of `c_void_p`.
fn c_result<'ctx>(
    shared: &mut Shared<'_, 'ctx>,
    builder: &Builder<'ctx>,
    value: BasicValueEnum<'ctx>,
    ty: CType,
) -> Result<BasicValueEnum<'ctx>, CodegenError> {
    let context = shared.context;
    let word = context.i64_type();
    let low = |shared: &mut Shared<'_, 'ctx>| {
        runtime_call(
            builder,
            shared,
            "typy_rt_int_low_bits",
            word.fn_type(&[word.into()], false),
            &[value.into()],
        )
    };
    Ok(match ty {
        CType::Float => builder
            .build_float_trunc(value.into_float_value(), context.f32_type(), "")?
            .into(),
        CType::Double => value,
        CType::Bool => builder
            .build_int_z_extend(value.into_int_value(), context.i8_type(), "")?
            .into(),
        CType::VoidPointer => {
            let address = low(shared)?;
            let result = builder.build_int_to_ptr(
                address.into_int_value(),
                context.ptr_type(AddressSpace::default()),
                "",
            )?;
            release(shared, builder, value, CType::Int64)?;
            result.into()
        }
        integer => {
            let bits = low(shared)?;
            release(shared, builder, value, CType::Int64)?;
            let narrow = c_type(context, integer).into_int_type();
            if narrow.get_bit_width() == 64 {
                bits
            } else {
                builder
                    .build_int_truncate(bits.into_int_value(), narrow, "")?
                    .into()
            }
        }
    })
}
