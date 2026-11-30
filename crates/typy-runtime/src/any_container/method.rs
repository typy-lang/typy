//! The methods of a list, a tuple, a dict and a set that an `Any` value holds, called with
//! their arguments as objects: each argument is converted to the item kind the collection
//! records, and the result is given as an object (TYP-25, ADR-0126).
#![allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]

mod dict_methods;
mod items;
mod list_methods;
mod set_methods;
mod table;

#[cfg(test)]
mod tests;

use table::Owner;

use crate::Raising;
use crate::dict::DictObject;
use crate::exception::{ExceptionKind, ExceptionObject};
use crate::header::ObjectHeader;
use crate::list::ListObject;
use crate::message::MessageBuffer;
use crate::string::StrObject;
use crate::type_object::type_of;

/// Returns null when `receiver` is a list, a tuple, a dict or a set whose type has the method
/// `name`, and CPython's `AttributeError` otherwise, as CPython looks a method up before it
/// evaluates the arguments.
///
/// # Safety
///
/// `name` points to a live `str`, and `receiver` to a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_method_found(
    name: *const StrObject,
    receiver: *mut ObjectHeader,
) -> *mut ExceptionObject {
    // SAFETY: the caller's guarantee.
    unsafe {
        if table::lookup(name, receiver).is_some() {
            return core::ptr::null_mut();
        }
        crate::any_failure::typy_rt_any_attribute_error(type_of(receiver), word(receiver), name)
    }
}

/// Returns `receiver.name(*arguments, **keywords)` as an object with a reference of its own,
/// or the exception CPython raises; `arguments` is a list of objects, and `keywords` a dict of
/// `str` keys and object values.
///
/// # Safety
///
/// `name` points to a live `str`, `receiver` to a live object, `arguments` to a live list of
/// open items and `keywords` to a live dict of `str` keys and open values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_method(
    name: *const StrObject,
    receiver: *mut ObjectHeader,
    arguments: *const ListObject,
    keywords: *const DictObject,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee; the arguments are object items.
    unsafe {
        let Some(entry) = table::lookup(name, receiver) else {
            return failed(crate::any_failure::typy_rt_any_attribute_error(
                type_of(receiver),
                word(receiver),
                name,
            ));
        };
        let given = if (*arguments).length == 0 {
            &[][..]
        } else {
            core::slice::from_raw_parts((*arguments).items, (*arguments).length)
        };
        let refused = entry.refused(given.len(), keywords);
        if !refused.is_null() {
            return failed(refused);
        }
        let call = Call {
            arguments: given,
            keywords,
        };
        match entry.owner {
            Owner::List | Owner::Tuple => {
                list_methods::call(entry.method, entry.owner, receiver.cast(), &call)
            }
            Owner::Dict => dict_methods::call(entry.method, receiver.cast(), &call),
            Owner::Set => set_methods::call(entry.method, receiver.cast(), &call),
        }
    }
}

/// The arguments of a call: positional ones as object items, and the keywords.
pub(super) struct Call<'call> {
    arguments: &'call [u64],
    keywords: *const DictObject,
}

impl Call<'_> {
    /// Returns positional argument `index`, an object, or `None` when the call has fewer.
    fn argument(&self, index: usize) -> Option<*mut ObjectHeader> {
        self.arguments.get(index).map(|item| {
            core::ptr::with_exposed_provenance_mut::<ObjectHeader>(
                usize::try_from(*item).unwrap_or(0),
            )
        })
    }

    /// Returns positional argument `index`, which the arity check has made sure is given.
    fn given(&self, index: usize) -> *mut ObjectHeader {
        self.argument(index).unwrap_or(core::ptr::null_mut())
    }

    /// Returns the value of the keyword `name`, or `None`.
    ///
    /// # Safety
    ///
    /// The keywords are a live dict of `str` keys and object values.
    unsafe fn keyword(&self, name: &[u8]) -> Option<*mut ObjectHeader> {
        // SAFETY: the caller's guarantee.
        unsafe {
            let keywords = &*self.keywords;
            keywords.live_entries().find_map(|position| {
                let key = core::ptr::with_exposed_provenance::<StrObject>(
                    usize::try_from(keywords.key(position)).unwrap_or(0),
                );
                (crate::string::ascii_bytes(key) == Some(name)).then(|| {
                    core::ptr::with_exposed_provenance_mut::<ObjectHeader>(
                        usize::try_from(keywords.value(position)).unwrap_or(0),
                    )
                })
            })
        }
    }
}

/// Returns a failed call's exception.
const fn failed(exception: *mut ExceptionObject) -> Raising<*mut ObjectHeader> {
    Raising::error(core::ptr::null_mut(), exception)
}

/// Returns `None`, the result of a method that changes its collection.
fn done() -> Raising<*mut ObjectHeader> {
    Raising::ok(crate::boxed::typy_rt_box_none())
}

/// Returns the `int` word `object` holds, or CPython's `TypeError` for an object that is no
/// integer: `'str' object cannot be interpreted as an integer`.
///
/// # Safety
///
/// `object` points to a live object.
unsafe fn integer(object: *mut ObjectHeader) -> Result<i64, *mut ExceptionObject> {
    // SAFETY: the caller's guarantee.
    unsafe {
        crate::boxed::int_word(object).ok_or_else(|| {
            let mut message = MessageBuffer::new();
            message.push_str("'");
            message.push_str(type_of(object).name());
            message.push_str("' object cannot be interpreted as an integer");
            message.raise(ExceptionKind::TypeError)
        })
    }
}

/// Returns the word that holds `receiver`, as the runtime's functions take an object.
fn word(receiver: *const crate::header::ObjectHeader) -> u64 {
    u64::try_from(receiver.expose_provenance()).unwrap_or(0)
}
