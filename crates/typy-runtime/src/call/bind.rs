//! Binding the arguments of a call of an `Any` value to the parameters of the function it holds,
//! as CPython binds them, for the function's boxed entry (TYP-25, ADR-0128).

use super::{Description, EITHER, KEYWORD_ONLY, POSITIONAL_ONLY, STAR_ARGS, STAR_STAR_KWARGS};
use super::{Text, typy_rt_call_check};
use crate::Raising;
use crate::dict::DictObject;
use crate::list::{ItemType, ListObject, OPEN_ITEMS};
use crate::string::StrObject;

/// Returns a new list of one object for each parameter of the callee `description` describes,
/// in order: the positional argument, the keyword argument, or the next of `defaults`, the
/// values of the parameters that have one, in their order; a tuple of the positional
/// arguments left for `*args`, and a dict of the keyword arguments left for `**kwargs`. A call
/// that does not fit raises CPython's `TypeError`, as `typy_rt_call_check` words it.
///
/// # Safety
///
/// `description` is a live description the compiler wrote, `arguments` a live list of open
/// items, `keywords` a live dict of `str` keys and open values, and `defaults` a live list of
/// open items with one for each parameter that has a default.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_any_bind(
    description: *const StrObject,
    arguments: *const ListObject,
    keywords: *const DictObject,
    defaults: *const ListObject,
) -> Raising<*mut ListObject> {
    // SAFETY: the caller's guarantee; every index read stays below its list's length.
    unsafe {
        let given = (*arguments).length;
        let raised = typy_rt_call_check(
            description,
            crate::word::small(given),
            keywords.expose_provenance() as u64,
        );
        if !raised.is_null() {
            return Raising::error(core::ptr::null_mut(), raised);
        }
        let description = Description::read(description);
        let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
        let slots = crate::list::new_list(open, description.parameters().count());
        let (mut position, mut defaulted) = (0, 0);
        for parameter in description.parameters() {
            let value = match parameter.kind {
                POSITIONAL_ONLY | EITHER if position < given => {
                    position += 1;
                    if parameter.default {
                        defaulted += 1;
                    }
                    (*arguments).item(position - 1)
                }
                STAR_ARGS => {
                    let rest = extras(arguments, position);
                    position = given;
                    crate::list::push_retained(slots, rest.expose_provenance() as u64);
                    crate::refcount::typy_rt_decrement(rest.cast());
                    continue;
                }
                STAR_STAR_KWARGS => {
                    let left = left_over(&description, keywords);
                    crate::list::push_retained(slots, left.expose_provenance() as u64);
                    crate::refcount::typy_rt_decrement(left.cast());
                    continue;
                }
                kind => {
                    let named = matches!(kind, EITHER | KEYWORD_ONLY)
                        .then(|| keyword(keywords, parameter.name))
                        .flatten();
                    if let Some(value) = named {
                        if parameter.default {
                            defaulted += 1;
                        }
                        value
                    } else {
                        // The check above found a default for any parameter left.
                        defaulted += 1;
                        (*defaults).item(defaulted - 1)
                    }
                }
            };
            crate::list::push_retained(slots, value);
        }
        Raising::ok(slots)
    }
}

/// Returns the value of the keyword argument `name`, if the call gives one.
///
/// # Safety
///
/// `keywords` points to a live dict of `str` keys.
unsafe fn keyword(keywords: *const DictObject, name: Text) -> Option<u64> {
    // SAFETY: the caller's guarantee; each live entry holds a live key.
    unsafe {
        (*keywords).live_entries().find_map(|index| {
            let key = core::ptr::with_exposed_provenance::<StrObject>(
                usize::try_from((*keywords).key(index)).unwrap_or(0),
            );
            Text::of(key).equals(name).then(|| (*keywords).value(index))
        })
    }
}

/// Returns a new tuple of the positional arguments from `start` on, for `*args`.
///
/// # Safety
///
/// `arguments` points to a live list of open items.
unsafe fn extras(arguments: *const ListObject, start: usize) -> *mut ListObject {
    let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
    // SAFETY: the caller's guarantee; each index is below the length.
    unsafe {
        let length = (*arguments).length;
        let tuple = crate::list::new_list(open, length.saturating_sub(start));
        for index in start..length {
            crate::list::push_retained(tuple, (*arguments).item(index));
        }
        crate::list::typy_rt_tuple_seal(tuple);
        tuple
    }
}

/// Returns a new dict of the keyword arguments no parameter takes by name, for `**kwargs`.
///
/// # Safety
///
/// `keywords` points to a live dict of `str` keys and open values.
unsafe fn left_over(description: &Description, keywords: *const DictObject) -> *mut DictObject {
    let open = crate::word::small(usize::try_from(OPEN_ITEMS).unwrap_or(0));
    let left = crate::dict::typy_rt_dict_new(open, 0, open, 0, crate::word::small(0));
    // SAFETY: the caller's guarantee; each live entry holds a live key.
    unsafe {
        for index in (*keywords).live_entries() {
            let key = (*keywords).key(index);
            let name = Text::of(core::ptr::with_exposed_provenance::<StrObject>(
                usize::try_from(key).unwrap_or(0),
            ));
            if description.named(name).is_none() {
                crate::dict::typy_rt_dict_set(left, key, (*keywords).value(index));
            }
        }
    }
    left
}

#[cfg(test)]
mod tests;
