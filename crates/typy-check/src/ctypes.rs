//! The `ctypes` module as TyPy compiles it: the C types of the declarations, which values
//! each takes as an argument and gives as a result, the classes of its objects, and the
//! libraries and functions a program declares (FFI-01 to FFI-03, ADR-0047, ADR-0048).

mod structure;

pub use structure::{BitField, MemberKind, StructureClass, StructureField, StructureMember};
pub(crate) use structure::{FieldRequest, LayoutOptions, lay_out};

use std::sync::Arc;

use crate::types::Type;

/// A C type a `ctypes` declaration names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CType {
    /// `c_int8` and `c_byte`.
    Int8,
    /// `c_uint8` and `c_ubyte`.
    UInt8,
    /// `c_int16` and `c_short`.
    Int16,
    /// `c_uint16` and `c_ushort`.
    UInt16,
    /// `c_int32` and `c_int`.
    Int32,
    /// `c_uint32` and `c_uint`.
    UInt32,
    /// `c_int64`, `c_long`, `c_longlong` and `c_ssize_t`.
    Int64,
    /// `c_uint64`, `c_ulong`, `c_ulonglong` and `c_size_t`.
    UInt64,
    /// `c_float`.
    Float,
    /// `c_double`.
    Double,
    /// `c_bool`.
    Bool,
    /// `c_char_p`: a string of bytes ended by a zero, or null.
    CharPointer,
    /// `c_void_p`: an address, or null.
    VoidPointer,
    /// `c_char`: one byte, whose value is a `bytes` of it (FFI-10).
    Char,
    /// `c_wchar`: one `wchar_t`, 4 bytes on Linux and macOS, whose value is a `str` of one
    /// character (FFI-10).
    WideChar,
    /// `c_wchar_p`: a string of `wchar_t` ended by a zero, or null, whose value is a `str`
    /// or `None` (FFI-10).
    WideCharPointer,
}

