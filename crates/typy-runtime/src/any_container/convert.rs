//! An `Any` value converted to a container of declared item types (TYP-25, ADR-0127): the
//! same object when it holds its items as declared, else a new container of its items, each
//! converted as an `Any` value converts to its declared type.
//!
//! The compiler describes the declared type in a shape, a short text read here:
//!
//! | Shape | Type | Item kind |
//! | --- | --- | --- |
//! | `L` item, `S` item, `T` item | `list`, `set`, `tuple[T, ...]` | object |
//! | `D` key value | `dict` | object |
//! | `i`, `f`, `b`, `n` | `int`, `float`, `bool`, `None` | held by value |
//! | `s`, `y` | `str`, `bytes` | object |
//! | `c` index `.` | the class at `index` of the classes given | object |
//! | `a` | `Any` or `object` | open |
//! | `o` item | the item or `None` | optional |
//!
//! The item kind of each shape is the one the compiler gives a container of that type.

#![allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]

use crate::dict::DictObject;
use crate::exception::ExceptionKind;
use crate::header::{
    BYTES_TYPE_ID, DICT_TYPE_ID, LIST_TYPE_ID, NONE_OBJECT_TYPE_ID, ObjectHeader, SET_TYPE_ID,
    STR_TYPE_ID, TUPLE_TYPE_ID,
};
use crate::list::{ItemKind, ItemType, ListObject, OPEN_ITEMS};
use crate::message::MessageBuffer;
use crate::refcount::{typy_rt_decrement, typy_rt_increment};
use crate::set::SetObject;
use crate::string::StrObject;
use crate::type_object::{TypeObject, type_of};
use crate::{ExceptionObject, Raising};

/// Returns `object` as the container `shape` describes, with a reference of its own, or the
/// `TypeError` of a value of another type or of an item that does not convert, such as
/// `Any holds str, not int`.
///
/// # Safety
///
/// `object` points to a live object, `shape` to a live `str` the compiler wrote, and
/// `classes` to a live list of the type objects the shape names.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_to_container(
    object: *mut ObjectHeader,
    shape: *const StrObject,
    classes: *const ListObject,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let shape = crate::string::ascii_bytes(shape).unwrap_or_default();
        match converted(object, shape, &*classes) {
            Ok(container) => Raising::ok(container),
            Err(exception) => Raising::error(core::ptr::null_mut(), exception),
        }
    }
}

/// Returns true when `object` is the container `shape` describes, holding its items as
/// declared, so a guard narrows it to that type as the same object (TYP-37, ADR-0159).
///
/// # Safety
///
/// `object` points to a live object, `shape` to a live `str` the compiler wrote, and
/// `classes` to a live list of the type objects the shape names.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_container_is(
    object: *mut ObjectHeader,
    shape: *const StrObject,
    classes: *const ListObject,
) -> bool {
    // SAFETY: the caller's guarantee.
    unsafe {
        let shape = crate::string::ascii_bytes(shape).unwrap_or_default();
        !shape.is_empty() && conforms(object, shape, &*classes)
    }
}

/// Returns `object` as the container `shape` describes, with a reference of its own.
///
/// # Safety
///
/// As for `typy_rt_any_to_container`; `shape` starts with a container.
unsafe fn converted(
    object: *mut ObjectHeader,
    shape: &[u8],
    classes: &ListObject,
) -> Result<*mut ObjectHeader, *mut ExceptionObject> {
    // SAFETY: the caller's guarantee.
    unsafe {
        if (*object).type_id != container_type(shape) {
            return Err(refused(object, shape, classes));
        }
        if same(object, shape, classes) {
            typy_rt_increment(object);
            return Ok(object);
        }
        copied(object, shape, classes)
    }
}

/// Returns the type ID of the container a shape describes.
fn container_type(shape: &[u8]) -> u32 {
    match shape.first() {
        Some(b'L') => LIST_TYPE_ID,
        Some(b'S') => SET_TYPE_ID,
        Some(b'T') => TUPLE_TYPE_ID,
        _ => DICT_TYPE_ID,
    }
}

