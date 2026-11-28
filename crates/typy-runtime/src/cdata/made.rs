//! `ctypes` classes made while the program runs: an array whose length is known only then, and
//! a pointer to a class made so. Each is made once for its item and length and lives for the
//! rest of the program, as CPython's own cache of array and pointer classes keeps them
//! (FFI-10).

use core::sync::atomic::{AtomicPtr, Ordering};

use super::{ARRAY, CDATA, CDataClass, POINTER, typy_rt_cdata_repr, typy_rt_cdata_truth};
use crate::exception::{ExceptionKind, ExceptionObject, raise};
use crate::type_object::TypeObject;
use crate::word::{inline_value, is_inline};

/// A class made while the program runs, linked to the one made before it.
struct Made {
    class: CDataClass,
    next: *mut Made,
}

/// The classes made so far, the last one first. Every one is immortal, so a class found here
/// stays valid after it is returned.
static MADE: AtomicPtr<Made> = AtomicPtr::new(core::ptr::null_mut());

/// The array and pointer classes the compiler emitted for the program, a list ended by null,
/// which the program registers when it starts; a class made while it runs is one of these
/// when one has its item and length, so the two are one class, as CPython's cache makes them.
static EMITTED: AtomicPtr<*const CDataClass> = AtomicPtr::new(core::ptr::null_mut());

/// Registers the array and pointer classes the compiler emitted, a list ended by null.
///
/// # Safety
///
/// `classes` is a list of live classes ended by null, which lives for the rest of the program.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_register(classes: *const *const CDataClass) {
    EMITTED.store(classes.cast_mut(), Ordering::Release);
}

/// Returns the class the compiler emitted of `kind` over `item` and `length`, if it did.
fn emitted(kind: u32, item: *const CDataClass, length: u64) -> Option<&'static CDataClass> {
    let mut entry = EMITTED.load(Ordering::Acquire).cast_const();
    if entry.is_null() {
        return None;
    }
    // SAFETY: the list holds live, immortal classes and ends with null.
    unsafe {
        while let Some(class) = (*entry).as_ref() {
            if class.kind == kind && core::ptr::eq(class.item, item) && class.length == length {
                return Some(class);
            }
            entry = entry.add(1);
        }
    }
    None
}

/// The module CPython names for an array class made by `T * length` in a program.
pub(super) const PROGRAM_MODULE: &str = "__main__";

/// The module CPython names for an array class `create_string_buffer` makes, and for every
/// pointer class.
pub(super) const CTYPES_MODULE: &str = "ctypes";

/// Returns the class made already of `kind` over `item` and `length`, searching from `made`.
fn find(
    mut made: *mut Made,
    kind: u32,
    item: *const CDataClass,
    length: u64,
) -> Option<&'static CDataClass> {
    // SAFETY: every entry is immortal and never written after it is published.
    unsafe {
        while let Some(entry) = made.as_ref() {
            let class = &entry.class;
            if class.kind == kind && core::ptr::eq(class.item, item) && class.length == length {
                return Some(class);
            }
            made = entry.next;
        }
    }
    None
}

/// Returns `parts` written one after another into memory that lives for the rest of the
/// program, with their length.
fn kept_text(parts: &[&[u8]]) -> (*const u8, u64) {
    let length: usize = parts.iter().map(|part| part.len()).sum();
    let bytes = crate::allocator::allocate(length);
    let mut at = 0;
    for part in parts {
        // SAFETY: the allocation holds every part, each written after the one before.
        unsafe { core::ptr::copy_nonoverlapping(part.as_ptr(), bytes.add(at), part.len()) };
        at += part.len();
    }
    (bytes, length as u64)
}

/// Returns the decimal digits of `value`, written at the end of `digits`.
fn decimal(mut value: u64, digits: &mut [u8; 20]) -> &[u8] {
    let mut at = digits.len();
    loop {
        at -= 1;
        digits[at] = b'0' + u8::try_from(value % 10).unwrap_or(0);
        value /= 10;
        if value == 0 {
            return &digits[at..];
        }
    }
}

