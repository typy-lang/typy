//! The declarations of a header the reader finds, with the line of each in the header.

use crate::c_type::{CType, RecordKind, Signature};
use crate::token::Place;

/// One declaration, and its place in a header `typy bind` was given, or `None` for one of
/// a file those headers include.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Declaration {
    pub(crate) kind: DeclarationKind,
    pub(crate) place: Option<Place>,
}

/// What a declaration declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DeclarationKind {
    /// A function.
    Function { name: String, signature: Signature },
    /// A variable defined elsewhere, which `extern` or no storage class declares.
    Variable { name: String },
    /// A name for a type.
    Typedef { name: String, ty: CType },
    /// A structure or a union, with its fields when the declaration defines it.
    Record {
        kind: RecordKind,
        tag: String,
        fields: Option<Vec<Field>>,
    },
    /// The constants of an enumeration, with their values.
    Enum { constants: Vec<(String, i128)> },
    /// A declaration the reader cannot read, which it passes over.
    Unreadable,
}

/// A field of a structure or a union: its name, `None` for an anonymous record, its type,
/// and its width in bits for a bit field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Field {
    pub(crate) name: Option<String>,
    pub(crate) ty: CType,
    pub(crate) bits: Option<u32>,
}