/// Returns true when `object`, of the container type `shape` describes, holds its items as
/// the shape declares them: under the declared item kinds, and each object item of a declared
/// type passing its test.
///
/// # Safety
///
/// `object` points to a live container of the shape's type, and the shape is the compiler's.
unsafe fn same(object: *mut ObjectHeader, shape: &[u8], classes: &ListObject) -> bool {
    // SAFETY: the caller's guarantee; each item read is live.
    unsafe {
        let first = &shape[1..];
        match shape[0] {
            b'L' | b'T' => {
                let list = &*object.cast::<ListObject>();
                held_as(list.item_type(), first)
                    && (0..list.length).all(|index| passes(list.item(index), first, classes))
            }
            b'S' => {
                let set = &*object.cast::<SetObject>();
                held_as(set.item_type(), first)
                    && set
                        .active()
                        .all(|slot| passes(set.item(slot), first, classes))
            }
            _ => {
                let dict = &*object.cast::<DictObject>();
                let second = &first[shape_length(first)..];
                held_as(dict.key_type(), first)
                    && held_as(dict.value_type(), second)
                    && dict.live_entries().all(|position| {
                        passes(dict.key(position), first, classes)
                            && passes(dict.value(position), second, classes)
                    })
            }
        }
    }
}

/// Returns true when a container holds its items under the item kind of `shape`.
fn held_as(item_type: ItemType, shape: &[u8]) -> bool {
    item_type == ItemType::of(kind_code(shape), core::ptr::null())
}

/// Returns true when `item`, held under the item kind of `shape`, is of the type `shape`
/// declares: a value held by value always is, and an object is when it passes its test.
///
/// # Safety
///
/// `item` is a live item of the shape's item kind.
unsafe fn passes(item: u64, shape: &[u8], classes: &ListObject) -> bool {
    match ItemKind::from_code(kind_code(shape)) {
        // SAFETY: the caller's guarantee: an object item points to a live object, and an
        // optional one is null for `None`.
        ItemKind::Object | ItemKind::OptionalObject => unsafe {
            let object = core::ptr::with_exposed_provenance_mut::<ObjectHeader>(
                usize::try_from(item).unwrap_or(0),
            );
            object.is_null() || conforms(object, shape, classes)
        },
        _ => true,
    }
}

/// Returns true when `object` is of the object type `shape` declares, and a container of it
/// holds its items as declared. A value held by value never comes here: its item kind alone
/// says its type.
///
/// # Safety
///
/// `object` points to a live object, and the shape is the compiler's.
unsafe fn conforms(object: *mut ObjectHeader, shape: &[u8], classes: &ListObject) -> bool {
    // SAFETY: the caller's guarantee.
    unsafe {
        let type_id = (*object).type_id;
        match shape[0] {
            b's' => type_id == STR_TYPE_ID,
            b'y' => type_id == BYTES_TYPE_ID,
            b'a' => true,
            b'c' => {
                crate::exception::classes::derives_from(type_of(object), &*class_at(shape, classes))
            }
            b'o' => type_id == NONE_OBJECT_TYPE_ID || conforms(object, &shape[1..], classes),
            b'L' | b'S' | b'T' | b'D' => {
                type_id == container_type(shape) && same(object, shape, classes)
            }
            _ => false,
        }
    }
}

