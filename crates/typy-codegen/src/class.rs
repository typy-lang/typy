//! Emits classes: the type object of each class, the function that writes an instance for
//! its `__repr__`, and making instances and reading and writing their attributes (ADR-0012,
//! CLS-01, CLS-08).

use inkwell::AddressSpace;
use inkwell::IntPredicate;
use inkwell::module::Linkage;
use inkwell::types::{BasicTypeEnum, StructType};
use inkwell::values::{BasicValue, BasicValueEnum, FunctionValue, PointerValue};
use typy_tyir::{TyirType, ValueId};

use crate::abi::{function_type, tuple_field, value_type};
use crate::descriptor::tuple_descriptor;
use crate::error::CodegenError;
use crate::function::{FunctionEmitter, Shared};
use crate::layout::{IMMORTAL, TYPE_TYPE_ID};
use crate::statics::Statics;

/// Returns a function the runtime defines, declared on first use.
pub(crate) fn runtime_symbol<'ctx>(
    shared: &Shared<'_, 'ctx>,
    name: &str,
    ty: inkwell::types::FunctionType<'ctx>,
) -> FunctionValue<'ctx> {
    shared.module.get_function(name).unwrap_or_else(|| {
        shared
            .module
            .add_function(name, ty, Some(Linkage::External))
    })
}

/// Returns the address of a static the runtime exports, such as a type object, declared on
/// first use.
pub(crate) fn runtime_global<'ctx>(shared: &Shared<'_, 'ctx>, name: &str) -> PointerValue<'ctx> {
    shared.module.get_global(name).map_or_else(
        || {
            let global = shared
                .module
                .add_global(shared.context.i8_type(), None, name);
            global.set_linkage(Linkage::External);
            global.as_pointer_value()
        },
        inkwell::values::GlobalValue::as_pointer_value,
    )
}

/// Returns the type of the functions that write an object for `repr`: the object in, then a
/// string and an exception out.
pub(crate) fn repr_type<'ctx>(shared: &Shared<'_, 'ctx>) -> inkwell::types::FunctionType<'ctx> {
    function_type(
        shared.context,
        &shared.tyir.tuple_types,
        &[TyirType::STR],
        TyirType::STR,
        true,
        true,
    )
}

/// Returns a constant array of the UTF-8 bytes of `text`, and its length.
fn text_global<'ctx>(
    shared: &Shared<'_, 'ctx>,
    text: &str,
    name: &str,
) -> (PointerValue<'ctx>, u64) {
    let bytes = shared.context.const_string(text.as_bytes(), false);
    let pointer = Statics::global(shared.module, bytes.as_basic_value_enum(), name);
    (pointer, text.len() as u64)
}

/// Returns the built-in container `class` derives from, through its chain of bases (CLS-48).
fn container_base(
    classes: &[typy_tyir::TyirClass],
    class: &typy_tyir::TyirClass,
) -> Option<typy_tyir::ContainerBase> {
    let mut current = class;
    for _ in 0..=classes.len() {
        if let Some(base) = current.container_base {
            return Some(base);
        }
        current = classes.get(current.base? as usize)?;
    }
    None
}

/// Returns the name of the runtime's `slot` function of the container `base`, which a class
/// derived from it takes where it defines no method of its own (CLS-48).
fn container_slot(base: typy_tyir::ContainerBase, slot: &str) -> String {
    let container = match base {
        typy_tyir::ContainerBase::Dict => "dict",
        typy_tyir::ContainerBase::List => "list",
    };
    format!("typy_rt_{container}_slot_{slot}")
}

/// Returns the address of the runtime's `slot` function of the container `container`, of
/// type `ty`, or `None` for a class derived from no container (CLS-48).
fn container_symbol<'ctx>(
    shared: &Shared<'_, 'ctx>,
    container: Option<typy_tyir::ContainerBase>,
    slot: &str,
    ty: inkwell::types::FunctionType<'ctx>,
) -> Option<PointerValue<'ctx>> {
    container.map(|base| {
        runtime_symbol(shared, &container_slot(base, slot), ty)
            .as_global_value()
            .as_pointer_value()
    })
}

/// Returns the function the type object of class `index` names to write an instance for
/// `repr`: one that calls the class's `__repr__`, or the runtime's default.
fn repr_function<'ctx>(
    shared: &Shared<'_, 'ctx>,
    index: u32,
) -> Result<FunctionValue<'ctx>, CodegenError> {
    let class = &shared.tyir.classes[index as usize];
    let default = match container_base(&shared.tyir.classes, class) {
        Some(base) => container_slot(base, "repr"),
        None if class.exception_base.is_some() => "typy_rt_exception_repr".to_owned(),
        None => "typy_rt_instance_repr".to_owned(),
    };
    match class.repr {
        Some(method) => method_writer(shared, index, method, "repr"),
        None => Ok(runtime_symbol(shared, &default, repr_type(shared))),
    }
}

/// Returns the function the type object of class `index` names to write an instance for
/// `str`, one that calls the class's `__str__`, or null when it has none and `str` is `repr`.
fn str_function<'ctx>(
    shared: &Shared<'_, 'ctx>,
    index: u32,
) -> Result<PointerValue<'ctx>, CodegenError> {
    let class = &shared.tyir.classes[index as usize];
    match (class.str, class.exception_base) {
        (Some(method), _) => Ok(method_writer(shared, index, method, "str")?
            .as_global_value()
            .as_pointer_value()),
        // An exception's `str` comes from its arguments (EXC-08), as `OSError` writes them
        // for a class derived from it (EXC-14).
        (None, Some(_)) => {
            let writer = if class.os_error {
                "typy_rt_os_error_str"
            } else {
                "typy_rt_exception_str"
            };
            Ok(runtime_symbol(shared, writer, repr_type(shared))
                .as_global_value()
                .as_pointer_value())
        }
        (None, None) => Ok(shared
            .context
            .ptr_type(AddressSpace::default())
            .const_null()),
    }
}

