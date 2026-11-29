//! Emits the `ctypes` classes a program uses: one constant for each, in the layout of the
//! runtime's `CDataClass`, which every object of the class points to (FFI-03, ADR-0048).

use inkwell::AddressSpace;
use inkwell::values::{BasicValue, PointerValue};
use typy_tyir::{CDataShape, CType};

use crate::class::{named_writer, repr_type, runtime_global, runtime_symbol, type_object_type};
use crate::error::CodegenError;
use crate::function::Shared;
use crate::layout::{IMMORTAL, TYPE_TYPE_ID};
use crate::statics::Statics;

/// The runtime's `CDataClass::kind` of each shape.
const SCALAR: u64 = 0;
const POINTER: u64 = 1;
const ARRAY: u64 = 2;
const STRUCTURE: u64 = 3;
/// The kind of a function pointer class, whose buffer holds a C function's address (FFI-06).
const FUNCTION: u64 = 5;

/// Returns the runtime's code for the C type of a scalar class.
fn ctype_code(ty: CType) -> Result<u64, CodegenError> {
    Ok(match ty {
        CType::Int8 => 0,
        CType::UInt8 => 1,
        CType::Int16 => 2,
        CType::UInt16 => 3,
        CType::Int32 => 4,
        CType::UInt32 => 5,
        CType::Int64 => 6,
        CType::UInt64 => 7,
        CType::Float => 8,
        CType::Double => 9,
        CType::Bool => 10,
        CType::CharPointer => 11,
        CType::VoidPointer => 12,
        CType::Char => 13,
        CType::WideChar => 14,
        CType::WideCharPointer => 15,
        CType::Pointer(_) | CType::Structure(_) => {
            return Err(CodegenError(
                "a pointer or a structure is a class of its own, not a scalar".to_owned(),
            ));
        }
    })
}

/// Returns the type object a class opens with: immortal, of type `type`, based on the
/// runtime's `CData` type and with its slots, named as CPython names the class and its
/// module, so the class is a value whose objects' type it is (FFI-10).
fn class_type<'ctx>(
    shared: &Shared<'_, 'ctx>,
    class: &typy_tyir::TyirCDataClass,
    (name, base): (&str, PointerValue<'ctx>),
) -> Result<inkwell::values::StructValue<'ctx>, CodegenError> {
    let context = shared.context;
    let (word, half) = (context.i64_type(), context.i32_type());
    let pointer = context.ptr_type(AddressSpace::default());
    let null = pointer.const_null();
    let text = |value: &str, suffix: &str| {
        let bytes = context.const_string(value.as_bytes(), false);
        Statics::global(
            shared.module,
            bytes.as_basic_value_enum(),
            &format!("{name}.{suffix}"),
        )
    };
    let header = context.const_struct(
        &[
            half.const_int(u64::from(IMMORTAL), false).into(),
            half.const_int(u64::from(TYPE_TYPE_ID), false).into(),
        ],
        false,
    );
    let truth = runtime_symbol(
        shared,
        "typy_rt_cdata_truth",
        context.bool_type().fn_type(&[pointer.into()], false),
    );
    // A structure class's `__repr__` and `__str__` write its objects (FFI-11).
    let repr = match class.repr {
        Some(method) => named_writer(shared, &format!("{name}.repr"), method, repr_type(shared))?,
        None => runtime_symbol(shared, "typy_rt_cdata_repr", repr_type(shared)),
    };
    let str = match class.str {
        Some(method) => named_writer(shared, &format!("{name}.str"), method, repr_type(shared))?
            .as_global_value()
            .as_pointer_value(),
        None => null,
    };
    let slot = |function: inkwell::values::FunctionValue<'ctx>| {
        function.as_global_value().as_pointer_value().into()
    };
    Ok(type_object_type(context).const_named_struct(&[
        header.into(),
        text(&class.type_name, "type_name").into(),
        word.const_int(class.type_name.len() as u64, false).into(),
        base.into(),
        slot(truth),
        null.into(),
        null.into(),
        null.into(),
        slot(repr),
        text(&class.module, "module").into(),
        word.const_int(class.module.len() as u64, false).into(),
        null.into(),
        str.into(),
        null.into(),
        null.into(),
        null.into(),
        word.const_zero().into(),
        null.into(),
        null.into(),
        null.into(),
        null.into(),
        null.into(),
    ]))
}

/// Returns whether a value of the class at `index` holds a pointer: a pointer, a `c_char_p` or
/// a `c_void_p`, or an array or a structure that holds one, which `copy` refuses as CPython
/// does (LIB-33).
fn holds_pointer(classes: &[typy_tyir::TyirCDataClass], index: u32) -> bool {
    match classes.get(index as usize).map(|class| &class.shape) {
        Some(CDataShape::Scalar(ty)) => matches!(
            ty,
            CType::CharPointer | CType::VoidPointer | CType::WideCharPointer
        ),
        Some(CDataShape::Pointer(_) | CDataShape::Function) => true,
        Some(CDataShape::Array(item, _)) => holds_pointer(classes, *item),
        Some(CDataShape::Structure(fields, _)) => fields
            .iter()
            .any(|field| holds_pointer(classes, field.class)),
        None => false,
    }
}

