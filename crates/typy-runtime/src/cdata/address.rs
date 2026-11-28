//! What `ctypes` does with addresses: `byref` as a value, `cast`, `addressof`, assigning a
//! pointer's `contents`, and `create_string_buffer`, with CPython's results and messages
//! (FFI-10).

use super::made::{CTYPES_MODULE, array_class, typy_rt_cdata_pointer_class};
use super::{
    CDATA, CDataClass, CDataObject, REFERENCE, class_of, held_address, keeper, kept,
    typy_rt_cdata_new, typy_rt_cdata_pointer, typy_rt_cdata_repr, typy_rt_cdata_truth,
};
use crate::Raising;
use crate::exception::{ExceptionKind, ExceptionObject};
use crate::header::{CDATA_TYPE_ID, ObjectHeader};
use crate::string::StrObject;
use crate::type_object::TypeObject;
use crate::word::{inline_value, is_inline};

/// The class of what `byref(object)` gives as a value: CPython's `CArgObject`, whose buffer
/// holds the address it passes.
static REFERENCE_CLASS: CDataClass = CDataClass {
    type_object: TypeObject {
        truth: Some(typy_rt_cdata_truth),
        repr: Some(typy_rt_cdata_repr),
        module: "_ctypes".as_ptr(),
        module_length: 7,
        ..TypeObject::new("CArgObject", &raw const CDATA)
    },
    name: "CArgObject".as_ptr(),
    name_length: 10,
    kind: REFERENCE,
    ctype: 0,
    size: 8,
    item: core::ptr::null(),
    length: 0,
    pointers: 1,
};

/// Returns a new object of `class` whose buffer holds `address`, keeping `owner` alive with
/// it when not null.
///
/// # Safety
///
/// `class` is a class whose buffer holds an address, and `owner` null or a live object.
unsafe fn holding(
    class: *const CDataClass,
    address: *mut u8,
    owner: *mut ObjectHeader,
) -> *mut CDataObject {
    // SAFETY: the caller's guarantee.
    unsafe {
        let made = typy_rt_cdata_new(class);
        let buffer = (*made).address;
        buffer.cast::<*mut u8>().write_unaligned(address);
        kept::keep(&mut (*made).kept, buffer, owner);
        made
    }
}

/// Returns `byref(object, offset)` as a value: the address of `object`'s buffer, moved on
/// `offset` bytes, which keeps `object` alive and a C function takes as a pointer.
///
/// # Safety
///
/// `object` is a live object, and `offset` an `int` word.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_ctypes_byref(
    object: *mut CDataObject,
    offset: i64,
) -> *mut CDataObject {
    let offset = if is_inline(offset) {
        isize::try_from(inline_value(offset)).unwrap_or(0)
    } else {
        0
    };
    // SAFETY: the caller's guarantee; the address is only passed on, never read here.
    unsafe {
        let address = (*object).address.wrapping_offset(offset);
        holding(&raw const REFERENCE_CLASS, address, object.cast())
    }
}

/// Returns the address `object` stands for when `ctypes` casts it: the address a pointer, a
/// `c_char_p`, a `c_void_p`, a `c_wchar_p` or a `byref` value holds, or an array's buffer.
///
/// # Safety
///
/// `object` is a live object of one of those classes.
unsafe fn cast_address(object: *mut CDataObject) -> *mut u8 {
    let class = class_of(object);
    // SAFETY: the caller's guarantee.
    unsafe {
        if class.kind == super::ARRAY || class.kind == super::STRUCTURE {
            (*object).address
        } else {
            held_address(object)
        }
    }
}

/// Returns `cast(object, class)`: a new object of `class`, a pointer class, `c_void_p`,
/// `c_char_p` or `c_wchar_p`, holding the address `object` stands for, which keeps `object`
/// alive. `object` is a `ctypes` object, `bytes`, whose buffer is the address, or null for
/// `None`.
///
/// # Safety
///
/// `class` is a class whose buffer holds an address, and `object` null, a live `ctypes`
/// object or a live `bytes`.
#[unsafe(no_mangle)]
#[allow(
    clippy::cast_ptr_alignment,
    reason = "an object that is not a `ctypes` one is `bytes`, from the allocator"
)]
pub unsafe extern "C" fn typy_rt_ctypes_cast(
    class: *const CDataClass,
    object: *mut ObjectHeader,
) -> *mut CDataObject {
    if object.is_null() {
        // SAFETY: the caller's guarantee.
        return unsafe { holding(class, core::ptr::null_mut(), core::ptr::null_mut()) };
    }
    // SAFETY: the caller's guarantee.
    unsafe {
        let address = if (*object).type_id == CDATA_TYPE_ID {
            cast_address(object.cast())
        } else {
            crate::string::typy_rt_bytes_data(object.cast::<StrObject>()).cast_mut()
        };
        holding(class, address, object)
    }
}

