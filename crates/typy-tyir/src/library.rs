//! The C side of a program: the C types its exports and its `ctypes` declarations name, what
//! a module built as a C library exports, and the C functions the program calls (CLI-09,
//! FFI-01 to FFI-05, ADR-0032, ADR-0044, ADR-0047).

use std::fmt;

use crate::function::FunctionId;

/// The C type of a parameter or a result of a C function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(
    missing_docs,
    reason = "each variant is the C type of the same name, as `c_name` writes it"
)]
pub enum CType {
    Int8,
    UInt8,
    Int16,
    UInt16,
    Int32,
    UInt32,
    Int64,
    UInt64,
    Float,
    Double,
    Bool,
    /// A string of bytes ended by a zero, or null: `char *`.
    CharPointer,
    /// An address, or null: `void *`.
    VoidPointer,
    /// One byte, `char`, which a TyPy program reads as `bytes` of it: the call passes and
    /// gives the byte as an `int` (FFI-10).
    Char,
    /// One `wchar_t`, a 32-bit code point on Linux and macOS, which a TyPy program reads as a
    /// `str` of one character: the call passes and gives the code point as an `int`.
    WideChar,
    /// A string of `wchar_t` ended by a zero, or null: `wchar_t *`, which the call passes as
    /// the buffer of `bytes` holding the code points and gives as an address.
    WideCharPointer,
    /// A pointer to a `ctypes` type, of the pointer class at this index of
    /// `TyirModule::cdata_classes`: an argument passes the address a `ctypes` object gives,
    /// and a result is a new pointer object of the class (FFI-03, ADR-0048).
    Pointer(u32),
    /// A structure passed by value, of the structure class at this index of
    /// `TyirModule::cdata_classes`: an argument passes the bytes of a structure object, and a
    /// result is a new object of the class (FFI-03, ADR-0049).
    Structure(u32),
}

impl CType {
    /// Returns the type as C writes it.
    #[must_use]
    pub const fn c_name(self) -> &'static str {
        match self {
            Self::Int8 => "int8_t",
            Self::UInt8 => "uint8_t",
            Self::Int16 => "int16_t",
            Self::UInt16 => "uint16_t",
            Self::Int32 => "int32_t",
            Self::UInt32 => "uint32_t",
            Self::Int64 => "int64_t",
            Self::UInt64 => "uint64_t",
            Self::Float => "float",
            Self::Double => "double",
            Self::Bool => "bool",
            Self::CharPointer => "char *",
            Self::Char => "char",
            Self::WideChar => "wchar_t",
            Self::WideCharPointer => "wchar_t *",
            Self::VoidPointer | Self::Pointer(_) => "void *",
            Self::Structure(_) => "struct",
        }
    }

    /// Returns the width in bits and the signedness of an integer type, or `None` for any
    /// other type.
    #[must_use]
    pub const fn integer(self) -> Option<(u32, bool)> {
        Some(match self {
            Self::Int8 => (8, true),
            Self::UInt8 | Self::Char => (8, false),
            Self::Int16 => (16, true),
            Self::UInt16 => (16, false),
            Self::Int32 => (32, true),
            Self::UInt32 | Self::WideChar => (32, false),
            Self::Int64 => (64, true),
            Self::UInt64 => (64, false),
            _ => return None,
        })
    }

    /// Returns the TyPy type a result of this C type is: `int` of an integer type, `float`,
    /// `bool`, `bytes | None` of `char *` and `int | None` of `void *`.
    #[must_use]
    pub const fn result_type(self) -> crate::types::TyirType {
        use crate::types::{OptionalBase, TyirType, TypeId};
        match self {
            Self::Float | Self::Double => TyirType::Float,
            Self::Bool => TyirType::Bool,
            Self::CharPointer => TyirType::Optional(OptionalBase::Object(TypeId::BYTES)),
            Self::VoidPointer => TyirType::Optional(OptionalBase::Int),
            // The result is the byte as `bytes`, the character as a `str` and the string of
            // them as a `str` or `None` (FFI-10).
            Self::Char => TyirType::BYTES,
            Self::WideChar => TyirType::STR,
            Self::WideCharPointer => TyirType::Optional(OptionalBase::Object(TypeId::STR)),
            Self::Pointer(_) | Self::Structure(_) => TyirType::CDATA,
            _ => TyirType::Int,
        }
    }

    /// Returns whether an argument of TyPy type `ty` passes as this C type: the conversion
    /// of an integer and a `float` takes the TyPy type of its result, a `char *` takes
    /// `bytes`, a `void *` an `int`, `bytes` or a `ctypes` object, and a pointer a `ctypes`
    /// object, each also optional.
    #[must_use]
    pub fn takes(self, ty: crate::types::TyirType) -> bool {
        use crate::types::{OptionalBase, TyirType, TypeId};
        let bytes = TyirType::Object(TypeId::BYTES);
        let optional_bytes = TyirType::Optional(OptionalBase::Object(TypeId::BYTES));
        let cdata =
            ty == TyirType::CDATA || ty == TyirType::Optional(OptionalBase::Object(TypeId::CDATA));
        match self {
            Self::Float | Self::Double => ty == TyirType::Float,
            Self::Bool => ty == TyirType::Bool,
            // An array of characters or a pointer to them passes its memory (FFI-10).
            Self::CharPointer | Self::WideCharPointer => {
                ty == bytes || ty == optional_bytes || cdata
            }
            Self::VoidPointer => {
                ty == TyirType::Int
                    || ty == TyirType::Optional(OptionalBase::Int)
                    || ty == bytes
                    || ty == optional_bytes
                    || cdata
            }
            Self::Pointer(_) => cdata,
            Self::Structure(_) => ty == TyirType::CDATA,
            _ => ty == TyirType::Int,
        }
    }
}