/// Returns a function of the writer type that calls `method`, `__repr__` or `__str__` of
/// class `index`, and adds a null exception to its string when the method cannot raise.
fn method_writer<'ctx>(
    shared: &Shared<'_, 'ctx>,
    index: u32,
    method: typy_tyir::FunctionId,
    slot: &str,
) -> Result<FunctionValue<'ctx>, CodegenError> {
    slot_writer(shared, (index, slot), method, repr_type(shared))
}

/// Returns the function the type object of class `index` names to format an instance, one
/// that calls the class's `__format__` with the instance and the specification, or null when
/// the class has none (CLS-50).
fn format_function<'ctx>(
    shared: &Shared<'_, 'ctx>,
    index: u32,
) -> Result<PointerValue<'ctx>, CodegenError> {
    let class = &shared.tyir.classes[index as usize];
    let Some(method) = class.format else {
        return Ok(shared
            .context
            .ptr_type(AddressSpace::default())
            .const_null());
    };
    let ty = function_type(
        shared.context,
        &shared.tyir.tuple_types,
        &[TyirType::STR, TyirType::STR],
        TyirType::STR,
        true,
        true,
    );
    Ok(slot_writer(shared, (index, "format"), method, ty)?
        .as_global_value()
        .as_pointer_value())
}

/// Returns the functions the type object of class `index` names to copy an instance, one that
/// calls the class's `__copy__` with the instance and one that calls its `__deepcopy__` with
/// the instance and the memo; each is null when the class has no such method (LIB-33).
fn copy_functions<'ctx>(
    shared: &Shared<'_, 'ctx>,
    index: u32,
) -> Result<(PointerValue<'ctx>, PointerValue<'ctx>), CodegenError> {
    let class = &shared.tyir.classes[index as usize];
    let null = shared
        .context
        .ptr_type(AddressSpace::default())
        .const_null();
    // The instance and the copy are objects, held as pointers, as a `str` is.
    let entries = [
        (class.copy, "copy", &[TyirType::STR][..]),
        (
            class.deep_copy,
            "deep_copy",
            &[TyirType::STR, TyirType::DICT][..],
        ),
    ];
    let mut made = [null, null];
    for (slot, (method, name, parameters)) in made.iter_mut().zip(entries) {
        let Some(method) = method else {
            continue;
        };
        let ty = function_type(
            shared.context,
            &shared.tyir.tuple_types,
            parameters,
            TyirType::STR,
            true,
            true,
        );
        *slot = slot_writer(shared, (index, name), method, ty)?
            .as_global_value()
            .as_pointer_value();
    }
    Ok((made[0], made[1]))
}

/// Returns a function of type `ty` that calls `method` of class `index` with its own
/// parameters and returns the string the method gives, with a null exception added when the
/// method cannot raise.
fn slot_writer<'ctx>(
    shared: &Shared<'_, 'ctx>,
    (index, slot): (u32, &str),
    method: typy_tyir::FunctionId,
    ty: inkwell::types::FunctionType<'ctx>,
) -> Result<FunctionValue<'ctx>, CodegenError> {
    named_writer(shared, &format!("typy.class{index}.{slot}"), method, ty)
}

/// Returns a function `name` of type `ty` that calls `method` with its arguments, and adds a
/// null exception to the result when the method cannot raise.
pub(crate) fn named_writer<'ctx>(
    shared: &Shared<'_, 'ctx>,
    name: &str,
    method: typy_tyir::FunctionId,
    ty: inkwell::types::FunctionType<'ctx>,
) -> Result<FunctionValue<'ctx>, CodegenError> {
    let function = shared.module.add_function(name, ty, Some(Linkage::Private));
    let builder = shared.context.create_builder();
    builder.position_at_end(shared.context.append_basic_block(function, ""));
    let parameters: Vec<inkwell::values::BasicMetadataValueEnum<'ctx>> =
        function.get_param_iter().map(Into::into).collect();
    let callee = shared.functions[method.0 as usize];
    let result = builder
        .build_call(callee, &parameters, "")?
        .try_as_basic_value()
        .basic()
        .ok_or_else(|| CodegenError("the method returns a string".to_owned()))?;
    let result = if shared.raising[method.0 as usize] {
        result
    } else {
        // The method cannot raise, so the writer adds a null exception to its string.
        let pair = ty
            .get_return_type()
            .ok_or_else(|| CodegenError("the writer returns a pair".to_owned()))?
            .into_struct_type();
        let pointer = shared.context.ptr_type(AddressSpace::default());
        let first = builder.build_insert_value(pair.get_undef(), result, 0, "")?;
        builder
            .build_insert_value(first, pointer.const_null(), 1, "")?
            .as_basic_value_enum()
    };
    builder.build_return(Some(&result))?;
    Ok(function)
}