/// Returns `cast(data, class)` of `bytes`, or of `None` as null: as `typy_rt_ctypes_cast`
/// does.
///
/// # Safety
///
/// As for `typy_rt_ctypes_cast`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_ctypes_cast_bytes(
    class: *const CDataClass,
    data: *mut StrObject,
) -> *mut CDataObject {
    // SAFETY: the caller's guarantee.
    unsafe { typy_rt_ctypes_cast(class, data.cast()) }
}

/// Returns `cast(address, class)` of an `int`, or of `None` as 0: a new object of `class`
/// holding the address, which keeps nothing alive.
///
/// # Safety
///
/// `class` is a class whose buffer holds an address, and `word` an `int` word or 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_ctypes_cast_address(
    class: *const CDataClass,
    word: i64,
) -> *mut CDataObject {
    // SAFETY: the caller's guarantee.
    unsafe {
        let bits = crate::foreign::typy_rt_int_low_bits(word);
        holding(
            class,
            core::ptr::with_exposed_provenance_mut(
                usize::try_from(bits.cast_unsigned()).unwrap_or(0),
            ),
            core::ptr::null_mut(),
        )
    }
}

/// Returns `addressof(object)`: the address of the object's buffer, as an `int` word, whose
/// provenance is exposed, since `cast` may read through it again.
///
/// # Safety
///
/// `object` is a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_ctypes_address_of(object: *mut CDataObject) -> i64 {
    // SAFETY: the caller's guarantee.
    let address = unsafe { (*object).address };
    crate::foreign::typy_rt_int_from_uint64(address.expose_provenance() as u64)
}

/// Points `pointer` at `target`, as assigning `pointer.contents` does, and keeps `target`
/// alive with it. CPython takes any `ctypes` object here, whatever its class.
///
/// # Safety
///
/// `pointer` is a live pointer, and `target` a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_set_contents(
    pointer: *mut CDataObject,
    target: *mut CDataObject,
) {
    // SAFETY: the caller's guarantee.
    unsafe {
        let address = (*pointer).address;
        address.cast::<*mut u8>().write_unaligned((*target).address);
        kept::keep(&mut (*keeper(pointer)).kept, address, target.cast());
    }
}

/// Returns a new pointer to `target`, of the class of pointers to `target`'s class, which is
/// made when the program first needs it.
///
/// # Safety
///
/// `target` is a live object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_pointer_to(target: *mut CDataObject) -> *mut CDataObject {
    // SAFETY: the caller's guarantee; every class is immortal.
    unsafe {
        let class = typy_rt_cdata_pointer_class(class_of(target));
        typy_rt_cdata_pointer(class, target)
    }
}

/// Returns whether objects of `given` may stand where `wanted` is written: the same class, or
/// one of the same shape, which a class made while the program runs, or made again for
/// another module, may be.
fn same_shape(wanted: &CDataClass, given: &CDataClass) -> bool {
    if core::ptr::eq(wanted, given) {
        return true;
    }
    // An object of a derived structure is written where its base is, as its first bytes; a
    // structure's item is the class it derives from (FFI-11).
    if wanted.kind == super::STRUCTURE {
        let mut class = Some(given);
        while let Some(each) = class {
            if core::ptr::eq(each, wanted)
                || (each.kind == super::STRUCTURE
                    && each.size == wanted.size
                    && each.type_object.name() == wanted.type_object.name()
                    && each.type_object.module() == wanted.type_object.module())
            {
                return true;
            }
            // SAFETY: a structure's item is null or the immortal class it derives from.
            class = unsafe { each.item.as_ref() };
        }
        return false;
    }
    if wanted.kind != given.kind
        || wanted.size != given.size
        || wanted.length != given.length
        || wanted.ctype != given.ctype
    {
        return false;
    }
    match (wanted.item.is_null(), given.item.is_null()) {
        (true, true) => true,
        (false, false) => same_shape(wanted.item(), given.item()),
        _ => false,
    }
}