impl fmt::Display for CType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.c_name())
    }
}

/// A function a library exports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TyirExport {
    /// The C symbol, the function's own name.
    pub name: String,
    /// The function it calls.
    pub function: FunctionId,
    /// The C type of each parameter, in order.
    pub parameters: Vec<CType>,
    /// The Python name of each parameter, in order, which the C header shows.
    pub parameter_names: Vec<String>,
    /// The C type of the result, or `None` for `void`.
    pub result: Option<CType>,
}

/// A `ctypes` class a program uses, which code generation emits once and each of its
/// objects points to (FFI-03, ADR-0048).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TyirCDataClass {
    /// CPython's name for it, such as `c_long`, `LP_c_int` or `c_int_Array_3`, which the `repr`
    /// of an object writes; a structure's holds its module.
    pub name: String,
    /// Its `__name__`, without its module (FFI-10).
    pub type_name: String,
    /// The module it belongs to: `ctypes` for a scalar and a pointer, the program's for an
    /// array and a structure.
    pub module: String,
    /// What its objects hold.
    pub shape: CDataShape,
    /// The bytes of an object's buffer.
    pub size: u64,
    /// The alignment of an object, which a structure passed by value is copied with.
    pub align: u64,
    /// The `__repr__` of a structure class that defines one, which `repr` calls (FFI-11).
    pub repr: Option<FunctionId>,
    /// The `__str__` of a structure class that defines one, which `str` calls (FFI-11).
    pub str: Option<FunctionId>,
}

/// What the objects of a `ctypes` class hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CDataShape {
    /// One value of a C type other than a pointer to a class.
    Scalar(CType),
    /// The address of an object of the class at this index.
    Pointer(u32),
    /// This many items of the class at this index.
    Array(u32, u64),
    /// The fields of a structure or a union, in order, the base's first, and the class at
    /// this index it derives from, whose type object its own is based on (FFI-11).
    Structure(Vec<TyirField>, Option<u32>),
    /// The address of a C function, which a call through the object calls (FFI-06).
    Function,
}

/// A field of a structure class: where it starts, and its class by its index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TyirField {
    /// The field's offset from the start of the structure.
    pub offset: u64,
    /// The field's class, by its index in `TyirModule::cdata_classes`.
    pub class: u32,
}

/// A C function a program calls through a `ctypes` declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TyirForeignFunction {
    /// Its C symbol.
    pub name: String,
    /// The library that defines it, by its index in `TyirModule::foreign_libraries`.
    pub library: u32,
    /// The C type of each parameter, in order.
    pub parameters: Vec<CType>,
    /// The C type of the result, or `None` for `void`.
    pub result: Option<CType>,
    /// Whether it is called through the address a function pointer object holds, the call's
    /// first argument, rather than by its symbol (FFI-06).
    pub indirect: bool,
}

/// A callback a program makes with a `CFUNCTYPE` class: the C function the compiler writes,
/// `typy.callback.N`, converts the values C passes, calls `function` and converts its result
/// (FFI-06, ADR-0165).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TyirCallback {
    /// The hidden function it calls, which takes the converted values.
    pub function: crate::function::FunctionId,
    /// The C type of each parameter, in order.
    pub parameters: Vec<CType>,
    /// The C type of the result, or `None` for `void`.
    pub result: Option<CType>,
    /// The name of the program's function, which the report of an exception names.
    pub name: String,
}

/// A module built as a C library: its exports. Its object also runs the module bodies when
/// it is loaded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TyirLibrary {
    /// The library's name, which its module and its C header have.
    pub name: String,
    /// The release its file names carry, such as `5.0`, or `None` (CLI-13).
    pub version: Option<String>,
    /// The functions it exports, in the order `__all__` lists them.
    pub exports: Vec<TyirExport>,
}

#[cfg(test)]
mod tests;
