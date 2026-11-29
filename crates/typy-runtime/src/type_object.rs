//! Type objects: the name of each type, its base, and the functions that test, hash, compare
//! and write its objects (ADR-0012, CLS-10). Every chain of bases ends at `object`. The runtime
//! frees its own types by their type IDs, so a program that only frees strings links none of
//! the other types' functions (NFR-01).

mod builtin;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) use builtin::{BOOL, BYTEARRAY, FLOAT, NONE_TYPE};
pub(crate) use builtin::{
    BYTES, DICT, DICT_ITEMS, DICT_KEYS, DICT_VALUES, INT, LIST, SET, STR, TUPLE,
};

use crate::Raising;
use crate::dict::DictObject;
use crate::exception::ExceptionObject;
use crate::header::{
    BIG_INT_TYPE_ID, BYTES_TYPE_ID, DICT_TYPE_ID, DICT_VIEW_TYPE_ID, EXCEPTION_TYPE_ID, IMMORTAL,
    INSTANCE_TYPE_ID, ITERATOR_TYPE_ID, LIST_TYPE_ID, MODULE_TYPE_ID, ObjectHeader, RANGE_TYPE_ID,
    SET_TYPE_ID, STR_TYPE_ID, TRACEBACK_TYPE_ID, TUPLE_TYPE_ID, TYPE_TYPE_ID,
};
use crate::string::StrObject;
use crate::tuple::TupleType;

/// Returns whether an object is true.
pub type Truth = unsafe extern "C" fn(*mut ObjectHeader) -> bool;
/// Returns the hash of an object.
pub type Hash = unsafe extern "C" fn(*mut ObjectHeader) -> i64;
/// Returns whether two objects of the type are equal.
pub type Equal = unsafe extern "C" fn(*mut ObjectHeader, *mut ObjectHeader) -> bool;
/// Returns whether two objects of the type stand in a comparison, given as an `int` word.
pub type Order = unsafe extern "C" fn(*mut ObjectHeader, *mut ObjectHeader, i64) -> bool;
/// Returns `repr` of an object, or the exception that writing it raised.
pub type Repr = unsafe extern "C" fn(*mut ObjectHeader) -> Raising<*mut StrObject>;
/// Formats an object for a format specification through its class's `__format__`; returns
/// the string, or the exception the method raised (CLS-50).
pub type Format =
    unsafe extern "C" fn(*mut ObjectHeader, *const StrObject) -> Raising<*mut StrObject>;
/// Calls `__next__` of an instance and writes its item into the slot, with a reference of its
/// own; returns the exception `__next__` raised, `StopIteration` at the end, or null
/// (ADR-0065).
pub type NextEntry = unsafe extern "C" fn(*mut ObjectHeader, *mut u64) -> *mut ExceptionObject;
/// Calls `__iter__` of an instance and writes the iterator it returns into the slot, with a
/// reference of its own; returns the exception `__iter__` raised, or null (ADR-0065).
pub type IterEntry = unsafe extern "C" fn(*mut ObjectHeader, *mut u64) -> *mut ExceptionObject;
/// Calls `__copy__` of an object's class; returns the copy, or the exception the method raised
/// (LIB-33).
pub type CopyEntry = unsafe extern "C" fn(*mut ObjectHeader) -> Raising<*mut ObjectHeader>;
/// Calls `__deepcopy__` of an object's class with the memo, a `dict[int, Any]`; returns the
/// copy, or the exception the method raised (LIB-33).
pub type DeepCopyEntry =
    unsafe extern "C" fn(*mut ObjectHeader, *mut DictObject) -> Raising<*mut ObjectHeader>;