/// Returns the `hash` slot of class `index`: it calls `__hash__` and reduces the `int` it
/// returns as CPython's `hash()` does (ADR-0026).
fn hash_slot<'ctx>(
    shared: &Shared<'_, 'ctx>,
    index: u32,
    method: typy_tyir::FunctionId,
) -> Result<FunctionValue<'ctx>, CodegenError> {
    let context = shared.context;
    let (word, pointer) = (
        context.i64_type(),
        context.ptr_type(AddressSpace::default()),
    );
    let function = shared.module.add_function(
        &format!("typy.class{index}.hash"),
        word.fn_type(&[pointer.into()], false),
        Some(Linkage::Private),
    );
    let builder = context.create_builder();
    builder.position_at_end(context.append_basic_block(function, ""));
    let instance = slot_parameter(function, 0)?;
    let default = word.const_zero().into();
    give_way_to_pending(shared, &builder, function, default)?;
    let value = slot_call(
        shared,
        &builder,
        function,
        method,
        &[instance.into()],
        default,
    )?;
    let reduce = runtime_symbol(
        shared,
        "typy_rt_int_hash",
        word.fn_type(&[word.into()], false),
    );
    let hash = builder
        .build_call(reduce, &[value.into()], "")?
        .try_as_basic_value()
        .basic()
        .ok_or_else(|| CodegenError("a hash is an integer".to_owned()))?;
    builder.build_return(Some(&hash))?;
    Ok(function)
}

/// Returns the `truth` slot of class `index`, which calls `__bool__` (CLS-07).
fn truth_slot<'ctx>(
    shared: &Shared<'_, 'ctx>,
    index: u32,
    method: typy_tyir::FunctionId,
) -> Result<FunctionValue<'ctx>, CodegenError> {
    let context = shared.context;
    let (byte, pointer) = (context.i8_type(), context.ptr_type(AddressSpace::default()));
    let function = shared.module.add_function(
        &format!("typy.class{index}.truth"),
        byte.fn_type(&[pointer.into()], false),
        Some(Linkage::Private),
    );
    let builder = context.create_builder();
    builder.position_at_end(context.append_basic_block(function, ""));
    let instance = slot_parameter(function, 0)?;
    let default = byte.const_zero().into();
    give_way_to_pending(shared, &builder, function, default)?;
    let truth = slot_call(
        shared,
        &builder,
        function,
        method,
        &[instance.into()],
        default,
    )?
    .into_int_value();
    let truth = builder.build_int_z_extend(truth, byte, "")?;
    builder.build_return(Some(&truth))?;
    Ok(function)
}

/// Returns the `next` and `iter` entries of class `index`, null when it has none, with the
/// item kind and the layout of what `next` writes (TYP-20).
fn iteration_entries<'ctx>(
    shared: &mut Shared<'_, 'ctx>,
    index: u32,
    class: &typy_tyir::TyirClass,
) -> Result<
    (
        PointerValue<'ctx>,
        PointerValue<'ctx>,
        u64,
        PointerValue<'ctx>,
    ),
    CodegenError,
> {
    let pointer = shared.context.ptr_type(AddressSpace::default());
    let (next, next_kind, next_tuple) = match class.next {
        Some(method) => {
            let item = shared.tyir.function(method).return_type;
            let kind = crate::descriptor::kind_code(item, &shared.tyir.tuple_types)?;
            let layout = match item {
                TyirType::Tuple(id) | TyirType::Optional(typy_tyir::OptionalBase::Tuple(id)) => {
                    crate::descriptor::tuple_descriptor(shared, id)?
                }
                _ => pointer.const_null(),
            };
            let entry = next_entry(shared, index, method, item)?;
            (entry.as_global_value().as_pointer_value(), kind, layout)
        }
        None => (pointer.const_null(), 0, pointer.const_null()),
    };
    let iter = match class.iter {
        Some(method) => iter_entry(shared, index, method)?
            .as_global_value()
            .as_pointer_value(),
        None => pointer.const_null(),
    };
    Ok((next, iter, next_kind, next_tuple))
}

/// Returns the `next` entry of class `index`: it calls `__next__` and writes the item, with the
/// reference the call gave, into the slot it is given, a word or a tuple's words, and returns
/// null, or the exception `__next__` raised (TYP-20, ADR-0065).
fn next_entry<'ctx>(
    shared: &Shared<'_, 'ctx>,
    index: u32,
    method: typy_tyir::FunctionId,
    item: TyirType,
) -> Result<FunctionValue<'ctx>, CodegenError> {
    let context = shared.context;
    let pointer = context.ptr_type(AddressSpace::default());
    let function = shared.module.add_function(
        &format!("typy.class{index}.next"),
        pointer.fn_type(&[pointer.into(), pointer.into()], false),
        Some(Linkage::Private),
    );
    let builder = context.create_builder();
    builder.position_at_end(context.append_basic_block(function, ""));
    let (instance, slot) = (slot_parameter(function, 0)?, slot_parameter(function, 1)?);
    let value = entry_call(shared, &builder, method, instance)?;
    if crate::bits::holds_words(item) {
        builder.build_store(slot, value)?;
    } else {
        let word = crate::bits::word_of(&builder, context.i64_type(), value, item)?;
        builder.build_store(slot, word)?;
    }
    builder.build_return(Some(&pointer.const_null()))?;
    Ok(function)
}

/// Returns the `iter` entry of class `index`: it calls `__iter__` and writes the iterator it
/// returns into the slot it is given, and returns null, or the exception `__iter__` raised
/// (TYP-20, ADR-0065).
fn iter_entry<'ctx>(
    shared: &Shared<'_, 'ctx>,
    index: u32,
    method: typy_tyir::FunctionId,
) -> Result<FunctionValue<'ctx>, CodegenError> {
    let context = shared.context;
    let pointer = context.ptr_type(AddressSpace::default());
    let function = shared.module.add_function(
        &format!("typy.class{index}.iter"),
        pointer.fn_type(&[pointer.into(), pointer.into()], false),
        Some(Linkage::Private),
    );
    let builder = context.create_builder();
    builder.position_at_end(context.append_basic_block(function, ""));
    let (instance, slot) = (slot_parameter(function, 0)?, slot_parameter(function, 1)?);
    let iterator = entry_call(shared, &builder, method, instance)?;
    builder.build_store(slot, iterator)?;
    builder.build_return(Some(&pointer.const_null()))?;
    Ok(function)
}

