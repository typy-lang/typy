//! An item of a collection as an object, and an object as an item, for an `Any` value that
//! holds the collection (TYP-25, ADR-0126).

use super::ListObject;
use super::item::{NONE_FLOAT, OPEN_ITEMS};
use super::{ItemKind, ItemType};
use crate::boxed::typy_rt_unbox_int;
use crate::header::{
    BIG_INT_TYPE_ID, BOOL_OBJECT_TYPE_ID, BOXED_FLOAT_TYPE_ID, BOXED_INT_TYPE_ID,
    NONE_OBJECT_TYPE_ID, ObjectHeader, TUPLE_TYPE_ID,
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

    /// Returns `object` as an item of this type to look for, with a reference of its own: any
    /// object among object items, which compare through their types' own functions, as
    /// `taken` gives it among items held by value, and the equal number among numbers of
    /// another type; `None` for one no item can equal.
    ///
    /// # Safety
    ///
    /// `object` points to a live object.
    pub(crate) unsafe fn sought(self, object: *mut ObjectHeader) -> Option<u64> {
        match self.kind() {
            ItemKind::Object => {
                // SAFETY: the caller's guarantee.
                unsafe { typy_rt_increment(object) };
                Some(object.expose_provenance() as u64)
            }
            // SAFETY: the caller's guarantee.
            ItemKind::Tuple => unsafe { self.sought_tuple(object) },
            // SAFETY: the caller's guarantee.
            _ => unsafe { self.taken(object).or_else(|| self.equal_number(object)) },
        }
    }

    /// Releases an item `sought` gave: its references, and the room of a tuple.
    ///
    /// # Safety
    ///
    /// `item` is an item `sought` gave for this type, not released yet.
    pub(crate) unsafe fn release_sought(self, item: u64) {
        // SAFETY: the caller's guarantee.
        unsafe { self.release(item) };
        if self.kind() == ItemKind::Tuple {
            crate::allocator::free(core::ptr::with_exposed_provenance_mut(
                usize::try_from(item).unwrap_or(0),
            ));
        }
    }

    /// Frees the room of a tuple `sought` gave once a collection took its bytes and the
    /// references they hold; an item of any other kind has no room of its own.
    ///
    /// # Safety
    ///
    /// `item` is an item `sought` gave for this type, whose references a collection took.
    pub(crate) unsafe fn moved_sought(self, item: u64) {
        if self.kind() == ItemKind::Tuple {
            crate::allocator::free(core::ptr::with_exposed_provenance_mut(
                usize::try_from(item).unwrap_or(0),
            ));
        }
    }

    /// Returns a tuple object as a tuple of this layout to look for: new room of its size, whose
    /// fields are its items each sought as its field's type, with references of their own;
    /// `None` for an object of another type or length, or with an item no field can equal.
    ///
    /// # Safety
    ///
    /// `object` points to a live object, and this type is a tuple type the compiler emitted.
    #[allow(
        clippy::cast_ptr_alignment,
        reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
    )]
    unsafe fn sought_tuple(self, object: *mut ObjectHeader) -> Option<u64> {
        let descriptor = self.descriptor();
        // SAFETY: the caller's guarantee; each field is stored inside the new room.
        unsafe {
            if (*object).type_id != TUPLE_TYPE_ID {
                return None;
            }
            let tuple = &*object.cast::<ListObject>();
            let length = usize::try_from((*descriptor).length).unwrap_or(0);
            if tuple.length != length {
                return None;
            }
            let size = usize::try_from((*descriptor).size).unwrap_or(0).max(8);
            let address = crate::allocator::allocate(size).expose_provenance() as u64;
            let items = tuple.item_type();
            for index in 0..length {
                let field_type = crate::tuple::field_type(descriptor, index);
                let item = items.object(tuple.item(index));
                let found = field_type.sought(item);
                typy_rt_decrement(item);
                let Some(value) = found else {
                    crate::tuple::release_first(descriptor, address, index);
                    crate::allocator::free(core::ptr::with_exposed_provenance_mut(
                        usize::try_from(address).unwrap_or(0),
                    ));
                    return None;
                };
                crate::tuple::store_field(descriptor, address, index, value);
                // A nested tuple's bytes, and the references they hold, now belong to this one.
                if field_type.kind() == ItemKind::Tuple {
                    crate::allocator::free(core::ptr::with_exposed_provenance_mut(
                        usize::try_from(value).unwrap_or(0),
                    ));
                }
            }
            Some(address)
        }
    }

    /// Returns the item of this numeric type equal to `object`, a number of another type, as
    /// CPython finds `1.0` among `int` keys and `True` among `float` items; `None` when no
    /// item of this type equals it.
    ///
    /// # Safety
    ///
    /// `object` points to a live object.
    unsafe fn equal_number(self, object: *mut ObjectHeader) -> Option<u64> {
        let item_type = match self.kind() {
            ItemKind::OptionalInt | ItemKind::OptionalFloat | ItemKind::OptionalBool => {
                self.base()?
            }
            _ => self,
        };
        // SAFETY: the caller's guarantee.
        let type_id = unsafe { (*object).type_id };
        if type_id == BOXED_FLOAT_TYPE_ID {
            // SAFETY: the object is a live `float`.
            let float = unsafe { crate::boxed::typy_rt_unbox_float(object) };
            return match item_type.kind() {
                ItemKind::Int => whole_number(float),
                ItemKind::Bool => bool_of_float(float),
                _ => None,
            };
        }
        if !matches!(
            type_id,
            BOXED_INT_TYPE_ID | BIG_INT_TYPE_ID | BOOL_OBJECT_TYPE_ID
        ) {
            return None;
        }
        // SAFETY: the object is a live `int` or `bool`, and each function takes the word.
        unsafe {
            let word = typy_rt_unbox_int(object);
            match item_type.kind() {
                ItemKind::Int => Some(word.cast_unsigned()),
                ItemKind::Float => float_of_int(word),
                ItemKind::Bool => bool_of_int(word),
                _ => {
                    crate::refcount::typy_rt_int_decrement(word);
                    None
                }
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
                Some(unsafe { typy_rt_unbox_int(object) }.cast_unsigned())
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

/// Returns the `int` word equal to `float`, with a reference of its own, or `None` for a float
/// that is not a whole number.
fn whole_number(float: f64) -> Option<u64> {
    (float.is_finite() && super::item::is_whole(float)).then(|| {
        crate::float::typy_rt_float_to_int(float)
            .value
            .cast_unsigned()
    })
}

/// Returns the `float` item equal to the `int` word `word`, which it releases, or `None` for
/// an integer no float equals.
///
/// # Safety
///
/// `word` is an `int` word with a reference of its own to a large integer.
unsafe fn float_of_int(word: i64) -> Option<u64> {
    // SAFETY: the caller's guarantee; the word and any exception are released here.
    unsafe {
        let converted = crate::float::int_to_float(word);
        let found = if converted.exception.is_null() {
            super::item::int_equals_float(word.cast_unsigned(), converted.value)
                .then(|| converted.value.to_bits())
        } else {
            typy_rt_decrement(converted.exception.cast());
            None
        };
        crate::refcount::typy_rt_int_decrement(word);
        found
    }
}

/// Returns the `bool` item equal to the `int` word `word`, which it releases: `0` for `0` and
/// `1` for `1`, or `None` for any other integer.
///
/// # Safety
///
/// `word` is an `int` word with a reference of its own to a large integer.
unsafe fn bool_of_int(word: i64) -> Option<u64> {
    let found = [0, 1]
        .into_iter()
        .find(|value| crate::word::inline(*value) == Some(word));
    // SAFETY: the caller's guarantee.
    unsafe { crate::refcount::typy_rt_int_decrement(word) };
    found.map(i64::cast_unsigned)
}

/// Returns the `bool` item equal to `float`: `0` for `0.0` and `1` for `1.0`, or `None`.
#[allow(
    clippy::float_cmp,
    reason = "a float equals `False` or `True` only when it is exactly 0.0 or 1.0"
)]
fn bool_of_float(float: f64) -> Option<u64> {
    [0_u32, 1]
        .into_iter()
        .find(|value| f64::from(*value) == float)
        .map(u64::from)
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