/// Returns a new class of `kind` over `item`, holding `length` items of an array, named as
/// CPython names it, in `module`, and of `size` bytes.
fn build(
    (kind, item, length): (u32, &'static CDataClass, u64),
    module: &'static str,
    size: u64,
) -> *mut Made {
    let item_name = item.type_object.name().as_bytes();
    let mut digits = [0_u8; 20];
    let (name, name_length) = if kind == ARRAY {
        kept_text(&[item_name, b"_Array_", decimal(length, &mut digits)])
    } else {
        kept_text(&[b"LP_", item_name])
    };
    let class = CDataClass {
        type_object: TypeObject {
            truth: Some(typy_rt_cdata_truth),
            repr: Some(typy_rt_cdata_repr),
            name,
            name_length,
            module: module.as_ptr(),
            module_length: module.len() as u64,
            ..TypeObject::new("", &raw const CDATA)
        },
        name,
        name_length,
        kind,
        ctype: 0,
        size,
        item,
        length,
        pointers: if kind == POINTER { 1 } else { item.pointers },
    };
    #[allow(
        clippy::cast_ptr_alignment,
        reason = "the allocator returns memory aligned for every type"
    )]
    let made = crate::allocator::allocate(core::mem::size_of::<Made>()).cast::<Made>();
    // SAFETY: the allocation holds a `Made`, aligned for it.
    unsafe {
        made.write(Made {
            class,
            next: core::ptr::null_mut(),
        });
    }
    made
}

/// Returns the class of `kind` over `item` and `length`, made at its first use, in `module`
/// and of `size` bytes.
fn made(
    (kind, item, length): (u32, &'static CDataClass, u64),
    module: &'static str,
    size: u64,
) -> &'static CDataClass {
    if let Some(found) = emitted(kind, item, length) {
        return found;
    }
    let mut head = MADE.load(Ordering::Acquire);
    if let Some(found) = find(head, kind, item, length) {
        return found;
    }
    let made = build((kind, item, length), module, size);
    loop {
        // SAFETY: the entry is this thread's own until it is published.
        unsafe { (*made).next = head };
        match MADE.compare_exchange(head, made, Ordering::AcqRel, Ordering::Acquire) {
            // SAFETY: the entry is published and immortal.
            Ok(_) => return unsafe { &(*made).class },
            Err(now) => {
                // Another thread made a class first; one of its classes may be this one.
                if let Some(found) = find(now, kind, item, length) {
                    // SAFETY: the entry and its name were never published.
                    unsafe { crate::allocator::free((*made).class.name.cast_mut()) };
                    crate::allocator::free(made.cast());
                    return found;
                }
                head = now;
            }
        }
    }
}

/// Returns the class of `length` items of `item`, as `item * length` makes it in `module`:
/// `ValueError` for a negative length, and `OverflowError` for an array larger than memory
/// can hold.
pub(super) fn array_class(
    item: &'static CDataClass,
    length: i64,
    module: &'static str,
) -> Result<&'static CDataClass, *mut ExceptionObject> {
    if !is_inline(length) {
        return Err(raise(
            ExceptionKind::OverflowError,
            "cannot fit 'int' into an index-sized integer",
        ));
    }
    let length = inline_value(length);
    let Ok(count) = u64::try_from(length) else {
        let mut message = crate::message::MessageBuffer::new();
        message.push_str("Array length must be >= 0, not ");
        message.push_number(length);
        return Err(message.raise(ExceptionKind::ValueError));
    };
    let size = item
        .size
        .checked_mul(count)
        .filter(|size| i64::try_from(*size).is_ok());
    let Some(size) = size else {
        return Err(raise(ExceptionKind::OverflowError, "array too large"));
    };
    Ok(made((ARRAY, item, count), module, size))
}

/// Returns the class `item * length` for a length known only when the program runs, made at
/// its first use.
///
/// # Safety
///
/// `item` is a live class, and `length` an `int` word.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_array_class(
    item: *const CDataClass,
    length: i64,
) -> crate::Raising<*const CDataClass> {
    // SAFETY: the caller's guarantee; every class is immortal.
    let item = unsafe { &*item };
    match array_class(item, length, PROGRAM_MODULE) {
        Ok(class) => crate::Raising::ok(class),
        Err(error) => crate::Raising::error(core::ptr::null(), error),
    }
}

/// Returns the class `POINTER(item)`, made at its first use.
///
/// # Safety
///
/// `item` is a live class.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_pointer_class(item: *const CDataClass) -> *const CDataClass {
    // SAFETY: the caller's guarantee; every class is immortal.
    let item = unsafe { &*item };
    made((POINTER, item, 0), CTYPES_MODULE, 8)
}

/// Returns the bytes of an object of `class`, as `ctypes.sizeof(class)` gives them, as an
/// `int` word.
///
/// # Safety
///
/// `class` is a live class.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_class_size(class: *const CDataClass) -> i64 {
    // SAFETY: the caller's guarantee.
    let size = unsafe { (*class).size };
    crate::word::inline(i64::try_from(size).unwrap_or(0)).unwrap_or(1)
}

#[cfg(test)]
mod tests;