/// Calls `method` on `instance` and returns its result; when it raises, the entry returns the
/// exception.
fn entry_call<'ctx>(
    shared: &Shared<'_, 'ctx>,
    builder: &inkwell::builder::Builder<'ctx>,
    method: typy_tyir::FunctionId,
    instance: PointerValue<'ctx>,
) -> Result<BasicValueEnum<'ctx>, CodegenError> {
    let result = builder
        .build_call(shared.functions[method.0 as usize], &[instance.into()], "")?
        .try_as_basic_value()
        .basic()
        .ok_or_else(|| CodegenError("an entry's method returns a value".to_owned()))?;
    if !shared.raising[method.0 as usize] {
        return Ok(result);
    }
    let context = shared.context;
    let function = builder
        .get_insert_block()
        .and_then(inkwell::basic_block::BasicBlock::get_parent)
        .ok_or_else(|| CodegenError("an entry is built inside its function".to_owned()))?;
    let pair = result.into_struct_value();
    let value = builder.build_extract_value(pair, 0, "")?;
    let exception = builder
        .build_extract_value(pair, 1, "")?
        .into_pointer_value();
    let failed = builder.build_is_not_null(exception, "")?;
    let (raised, returned) = (
        context.append_basic_block(function, ""),
        context.append_basic_block(function, ""),
    );
    builder.build_conditional_branch(failed, raised, returned)?;
    builder.position_at_end(raised);
    builder.build_return(Some(&exception))?;
    builder.position_at_end(returned);
    Ok(value)
}

/// Returns the `equal` slot of class `index`: it calls `__eq__` when the other object is an
/// instance of the class its parameter takes, and otherwise compares identities, as
/// `NotImplemented` and CPython's fallback give (ADR-0026).
fn equal_slot<'ctx>(
    shared: &mut Shared<'_, 'ctx>,
    index: u32,
    method: typy_tyir::FunctionId,
    takes: u32,
) -> Result<FunctionValue<'ctx>, CodegenError> {
    let context = shared.context;
    let (byte, pointer) = (context.i8_type(), context.ptr_type(AddressSpace::default()));
    let takes = type_object(shared, takes)?;
    let function = shared.module.add_function(
        &format!("typy.class{index}.equal"),
        byte.fn_type(&[pointer.into(), pointer.into()], false),
        Some(Linkage::Private),
    );
    let builder = context.create_builder();
    let entry = context.append_basic_block(function, "");
    let call = context.append_basic_block(function, "");
    let identity = context.append_basic_block(function, "");
    builder.position_at_end(entry);
    let (left, right) = (slot_parameter(function, 0)?, slot_parameter(function, 1)?);
    give_way_to_pending(shared, &builder, function, byte.const_zero().into())?;
    let is_instance = crate::runtime::runtime_function(
        context,
        shared.module,
        typy_tyir::RuntimeFunction::IsInstance,
    );
    // The runtime takes the object as the word a list item is.
    let right_bits = builder.build_ptr_to_int(right, context.i64_type(), "")?;
    let accepted = builder
        .build_call(is_instance, &[right_bits.into(), takes.into()], "")?
        .try_as_basic_value()
        .basic()
        .ok_or_else(|| CodegenError("`is_instance` gives a bool".to_owned()))?
        .into_int_value();
    let accepted = builder.build_int_compare(IntPredicate::NE, accepted, byte.const_zero(), "")?;
    builder.build_conditional_branch(accepted, call, identity)?;
    builder.position_at_end(call);
    let equal = call_comparison(shared, (&builder, function), method, left, right)?;
    builder.build_return(Some(&equal))?;
    builder.position_at_end(identity);
    let same = builder.build_int_compare(
        IntPredicate::EQ,
        builder.build_ptr_to_int(left, context.i64_type(), "")?,
        builder.build_ptr_to_int(right, context.i64_type(), "")?,
        "",
    )?;
    let same = builder.build_int_z_extend(same, byte, "")?;
    builder.build_return(Some(&same))?;
    Ok(function)
}

/// Returns the `order` slot of class `index`: for the comparison the runtime asks for, by its
/// tagged code, it calls `__lt__`, `__le__`, `__gt__` or `__ge__`, or the reflected method
/// with the operands exchanged (ADR-0026).
fn order_slot<'ctx>(
    shared: &Shared<'_, 'ctx>,
    index: u32,
    methods: [Option<typy_tyir::FunctionId>; 4],
) -> Result<FunctionValue<'ctx>, CodegenError> {
    let context = shared.context;
    let (byte, word) = (context.i8_type(), context.i64_type());
    let pointer = context.ptr_type(AddressSpace::default());
    let function = shared.module.add_function(
        &format!("typy.class{index}.order"),
        byte.fn_type(&[pointer.into(), pointer.into(), word.into()], false),
        Some(Linkage::Private),
    );
    let builder = context.create_builder();
    let entry = context.append_basic_block(function, "");
    let otherwise = context.append_basic_block(function, "");
    let (left, right) = (slot_parameter(function, 0)?, slot_parameter(function, 1)?);
    builder.position_at_end(entry);
    give_way_to_pending(shared, &builder, function, byte.const_zero().into())?;
    let dispatch = builder
        .get_insert_block()
        .ok_or_else(|| CodegenError("the slot has a block".to_owned()))?;
    let code = function
        .get_nth_param(2)
        .ok_or_else(|| CodegenError("the slot takes a comparison".to_owned()))?
        .into_int_value();
    // `<`, `<=`, `>` and `>=` are the comparisons 2 to 5, tagged as `int` words; `a > b` is
    // `b < a` when only the reflected method is defined.
    let mut cases = Vec::new();
    for (position, method) in (2_u64..).zip(methods) {
        let reflected = methods[[2, 3, 0, 1][usize::try_from(position - 2).unwrap_or(0)]];
        let (callee, first, second) = match (method, reflected) {
            (Some(method), _) => (method, left, right),
            (None, Some(method)) => (method, right, left),
            (None, None) => continue,
        };
        let block = context.append_basic_block(function, "");
        builder.position_at_end(block);
        let result = call_comparison(shared, (&builder, function), callee, first, second)?;
        builder.build_return(Some(&result))?;
        cases.push((word.const_int((position << 1) | 1, false), block));
    }
    builder.position_at_end(otherwise);
    builder.build_return(Some(&byte.const_zero()))?;
    builder.position_at_end(dispatch);
    builder.build_switch(code, otherwise, &cases)?;
    Ok(function)
}