/// A type: itself an immortal object, whose type is `type`.
#[repr(C)]
#[derive(Debug)]
pub struct TypeObject {
    /// The object header, immortal, with the type ID of `type`.
    pub header: ObjectHeader,
    /// The UTF-8 bytes of the type's name.
    pub name: *const u8,
    /// The number of bytes of the name.
    pub name_length: u64,
    /// The base type, or null for `object`, which has none.
    pub base: *const TypeObject,
    /// Tests an object; absent when every object of the type is true, as for `object`.
    pub truth: Option<Truth>,
    /// Hashes an object; absent for a type whose objects are not hashable.
    pub hash: Option<Hash>,
    /// Compares two objects for equality; absent when equality is identity, as for `object`.
    pub equal: Option<Equal>,
    /// Orders two objects; absent for a type whose objects have no order.
    pub order: Option<Order>,
    /// Writes an object as `repr` does; absent for a type with no text of its own.
    pub repr: Option<Repr>,
    /// The UTF-8 bytes of the name of the module that defines a class; empty for the
    /// runtime's own types, which `builtins` defines.
    pub module: *const u8,
    /// The number of bytes of the module's name.
    pub module_length: u64,
    /// The layout of a class's attributes, after the instance's header and class; null for
    /// the runtime's own types.
    pub fields: *const TupleType,
    /// Writes an object as `str` does; absent for a type whose `str` is its `repr`.
    pub str: Option<Repr>,
    /// The class `type()` gives for an object of this type: for a copy of a generic class, the
    /// generic class; null for every other type, which is its own (ADR-0028).
    pub public: *const TypeObject,
    /// Steps an instance of a class with `__next__`; absent for every other type (TYP-20).
    pub next: Option<NextEntry>,
    /// Gives an iterator of an instance of a class with `__iter__`; absent for every other
    /// type (TYP-20).
    pub iter: Option<IterEntry>,
    /// How the items `next` writes are held, as an `ItemKind` code.
    pub next_kind: u64,
    /// The layout of tuple items `next` writes, or null.
    pub next_tuple: *const TupleType,
    /// The descriptor of the class's boxed constructor, which a call of an `Any` value
    /// holding the class runs, or null (TYP-25, ADR-0128).
    pub call: *const core::ffi::c_void,
    /// Formats an instance of a class with `__format__`; absent for every other type, which
    /// formats by its own rules or `object.__format__`'s (CLS-50).
    pub format: Option<Format>,
    /// Copies an object of a class with `__copy__`; absent for every other type, which
    /// `copy.copy` copies by its layout (LIB-33, ADR-0152).
    pub copy: Option<CopyEntry>,
    /// Copies an object of a class with `__deepcopy__`; absent for every other type, which
    /// `copy.deepcopy` copies by its layout (LIB-33, ADR-0152).
    pub deep_copy: Option<DeepCopyEntry>,
}

// SAFETY: a type object is immortal and never written after it is built, so threads may share it.
unsafe impl Sync for TypeObject {}

impl TypeObject {
    /// Returns a type object with a name, a base and no functions of its own.
    pub(crate) const fn new(name: &'static str, base: *const Self) -> Self {
        Self {
            header: ObjectHeader {
                reference_count: IMMORTAL,
                type_id: TYPE_TYPE_ID,
            },
            name: name.as_ptr(),
            name_length: name.len() as u64,
            base,
            truth: None,
            hash: None,
            equal: None,
            order: None,
            repr: None,
            module: "".as_ptr(),
            module_length: 0,
            fields: core::ptr::null(),
            str: None,
            public: core::ptr::null(),
            next: None,
            iter: None,
            next_kind: 0,
            next_tuple: core::ptr::null(),
            call: core::ptr::null(),
            format: None,
            copy: None,
            deep_copy: None,
        }
    }

    /// Returns the type's name.
    pub(crate) fn name(&self) -> &str {
        // SAFETY: `name` points to `name_length` bytes of UTF-8 that live as long as the type.
        unsafe { text(self.name, self.name_length) }
    }

    /// Returns the name of the module that defines the type, empty for the runtime's own.
    pub(crate) fn module(&self) -> &str {
        // SAFETY: `module` points to `module_length` bytes of UTF-8 that live as long as the
        // type.
        unsafe { text(self.module, self.module_length) }
    }

    /// Returns the base type, or `None` for `object`.
    #[cfg(test)]
    pub(crate) fn base(&self) -> Option<&Self> {
        // SAFETY: a base is null or a live, immortal type object.
        unsafe { self.base.as_ref() }
    }
}

