//! An iterator that gives each item of another as an object, for an `Any` value a program
//! goes over: the item boxed by how the other holds it (TYP-25, ADR-0126).

use super::{IteratorKind, IteratorObject, drop_source, instance, made};
use crate::Raising;
use crate::exception::{ExceptionKind, raise_bare};
use crate::header::{
    BYTEARRAY_TYPE_ID, BYTES_TYPE_ID, DICT_TYPE_ID, DICT_VIEW_TYPE_ID, GENERATOR_TYPE_ID,
    INSTANCE_TYPE_ID, ITERATOR_TYPE_ID, LIST_TYPE_ID, ObjectHeader, RANGE_TYPE_ID, SET_TYPE_ID,
    STR_TYPE_ID, TEXT_FILE_TYPE_ID, TUPLE_TYPE_ID,
};
use crate::list::{ItemKind, ItemType, ListObject, OPEN_ITEMS};
use crate::message::MessageBuffer;
use crate::refcount::typy_rt_decrement;
use crate::word::inline;

/// Returns an iterator over `object`, an `Any` value, which gives each item as an object, or
/// CPython's `TypeError` for an object that cannot be gone over.
///
/// # Safety
///
/// `object` points to a live object.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_iterator(
    object: *mut ObjectHeader,
) -> Raising<*mut IteratorObject> {
    let failed = core::ptr::null_mut();
    // SAFETY: the caller's guarantee; the header says what the object is.
    unsafe {
        let type_id = (*object).type_id;
        let inner = match type_id {
            // A view of a dict's items is gone over as a list of its pairs, each a tuple object,
            // as their layout is one the compiler emits for a typed program.
            DICT_VIEW_TYPE_ID if (*object.cast::<crate::dict::view::ViewObject>()).kind == 2 => {
                let pairs = pairs(object.cast());
                let made = super::typy_rt_iterable_iterator(pairs.cast(), core::ptr::null());
                typy_rt_decrement(pairs.cast());
                made
            }
            BYTEARRAY_TYPE_ID => {
                crate::refcount::typy_rt_increment(object);
                Raising::ok(made(
                    object,
                    IteratorKind::Bytearray,
                    (0, 0),
                    core::ptr::null(),
                ))
            }
            LIST_TYPE_ID | TUPLE_TYPE_ID | STR_TYPE_ID | BYTES_TYPE_ID | SET_TYPE_ID
            | DICT_TYPE_ID | DICT_VIEW_TYPE_ID | RANGE_TYPE_ID | TEXT_FILE_TYPE_ID
            | ITERATOR_TYPE_ID | GENERATOR_TYPE_ID => {
                super::typy_rt_iterable_iterator(object, core::ptr::null())
            }
            INSTANCE_TYPE_ID
                if crate::instance::class_of(object.cast()).iter.is_some()
                    || instance::steps(object) =>
            {
                super::typy_rt_iterable_iterator(object, core::ptr::null())
            }
            _ => {
                let mut message = MessageBuffer::new();
                message.push_str("'");
                message.push_str(crate::type_object::type_of(object).name());
                message.push_str("' object is not iterable");
                return Raising::error(failed, message.raise(ExceptionKind::TypeError));
            }
        };
        if !inner.exception.is_null() {
            return Raising::error(failed, inner.exception);
        }
        Raising::ok(made(
            inner.value.cast(),
            IteratorKind::Boxed,
            (0, 0),
            core::ptr::null(),
        ))
    }
}

/// Returns an iterator over `object`, an `Any` value `next` steps, which shares its position
/// and gives each item as an object: an iterator, a generator, a file, or an instance of a
/// class with `__next__`; CPython's `TypeError` for any other value, `'list' object is not an
/// iterator`.
///
/// # Safety
///
/// `object` points to a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_as_iterator(
    object: *mut ObjectHeader,
) -> Raising<*mut IteratorObject> {
    // SAFETY: the caller's guarantee; the header says what the object is.
    unsafe {
        let steps = matches!(
            (*object).type_id,
            ITERATOR_TYPE_ID | GENERATOR_TYPE_ID | TEXT_FILE_TYPE_ID
        ) || instance::steps(object);
        if !steps {
            let mut message = MessageBuffer::new();
            message.push_str("'");
            message.push_str(crate::type_object::type_of(object).name());
            message.push_str("' object is not an iterator");
            return Raising::error(
                core::ptr::null_mut(),
                message.raise(ExceptionKind::TypeError),
            );
        }
        typy_rt_any_iterator(object)
    }
}

/// Returns `reversed(object)` of an `Any` value: an iterator, as an object, that reads a
/// sequence, a dict or a view of one from its last item, or CPython's `TypeError` for an
/// object that has no order to reverse. A program goes over it through an iterator that boxes
/// each item, as over any `Any` value.
///
/// # Safety
///
/// `object` points to a live object.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_reversed(
    object: *mut ObjectHeader,
) -> Raising<*mut ObjectHeader> {
    let reversed = super::reversed::typy_rt_iterator_reversed;
    // SAFETY: the caller's guarantee; the header says what the object is.
    unsafe {
        let iterator = match (*object).type_id {
            // The pairs of a view of items are tuple objects, read from a list of them.
            DICT_VIEW_TYPE_ID if (*object.cast::<crate::dict::view::ViewObject>()).kind == 2 => {
                let pairs = pairs(object.cast());
                let iterator = reversed(pairs.cast(), core::ptr::null());
                typy_rt_decrement(pairs.cast());
                iterator
            }
            LIST_TYPE_ID | TUPLE_TYPE_ID | STR_TYPE_ID | BYTES_TYPE_ID | RANGE_TYPE_ID
            | DICT_TYPE_ID | DICT_VIEW_TYPE_ID => reversed(object, core::ptr::null()),
            // A bytearray is read from a copy of its bytes as they are when `reversed` runs.
            BYTEARRAY_TYPE_ID => {
                let bytes = crate::bytearray::typy_rt_bytearray_to_bytes(object.cast());
                let iterator = reversed(bytes.cast(), core::ptr::null());
                typy_rt_decrement(bytes.cast());
                iterator
            }
            _ => {
                let mut message = MessageBuffer::new();
                message.push_str("'");
                message.push_str(crate::type_object::type_of(object).name());
                message.push_str("' object is not reversible");
                return Raising::error(
                    core::ptr::null_mut(),
                    message.raise(ExceptionKind::TypeError),
                );
            }
        };
        Raising::ok(iterator.cast())
    }
}

