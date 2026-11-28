//! Classes derived from `typing.TypedDict` (TYP-32, ADR-0157): the keys a class's body
//! annotates, each with its type, whether a value of the class must have it, from `total` and
//! `Required` or `NotRequired`, and whether it is `ReadOnly`; and the keys of the
//! `TypedDict` classes it derives from.

use std::collections::BTreeMap;

use typy_diagnostics::{Diagnostic, DiagnosticCode, Diagnostics, RuleId};
use typy_source::syntax::{Constant, Expr, Stmt};

use super::annotation::{AnnotationName, AnnotationScope, annotation_type};
use super::class::ClassStatement;
use crate::TypedKey;

/// A qualifier of a key of a `TypedDict` class.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum KeyQualifier {
    /// `Required[T]`: a value of the class has the key, whatever `total` says.
    Required,
    /// `NotRequired[T]`: a value of the class may leave the key out.
    NotRequired,
    /// `ReadOnly[T]`: the key may not be assigned or deleted (Python 3.13).
    ReadOnly,
}

impl KeyQualifier {
    /// Returns the qualifier's name in `typing`.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Required => "Required",
            Self::NotRequired => "NotRequired",
            Self::ReadOnly => "ReadOnly",
        }
    }

    /// Returns the qualifier `typing` names `name`.
    pub(crate) fn named(name: &str) -> Option<Self> {
        [Self::Required, Self::NotRequired, Self::ReadOnly]
            .into_iter()
            .find(|qualifier| qualifier.name() == name)
    }
}

/// The annotation of a key with its qualifiers taken off: the annotation of its type, whether
/// `Required` or `NotRequired` says if a value must have it, and whether it is `ReadOnly`.
pub(crate) struct KeyAnnotation<'tree> {
    pub(crate) ty: &'tree Expr,
    pub(crate) required: Option<bool>,
    pub(crate) read_only: bool,
}

/// Returns the annotation of a key with the qualifiers around its type taken off, as
/// `Required[ReadOnly[int]]` is `int`, required and read-only.
pub(crate) fn key_annotation<'tree>(
    annotation: &'tree Expr,
    names: &BTreeMap<String, AnnotationName>,
    standard: &BTreeMap<String, String>,
) -> KeyAnnotation<'tree> {
    let mut read = KeyAnnotation {
        ty: annotation,
        required: None,
        read_only: false,
    };
    while let Expr::Subscript { value, index, .. } = read.ty {
        let Some(qualifier) = qualifier_of(value, names, standard) else {
            break;
        };
        match qualifier {
            KeyQualifier::Required => read.required = Some(true),
            KeyQualifier::NotRequired => read.required = Some(false),
            KeyQualifier::ReadOnly => read.read_only = true,
        }
        read.ty = index;
    }
    read
}

/// Returns the key qualifier `expression` names, through a name `typing` gives or the module.
fn qualifier_of(
    expression: &Expr,
    names: &BTreeMap<String, AnnotationName>,
    standard: &BTreeMap<String, String>,
) -> Option<KeyQualifier> {
    match expression {
        Expr::Name { id, .. } => match names.get(id) {
            Some(AnnotationName::KeyQualifier(qualifier)) => Some(*qualifier),
            _ => None,
        },
        Expr::Attribute {
            value, attribute, ..
        } if matches!(value.as_ref(), Expr::Name { id, .. }
            if standard.get(id).map(String::as_str) == Some("typing")) =>
        {
            KeyQualifier::named(&attribute.name)
        }
        _ => None,
    }
}

/// Returns true when `base` names `typing.TypedDict`, through a name `typing` gives or the
/// module.
pub(crate) fn is_typed_dict(
    base: &Expr,
    names: &BTreeMap<String, AnnotationName>,
    standard: &BTreeMap<String, String>,
) -> bool {
    match base {
        Expr::Name { id, .. } => names.get(id) == Some(&AnnotationName::TypedDict),
        Expr::Attribute {
            value, attribute, ..
        } => {
            attribute.name == "TypedDict"
                && matches!(value.as_ref(), Expr::Name { id, .. }
                    if standard.get(id).map(String::as_str) == Some("typing"))
        }
        _ => false,
    }
}

/// Returns the keys of a `TypedDict` class: those of the class it derives from, then those its
/// body annotates, each required as `total`, `Required` or `NotRequired` say. Anything else
/// in the body, a value given to a key, a key given again and a `total` that is not `True` or
/// `False` are reported.
pub(super) fn read_keys(
    class: &ClassStatement<'_>,
    mut keys: Vec<TypedKey>,
    (scope, names): (&AnnotationScope<'_>, &super::ImportedNames),
    diagnostics: &mut Diagnostics,
) -> Vec<TypedKey> {
    let total = total(class, diagnostics);
    for statement in class.body {
        match statement {
            // A docstring and `pass` hold no key.
            Stmt::Expr {
                value: Expr::Constant {
                    value: Constant::Str(_),
                    ..
                },
                ..
            }
            | Stmt::Pass { .. } => {}
            Stmt::AnnAssign {
                target: Expr::Name { id, span: at },
                annotation,
                value: None,
                ..
            } => {
                if keys.iter().any(|key| key.name == *id) {
                    diagnostics.push(body_error(
                        *at,
                        format!("the key `{id}` is given again; a `TypedDict` class keeps the type its base gives a key"),
                    ));
                    continue;
                }
                let read = key_annotation(annotation, &names.names, &names.standard);
                keys.push(TypedKey {
                    name: id.clone(),
                    ty: annotation_type(read.ty, scope, diagnostics),
                    required: read.required.unwrap_or(total),
                    read_only: read.read_only,
                });
            }
            other => diagnostics.push(body_error(
                other.span(),
                "a `TypedDict` class's body holds only the annotations of its keys, each without a value".to_owned(),
            )),
        }
    }
    keys
}

/// Returns the `total` keyword of a `TypedDict` class, `True` when it has none.
fn total(class: &ClassStatement<'_>, diagnostics: &mut Diagnostics) -> bool {
    let Some(keyword) = class.keywords.iter().find(|keyword| {
        keyword
            .name
            .as_ref()
            .is_some_and(|name| name.name == "total")
    }) else {
        return true;
    };
    match &keyword.value {
        Expr::Constant {
            value: Constant::Bool(value),
            ..
        } => *value,
        other => {
            diagnostics.push(body_error(
                other.span(),
                "`total` of a `TypedDict` class is `True` or `False`".to_owned(),
            ));
            true
        }
    }
}

/// Returns E0408 about the body of a `TypedDict` class.
fn body_error(span: typy_diagnostics::Span, message: String) -> Diagnostic {
    Diagnostic::new(DiagnosticCode::error(408), span, message).with_rule(RuleId::TYP_32)
}