/// Returns a new container of the type `shape` describes, of the items of `object` converted
/// in order.
///
/// # Safety
///
/// `object` points to a live container of the shape's type, and the shape is the compiler's.
unsafe fn copied(
    object: *mut ObjectHeader,
    shape: &[u8],
    classes: &ListObject,
) -> Result<*mut ObjectHeader, *mut ExceptionObject> {
    let first = &shape[1..];
    let word = |shape: &[u8]| crate::word::small(usize::try_from(kind_code(shape)).unwrap_or(0));
    // SAFETY: the caller's guarantee; each item read is live, and each converted one moves
    // into the new container, which is released when an item does not convert.
    unsafe {
        match shape[0] {
            b'L' | b'T' => {
                let list = &*object.cast::<ListObject>();
                let made = crate::list::typy_rt_list_new(word(first), crate::word::small(0), 0);
                for index in 0..list.length {
                    match item_converted(list.item_type(), list.item(index), first, classes) {
                        Ok(item) => crate::list::typy_rt_list_append_moved(made, item),
                        Err(exception) => return released(made.cast(), exception),
                    }
                }
                if shape[0] == b'T' {
                    crate::list::typy_rt_tuple_seal(made);
                }
                Ok(made.cast())
            }
            b'S' => {
                let set = &*object.cast::<SetObject>();
                let made = crate::set::typy_rt_set_new(word(first), 0);
                for slot in set.active() {
                    match item_converted(set.item_type(), set.item(slot), first, classes) {
                        Ok(item) => crate::set::typy_rt_set_add_moved(made, item),
                        Err(exception) => return released(made.cast(), exception),
                    }
                }
                Ok(made.cast())
            }
            _ => {
                let dict = &*object.cast::<DictObject>();
                let second = &first[shape_length(first)..];
                let made = crate::dict::typy_rt_dict_new(
                    word(first),
                    0,
                    word(second),
                    0,
                    crate::word::small(0),
                );
                for position in dict.live_entries() {
                    let key = item_converted(dict.key_type(), dict.key(position), first, classes);
                    let key = match key {
                        Ok(key) => key,
                        Err(exception) => return released(made.cast(), exception),
                    };
                    let value = dict.value(position);
                    match item_converted(dict.value_type(), value, second, classes) {
                        Ok(value) => crate::dict::typy_rt_dict_set_moved(made, key, value),
                        Err(exception) => {
                            ItemType::of(kind_code(first), core::ptr::null()).release(key);
                            return released(made.cast(), exception);
                        }
                    }
                }
                Ok(made.cast())
            }
        }
    }
}

/// Releases a container left unfinished, and gives back the exception that ended it.
///
/// # Safety
///
/// `container` points to a live container the caller owns.
unsafe fn released(
    container: *mut ObjectHeader,
    exception: *mut ExceptionObject,
) -> Result<*mut ObjectHeader, *mut ExceptionObject> {
    // SAFETY: the caller's guarantee.
    unsafe { typy_rt_decrement(container) };
    Err(exception)
}

/// Returns `item`, of `item_type`, as an item of the type `shape` declares, with a reference
/// of its own.
///
/// # Safety
///
/// `item` is a live item of `item_type`, and the shape is the compiler's.
unsafe fn item_converted(
    item_type: ItemType,
    item: u64,
    shape: &[u8],
    classes: &ListObject,
) -> Result<u64, *mut ExceptionObject> {
    // SAFETY: the caller's guarantee; the object made here is released.
    unsafe {
        let object = item_type.object(item);
        let converted = object_converted(object, shape, classes);
        typy_rt_decrement(object);
        converted
    }
}

/// Returns `object` as an item of the type `shape` declares, with a reference of its own: a
/// value held by value as its kind takes it, an object that passes its test as it is, and a
/// container converted by this rule again.
///
/// # Safety
///
/// `object` points to a live object, and the shape is the compiler's.
unsafe fn object_converted(
    object: *mut ObjectHeader,
    shape: &[u8],
    classes: &ListObject,
) -> Result<u64, *mut ExceptionObject> {
    let item_type = ItemType::of(kind_code(shape), core::ptr::null());
    // SAFETY: the caller's guarantee.
    unsafe {
        let none = (*object).type_id == NONE_OBJECT_TYPE_ID;
        let found = match (shape[0], item_type.kind()) {
            // A value held by value, or `None` of an optional item, is the item its kind takes.
            (b'i' | b'f' | b'b' | b'n', _)
            | (b'o', ItemKind::OptionalInt | ItemKind::OptionalFloat | ItemKind::OptionalBool) => {
                item_type.taken(object)
            }
            (b'o', _) if none => Some(0),
            // An optional container of its own type converts by its rule; any other value is
            // refused as the optional type.
            (b'o', _)
                if matches!(shape[1], b'L' | b'S' | b'T' | b'D')
                    && (*object).type_id == container_type(&shape[1..]) =>
            {
                return converted(object, &shape[1..], classes)
                    .map(|container| container.expose_provenance() as u64);
            }
            (b'L' | b'S' | b'T' | b'D', _) => {
                return converted(object, shape, classes)
                    .map(|container| container.expose_provenance() as u64);
            }
            _ if conforms(object, shape, classes) => {
                typy_rt_increment(object);
                Some(object.expose_provenance() as u64)
            }
            _ => None,
        };
        found.ok_or_else(|| refused(object, shape, classes))
    }
}