impl CType {
    /// Returns the C type a `ctypes` name stands for on 64-bit Linux, or `None` for a name
    /// that is not one TyPy compiles.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "c_int8" | "c_byte" => Self::Int8,
            "c_uint8" | "c_ubyte" => Self::UInt8,
            "c_int16" | "c_short" => Self::Int16,
            "c_uint16" | "c_ushort" => Self::UInt16,
            "c_int32" | "c_int" => Self::Int32,
            "c_uint32" | "c_uint" => Self::UInt32,
            "c_int64" | "c_long" | "c_longlong" | "c_ssize_t" => Self::Int64,
            "c_uint64" | "c_ulong" | "c_ulonglong" | "c_size_t" => Self::UInt64,
            "c_float" => Self::Float,
            "c_double" => Self::Double,
            "c_bool" => Self::Bool,
            "c_char_p" => Self::CharPointer,
            "c_void_p" => Self::VoidPointer,
            "c_char" => Self::Char,
            "c_wchar" => Self::WideChar,
            "c_wchar_p" => Self::WideCharPointer,
            _ => return None,
        })
    }

    /// Returns CPython's name for the class on 64-bit Linux, where `c_int64` is `c_long`.
    #[must_use]
    pub const fn class_name(self) -> &'static str {
        match self {
            Self::Int8 => "c_byte",
            Self::UInt8 => "c_ubyte",
            Self::Int16 => "c_short",
            Self::UInt16 => "c_ushort",
            Self::Int32 => "c_int",
            Self::UInt32 => "c_uint",
            Self::Int64 => "c_long",
            Self::UInt64 => "c_ulong",
            Self::Float => "c_float",
            Self::Double => "c_double",
            Self::Bool => "c_bool",
            Self::CharPointer => "c_char_p",
            Self::VoidPointer => "c_void_p",
            Self::Char => "c_char",
            Self::WideChar => "c_wchar",
            Self::WideCharPointer => "c_wchar_p",
        }
    }

    /// Returns the bytes a value of this C type takes on 64-bit Linux.
    #[must_use]
    pub const fn size(self) -> u64 {
        match self {
            Self::Int8 | Self::UInt8 | Self::Bool | Self::Char => 1,
            Self::Int16 | Self::UInt16 => 2,
            Self::Int32 | Self::UInt32 | Self::Float | Self::WideChar => 4,
            _ => 8,
        }
    }

    /// Returns whether an object's `value`, or an item, takes a value of type `ty` as
    /// `ctypes` converts it: as an argument does, but for `c_void_p`, which takes an `int`
    /// or `None` and refuses `bytes`.
    #[must_use]
    pub fn stores(self, ty: &Type) -> bool {
        match self {
            Self::VoidPointer => {
                matches!(ty, Type::Int | Type::Bool | Type::NoneType)
                    || *ty == Type::Optional(Box::new(Type::Int))
            }
            _ => self.accepts(ty),
        }
    }

    /// Returns the type a message names for a value this C type stores.
    #[must_use]
    pub const fn stored_types(self) -> &'static str {
        match self {
            Self::VoidPointer => "an `int` or `None`",
            _ => self.argument_types(),
        }
    }

    /// Returns the type of a call's result of this C type: `ctypes` gives an `int` of the
    /// integer types, a `float`, a `bool`, `bytes` or `None` of `c_char_p`, and an `int` or
    /// `None` of `c_void_p`.
    #[must_use]
    pub fn result_type(self) -> Type {
        match self {
            Self::Float | Self::Double => Type::Float,
            Self::Bool => Type::Bool,
            Self::CharPointer => Type::Optional(Box::new(Type::Bytes)),
            Self::VoidPointer => Type::Optional(Box::new(Type::Int)),
            Self::Char => Type::Bytes,
            Self::WideChar => Type::Str,
            Self::WideCharPointer => Type::Optional(Box::new(Type::Str)),
            _ => Type::Int,
        }
    }

    /// Returns whether an argument of type `ty` converts to this C type as `ctypes` converts
    /// it. A `c_bool` argument takes any value with a truth, which the caller checks.
    #[must_use]
    pub fn accepts(self, ty: &Type) -> bool {
        let integer = matches!(ty, Type::Int | Type::Bool);
        match self {
            Self::Float | Self::Double => integer || *ty == Type::Float,
            Self::Bool => true,
            Self::CharPointer => {
                matches!(ty, Type::Bytes | Type::NoneType)
                    || *ty == Type::Optional(Box::new(Type::Bytes))
            }
            Self::VoidPointer => {
                matches!(ty, Type::Int | Type::Bool | Type::Bytes | Type::NoneType)
                    || *ty == Type::Optional(Box::new(Type::Int))
                    || *ty == Type::Optional(Box::new(Type::Bytes))
            }
            // One byte, or an `int` in `range(256)`, which the program checks as it runs.
            Self::Char => integer || *ty == Type::Bytes,
            // One character, which the program checks as it runs.
            Self::WideChar => *ty == Type::Str,
            Self::WideCharPointer => {
                matches!(ty, Type::Str | Type::NoneType | Type::Int | Type::Bool)
                    || *ty == Type::Optional(Box::new(Type::Str))
            }
            _ => integer,
        }
    }

    /// Returns the character type of a string type: `c_char` of `c_char_p` and `c_wchar` of
    /// `c_wchar_p`, or `None` for any other type.
    #[must_use]
    pub const fn character(self) -> Option<Self> {
        match self {
            Self::CharPointer => Some(Self::Char),
            Self::WideCharPointer => Some(Self::WideChar),
            _ => None,
        }
    }

    /// Returns the type a message names for an argument of this C type.
    #[must_use]
    pub const fn argument_types(self) -> &'static str {
        match self {
            Self::Float | Self::Double => "an `int` or a `float`",
            Self::Bool => "a value with a truth",
            Self::CharPointer => "`bytes` or `None`, or an array of or a pointer to `c_char`",
            Self::VoidPointer => "an `int`, `bytes` or `None`",
            Self::Char => "`bytes` of one byte or an `int` in `range(256)`",
            Self::WideChar => "a `str` of one character",
            Self::WideCharPointer => {
                "a `str`, an `int` address or `None`, or an array of or a pointer to `c_wchar`"
            }
            _ => "an `int`",
        }
    }
}

