//! The C types a header's declarations name, before they become `ctypes` classes.

/// A C type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CType {
    /// `void`, which a pointer points to or a function returns.
    Void,
    /// `char`, `signed char` or `unsigned char`.
    Char(Signedness),
    /// An integer type other than `char` and `_Bool`.
    Integer(Width, bool),
    /// `_Bool`.
    Bool,
    /// `float`.
    Float,
    /// `double`.
    Double,
    /// `long double`, which no `ctypes` class TyPy compiles has.
    LongDouble,
    /// A pointer to a type.
    Pointer(Box<CType>),
    /// An array of a type, of a length or of none written.
    Array(Box<CType>, Option<u64>),
    /// A function, which a declaration declares or a pointer points to.
    Function(Box<Signature>),
    /// A structure or a union, by its tag, or by the tag the reader gave an anonymous one.
    Record(RecordKind, String),
    /// An enumeration, whose values are `int`.
    Enum,
    /// A name a `typedef` gives a type.
    Named(String),
}

/// Whether a `char` was written signed, unsigned, or neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Signedness {
    Plain,
    Signed,
    Unsigned,
}

/// The width an integer type is written with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Width {
    Short,
    Int,
    Long,
    LongLong,
}

/// Whether a record is a structure or a union.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RecordKind {
    Struct,
    Union,
}

/// A function's result, parameters and whether it takes more arguments after them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Signature {
    pub(crate) result: CType,
    pub(crate) parameters: Vec<CType>,
    pub(crate) variadic: bool,
}

impl CType {
    /// Returns the type a parameter of this type passes as: an array as a pointer to its
    /// item, and a function as a pointer to it, as C adjusts them.
    pub(crate) fn adjusted(self) -> Self {
        match self {
            Self::Array(item, _) => Self::Pointer(item),
            function @ Self::Function(_) => Self::Pointer(Box::new(function)),
            other => other,
        }
    }
}
