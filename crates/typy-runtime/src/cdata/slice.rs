//! Slices of `ctypes` arrays and pointers: the values of the items selected, as `bytes` of
//! `c_char` items, a `str` of `c_wchar` items and a list otherwise, with CPython's rules for
//! the bounds of each (FFI-10).

use super::{
    ARRAY, CDataClass, CDataObject, SCALAR, class_of, ctype, held_address, memory_owner,
    null_access, pointed_owner, read_integer, view,
};
use crate::Raising;
use crate::exception::{ExceptionKind, ExceptionObject, raise};
use crate::header::ObjectHeader;
use crate::list::{ItemKind, ListObject, new_list};
use crate::slice::{START, STEP, STOP, clamped, select};
use crate::word::inline_value;

/// The positions a slice selects: the first, the distance to the next, and how many.
#[derive(Clone, Copy)]
struct Positions {
    start: i64,
    step: i64,
    count: usize,
}

impl Positions {
    /// Returns the byte offset of the `index`-th position for items of `size` bytes.
    fn offset(self, index: usize, size: u64) -> isize {
        let position = self.start + i64::try_from(index).unwrap_or(i64::MAX) * self.step;
        isize::try_from(position)
            .unwrap_or(0)
            .wrapping_mul(isize::try_from(size).unwrap_or(0))
    }
}

/// Returns the positions `[start:stop:stride]` selects through a pointer, which has no length:
/// the stop is required, and so is the start of a negative step; neither counts from an end.
fn pointer_positions(
    start: i64,
    stop: i64,
    stride: i64,
    present: i64,
) -> Result<Positions, *mut ExceptionObject> {
    let written = |bit: i64, word: i64| inline_value(present) & bit != 0 && word != 0;
    let distance = if written(STEP, stride) {
        clamped(stride)
    } else {
        1
    };
    if distance == 0 {
        return Err(raise(
            ExceptionKind::ValueError,
            "slice step cannot be zero",
        ));
    }
    let start = if written(START, start) {
        clamped(start)
    } else if distance < 0 {
        return Err(raise(
            ExceptionKind::ValueError,
            "slice start is required for step < 0",
        ));
    } else {
        0
    };
    if !written(STOP, stop) {
        return Err(raise(ExceptionKind::ValueError, "slice stop is required"));
    }
    let stop = clamped(stop);
    let count = if distance < 0 {
        if stop < start {
            (start - stop - 1) / distance.saturating_neg() + 1
        } else {
            0
        }
    } else if start < stop {
        (stop - start - 1) / distance + 1
    } else {
        0
    };
    Ok(Positions {
        start,
        step: distance,
        count: usize::try_from(count).unwrap_or(0),
    })
}

/// Returns the list kind of the values of `item`'s objects.
fn item_kind(item: &CDataClass) -> ItemKind {
    if item.kind != SCALAR {
        return ItemKind::Object;
    }
    match item.ctype {
        ctype::FLOAT | ctype::DOUBLE => ItemKind::Float,
        ctype::BOOL => ItemKind::Bool,
        ctype::VOID_POINTER => ItemKind::OptionalInt,
        ctype::CHAR_POINTER | ctype::WIDE_CHAR_POINTER => ItemKind::OptionalObject,
        _ => ItemKind::Int,
    }
}

/// Returns the value of the object over `address` of class `item`, as a list item the caller
/// owns: a scalar's value, or for any other class a new object over the memory, which keeps
/// `owner` alive.
///
/// # Safety
///
/// `address` holds a value of `item`, and `owner` is a live object that keeps it.
unsafe fn item_value(item: &'static CDataClass, address: *mut u8, owner: *mut ObjectHeader) -> u64 {
    // SAFETY: the caller's guarantee.
    unsafe {
        let object = view(item, address, owner);
        if item.kind != SCALAR {
            return object.expose_provenance() as u64;
        }
        let value = match item.ctype {
            ctype::FLOAT | ctype::DOUBLE => super::typy_rt_cdata_get_float(object).to_bits(),
            ctype::BOOL => u64::from(super::typy_rt_cdata_get_bool(object)),
            ctype::VOID_POINTER => super::typy_rt_cdata_get_address(object).cast_unsigned(),
            ctype::CHAR_POINTER => {
                super::typy_rt_cdata_get_bytes(object).expose_provenance() as u64
            }
            ctype::WIDE_CHAR_POINTER => {
                super::text::typy_rt_cdata_get_wide_text(object).expose_provenance() as u64
            }
            other => crate::int::value::Integer::from_i128(read_integer(address, other))
                .into_word()
                .cast_unsigned(),
        };
        crate::refcount::typy_rt_decrement(object.cast());
        value
    }
}

