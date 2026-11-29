//! Reference counting of heap objects (ADR-0001, MEM-01).

mod deferred;

use crate::header::{
    BIG_INT_TYPE_ID, BYTES_TYPE_ID, DICT_TYPE_ID, DICT_VIEW_TYPE_ID, EXCEPTION_TYPE_ID, IMMORTAL,
    INSTANCE_TYPE_ID, ITERATOR_TYPE_ID, LIST_TYPE_ID, ObjectHeader, RANGE_TYPE_ID, SET_TYPE_ID,
    STR_TYPE_ID, TEXT_FILE_TYPE_ID, TUPLE_TYPE_ID,
};

/// Adds a reference to an object; the null address, `None` of an optional object, has none.
///
/// # Safety
///
/// `object` is null or points to a live object with a valid header.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_increment(object: *mut ObjectHeader) {
    if object.is_null() {
        return;
    }
    // An immortal object may be a static in read-only memory, so the count is read through the
    // pointer and written only when it is not immortal.
    // SAFETY: the caller passes a live object.
    unsafe {
        let count = (*object).reference_count;
        if count != IMMORTAL {
            // A count that reaches the immortal value keeps the object alive for good, which is
            // safe.
            (*object).reference_count = count + 1;
        }
    }
}

/// Drops a reference to an object, and frees it when it was the last; the null address, `None`
/// of an optional object, has none.
///
/// # Safety
///
/// `object` is null or points to a live object with a valid header, and the caller owns the
/// reference it drops.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_decrement(object: *mut ObjectHeader) {
    if object.is_null() {
        return;
    }
    // SAFETY: the caller passes a live object it holds a reference to; an immortal one is never
    // written, as in `typy_rt_increment`.
    unsafe {
        match (*object).reference_count {
            IMMORTAL => {}
            // This was the last reference, so nothing else uses the object.
            1 => release(object),
            count => (*object).reference_count = count - 1,
        }
    }
}

/// Frees an object whose last reference went, with at most `deferred::DEPTH` releases nested:
/// an object reached deeper waits, and the outermost release frees what waits one at a time,
/// so a chain of any length is freed on a stack of bounded depth (MEM-01).
///
/// # Safety
///
/// `object` points to a live object that nothing else refers to.
unsafe fn release(object: *mut ObjectHeader) {
    let outermost = match deferred::enter(object) {
        deferred::Turn::Waits => return,
        deferred::Turn::Outermost => true,
        deferred::Turn::Nested => false,
    };
    // SAFETY: the caller's guarantee.
    unsafe { destroy(object, (*object).type_id) };
    if outermost {
        loop {
            let waiting = deferred::next();
            if waiting.is_null() {
                break;
            }
            // SAFETY: an object waits only once its last reference went, and is freed once.
            unsafe { destroy(waiting, (*waiting).type_id) };
        }
    }
    deferred::leave();
}

/// Adds a reference to an `int` word when it points to a large integer.
///
/// # Safety
///
/// A word with its lowest bit clear points to a live large integer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_int_increment(word: i64) {
    // The word 0 is `None` of an `int | None` (ADR-0011).
    if word & 1 == 0 && word != 0 {
        // SAFETY: a word with its lowest bit clear is the address of a large integer.
        unsafe { typy_rt_increment(crate::int::object_of(word).cast()) };
    }
}

/// Drops a reference to an `int` word when it points to a large integer.
///
/// # Safety
///
/// A word with its lowest bit clear points to a live large integer that the caller holds a reference to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_int_decrement(word: i64) {
    // The word 0 is `None` of an `int | None` (ADR-0011).
    if word & 1 == 0 && word != 0 {
        // SAFETY: a word with its lowest bit clear is the address of a large integer.
        unsafe { typy_rt_decrement(crate::int::object_of(word).cast()) };
    }
}