/// Returns the address of the class at `index` of the module's `ctypes` classes, emitting it
/// and the class of its item the first time.
pub(crate) fn cdata_class<'ctx>(
    shared: &Shared<'_, 'ctx>,
    index: u32,
) -> Result<PointerValue<'ctx>, CodegenError> {
    let name = format!("typy.cdata.{index}");
    if let Some(global) = shared.module.get_global(&name) {
        return Ok(global.as_pointer_value());
    }
    let class = shared
        .tyir
        .cdata_classes
        .get(index as usize)
        .ok_or_else(|| CodegenError(format!("cdata class#{index} does not exist")))?
        .clone();
    let context = shared.context;
    let (word, half) = (context.i64_type(), context.i32_type());
    let pointer = context.ptr_type(AddressSpace::default());
    let (kind, ctype, item, length) = match class.shape {
        CDataShape::Scalar(ty) => (SCALAR, ctype_code(ty)?, pointer.const_null(), 0),
        CDataShape::Pointer(item) => (POINTER, 0, cdata_class(shared, item)?, 0),
        CDataShape::Array(item, length) => (ARRAY, 0, cdata_class(shared, item)?, length),
        // A structure's fields are read where the compiler knows their offsets, and its item
        // is the class it derives from, which a write of a derived object checks (FFI-11).
        CDataShape::Structure(_, Some(base)) => (STRUCTURE, 0, cdata_class(shared, base)?, 0),
        CDataShape::Structure(_, None) => (STRUCTURE, 0, pointer.const_null(), 0),
        CDataShape::Function => (FUNCTION, 0, pointer.const_null(), 0),
    };
    let text = context.const_string(class.name.as_bytes(), false);
    let text = Statics::global(
        shared.module,
        text.as_basic_value_enum(),
        &format!("{name}.name"),
    );
    // The type object of a derived structure is based on its base's, so `isinstance` with
    // the base is true of its objects (FFI-11).
    let base_type = match class.shape {
        CDataShape::Structure(_, Some(_)) => item,
        _ => runtime_global(shared, "typy_rt_cdata_type"),
    };
    let type_object = class_type(shared, &class, (&name, base_type))?;
    let value = context.const_struct(
        &[
            type_object.into(),
            text.into(),
            word.const_int(class.name.len() as u64, false).into(),
            half.const_int(kind, false).into(),
            half.const_int(ctype, false).into(),
            word.const_int(class.size, false).into(),
            item.into(),
            word.const_int(length, false).into(),
            word.const_int(
                u64::from(holds_pointer(&shared.tyir.cdata_classes, index)),
                false,
            )
            .into(),
        ],
        false,
    );
    Ok(Statics::global(
        shared.module,
        value.as_basic_value_enum(),
        &name,
    ))
}

/// Registers the program's array and pointer classes with the runtime as its entry starts, so
/// one made while the program runs with the item and length of one of them is that class, as
/// CPython's cache of array and pointer classes makes them one (FFI-10). A program with none
/// calls nothing.
pub(crate) fn register_classes<'ctx>(
    shared: &Shared<'_, 'ctx>,
    entry: inkwell::values::FunctionValue<'ctx>,
) -> Result<(), CodegenError> {
    let indices: Vec<u32> = shared
        .tyir
        .cdata_classes
        .iter()
        .enumerate()
        .filter(|(_, class)| matches!(class.shape, CDataShape::Array(..) | CDataShape::Pointer(_)))
        .filter_map(|(index, _)| u32::try_from(index).ok())
        .collect();
    if indices.is_empty() {
        return Ok(());
    }
    let context = shared.context;
    let pointer = context.ptr_type(AddressSpace::default());
    let mut entries = indices
        .into_iter()
        .map(|index| cdata_class(shared, index))
        .collect::<Result<Vec<PointerValue<'ctx>>, CodegenError>>()?;
    entries.push(pointer.const_null());
    let table = Statics::global(
        shared.module,
        pointer.const_array(&entries).as_basic_value_enum(),
        "typy.cdata.registry",
    );
    let register = shared
        .module
        .get_function("typy_rt_cdata_register")
        .unwrap_or_else(|| {
            shared.module.add_function(
                "typy_rt_cdata_register",
                context.void_type().fn_type(&[pointer.into()], false),
                Some(inkwell::module::Linkage::External),
            )
        });
    let Some(first) = entry
        .get_first_basic_block()
        .and_then(inkwell::basic_block::BasicBlock::get_first_instruction)
    else {
        return Err(CodegenError("the entry function has no body".to_owned()));
    };
    let builder = context.create_builder();
    builder.position_before(&first);
    builder.build_call(register, &[table.into()], "")?;
    Ok(())
}