/// Returns the UTF-8 text of `length` bytes at `bytes`.
///
/// # Safety
///
/// `bytes` points to `length` bytes of UTF-8 that live for the rest of the program.
unsafe fn text(bytes: *const u8, length: u64) -> &'static str {
    let length = usize::try_from(length).unwrap_or(0);
    // SAFETY: the caller's guarantee.
    unsafe { core::str::from_utf8_unchecked(core::slice::from_raw_parts(bytes, length)) }
}

/// The root of every type: its objects are true, equal only to themselves, and have no base.
/// Generated code names it as the base of each class.
#[unsafe(export_name = "typy_rt_object")]
pub(crate) static OBJECT: TypeObject = TypeObject::new("object", core::ptr::null());

/// The type of every type object. Type objects are equal only to themselves, hashed by
/// identity, and written as `<class 'name'>` (CLS-12).
#[unsafe(export_name = "typy_rt_type_type")]
pub(crate) static TYPE: TypeObject = TypeObject {
    hash: Some(crate::instance::typy_rt_identity_hash),
    repr: Some(type_repr),
    ..TypeObject::new("type", &raw const OBJECT)
};

/// Writes a type object for `repr`.
unsafe extern "C" fn type_repr(object: *mut ObjectHeader) -> Raising<*mut StrObject> {
    // SAFETY: the type of the object says it is a type object.
    Raising::ok(unsafe { typy_rt_type_text(object.cast()) })
}

/// Returns `<class 'name'>` for a runtime type, or `<class 'module.Name'>` for a class, as
/// CPython writes a type.
///
/// # Safety
///
/// `ty` points to a live type object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_type_text(ty: *const TypeObject) -> *mut StrObject {
    // SAFETY: the caller's guarantee.
    let ty = unsafe { &*ty };
    let module = ty.module();
    let dot = if module.is_empty() { "" } else { "." };
    crate::string::from_parts(&["<class '", module, dot, ty.name(), "'>"])
}

/// Returns a type's `__name__`.
///
/// # Safety
///
/// `ty` points to a live type object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_type_name(ty: *const TypeObject) -> *mut StrObject {
    // SAFETY: the caller's guarantee.
    crate::string::from_str(unsafe { &*ty }.name())
}

/// The type of the traceback `__exit__` receives: hashed by identity and written as
/// `<traceback object at 0x...>` (CST-10).
static TRACEBACK_TYPE: TypeObject = TypeObject {
    hash: Some(crate::instance::typy_rt_identity_hash),
    repr: Some(traceback_repr),
    ..TypeObject::new("traceback", &raw const OBJECT)
};

/// The one traceback, an immortal object that holds no frames, since TyPy keeps them in the
/// exception for its report (CST-10).
static TRACEBACK: ObjectHeader = ObjectHeader {
    reference_count: IMMORTAL,
    type_id: TRACEBACK_TYPE_ID,
};

/// Returns the traceback `__exit__` receives with an exception.
#[unsafe(no_mangle)]
pub extern "C" fn typy_rt_traceback() -> *const ObjectHeader {
    &raw const TRACEBACK
}

/// Writes the traceback as CPython's `object.__repr__` does.
unsafe extern "C" fn traceback_repr(object: *mut ObjectHeader) -> Raising<*mut StrObject> {
    Raising::ok(crate::instance::object_text(object, "", "traceback"))
}

/// Returns `repr(object)` through the object's type, for a value whose type only the object
/// knows.
///
/// # Safety
///
/// `object` points to a live object whose type writes it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_object_repr(object: *mut ObjectHeader) -> Raising<*mut StrObject> {
    // SAFETY: the caller's guarantee.
    match unsafe { type_of(object) }.repr {
        // SAFETY: the type's function takes an object of the type.
        Some(repr) => unsafe { repr(object) },
        None => Raising::ok(crate::string::from_str("")),
    }
}

/// Returns `str(object)` through the object's type: its `__str__`, or else its `__repr__`, for
/// an instance whose class may be a subclass of the one the program names (CLS-08, ADR-0021).
///
/// # Safety
///
/// `object` points to a live object whose type writes it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_object_str(object: *mut ObjectHeader) -> Raising<*mut StrObject> {
    // SAFETY: the caller's guarantee.
    match unsafe { type_of(object) }.str {
        // SAFETY: the type's function takes an object of the type.
        Some(str) => unsafe { str(object) },
        // SAFETY: the caller's guarantee.
        None => unsafe { typy_rt_object_repr(object) },
    }
}