/// A `ctypes` type, whose objects are counted objects over a C buffer: a scalar of a C
/// type, a pointer to an object of a type, an array of a number of items of a type, or a
/// structure (FFI-03, ADR-0048, ADR-0049). Two of one shape are one class, as `c_int32` and
/// `c_int` are in CPython; two structures are one class only when they are one declaration.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CData {
    /// A scalar: `c_int`, `c_double`, `c_char_p` and the others of `CType`.
    Scalar(CType),
    /// `POINTER(T)`.
    Pointer(Box<CData>),
    /// `T * length`, of a length known when the program compiles, or `None` for one known
    /// only when it runs, whose class the program makes then (FFI-10).
    Array(Box<CData>, Option<u32>),
    /// A `ctypes.Structure` subclass.
    Structure(Arc<StructureClass>),
    /// `CFUNCTYPE(restype, *argtypes)`: a pointer to a C function of this prototype, which
    /// CPython calls `CFunctionType` (FFI-06).
    Function(Box<Prototype>),
}

/// The prototype of a C function a `CFUNCTYPE` class points to: the `ctypes` type of each
/// parameter and of the result, `None` for `void` (FFI-06).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Prototype {
    /// The `ctypes` type of the result, or `None` for `void`.
    pub result: Option<CData>,
    /// The `ctypes` type of each parameter.
    pub parameters: Vec<CData>,
}

impl CData {
    /// Returns CPython's name for the class: `c_long`, `LP_c_int` or `c_int_Array_3`.
    #[must_use]
    pub fn class_name(&self) -> String {
        match self {
            Self::Scalar(ty) => ty.class_name().to_owned(),
            Self::Pointer(target) => format!("LP_{}", target.class_name()),
            Self::Array(item, Some(length)) => format!("{}_Array_{length}", item.class_name()),
            Self::Array(item, None) => format!("{}_Array", item.class_name()),
            Self::Structure(structure) => structure.name.clone(),
            Self::Function(_) => "CFunctionType".to_owned(),
        }
    }

    /// Returns whether an object of class `given` may be one of this class: the same class, or
    /// one that differs only in the length of an array known only when the program runs,
    /// which a write checks then (FFI-10).
    #[must_use]
    pub fn may_be(&self, given: &Self) -> bool {
        match (self, given) {
            (Self::Array(item, length), Self::Array(given_item, given_length)) => {
                item.may_be(given_item)
                    && (length.is_none() || given_length.is_none() || length == given_length)
            }
            (Self::Pointer(target), Self::Pointer(given_target)) => target.may_be(given_target),
            // An object of a derived structure is written where its base is, as its first
            // bytes (FFI-11).
            (Self::Structure(wanted), Self::Structure(given)) => given.derives_from(wanted),
            _ => self == given,
        }
    }

    /// Returns the type a structure's field of this class reads and takes as CPython's field
    /// does: `bytes` for an array of `c_char` and a `str` for an array of `c_wchar`, which
    /// are written up to a zero item; `None` for any other class, whose field is an object.
    #[must_use]
    pub fn field_text(&self) -> Option<Type> {
        match self {
            Self::Array(item, _) if **item == Self::Scalar(CType::Char) => Some(Type::Bytes),
            Self::Array(item, _) if **item == Self::Scalar(CType::WideChar) => Some(Type::Str),
            _ => None,
        }
    }

    /// Returns whether an object of the class has its size: every structure or union it holds
    /// by value has its `_fields_` laid out (FFI-11).
    #[must_use]
    pub fn is_laid_out(&self) -> bool {
        match self {
            Self::Structure(structure) => structure.is_laid_out(),
            Self::Array(item, _) => item.is_laid_out(),
            Self::Scalar(_) | Self::Pointer(_) | Self::Function(_) => true,
        }
    }

    /// Returns whether the class is known when the program compiles: it holds no array whose
    /// length is known only when the program runs (FFI-10).
    #[must_use]
    pub fn is_static(&self) -> bool {
        match self {
            Self::Scalar(_) | Self::Structure(_) | Self::Function(_) => true,
            Self::Pointer(item) => item.is_static(),
            Self::Array(item, length) => length.is_some() && item.is_static(),
        }
    }