/// Returns CPython's `TypeError` for an object of `given` written where `wanted` is.
fn incompatible(wanted: &CDataClass, given: &CDataClass) -> *mut ExceptionObject {
    let mut message = crate::message::MessageBuffer::new();
    message.push_str("incompatible types, ");
    message.push_str(given.type_object.name());
    message.push_str(" instance instead of ");
    message.push_str(wanted.type_object.name());
    message.push_str(" instance");
    message.raise(ExceptionKind::TypeError)
}

/// Copies the bytes of `source` into `destination`, as `copy_into` does, after
/// checking the two are of one shape: `TypeError` as CPython words it otherwise, which a class
/// the program makes as it runs may need.
///
/// # Safety
///
/// Both are live objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_copy_checked(
    destination: *mut CDataObject,
    source: *mut CDataObject,
) -> *mut ExceptionObject {
    let wanted = class_of(destination);
    let given = class_of(source);
    if !same_shape(wanted, given) {
        return incompatible(wanted, given);
    }
    // SAFETY: the caller's guarantee; the two are of one size.
    unsafe { super::copy_into(destination, source) };
    core::ptr::null_mut()
}

/// Writes the address `pointer` holds, or null for `None`, into the pointer `destination`, as
/// `point_into` does, after checking the two are of one shape.
///
/// # Safety
///
/// `destination` is a live pointer, and `pointer` null or a live pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_cdata_set_pointer_checked(
    destination: *mut CDataObject,
    pointer: *mut CDataObject,
) -> *mut ExceptionObject {
    if !pointer.is_null() {
        let wanted = class_of(destination);
        let given = class_of(pointer);
        if !same_shape(wanted, given) {
            return incompatible(wanted, given);
        }
    }
    // SAFETY: the caller's guarantee.
    unsafe { super::point_into(destination, pointer) };
    core::ptr::null_mut()
}

/// Returns a new array of `length` `c_char`, of a class in `ctypes`, made when the program
/// first needs it.
///
/// # Safety
///
/// `item` is the class `c_char`, and `length` an `int` word.
unsafe fn char_array(
    item: *const CDataClass,
    length: i64,
) -> Result<*mut CDataObject, *mut ExceptionObject> {
    // SAFETY: the caller's guarantee; every class is immortal.
    let class = array_class(unsafe { &*item }, length, CTYPES_MODULE)?;
    // SAFETY: the class is live.
    Ok(unsafe { typy_rt_cdata_new(class) })
}

/// Returns `create_string_buffer(size)`: an array of `size` zero bytes.
///
/// # Safety
///
/// `item` is the class `c_char`, and `size` an `int` word.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_ctypes_string_buffer_sized(
    item: *const CDataClass,
    size: i64,
) -> Raising<*mut CDataObject> {
    // SAFETY: the caller's guarantee.
    match unsafe { char_array(item, size) } {
        Ok(array) => Raising::ok(array),
        Err(error) => Raising::error(core::ptr::null_mut(), error),
    }
}

/// Returns `create_string_buffer(init, size)`: an array of `size` bytes, or one more than
/// `init` holds when `size` is 0, `None`, whose `value` is `init`; `ValueError` when `init`
/// is longer than `size`.
///
/// # Safety
///
/// `item` is the class `c_char`, `init` a live `bytes`, and `size` an `int` word or 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_ctypes_string_buffer(
    item: *const CDataClass,
    init: *mut StrObject,
    size: i64,
) -> Raising<*mut CDataObject> {
    // SAFETY: the caller's guarantee.
    unsafe {
        let length = if size == 0 {
            let given = i64::try_from(crate::string::length(init)).unwrap_or(i64::MAX);
            crate::word::inline(given + 1).unwrap_or(1)
        } else {
            size
        };
        let array = match char_array(item, length) {
            Ok(array) => array,
            Err(error) => return Raising::error(core::ptr::null_mut(), error),
        };
        let error = super::text::typy_rt_cdata_set_chars_value(array, init);
        if !error.is_null() {
            crate::refcount::typy_rt_decrement(array.cast());
            return Raising::error(core::ptr::null_mut(), error);
        }
        Raising::ok(array)
    }
}

#[cfg(test)]
mod tests;