/// Calls a comparison method and returns its `bool` as a byte, false when it raised.
fn call_comparison<'ctx>(
    shared: &Shared<'_, 'ctx>,
    (builder, function): (&inkwell::builder::Builder<'ctx>, FunctionValue<'ctx>),
    method: typy_tyir::FunctionId,
    left: PointerValue<'ctx>,
    right: PointerValue<'ctx>,
) -> Result<BasicValueEnum<'ctx>, CodegenError> {
    let byte = shared.context.i8_type();
    let arguments = [left.into(), right.into()];
    let default = byte.const_zero().into();
    let result = slot_call(shared, builder, function, method, &arguments, default)?;
    Ok(builder
        .build_int_z_extend(result.into_int_value(), byte, "")?
        .into())
}

/// Calls `method` from the slot `function` and returns its result. A method that may raise
/// leaves the exception it raised with the runtime, and the slot returns `default`, since a
/// slot cannot pass an exception on (CLS-22, ADR-0039).
fn slot_call<'ctx>(
    shared: &Shared<'_, 'ctx>,
    builder: &inkwell::builder::Builder<'ctx>,
    function: FunctionValue<'ctx>,
    method: typy_tyir::FunctionId,
    arguments: &[inkwell::values::BasicMetadataValueEnum<'ctx>],
    default: BasicValueEnum<'ctx>,
) -> Result<BasicValueEnum<'ctx>, CodegenError> {
    let result = builder
        .build_call(shared.functions[method.0 as usize], arguments, "")?
        .try_as_basic_value()
        .basic()
        .ok_or_else(|| CodegenError("a slot's method returns a value".to_owned()))?;
    if !shared.raising[method.0 as usize] {
        return Ok(result);
    }
    let context = shared.context;
    let pair = result.into_struct_value();
    let value = builder.build_extract_value(pair, 0, "")?;
    let exception = builder
        .build_extract_value(pair, 1, "")?
        .into_pointer_value();
    let failed = builder.build_is_not_null(exception, "")?;
    let (raised, returned) = (
        context.append_basic_block(function, ""),
        context.append_basic_block(function, ""),
    );
    builder.build_conditional_branch(failed, raised, returned)?;
    builder.position_at_end(raised);
    let pointer = context.ptr_type(AddressSpace::default());
    let keep = runtime_symbol(
        shared,
        "typy_rt_slot_failed",
        context.void_type().fn_type(&[pointer.into()], false),
    );
    builder.build_call(keep, &[exception.into()], "")?;
    builder.build_return(Some(&default))?;
    builder.position_at_end(returned);
    Ok(value)
}

/// Returns from the slot `function` with `default` when a slot's method raised an exception
/// the program has not raised yet, so no method of the program runs after it, as none would
/// in CPython; only a program with a slot method that may raise tests it (CLS-22, ADR-0039).
fn give_way_to_pending<'ctx>(
    shared: &Shared<'_, 'ctx>,
    builder: &inkwell::builder::Builder<'ctx>,
    function: FunctionValue<'ctx>,
    default: BasicValueEnum<'ctx>,
) -> Result<(), CodegenError> {
    if !raising_slots(shared) {
        return Ok(());
    }
    let context = shared.context;
    let byte = context.i8_type();
    let pending = runtime_symbol(shared, "typy_rt_slot_pending", byte.fn_type(&[], false));
    let pending = builder
        .build_call(pending, &[], "")?
        .try_as_basic_value()
        .basic()
        .ok_or_else(|| CodegenError("the runtime answers with a bool".to_owned()))?
        .into_int_value();
    let pending = builder.build_int_compare(IntPredicate::NE, pending, byte.const_zero(), "")?;
    let (stop, run) = (
        context.append_basic_block(function, ""),
        context.append_basic_block(function, ""),
    );
    builder.build_conditional_branch(pending, stop, run)?;
    builder.position_at_end(stop);
    builder.build_return(Some(&default))?;
    builder.position_at_end(run);
    Ok(())
}

/// Returns true when a method a slot of a class of the program calls may raise.
fn raising_slots(shared: &Shared<'_, '_>) -> bool {
    shared.tyir.classes.iter().any(|class| {
        class
            .equal
            .map(|(method, _)| method)
            .into_iter()
            .chain(class.order.iter().flatten().copied())
            .chain(class.hash)
            .chain(class.truth)
            .any(|method| shared.raising[method.0 as usize])
    })
}