/// Returns the code of the item kind a container of the type `shape` declares holds it as.
fn kind_code(shape: &[u8]) -> u32 {
    let code = match shape[0] {
        b'i' => ItemKind::Int,
        b'f' => ItemKind::Float,
        b'b' => ItemKind::Bool,
        b'n' => ItemKind::NoneValue,
        b'a' => return OPEN_ITEMS,
        b'o' => match shape[1] {
            b'i' => ItemKind::OptionalInt,
            b'f' => ItemKind::OptionalFloat,
            b'b' => ItemKind::OptionalBool,
            _ => ItemKind::OptionalObject,
        },
        _ => ItemKind::Object,
    };
    code as u32
}

/// Returns the number of bytes of the shape that starts `shape`.
fn shape_length(shape: &[u8]) -> usize {
    match shape[0] {
        b'c' => shape
            .iter()
            .position(|byte| *byte == b'.')
            .map_or(1, |end| end + 1),
        b'o' | b'L' | b'S' | b'T' => 1 + shape_length(&shape[1..]),
        b'D' => {
            let key = 1 + shape_length(&shape[1..]);
            key + shape_length(&shape[key..])
        }
        _ => 1,
    }
}

/// Returns the type object a shape `c` names among `classes`.
///
/// # Safety
///
/// The shape starts with `c` and an index of `classes`, a live list of type objects.
unsafe fn class_at(shape: &[u8], classes: &ListObject) -> *const TypeObject {
    let index = shape[1..]
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .fold(0, |index, digit| index * 10 + usize::from(digit - b'0'));
    // SAFETY: the caller's guarantee.
    core::ptr::with_exposed_provenance(usize::try_from(unsafe { classes.item(index) }).unwrap_or(0))
}

/// Returns the `TypeError` of `object` where a value of the type `shape` declares is needed:
/// `Any holds str, not int`.
///
/// # Safety
///
/// `object` points to a live object, and the shape is the compiler's.
unsafe fn refused(
    object: *mut ObjectHeader,
    shape: &[u8],
    classes: &ListObject,
) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    message.push_str("Any holds ");
    // SAFETY: the caller's guarantee.
    unsafe {
        message.push_str(type_of(object).name());
        message.push_str(", not ");
        written(&mut message, shape, classes);
    }
    message.raise(ExceptionKind::TypeError)
}

/// Writes the type a shape declares, as Python writes it: `dict[str, list[int]]`.
///
/// # Safety
///
/// The shape is the compiler's, and `classes` a live list of the type objects it names.
unsafe fn written(message: &mut MessageBuffer, shape: &[u8], classes: &ListObject) {
    let first = &shape[1..];
    // SAFETY: the caller's guarantee.
    unsafe {
        match shape[0] {
            b'i' => message.push_str("int"),
            b'f' => message.push_str("float"),
            b'b' => message.push_str("bool"),
            b'n' => message.push_str("None"),
            b's' => message.push_str("str"),
            b'y' => message.push_str("bytes"),
            b'a' => message.push_str("Any"),
            b'c' => message.push_str((*class_at(shape, classes)).name()),
            b'o' => {
                written(message, first, classes);
                message.push_str(" | None");
            }
            b'D' => {
                message.push_str("dict[");
                written(message, first, classes);
                message.push_str(", ");
                written(message, &first[shape_length(first)..], classes);
                message.push_str("]");
            }
            kind => {
                let (open, close) = match kind {
                    b'L' => ("list[", "]"),
                    b'S' => ("set[", "]"),
                    _ => ("tuple[", ", ...]"),
                };
                message.push_str(open);
                written(message, first, classes);
                message.push_str(close);
            }
        }
    }
}

#[cfg(test)]
mod tests;