/// Returns the items at `positions` from `base`, of class `item`, which `owner` keeps: `bytes`
/// of `c_char` items, a `str` of `c_wchar` items, and a list of their values otherwise.
///
/// # Safety
///
/// Every selected item lies in memory `owner` keeps alive.
unsafe fn selected(
    item: &'static CDataClass,
    base: *mut u8,
    positions: Positions,
    owner: *mut ObjectHeader,
) -> *mut ObjectHeader {
    let at = |index: usize| base.wrapping_offset(positions.offset(index, item.size));
    if item.kind == SCALAR && item.ctype == ctype::CHAR {
        let bytes = crate::bytes::new_bytes(positions.count);
        for index in 0..positions.count {
            // SAFETY: the caller's guarantee; the new `bytes` holds `count` bytes.
            unsafe {
                crate::string::typy_rt_bytes_data(bytes)
                    .cast_mut()
                    .add(index)
                    .write(at(index).read());
            }
        }
        return bytes.cast();
    }
    if item.kind == SCALAR && item.ctype == ctype::WIDE_CHAR {
        let point = |index: usize| {
            // SAFETY: the caller's guarantee; each item is four bytes, not aligned of need.
            u32::from_ne_bytes(unsafe { at(index).cast::<[u8; 4]>().read_unaligned() })
        };
        return super::text::str_of_points(positions.count, point).cast();
    }
    let list: *mut ListObject = new_list(item_kind(item), positions.count);
    for index in 0..positions.count {
        // SAFETY: the caller's guarantee; the list has room for `count` items, and takes over
        // the reference to each value.
        unsafe {
            let value = item_value(item, at(index), owner);
            (*list)
                .item_type()
                .store((*list).slot((*list).length), value);
            (*list).length += 1;
        }
    }
    list.cast()
}

/// Returns `object[start:stop:step]` of an array or a pointer: the selected items' values, as
/// `bytes`, a `str` or a list, which the caller owns; `present` says which bounds are given, as
/// for a list. A pointer's slice needs its stop, and its start for a negative step, and a
/// null pointer raises `ValueError` when the slice reads an item.
///
/// # Safety
///
/// `object` is a live array or pointer, and the bounds are `int` words.
unsafe fn slice(
    object: *mut CDataObject,
    [start, stop, stride]: [i64; 3],
    present: i64,
) -> Raising<*mut ObjectHeader> {
    let class = class_of(object);
    let item = class.item();
    // SAFETY: the caller's guarantee.
    unsafe {
        let (base, positions, owner) = if class.kind == ARRAY {
            let length = usize::try_from(class.length).unwrap_or(0);
            match select(start, stop, stride, present, length) {
                Ok(selection) => (
                    (*object).address,
                    Positions {
                        start: selection.start,
                        step: selection.step,
                        count: selection.count,
                    },
                    memory_owner(object),
                ),
                Err(error) => return Raising::error(core::ptr::null_mut(), error),
            }
        } else {
            let positions = match pointer_positions(start, stop, stride, present) {
                Ok(positions) => positions,
                Err(error) => return Raising::error(core::ptr::null_mut(), error),
            };
            let address = held_address(object);
            if address.is_null() && positions.count > 0 {
                return Raising::error(core::ptr::null_mut(), null_access());
            }
            (address, positions, pointed_owner(object))
        };
        Raising::ok(selected(item, base, positions, owner))
    }
}

/// Returns a slice of an array or a pointer of items other than `c_char` and `c_wchar`: a list
/// of their values.
///
/// # Safety
///
/// As for `slice`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_slice(
    object: *mut CDataObject,
    start: i64,
    stop: i64,
    stride: i64,
    present: i64,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe { slice(object, [start, stop, stride], present) }
}

/// Returns a slice of an array or a pointer of `c_char`: `bytes`.
///
/// # Safety
///
/// As for `slice`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_slice_bytes(
    object: *mut CDataObject,
    start: i64,
    stop: i64,
    stride: i64,
    present: i64,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe { slice(object, [start, stop, stride], present) }
}

/// Returns a slice of an array or a pointer of `c_wchar`: a `str`.
///
/// # Safety
///
/// As for `slice`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_slice_str(
    object: *mut CDataObject,
    start: i64,
    stop: i64,
    stride: i64,
    present: i64,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe { slice(object, [start, stop, stride], present) }
}

#[cfg(test)]
mod tests;