/// Returns a pointer parameter of a slot function.
fn slot_parameter(
    function: FunctionValue<'_>,
    position: u32,
) -> Result<PointerValue<'_>, CodegenError> {
    Ok(function
        .get_nth_param(position)
        .ok_or_else(|| CodegenError("the slot takes the objects".to_owned()))?
        .into_pointer_value())
}

/// Returns the base a class's type object names and its public type: for a copy of a generic
/// class, the generic class both times, so `isinstance` holds and `type()` gives it
/// (ADR-0028); otherwise the class's base, the runtime's `tuple` for a named tuple (CLS-27) or
/// its `object`, and null.
fn bases<'ctx>(
    shared: &mut Shared<'_, 'ctx>,
    class: &typy_tyir::TyirClass,
) -> Result<(PointerValue<'ctx>, PointerValue<'ctx>), CodegenError> {
    let pointer = shared.context.ptr_type(AddressSpace::default());
    let public = match class.public {
        Some(generic) => type_object(shared, generic)?,
        None => pointer.const_null(),
    };
    let base = match (class.public.or(class.base), class.exception_base) {
        (Some(base), _) | (_, Some(typy_tyir::TypeObjectRef::Class(base))) => {
            type_object(shared, base)?
        }
        (None, Some(reference)) => {
            let symbol = reference
                .runtime_symbol()
                .ok_or_else(|| CodegenError("a runtime class has a symbol".to_owned()))?;
            runtime_global(shared, &symbol)
        }
        (None, None) if class.tuple_base => runtime_global(shared, "typy_rt_type_tuple"),
        (None, None) if class.container_base == Some(typy_tyir::ContainerBase::Dict) => {
            runtime_global(shared, "typy_rt_type_dict")
        }
        (None, None) if class.container_base == Some(typy_tyir::ContainerBase::List) => {
            runtime_global(shared, "typy_rt_type_list")
        }
        (None, None) => runtime_global(shared, "typy_rt_object"),
    };
    Ok((base, public))
}

/// Returns the descriptor of a class's boxed constructor, which a call of an `Any` value
/// holding the class runs, or null when the class has none (ADR-0128).
fn constructor_descriptor<'ctx>(
    shared: &mut Shared<'_, 'ctx>,
    constructor: Option<typy_tyir::FunctionId>,
) -> Result<PointerValue<'ctx>, CodegenError> {
    let null = shared
        .context
        .ptr_type(AddressSpace::default())
        .const_null();
    let Some(entry) = constructor else {
        return Ok(null);
    };
    crate::function_object::function_object(shared, entry)?;
    Ok(shared.statics.function_descriptor(entry.0).unwrap_or(null))
}

/// Returns the layout of a runtime `TypeObject`, which the runtime reads.
pub(crate) fn type_object_type(context: &inkwell::context::Context) -> StructType<'_> {
    let (half, word) = (context.i32_type(), context.i64_type());
    let pointer = context.ptr_type(AddressSpace::default());
    let header = context.struct_type(&[half.into(), half.into()], false);
    context.struct_type(
        &[
            header.into(),
            pointer.into(),
            word.into(),
            pointer.into(),
            pointer.into(),
            pointer.into(),
            pointer.into(),
            pointer.into(),
            pointer.into(),
            pointer.into(),
            word.into(),
            pointer.into(),
            pointer.into(),
            pointer.into(),
            // `next`, `iter`, the kind of the items `next` writes and their layout (TYP-20).
            pointer.into(),
            pointer.into(),
            word.into(),
            pointer.into(),
            // The descriptor of the boxed constructor (ADR-0128).
            pointer.into(),
            // `format`, which calls `__format__` (CLS-50).
            pointer.into(),
            // `copy` and `deep_copy`, which call `__copy__` and `__deepcopy__` (LIB-33).
            pointer.into(),
            pointer.into(),
        ],
        false,
    )
}

/// Returns the layout of a class's type object followed by its method table, which only the
/// program reads (ADR-0021).
fn class_object_type(context: &inkwell::context::Context, methods: u32) -> StructType<'_> {
    let pointer = context.ptr_type(AddressSpace::default());
    context.struct_type(
        &[
            type_object_type(context).into(),
            pointer.array_type(methods).into(),
        ],
        false,
    )
}

/// Returns the hash, truth, equality and order slots of the type object of class `index`: the
/// class's own methods, or what its base gives.
fn value_slots<'ctx>(
    shared: &mut Shared<'_, 'ctx>,
    index: u32,
) -> Result<ValueSlots<'ctx>, CodegenError> {
    let class = &shared.tyir.classes[index as usize];
    let context = shared.context;
    let word = context.i64_type();
    let pointer = context.ptr_type(AddressSpace::default());
    // An instance of a class derived from `dict` or `list` is unhashable, and is true, equal
    // and ordered as the built-in is where the class defines no method (CLS-48).
    let container = container_base(&shared.tyir.classes, class);
    let hash = match class.hash {
        Some(method) => hash_slot(shared, index, method)?
            .as_global_value()
            .as_pointer_value(),
        None if container.is_some() => pointer.const_null(),
        None => runtime_symbol(
            shared,
            "typy_rt_identity_hash",
            word.fn_type(&[pointer.into()], false),
        )
        .as_global_value()
        .as_pointer_value(),
    };
    let bool_type = context.bool_type();
    let truth = match class.truth {
        Some(method) => truth_slot(shared, index, method)?
            .as_global_value()
            .as_pointer_value(),
        None => container_symbol(
            shared,
            container,
            "truth",
            bool_type.fn_type(&[pointer.into()], false),
        )
        .unwrap_or_else(|| pointer.const_null()),
    };
    let equal = match class.equal {
        Some((method, takes)) => equal_slot(shared, index, method, takes)?
            .as_global_value()
            .as_pointer_value(),
        None => container_symbol(
            shared,
            container,
            "equal",
            bool_type.fn_type(&[pointer.into(), pointer.into()], false),
        )
        .unwrap_or_else(|| pointer.const_null()),
    };
    let order = if class.order.iter().any(Option::is_some) {
        order_slot(shared, index, class.order)?
            .as_global_value()
            .as_pointer_value()
    } else if container == Some(typy_tyir::ContainerBase::List) {
        container_symbol(
            shared,
            container,
            "order",
            bool_type.fn_type(&[pointer.into(), pointer.into(), word.into()], false),
        )
        .unwrap_or_else(|| pointer.const_null())
    } else {
        pointer.const_null()
    };
    Ok((hash, truth, equal, order))
}