/// Returns a new tuple of the key and the value of each entry of the dict a view of its items
/// shows, each a tuple object of two objects, in a list of open items.
///
/// # Safety
///
/// `view` points to a live view of a dict's items.
unsafe fn pairs(view: *const crate::dict::view::ViewObject) -> *mut ListObject {
    // SAFETY: the caller's guarantee; each entry read is live.
    unsafe {
        let dict = &*(*view).dict;
        let (key_type, value_type) = (dict.key_type(), dict.value_type());
        let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
        let list = crate::list::new_list(open, dict.used);
        for position in 0..dict.filled {
            if !dict.is_live(position) {
                continue;
            }
            let pair = crate::list::new_list(open, 2);
            for object in [
                key_type.object(dict.key(position)),
                value_type.object(dict.value(position)),
            ] {
                crate::list::push_retained(pair, object.expose_provenance() as u64);
                typy_rt_decrement(object);
            }
            crate::list::typy_rt_tuple_seal(pair);
            crate::list::push_retained(list, pair.expose_provenance() as u64);
            typy_rt_decrement(pair.cast());
        }
        list
    }
}

/// Moves the iterator to the next item of the one it wraps, which it holds as an object, and
/// returns true, or returns false once that one has none, raising `StopIteration` when `stop`.
///
/// # Safety
///
/// `iterator` wraps a live iterator, or none once it ended.
pub(super) unsafe fn advance(iterator: &mut IteratorObject, stop: bool) -> Raising<bool> {
    let ended = |iterator: &mut IteratorObject| {
        // SAFETY: the caller's guarantee.
        unsafe { drop_source(iterator) };
        if stop {
            Raising::error(false, raise_bare(ExceptionKind::StopIteration))
        } else {
            Raising::ok(false)
        }
    };
    if iterator.source.is_null() {
        return ended(iterator);
    }
    #[allow(
        clippy::cast_ptr_alignment,
        reason = "the source is an iterator or a generator from malloc, aligned for every type"
    )]
    let inner = iterator.source.cast::<IteratorObject>();
    // SAFETY: the caller's guarantee; the wrapped iterator is live until dropped.
    unsafe {
        let stepped = super::typy_rt_iterator_advance(inner, inline(0).unwrap_or(1));
        if !stepped.exception.is_null() {
            return Raising::error(false, stepped.exception);
        }
        if !stepped.value {
            return ended(iterator);
        }
        let object = item_type(inner).object(super::typy_rt_iterator_item(inner));
        if !iterator.owned.is_null() {
            typy_rt_decrement(iterator.owned);
        }
        iterator.owned = object;
        iterator.current = object.expose_provenance() as u64;
    }
    Raising::ok(true)
}

/// Returns how the current item of `iterator`, which just stepped to one, is held.
///
/// # Safety
///
/// `iterator` points to a live iterator or generator whose source is live.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]
unsafe fn item_type(iterator: *const IteratorObject) -> ItemType {
    // SAFETY: the caller's guarantee; the header and the kind say what the source is.
    unsafe {
        if (*iterator.cast::<ObjectHeader>()).type_id == GENERATOR_TYPE_ID {
            return crate::generator::item_type(iterator.cast());
        }
        let source = (*iterator).source;
        match (*iterator).kind {
            IteratorKind::List
            | IteratorKind::Tuple
            | IteratorKind::ReversedList
            | IteratorKind::ReversedTuple => (*source.cast::<ListObject>()).item_type(),
            IteratorKind::Set => (*source.cast::<crate::set::SetObject>()).item_type(),
            IteratorKind::DictKeys | IteratorKind::ReversedDictKeys => {
                (*source.cast::<crate::dict::DictObject>()).key_type()
            }
            IteratorKind::DictValues | IteratorKind::ReversedDictValues => {
                (*source.cast::<crate::dict::DictObject>()).value_type()
            }
            IteratorKind::DictItems | IteratorKind::ReversedDictItems => {
                ItemType::tuple((*iterator).pair_type)
            }
            IteratorKind::Bytes
            | IteratorKind::ReversedBytes
            | IteratorKind::Bytearray
            | IteratorKind::Range
            | IteratorKind::LongRange
            | IteratorKind::ReversedRange => ItemType::from(ItemKind::Int),
            IteratorKind::Instance => instance::item_type(instance::class(&*iterator)),
            IteratorKind::Str
            | IteratorKind::StrAscii
            | IteratorKind::ReversedStr
            | IteratorKind::TextFile
            | IteratorKind::ZipMany
            | IteratorKind::Boxed => ItemType::from(ItemKind::Object),
        }
    }
}

#[cfg(test)]
mod tests;
