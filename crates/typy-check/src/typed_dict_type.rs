//! The type of a class derived from `typing.TypedDict` (TYP-32, ADR-0157): its instances are
//! dicts whose keys the class names, each with its own type, held as a `dict[str, Any]`, as
//! CPython's instances of it are plain dicts.

use std::sync::Arc;

use crate::typed::ClassId;
use crate::types::Type;

/// A class derived from `typing.TypedDict`, named by its ID and its name; its keys are the
/// program's, which `TypedKey` describes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TypedDictClass {
    /// The class.
    pub id: ClassId,
    /// Its name.
    pub name: String,
    /// The `TypedDict` classes it derives from, nearest first, whose keys it has, so a value
    /// of it is one of theirs.
    pub ancestors: Vec<ClassId>,
}

impl TypedDictClass {
    /// Returns true when a value of this class is one of `other`: the same class or one it
    /// derives from.
    #[must_use]
    pub fn derives_from(&self, other: &Self) -> bool {
        self.id == other.id || self.ancestors.contains(&other.id)
    }
}

/// One key of a `TypedDict` class: its name, the type of its value, whether a value of the
/// class must have it, and whether it may be assigned (`ReadOnly`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TypedKey {
    /// The key.
    pub name: String,
    /// The type of its value.
    pub ty: Type,
    /// Whether every value of the class has it: `Required`, or a key of a class with the
    /// default `total=True` that is not `NotRequired`.
    pub required: bool,
    /// Whether the key is `ReadOnly`, so it may not be assigned or deleted.
    pub read_only: bool,
}

impl Type {
    /// Returns the type of a value of the `TypedDict` class `id`, named `name`, derived from
    /// the `TypedDict` classes `ancestors`.
    #[must_use]
    pub fn typed_dict(id: ClassId, name: String, ancestors: Vec<ClassId>) -> Self {
        Self::TypedDict(Arc::new(TypedDictClass {
            id,
            name,
            ancestors,
        }))
    }

    /// Returns the type a `TypedDict` value is held as, `dict[str, Any]`.
    #[must_use]
    pub fn typed_dict_held() -> Self {
        Self::Dict(Box::new(Self::Str), Box::new(Self::Any))
    }
}