/// The hash, truth, equality and order slots of a type object.
type ValueSlots<'ctx> = (
    PointerValue<'ctx>,
    PointerValue<'ctx>,
    PointerValue<'ctx>,
    PointerValue<'ctx>,
);

/// Returns the address of the type object of class `index`, emitting it on first use: an
/// immortal object of type `type`, whose base is the class's base or the runtime's `object`,
/// followed by the class's method table.
pub(crate) fn type_object<'ctx>(
    shared: &mut Shared<'_, 'ctx>,
    index: u32,
) -> Result<PointerValue<'ctx>, CodegenError> {
    if let Some(pointer) = shared.statics.type_object(index) {
        return Ok(pointer);
    }
    let class = &shared.tyir.classes[index as usize];
    // The global exists before its contents, so a slot function of the class, such as one
    // whose `__eq__` takes the class itself, can name the class's type object.
    let count = u32::try_from(class.methods.len()).unwrap_or(u32::MAX);
    let global = shared.module.add_global(
        class_object_type(shared.context, count),
        None,
        &format!("typy.class{index}"),
    );
    // A type object is its class's identity, which `isinstance`, `type(x) is C` and the
    // switch over the copies of a generic class compare, so two copies whose type objects
    // hold the same bytes keep addresses of their own (GEN-14).
    global.set_constant(true);
    global.set_linkage(Linkage::Private);
    shared
        .statics
        .add_type_object(index, global.as_pointer_value());
    let fields = tuple_descriptor(shared, class.fields)?;
    let context = shared.context;
    let (half, word) = (context.i32_type(), context.i64_type());
    let pointer = context.ptr_type(AddressSpace::default());
    let (name, name_length) = text_global(shared, &class.name, &format!("typy.class{index}.name"));
    let (module, module_length) =
        text_global(shared, &class.module, &format!("typy.class{index}.module"));
    let (base, public) = bases(shared, class)?;
    let (hash, truth, equal, order) = value_slots(shared, index)?;
    let repr = repr_function(shared, index)?;
    let str = str_function(shared, index)?;
    let (next, iter, next_kind, next_tuple) = iteration_entries(shared, index, class)?;
    let constructor = constructor_descriptor(shared, class.constructor)?;
    let format = format_function(shared, index)?;
    let (copy, deep_copy) = copy_functions(shared, index)?;
    let header = context.const_struct(
        &[
            half.const_int(u64::from(IMMORTAL), false).into(),
            half.const_int(u64::from(TYPE_TYPE_ID), false).into(),
        ],
        false,
    );
    let object = type_object_type(context).const_named_struct(&[
        header.into(),
        name.into(),
        word.const_int(name_length, false).into(),
        base.into(),
        truth.into(),
        hash.into(),
        equal.into(),
        order.into(),
        repr.as_global_value().as_pointer_value().into(),
        module.into(),
        word.const_int(module_length, false).into(),
        fields.into(),
        str.into(),
        public.into(),
        next.into(),
        iter.into(),
        word.const_int(next_kind, false).into(),
        next_tuple.into(),
        constructor.into(),
        format.into(),
        copy.into(),
        deep_copy.into(),
    ]);
    let methods: Vec<PointerValue<'ctx>> = class
        .methods
        .iter()
        .map(|method| {
            shared.functions[method.0 as usize]
                .as_global_value()
                .as_pointer_value()
        })
        .collect();
    let class_object = class_object_type(context, count)
        .const_named_struct(&[object.into(), pointer.const_array(&methods).into()]);
    global.set_initializer(&class_object.as_basic_value_enum());
    Ok(global.as_pointer_value())
}

impl<'ctx> FunctionEmitter<'_, '_, 'ctx> {
    /// Returns the function at `slot` of the method table of the class of `instance`, an
    /// instance of class `class` or of one derived from it, with the type of `class`'s entry
    /// (ADR-0021). An instance and an exception both hold their class after their header.
    pub(crate) fn method(
        &mut self,
        class: u32,
        slot: u32,
        instance: ValueId,
    ) -> Result<(PointerValue<'ctx>, inkwell::types::FunctionType<'ctx>), CodegenError> {
        let entry = self
            .shared
            .tyir
            .classes
            .get(class as usize)
            .and_then(|owner| owner.methods.get(slot as usize))
            .ok_or_else(|| CodegenError(format!("class#{class} has no method#{slot}")))?;
        let function_type = self.shared.functions[entry.0 as usize].get_type();
        let context = self.shared.context;
        let pointer = context.ptr_type(AddressSpace::default());
        let object = self.value(instance)?.into_pointer_value();
        let header = context.struct_type(&[pointer.into(), pointer.into()], false);
        let class_field = self.builder.build_struct_gep(header, object, 1, "")?;
        let class_object = self
            .builder
            .build_load(pointer, class_field, "")?
            .into_pointer_value();
        // The entries before `slot`, then the entry, laid out as the table is.
        let reach = context.struct_type(
            &[
                type_object_type(context).into(),
                pointer.array_type(slot).into(),
                pointer.into(),
            ],
            false,
        );
        let address = self.builder.build_struct_gep(reach, class_object, 2, "")?;
        let function = self
            .builder
            .build_load(pointer, address, "")?
            .into_pointer_value();
        Ok((function, function_type))
    }