    /// Returns the bytes of an object's buffer, as `ctypes.sizeof` gives them, for a class
    /// known when the program compiles; 0 for any other.
    #[must_use]
    pub fn size(&self) -> u64 {
        match self {
            Self::Scalar(ty) => ty.size(),
            Self::Pointer(_) | Self::Function(_) => 8,
            Self::Array(item, length) => item.size() * u64::from(length.unwrap_or(0)),
            Self::Structure(structure) => structure.size(),
        }
    }

    /// Returns the alignment C gives an object of the class on 64-bit Linux.
    #[must_use]
    pub fn align(&self) -> u64 {
        match self {
            Self::Scalar(ty) => ty.size(),
            Self::Pointer(_) | Self::Function(_) => 8,
            Self::Array(item, _) => item.align(),
            Self::Structure(structure) => structure.align(),
        }
    }

    /// Returns the type of a pointer's target or an array's item, or `None` for a scalar or a
    /// structure.
    #[must_use]
    pub fn item(&self) -> Option<&Self> {
        match self {
            Self::Scalar(_) | Self::Structure(_) | Self::Function(_) => None,
            Self::Pointer(item) | Self::Array(item, _) => Some(item),
        }
    }

    /// Returns the C type of a scalar, or `None` for a pointer or an array.
    #[must_use]
    pub const fn scalar(&self) -> Option<CType> {
        match self {
            Self::Scalar(ty) => Some(*ty),
            _ => None,
        }
    }

    /// Returns the type a C function's argument of this type takes, as `ctypes` checks it:
    /// a scalar's own values; for `POINTER(T)`, a pointer to `T`, an object of `T` passed by
    /// reference, an array of `T`, `byref` of an object of `T`, or `None`; a structure an
    /// object of its class, passed by value. `by_reference` is true for an argument
    /// `ctypes.byref(object)`, whose type is the object's.
    #[must_use]
    pub fn accepts(&self, ty: &Type, by_reference: bool) -> bool {
        match self {
            Self::Scalar(CType::VoidPointer) => {
                by_reference
                    || matches!(ty, Type::CData(Self::Pointer(_) | Self::Array(..)))
                    || CType::VoidPointer.accepts(ty)
            }
            // A string parameter takes the memory of an array of its characters, or a
            // pointer to one, as CPython's `from_param` does (FFI-10).
            Self::Scalar(scalar @ (CType::CharPointer | CType::WideCharPointer))
                if !by_reference
                    && matches!(ty, Type::CData(Self::Array(item, _) | Self::Pointer(item))
                        if item.scalar() == scalar.character()) =>
            {
                true
            }
            Self::Scalar(scalar) => !by_reference && scalar.accepts(ty),
            Self::Pointer(target) => match ty {
                Type::CData(Self::Pointer(other)) if !by_reference => other == target,
                Type::CData(Self::Array(item, _)) => item == target,
                // An object of a derived structure passes by reference where its base does.
                Type::CData(Self::Structure(other))
                    if let Self::Structure(base) = target.as_ref() =>
                {
                    other.derives_from(base)
                }
                Type::CData(other) => other == target.as_ref(),
                Type::NoneType => !by_reference,
                _ => false,
            },
            Self::Structure(wanted) => {
                !by_reference
                    && matches!(ty, Type::CData(Self::Structure(given)) if given.derives_from(wanted))
            }
            // A function pointer takes an object of its prototype, or `None`, null (FFI-06).
            Self::Function(_) => {
                !by_reference && (*ty == Type::NoneType || *ty == Type::CData(self.clone()))
            }
            Self::Array(..) => false,
        }
    }

    /// Returns the type a message names for an argument of this type.
    #[must_use]
    pub fn argument_types(&self) -> String {
        match self {
            Self::Scalar(CType::VoidPointer) => {
                "an `int`, `bytes`, `None`, a pointer, an array or `byref` of an object".to_owned()
            }
            Self::Scalar(scalar) => scalar.argument_types().to_owned(),
            Self::Pointer(target) => {
                let name = target.class_name();
                format!(
                    "a pointer to `{name}`, a `{name}` or an array of them, `byref` of a \
                     `{name}`, or `None`"
                )
            }
            Self::Array(..) => "an array".to_owned(),
            Self::Structure(structure) => format!("a `{}`", structure.name),
            Self::Function(_) => "a `CFunctionType` of the same prototype, or `None`".to_owned(),
        }
    }