/// Frees an object whose last reference is gone, after releasing what it refers to.
unsafe fn destroy(object: *mut ObjectHeader, type_id: u32) {
    match type_id {
        STR_TYPE_ID | BYTES_TYPE_ID | BIG_INT_TYPE_ID | crate::header::BOXED_FLOAT_TYPE_ID => {
            crate::allocator::free(object.cast());
        }
        // SAFETY: an object with the exception type ID is an `ExceptionObject`.
        EXCEPTION_TYPE_ID => unsafe { crate::exception::destroy(object.cast()) },
        // SAFETY: an object with the bytearray type ID is a `BytearrayObject`.
        crate::header::BYTEARRAY_TYPE_ID => unsafe { crate::bytearray::destroy(object.cast()) },
        // SAFETY: an object with the list or tuple type ID is a `ListObject`.
        LIST_TYPE_ID | TUPLE_TYPE_ID => unsafe { crate::list::destroy(object.cast()) },
        // SAFETY: an object with the set type ID is a `SetObject`.
        SET_TYPE_ID => unsafe { crate::set::destroy(object.cast()) },
        // SAFETY: an object with the dict type ID is a `DictObject`.
        DICT_TYPE_ID => unsafe { crate::dict::destroy(object.cast()) },
        // SAFETY: an object with the view type ID is a `ViewObject`.
        DICT_VIEW_TYPE_ID => unsafe { crate::dict::destroy_view(object.cast()) },
        // SAFETY: an object with the instance type ID is an `InstanceObject`.
        INSTANCE_TYPE_ID => unsafe { crate::instance::destroy(object.cast()) },
        // SAFETY: the type ID says the object is an iterator.
        ITERATOR_TYPE_ID => unsafe { crate::iterator::destroy(object.cast()) },
        // SAFETY: the type ID says the object is a range.
        RANGE_TYPE_ID => unsafe { crate::range::destroy(object.cast()) },
        // SAFETY: the type ID says the object is a slice.
        crate::header::SLICE_TYPE_ID => unsafe { crate::slice::object::destroy(object.cast()) },
        // SAFETY: the type ID says the object is a text file; a standard one is immortal.
        TEXT_FILE_TYPE_ID => unsafe { crate::text_file::destroy(object) },
        // SAFETY: the type ID says the object is a `ctypes` object.
        crate::header::CDATA_TYPE_ID => unsafe { crate::cdata::destroy(object.cast()) },
        // SAFETY: the type ID says the object is a library a copy made; the others are
        // immortal.
        crate::header::FOREIGN_LIBRARY_TYPE_ID => unsafe {
            crate::cdata::library::destroy(object);
        },
        crate::header::FUNCTION_TYPE_ID
        | crate::header::BUILTIN_FUNCTION_TYPE_ID
        | crate::header::METHOD_DESCRIPTOR_TYPE_ID
        | crate::header::BUILTIN_TYPE_FUNCTION_TYPE_ID
        | crate::header::FOREIGN_FUNCTION_TYPE_ID => {
            // SAFETY: the type ID says the object is a function object a `def` made; the
            // immortal ones are never freed.
            unsafe { crate::function::destroy(object.cast()) };
        }
        // SAFETY: the type ID says the object is a cell.
        crate::header::CELL_TYPE_ID => unsafe { crate::variable_cell::destroy(object.cast()) },
        // SAFETY: the type ID says the object is a bound method.
        crate::header::METHOD_TYPE_ID | crate::header::BUILTIN_METHOD_TYPE_ID => unsafe {
            crate::method::destroy(object.cast());
        },
        // SAFETY: the type ID says the object is a generator.
        crate::header::GENERATOR_TYPE_ID => unsafe { crate::generator::destroy(object.cast()) },
        // SAFETY: the type ID says the object is a boxed `int`.
        crate::header::BOXED_INT_TYPE_ID => unsafe { crate::boxed::destroy_int(object.cast()) },
        // A type alias a function's `type` statement made shares its description's strings;
        // the aliases of a module are immortal.
        crate::header::TYPE_ALIAS_TYPE_ID => crate::allocator::free(object.cast()),
        _ => crate::libc::abort_with(b"typy runtime: an object has an unknown type\n"),
    }
}

#[cfg(test)]
mod tests;