    /// Returns the layout of an instance of the class of `object`: its header, its class, then
    /// its attributes as a tuple, with the attributes' types and the position of the tuple. An
    /// exception of class `class` holds its fixed part, then its attributes (ADR-0013).
    fn instance_layout(
        &self,
        object: ValueId,
        class: Option<u32>,
    ) -> Result<(StructType<'ctx>, Vec<TyirType>, u32), CodegenError> {
        let ty = self.function.value(object).ty;
        let class = match (ty, class) {
            (_, Some(index)) => self.shared.tyir.classes.get(index as usize),
            (TyirType::Object(id), None) => self.shared.tyir.class(id),
            _ => None,
        }
        .ok_or_else(|| CodegenError(format!("v{} is not an instance", object.0)))?;
        let tuples = &self.shared.tyir.tuple_types;
        let items = tuples.items(class.fields).unwrap_or_default().to_vec();
        let fields = value_type(self.shared.context, tuples, TyirType::Tuple(class.fields))
            .ok_or_else(|| CodegenError("attributes have a type".to_owned()))?;
        let context = self.shared.context;
        // An exception's, a dict's or a list's fixed part comes before the attributes
        // (ADR-0024, ADR-0143).
        let prefix = if class.exception_base.is_some() {
            Some(crate::layout::EXCEPTION_PREFIX)
        } else {
            match container_base(&self.shared.tyir.classes, class) {
                Some(typy_tyir::ContainerBase::Dict) => Some(crate::layout::DICT_PREFIX),
                Some(typy_tyir::ContainerBase::List) => Some(crate::layout::LIST_PREFIX),
                None => None,
            }
        };
        if let Some(prefix) = prefix {
            let fixed = context.i8_type().array_type(prefix);
            let layout = context.struct_type(&[fixed.into(), fields], false);
            return Ok((layout, items, 1));
        }
        let layout = context.struct_type(
            &[
                context.i64_type().into(),
                context.ptr_type(AddressSpace::default()).into(),
                fields,
            ],
            false,
        );
        Ok((layout, items, 2))
    }

    /// Returns the address of the attribute at `index` of `object`, with its type, or `None`
    /// for an attribute of type `None`, which takes no room.
    fn field_address(
        &self,
        object: ValueId,
        class: Option<u32>,
        index: u32,
    ) -> Result<Option<(PointerValue<'ctx>, BasicTypeEnum<'ctx>)>, CodegenError> {
        let (layout, items, position) = self.instance_layout(object, class)?;
        let Some(field) = tuple_field(&self.shared.tyir.tuple_types, &items, index as usize) else {
            return Ok(None);
        };
        let fields = layout
            .get_field_type_at_index(position)
            .ok_or_else(|| CodegenError("an instance has attributes".to_owned()))?
            .into_struct_type();
        let field_type = fields
            .get_field_type_at_index(field)
            .ok_or_else(|| CodegenError(format!("attribute {index} has a type")))?;
        let pointer = self.value(object)?.into_pointer_value();
        let attributes = self
            .builder
            .build_struct_gep(layout, pointer, position, "")?;
        let address = self
            .builder
            .build_struct_gep(fields, attributes, field, "")?;
        Ok(Some((address, field_type)))
    }

    /// Returns a new instance of class `class`.
    pub(crate) fn new_instance(
        &mut self,
        class: u32,
    ) -> Result<BasicValueEnum<'ctx>, CodegenError> {
        let type_object = type_object(self.shared, class)?;
        let pointer = self.shared.context.ptr_type(AddressSpace::default());
        let allocate = runtime_symbol(
            self.shared,
            "typy_rt_instance_new",
            pointer.fn_type(&[pointer.into()], false),
        );
        self.builder
            .build_call(allocate, &[type_object.into()], "")?
            .try_as_basic_value()
            .basic()
            .ok_or_else(|| CodegenError("the runtime returns the instance".to_owned()))
    }

    /// Returns the attribute at `index` of `object`, or `None` for an attribute of type `None`.
    pub(crate) fn field(
        &mut self,
        object: ValueId,
        class: Option<u32>,
        index: u32,
    ) -> Result<Option<BasicValueEnum<'ctx>>, CodegenError> {
        let Some((address, ty)) = self.field_address(object, class, index)? else {
            return Ok(None);
        };
        Ok(Some(self.builder.build_load(ty, address, "")?))
    }

    /// Stores `value` in the attribute at `index` of `object`.
    pub(crate) fn set_field(
        &mut self,
        object: ValueId,
        class: Option<u32>,
        index: u32,
        value: ValueId,
    ) -> Result<(), CodegenError> {
        if let Some((address, _)) = self.field_address(object, class, index)? {
            let value = self.value(value)?;
            self.builder.build_store(address, value)?;
        }
        Ok(())
    }

    /// Returns whether two objects are one, by address.
    pub(crate) fn identical(
        &mut self,
        left: ValueId,
        right: ValueId,
    ) -> Result<BasicValueEnum<'ctx>, CodegenError> {
        let left = self.value(left)?.into_pointer_value();
        let right = self.value(right)?.into_pointer_value();
        Ok(self
            .builder
            .build_int_compare(IntPredicate::EQ, left, right, "")?
            .into())
    }
}
