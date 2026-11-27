//! Copies of iterators, as `copy` makes them from what CPython's `__reduce__` of each iterator
//! gives (LIB-33, ADR-0152): an iterator over the same source at its position, or over the
//! source's deep copy; an iterator of a set or a dict becomes a `list_iterator` over the items
//! it has left; and an exhausted iterator becomes an empty one of the type CPython gives.

#[cfg(test)]
mod tests;

use super::{IteratorKind, IteratorObject, instance, made, step};
use crate::ExceptionObject;
use crate::copy::Deep;
use crate::dict::DictObject;
use crate::exception::{ExceptionKind, raise};
use crate::header::ObjectHeader;
use crate::list::{ItemType, ListObject};
use crate::message::MessageBuffer;
use crate::refcount::{typy_rt_decrement, typy_rt_increment};
use crate::set::SetObject;

/// What a copy gives: the copy, with a reference of its own, or the exception it raised.
type Copied = Result<*mut ObjectHeader, *mut ExceptionObject>;

/// Returns a copy of `iterator`: shallow without `deep`, deep through it.
///
/// # Safety
///
/// `iterator` points to a live iterator.
pub(crate) unsafe fn copied(iterator: *mut IteratorObject, deep: Option<&mut Deep>) -> Copied {
    // SAFETY: the caller's guarantee; the source is live while the iterator holds it.
    unsafe {
        let original = &*iterator;
        let kind = original.kind;
        if kind == IteratorKind::TextFile {
            return Err(cannot_pickle(iterator));
        }
        if original.source.is_null() {
            return exhausted(kind);
        }
        match kind {
            IteratorKind::Set
            | IteratorKind::DictKeys
            | IteratorKind::DictValues
            | IteratorKind::DictItems
            | IteratorKind::ReversedDictKeys
            | IteratorKind::ReversedDictValues
            | IteratorKind::ReversedDictItems => {
                let left = remaining(original)?;
                let source = match deep {
                    None => left.cast(),
                    Some(deep) => {
                        let copy = deep.object(left.cast());
                        typy_rt_decrement(left.cast());
                        copy?
                    }
                };
                Ok(made(source, IteratorKind::List, (0, 0), core::ptr::null()).cast())
            }
            // The iterator stands for the object it wraps, which is copied in its place.
            IteratorKind::Boxed | IteratorKind::Instance => {
                let source = match deep {
                    None => crate::copy::shallow(original.source)?,
                    Some(deep) => deep.object(original.source)?,
                };
                Ok(if kind == IteratorKind::Boxed {
                    made(source, kind, (0, 0), core::ptr::null()).cast()
                } else {
                    instance::wrap(source).cast()
                })
            }
            _ => {
                let source = match deep {
                    None => {
                        typy_rt_increment(original.source);
                        original.source
                    }
                    Some(deep) => deep.object(original.source)?,
                };
                Ok(alike(original, source).cast())
            }
        }
    }
}

/// Returns a new iterator of the kind of `original`, at its position, over `source`, whose
/// reference it takes over.
///
/// # Safety
///
/// `original` is a live iterator of a kind that reads a collection, and `source` an object of
/// that collection's type.
unsafe fn alike(original: &IteratorObject, source: *mut ObjectHeader) -> *mut IteratorObject {
    let kind = original.kind;
    let span = (original.position, original.length);
    // A zip's descriptor lays out the tuples it makes, which it holds no room for.
    let pair_type = if kind == IteratorKind::ZipMany {
        core::ptr::null()
    } else {
        original.pair_type
    };
    // SAFETY: the caller's guarantee; the descriptor lives as long as the program.
    unsafe {
        let copy = made(source, kind, span, pair_type);
        (*copy).pair_type = original.pair_type;
        (*copy).visited = original.visited;
        copy
    }
}

/// Returns the empty iterator a copy of an exhausted iterator of `kind` is: of the type the
/// iterator CPython's `__reduce__` names gives over nothing.
fn exhausted(kind: IteratorKind) -> Copied {
    let kind = match kind {
        IteratorKind::Tuple | IteratorKind::Bytes | IteratorKind::Bytearray => IteratorKind::Tuple,
        IteratorKind::Str | IteratorKind::StrAscii => IteratorKind::StrAscii,
        IteratorKind::Range | IteratorKind::ReversedRange => IteratorKind::Range,
        // CPython's `reversed` gives itself again with no sequence, which `reversed()` refuses.
        IteratorKind::ReversedTuple | IteratorKind::ReversedStr | IteratorKind::ReversedBytes => {
            return Err(raise(
                ExceptionKind::TypeError,
                "reversed expected 1 argument, got 0",
            ));
        }
        kind @ (IteratorKind::LongRange
        | IteratorKind::ZipMany
        | IteratorKind::Boxed
        | IteratorKind::Instance) => kind,
        _ => IteratorKind::List,
    };
    // SAFETY: an iterator with no source gives nothing and reads nothing.
    Ok(unsafe { made(core::ptr::null_mut(), kind, (0, 0), core::ptr::null()) }.cast())
}

/// Returns a new list of the items an iterator of a set or a dict has left, as CPython's
/// `__reduce__` of such an iterator lists them; a set or a dict that changed size raises
/// `RuntimeError`, as it would for the iterator.
///
/// # Safety
///
/// `original` is a live iterator of a set or a dict, with its source.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]
unsafe fn remaining(original: &IteratorObject) -> Result<*mut ListObject, *mut ExceptionObject> {
    // SAFETY: the caller's guarantee; the probe steps a copy of the iterator, which holds a
    // reference of its own to the source, and each item is live until the next step.
    unsafe {
        let source = original.source;
        let item_type = match original.kind {
            IteratorKind::Set => (*source.cast::<SetObject>()).item_type(),
            IteratorKind::DictKeys | IteratorKind::ReversedDictKeys => {
                (*source.cast::<DictObject>()).key_type()
            }
            IteratorKind::DictValues | IteratorKind::ReversedDictValues => {
                (*source.cast::<DictObject>()).value_type()
            }
            _ => ItemType::tuple(original.pair_type),
        };
        typy_rt_increment(source);
        let probe = alike(original, source);
        let left = crate::list::new_list(item_type, 0);
        let result = loop {
            match step(&mut *probe) {
                Ok(true) => {
                    crate::list::reserve(left, 1);
                    crate::list::push_retained(left, (*probe).current);
                }
                Ok(false) => break Ok(left),
                Err(error) => {
                    typy_rt_decrement(left.cast());
                    break Err(error);
                }
            }
        };
        typy_rt_decrement(probe.cast());
        result
    }
}

/// Returns `TypeError` for a copy of a file, `cannot pickle 'TextIOWrapper' instances`, as
/// CPython's file refuses `__reduce_ex__`.
///
/// # Safety
///
/// `iterator` points to a live iterator.
unsafe fn cannot_pickle(iterator: *const IteratorObject) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    message.push_str("cannot pickle '");
    // SAFETY: the caller's guarantee.
    message.push_str(unsafe { super::type_of(iterator) }.name());
    message.push_str("' instances");
    message.raise(ExceptionKind::TypeError)
}