    /// Returns the type of a call's result of this type: a scalar's value, or a new pointer
    /// object.
    #[must_use]
    pub fn result_type(&self) -> Type {
        match self {
            Self::Scalar(scalar) => scalar.result_type(),
            other => Type::CData(other.clone()),
        }
    }
}

/// A function of `ctypes` that makes or measures its classes and objects (FFI-03), or, as a
/// value, `ctypes.CDLL` and `ctypes.cdll` (FFI-10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CtypesFunction {
    /// `POINTER(T)`: the class of pointers to `T`.
    PointerType,
    /// `pointer(object)`: a new pointer to the object.
    Pointer,
    /// `byref(object)`: the object passed by reference to a C function.
    Reference,
    /// `sizeof(class_or_object)`.
    Size,
    /// `cast(object, class)`: an object of a pointer class over the object's address.
    Cast,
    /// `addressof(object)`: the address of the object's buffer.
    AddressOf,
    /// `create_string_buffer(init, size)`: a `c_char` array.
    StringBuffer,
    /// `CFUNCTYPE(restype, *argtypes)`: the class of pointers to C functions of that
    /// prototype (FFI-06).
    FunctionType,
    /// `ctypes.CDLL`, the class of a loaded library, held as a value.
    Library,
    /// `ctypes.cdll`, the loader of libraries, held as a value.
    Loader,
}

impl CtypesFunction {
    /// Returns the function of `ctypes` named `name`, which a call makes or measures with.
    #[must_use]
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "POINTER" => Self::PointerType,
            "pointer" => Self::Pointer,
            "byref" => Self::Reference,
            "sizeof" => Self::Size,
            "cast" => Self::Cast,
            "addressof" => Self::AddressOf,
            "create_string_buffer" => Self::StringBuffer,
            "CFUNCTYPE" => Self::FunctionType,
            _ => return None,
        })
    }

    /// Returns the value's name in `ctypes`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::PointerType => "POINTER",
            Self::Pointer => "pointer",
            Self::Reference => "byref",
            Self::Size => "sizeof",
            Self::Cast => "cast",
            Self::AddressOf => "addressof",
            Self::StringBuffer => "create_string_buffer",
            Self::FunctionType => "CFUNCTYPE",
            Self::Library => "CDLL",
            Self::Loader => "cdll",
        }
    }
}

/// A callback a program makes with a `CFUNCTYPE` class: the hidden function C calls through
/// the wrapper the compiler writes for it, the prototype, and the name of the function it
/// calls, which a report of an exception it raises names (FFI-06).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForeignCallback {
    /// The hidden function that takes the values C passes and calls the program's function.
    pub function: crate::typed::FunctionId,
    /// The prototype C calls it with.
    pub prototype: Prototype,
    /// The name of the function it calls, or `<lambda>`.
    pub name: String,
}

/// A library a module declares with `ctypes.CDLL` or `ctypes.cdll.LoadLibrary`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForeignLibrary {
    /// The name the declaration gives, which the build links, or `None` for `CDLL(None)`:
    /// the C library and the C maths library every program links, which need nothing more
    /// (FFI-14).
    pub name: Option<String>,
}

/// A C function a module declares through its `argtypes` and `restype`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForeignFunction {
    /// The library it is declared on, by index.
    pub library: u32,
    /// Its C symbol.
    pub name: String,
    /// The `ctypes` type of each parameter.
    pub parameters: Vec<CData>,
    /// The `ctypes` type of the result, or `None` for `void`.
    pub result: Option<CData>,
    /// Whether it is called through the address a function pointer object holds, the call's
    /// first argument, rather than by its symbol (FFI-06).
    pub indirect: bool,
}

#[cfg(test)]
mod tests;
