//! Literal values and the string pool.

use std::fmt;

use crate::types::{TupleTypeId, TyirType};

/// A function of `ctypes`, `ctypes.CDLL` or `ctypes.cdll` held as a value, which a call through
/// it does not reach, since the checker reads the call as the function's own (FFI-10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CtypesValue {
    /// A function CPython writes as a built-in one, such as `sizeof`, by its name.
    Builtin(&'static str),
    /// A function CPython writes as one written in Python, such as `pointer`, by its name.
    Function(&'static str),
    /// `ctypes.CDLL`, the class of a loaded library.
    Library,
    /// `ctypes.cdll`, the loader of libraries.
    Loader,
}

/// Index of a string in the module's string pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StringId(pub u32);

/// A literal value.
#[derive(Clone, Debug, PartialEq)]
pub enum Constant {
    /// An integer of any size, as decimal digits with an optional leading `-`.
    Int(String),
    /// A float.
    Float(f64),
    /// A truth value.
    Bool(bool),
    /// No value.
    Unit,
    /// A string from the pool; string constants are never freed.
    Str(StringId),
    /// A `bytes` from the pool, each byte the code point of its value; never freed.
    Bytes(StringId),
    /// A string that holds a surrogate, at this index of `TyirModule::str_points`, which
    /// Rust's text cannot hold; never freed (LEX-10).
    StrPoints(u32),
    /// The runtime's immortal empty list, the first value of a list slot. Definite assignment
    /// guarantees it is never read, so it is never changed.
    PlaceholderList,
    /// The runtime's immortal empty set, the first value of a set slot, never read either.
    PlaceholderSet,
    /// The runtime's immortal empty dict, the first value of a dict slot, never read either.
    PlaceholderDict,
    /// `None` of an optional type (ADR-0011).
    NoneOf(crate::types::OptionalBase),
    /// The null address, typed as an instance of a class: the first value of a slot of a
    /// class type, which definite assignment guarantees is never read, and which counting
    /// ignores.
    NoInstance(crate::types::TypeId),
    /// The address of a type object (CLS-12).
    TypeObject(crate::types::TypeObjectRef),
    /// The module object of the module at this index of `TyirModule::modules` (MOD-10).
    Module(u32),
    /// The type alias object at this index of `TyirModule::type_aliases` (SMT-12).
    TypeAlias(u32),
    /// The typing value at this index of `TyirModule::typing_values`, an object whose header
    /// says what it is (TYP-18).
    TypingValue(u32),
    /// The address of the descriptor of a tuple type that a list holds, which the runtime
    /// reads to store, count, compare and write its items (ADR-0009).
    TupleDescriptor(TupleTypeId),
    /// The address of the `ctypes` class at this index of `TyirModule::cdata_classes`, which
    /// the runtime reads to make and read its objects (FFI-03).
    CDataClass(u32),
    /// The same `ctypes` class as a value of type `type`, which its type object opens
    /// (FFI-10).
    CDataType(u32),
    /// A function of `ctypes` as a value: an immortal object (FFI-10).
    CtypesValue(CtypesValue),
    /// The immortal object of the library at this index of `TyirModule::foreign_libraries`
    /// (FFI-09, ADR-0164).
    Library(u32),
    /// The address of the C function the compiler writes for the callback at this index of
    /// `TyirModule::callbacks` (FFI-06).
    Callback(u32),
    /// The immortal function object of a function that captures nothing (FUN-05,
    /// ADR-0060).
    Function(crate::function::FunctionId),
    /// The address of the descriptor of a method used as a bound method, whose code takes
    /// the bound method and reads the instance from it (FUN-05).
    MethodDescriptor(crate::function::FunctionId),
}

impl Constant {
    /// Returns the constant's type.
    #[must_use]
    pub fn ty(&self) -> TyirType {
        match self {
            Self::Int(_) => TyirType::Int,
            Self::Float(_) => TyirType::Float,
            Self::Bool(_) => TyirType::Bool,
            Self::Unit => TyirType::Unit,
            Self::Str(_) | Self::StrPoints(_) => TyirType::STR,
            Self::Bytes(_) => TyirType::BYTES,
            Self::PlaceholderList => TyirType::LIST,
            Self::PlaceholderSet => TyirType::SET,
            Self::PlaceholderDict => TyirType::DICT,
            Self::NoneOf(base) => TyirType::Optional(*base),
            Self::NoInstance(id) => TyirType::Object(*id),
            Self::TypeObject(_) | Self::CDataType(_) => TyirType::TYPE,
            Self::CtypesValue(value) => value.ty(),
            Self::Module(_) => TyirType::MODULE,
            Self::Library(_) => TyirType::OPEN,
            Self::TypeAlias(_) => TyirType::TYPE_ALIAS,
            Self::TypingValue(_) => TyirType::UNION,
            Self::Function(_) => TyirType::FUNCTION,
            Self::TupleDescriptor(_)
            | Self::CDataClass(_)
            | Self::MethodDescriptor(_)
            | Self::Callback(_) => TyirType::Bits,
        }
    }
}

impl fmt::Display for Constant {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(digits) => write!(formatter, "int {digits}"),
            Self::Float(value) => write!(formatter, "float {value:?}"),
            Self::Bool(value) => write!(formatter, "bool {value}"),
            Self::Unit => formatter.write_str("unit"),
            Self::Str(StringId(id)) => write!(formatter, "str s{id}"),
            Self::Bytes(StringId(id)) => write!(formatter, "bytes s{id}"),
            Self::StrPoints(index) => write!(formatter, "str p{index}"),
            Self::PlaceholderList => formatter.write_str("placeholder list"),
            Self::PlaceholderSet => formatter.write_str("placeholder set"),
            Self::PlaceholderDict => formatter.write_str("placeholder dict"),
            Self::NoneOf(base) => write!(formatter, "none {}", TyirType::Optional(*base)),
            Self::NoInstance(id) => write!(formatter, "null {}", TyirType::Object(*id)),
            Self::TypeObject(ty) => write!(formatter, "type {ty}"),
            Self::Module(index) => write!(formatter, "module m{index}"),
            Self::Library(index) => write!(formatter, "library l{index}"),
            Self::Callback(index) => write!(formatter, "callback c{index}"),
            Self::TypeAlias(index) => write!(formatter, "type_alias a{index}"),
            Self::TypingValue(index) => write!(formatter, "typing_value t{index}"),
            Self::TupleDescriptor(TupleTypeId(id)) => write!(formatter, "descriptor tuple#{id}"),
            Self::CDataClass(id) => write!(formatter, "cdata_class#{id}"),
            Self::CDataType(id) => write!(formatter, "cdata_type#{id}"),
            Self::CtypesValue(value) => write!(formatter, "ctypes {}", value.name()),
            Self::Function(id) => write!(formatter, "function fn{}", id.0),
            Self::MethodDescriptor(id) => write!(formatter, "method_descriptor fn{}", id.0),
        }
    }
}

#[cfg(test)]
mod tests;

impl CtypesValue {
    /// Returns the type of the value: a function, `CDLL`'s type object, or the loader, an
    /// object.
    #[must_use]
    pub const fn ty(self) -> TyirType {
        match self {
            Self::Builtin(_) | Self::Function(_) => TyirType::FUNCTION,
            Self::Library => TyirType::TYPE,
            Self::Loader => TyirType::OPEN,
        }
    }

    /// Returns the value's name in `ctypes`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Builtin(name) | Self::Function(name) => name,
            Self::Library => "CDLL",
            Self::Loader => "cdll",
        }
    }
}