/// Returns whether a heap object is true, as its type tests it; an object whose type has no
/// test is true, as in CPython (TYP-14).
///
/// # Safety
///
/// `object` points to a live object with a valid header.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_object_is_true(object: *mut ObjectHeader) -> bool {
    // SAFETY: the caller's guarantee.
    match unsafe { type_of(object) }.truth {
        // SAFETY: the type's function takes an object of the type.
        Some(truth) => unsafe { truth(object) },
        None => true,
    }
}

/// Returns the type object of a heap object, as `type(value)` gives it for a value whose
/// type only the object knows, such as an iterator (CLS-12).
///
/// # Safety
///
/// `object` points to a live object with a valid header.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_object_type(object: *const ObjectHeader) -> *const TypeObject {
    // SAFETY: the caller's guarantee.
    let own = unsafe { type_of(object) };
    // A copy of a generic class answers as the generic class (ADR-0028).
    if own.public.is_null() {
        own
    } else {
        own.public
    }
}

/// Returns whether the header of the heap object at `object` holds the type ID `id`, an `int`
/// word: the kind of the runtime's own objects that have no type object to test against, such
/// as an iterator or a file (TYP-14).
///
/// # Safety
///
/// `object` points to a live object with a valid header.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_object_has_type_id(object: *const ObjectHeader, id: i64) -> bool {
    // SAFETY: the caller's guarantee.
    i64::from(unsafe { (*object).type_id }) == crate::word::inline_value(id)
}

/// Returns `left == right` for two objects of any types, as a union of objects compares them:
/// the `equal` slot of the class that decides, the left one first, or their identity
/// (GEN-10, ADR-0041).
///
/// # Safety
///
/// Each points to a live object with a valid header.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_objects_equal(
    left: *mut ObjectHeader,
    right: *mut ObjectHeader,
) -> bool {
    // SAFETY: the caller's guarantee.
    unsafe { crate::list::objects_equal(left, right) }
}

/// Returns whether the type `class` is `base` or derives from it, as `isinstance` with a
/// class held in a value and `issubclass` test (CLS-18, CLS-19).
///
/// # Safety
///
/// `class` and `base` point to live type objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_type_derives_from(
    class: *const TypeObject,
    base: *const TypeObject,
) -> bool {
    // SAFETY: the caller's guarantee.
    unsafe { crate::exception::classes::derives_from(&*class, &*base) }
}

/// Returns whether the type object `class` is or derives from one of the type objects the
/// `tuple[type, ...]` `classes` holds, as `isinstance` and `issubclass` test a tuple of
/// classes whose length the program does not know when it compiles (CLS-18, CLS-19).
///
/// # Safety
///
/// `class` points to a live type object, and `classes` to a live tuple whose items are
/// addresses of live type objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_type_derives_from_any(
    class: *const TypeObject,
    classes: *const crate::list::ListObject,
) -> bool {
    // SAFETY: the caller's guarantee.
    let classes = unsafe { &*classes };
    (0..classes.length).any(|index| {
        // SAFETY: `index` is below the length, and each item is a type object's address.
        let word = unsafe { classes.item(index) };
        let base =
            core::ptr::with_exposed_provenance::<TypeObject>(usize::try_from(word).unwrap_or(0));
        // SAFETY: the caller's guarantee.
        unsafe { crate::exception::classes::derives_from(&*class, &*base) }
    })
}

/// Returns whether the heap object at `object` is an instance of `class`: its type is
/// `class` or derives from it, as `isinstance` tests (CLS-09).
///
/// # Safety
///
/// `object` points to a live object with a valid header, and `class` to a live type object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_is_instance(
    object: *const ObjectHeader,
    class: *const TypeObject,
) -> bool {
    // SAFETY: the caller's guarantee.
    unsafe { crate::exception::classes::derives_from(type_of(object), &*class) }
}

