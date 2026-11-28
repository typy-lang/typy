//! Attribute paths a test or an assignment narrows, as mypy narrows them: a variable followed
//! by attributes, such as `node.left` or `self.tail.next_node` (TYP-38, ADR-0124).

use super::flow::narrowable_variable;
use crate::typed::{ClassId, SymbolId, TypedExpr, TypedExprKind};

/// A variable followed by attributes, each named by its class and its position there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AttributePath {
    /// The variable the path starts from.
    pub(super) root: SymbolId,
    /// Each attribute read in turn, by the class it is read from and its position.
    pub(super) steps: Vec<(ClassId, usize)>,
}

impl AttributePath {
    /// Returns true when the path is `prefix` or reads on from it.
    pub(super) fn starts_with(&self, prefix: &Self) -> bool {
        self.root == prefix.root && self.steps.starts_with(&prefix.steps)
    }
}

/// The attribute paths of a function, each known by its position, which a fact holds.
#[derive(Clone, Debug, Default)]
pub(crate) struct Paths(Vec<AttributePath>);

impl Paths {
    /// Returns the position of `path`, adding it when it is new.
    pub(super) fn intern(&mut self, path: AttributePath) -> u32 {
        if let Some(position) = self.find(&path) {
            return position;
        }
        self.0.push(path);
        u32::try_from(self.0.len() - 1).unwrap_or(u32::MAX)
    }

    /// Returns the position of `path`, when it has one.
    pub(super) fn find(&self, path: &AttributePath) -> Option<u32> {
        self.0
            .iter()
            .position(|each| each == path)
            .and_then(|position| u32::try_from(position).ok())
    }

    /// Returns the path at `position`.
    pub(super) fn get(&self, position: u32) -> Option<&AttributePath> {
        self.0.get(position as usize)
    }
}

/// Returns the path of the attribute `step` of `object`, when `object` is a variable or a
/// path; `None` for any other object.
pub(super) fn path_of_step(object: &TypedExpr, step: (ClassId, usize)) -> Option<AttributePath> {
    let mut path = match narrowable_variable(object) {
        Some(root) => AttributePath {
            root,
            steps: Vec::new(),
        },
        None => attribute_path(object)?,
    };
    path.steps.push(step);
    Some(path)
}

/// Returns the attribute path an expression reads: an attribute of a variable, or of such a
/// path, also through what a test showed of it; `None` for any other expression.
pub(super) fn attribute_path(expression: &TypedExpr) -> Option<AttributePath> {
    match &expression.kind {
        TypedExprKind::Attribute { object, index } => {
            path_of_step(object, (object.ty.class_id()?, *index))
        }
        TypedExprKind::Unwrap(inner) | TypedExprKind::Downcast(inner) => attribute_path(inner),
        TypedExprKind::NoneChecked { value, .. } => attribute_path(value),
        // An attribute declared `Self`, read as a derived class after a test (TYP-36).
        TypedExprKind::Cast(check) => attribute_path(&check.test.value),
        _ => None,
    }
}
