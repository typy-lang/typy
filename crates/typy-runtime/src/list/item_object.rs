//! An item of a collection as an object, and an object as an item, for an `Any` value that
//! holds the collection (TYP-25, ADR-0126).

use super::item::{NONE_FLOAT, OPEN_ITEMS};
use super::{ItemKind, ItemType};
use crate::header::{
    BIG_INT_TYPE_ID, BOOL_OBJECT_TYPE_ID, BOXED_FLOAT_TYPE_ID, BOXED_INT_TYPE_ID,
    NONE_OBJECT_TYPE_ID, ObjectHeader,
};
use crate::refcount::{typy_rt_decrement, typy_rt_increment};

impl ItemType {
    /// Returns `item`, of this type, as an object with a reference of its own: an object as it
    /// is, a value held by value boxed, `None` as the `None` object, and a tuple held in place
    /// as a tuple object of its items.
    ///
    /// # Safety
    ///
    /// `item` is a live item of this type.
    pub(crate) unsafe fn object(self, item: u64) -> *mut ObjectHeader {
        // SAFETY: the caller's guarantee.
        let Some((held, value)) = (unsafe { self.held_value(item) }) else {
            return crate::boxed::typy_rt_box_none();
        };
        match held.kind() {
            // SAFETY: an `int` item is a live `int` word.
            ItemKind::Int => unsafe { crate::boxed::typy_rt_box_int(value.cast_signed()) },
            ItemKind::Float => crate::boxed::typy_rt_box_float(f64::from_bits(value)),
            ItemKind::Bool => crate::boxed::typy_rt_box_bool(value != 0),
            ItemKind::NoneValue => crate::boxed::typy_rt_box_none(),
            // SAFETY: a tuple item is the address of a live tuple of the descriptor.
            ItemKind::Tuple => unsafe { tuple_object(held, value) },
            _ => {
                let object = core::ptr::with_exposed_provenance_mut::<ObjectHeader>(
                    usize::try_from(value).unwrap_or(0),
                );
                // SAFETY: an object item points to a live object.
                unsafe { typy_rt_increment(object) };
                object
            }
        }
    }

    /// Returns `object` as an item of this type, with a reference of its own, when the item
    /// kind takes it: any object for items of an open type, an `int`, a `float`, a `bool` or
    /// `None` for items held by value of that type, also optional ones; `None` for any other,
    /// since the type of object items of one declared type is not known here.
    ///
    /// # Safety
    ///
    /// `object` points to a live object.
    pub(crate) unsafe fn taken(self, object: *mut ObjectHeader) -> Option<u64> {
        if self.is_open() {
            // SAFETY: the caller's guarantee.
            unsafe { typy_rt_increment(object) };
            return Some(object.expose_provenance() as u64);
        }
        // SAFETY: the caller's guarantee.
        let type_id = unsafe { (*object).type_id };
        let none = type_id == NONE_OBJECT_TYPE_ID;
        match self.kind() {
            ItemKind::Int if matches!(type_id, BOXED_INT_TYPE_ID | BIG_INT_TYPE_ID) => {
                // SAFETY: the object is a live `int`.
                Some(unsafe { crate::boxed::typy_rt_unbox_int(object) }.cast_unsigned())
            }
            ItemKind::Float if type_id == BOXED_FLOAT_TYPE_ID => {
                // SAFETY: the object is a live boxed `float`.
                Some(unsafe { crate::boxed::typy_rt_unbox_float(object) }.to_bits())
            }
            ItemKind::Bool if type_id == BOOL_OBJECT_TYPE_ID => {
                Some(u64::from(crate::boxed::typy_rt_unbox_bool(object)))
            }
            ItemKind::NoneValue | ItemKind::OptionalInt | ItemKind::OptionalObject if none => {
                Some(0)
            }
            ItemKind::OptionalFloat if none => Some(NONE_FLOAT),
            ItemKind::OptionalBool if none => Some(2),
            ItemKind::OptionalInt | ItemKind::OptionalFloat | ItemKind::OptionalBool => {
                // SAFETY: the caller's guarantee.
                self.base().and_then(|base| unsafe { base.taken(object) })
            }
            _ => None,
        }
    }
}

/// Returns the tuple at `address`, laid out by the descriptor of `tuple`, as a tuple object
/// of its items, each an object.
///
/// # Safety
///
/// `address` is the address of a live tuple of the descriptor.
unsafe fn tuple_object(tuple: ItemType, address: u64) -> *mut ObjectHeader {
    let descriptor = tuple.descriptor();
    // SAFETY: the caller passes a live descriptor.
    let length = usize::try_from(unsafe { (*descriptor).length }).unwrap_or(0);
    let list = super::new_list(ItemType::of(OPEN_ITEMS, core::ptr::null()), length);
    for index in 0..length {
        // SAFETY: the tuple has `length` items, each a live item of its field's type, and the
        // list has room for each.
        unsafe {
            let field = crate::tuple::field(descriptor, address, index);
            let object = crate::tuple::field_type(descriptor, index).object(field);
            super::push_retained(list, object.expose_provenance() as u64);
            typy_rt_decrement(object);
        }
    }
    // SAFETY: the list was just made.
    unsafe { super::typy_rt_tuple_seal(list) };
    list.cast()
}

#[cfg(test)]
mod tests;