/// Returns the type of a heap object.
///
/// # Safety
///
/// `object` points to a live object with a valid header.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]
pub(crate) unsafe fn type_of(object: *const ObjectHeader) -> &'static TypeObject {
    // SAFETY: the caller passes a live object; the type ID says which it is.
    unsafe {
        match (*object).type_id {
            STR_TYPE_ID => &STR,
            BYTES_TYPE_ID => &BYTES,
            crate::header::BYTEARRAY_TYPE_ID => &builtin::BYTEARRAY,
            BIG_INT_TYPE_ID | crate::header::BOXED_INT_TYPE_ID => &INT,
            // An instance of a class derived from `list` or `dict` is of its class (CLS-48).
            LIST_TYPE_ID => match (*object.cast::<crate::list::ListObject>()).class {
                class if class.is_null() => &LIST,
                class => &*class,
            },
            TUPLE_TYPE_ID => &TUPLE,
            SET_TYPE_ID => &SET,
            DICT_TYPE_ID => match (*object.cast::<crate::dict::DictObject>()).class {
                class if class.is_null() => &DICT,
                class => &*class,
            },
            DICT_VIEW_TYPE_ID => match (*object.cast::<crate::dict::ViewObject>()).kind {
                0 => &DICT_KEYS,
                1 => &DICT_VALUES,
                _ => &DICT_ITEMS,
            },
            EXCEPTION_TYPE_ID => crate::exception::class_of(object.cast()),
            TYPE_TYPE_ID => &TYPE,
            INSTANCE_TYPE_ID => crate::instance::class_of(object.cast()),
            ITERATOR_TYPE_ID => crate::iterator::type_of(object.cast()),
            TRACEBACK_TYPE_ID => &TRACEBACK_TYPE,
            RANGE_TYPE_ID => &crate::range::RANGE,
            MODULE_TYPE_ID => &crate::module::MODULE,
            crate::header::TYPE_ALIAS_TYPE_ID => &crate::type_alias::TYPE_ALIAS,
            crate::header::VERSION_INFO_TYPE_ID => &crate::sys::VERSION_INFO_TYPE,
            crate::header::NOT_IMPLEMENTED_TYPE_ID => &crate::not_implemented::NOT_IMPLEMENTED_TYPE,
            crate::header::SLICE_TYPE_ID => &crate::slice::object::SLICE,
            crate::header::TEXT_FILE_TYPE_ID => &crate::text_file::TEXT_FILE,
            crate::header::CDATA_TYPE_ID => crate::cdata::type_of(object),
            crate::header::LIBRARY_LOADER_TYPE_ID => crate::cdata::library_loader_type(),
            crate::header::FOREIGN_LIBRARY_TYPE_ID => crate::cdata::library::library_type(),
            crate::header::FOREIGN_FUNCTION_TYPE_ID => &crate::cdata::library::FOREIGN_FUNCTION,
            crate::header::FUNCTION_TYPE_ID => &crate::function::FUNCTION,
            crate::header::BUILTIN_FUNCTION_TYPE_ID | crate::header::BUILTIN_METHOD_TYPE_ID => {
                &crate::function::BUILTIN_FUNCTION
            }
            crate::header::METHOD_DESCRIPTOR_TYPE_ID => &crate::function::METHOD_DESCRIPTOR,
            crate::header::BUILTIN_TYPE_FUNCTION_TYPE_ID => &crate::function::BUILTIN_TYPE_FUNCTION,
            crate::header::METHOD_TYPE_ID => &crate::method::METHOD,
            crate::header::GENERATOR_TYPE_ID => &crate::generator::GENERATOR,
            // A value held by value, boxed where a value of type `object` holds it (TYP-23).
            crate::header::BOXED_FLOAT_TYPE_ID => &builtin::FLOAT,
            crate::header::BOOL_OBJECT_TYPE_ID => &builtin::BOOL,
            crate::header::NONE_OBJECT_TYPE_ID => &builtin::NONE_TYPE,
            crate::header::TYPING_VALUE_TYPE_ID => &crate::typing_value::TYPING_VALUE,
            _ => crate::libc::abort_with(b"typy runtime: an object has an unknown type\n"),
        }
    }
}
