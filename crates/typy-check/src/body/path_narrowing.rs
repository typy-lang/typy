//! Reads of attribute paths a test or an assignment narrowed, each through a check that the
//! value is not `None`, which raises CPython's exception for the use when a call reset it
//! (TYP-38, ADR-0124).

use std::collections::BTreeSet;

use typy_diagnostics::Span;

use super::BodyChecker;
use super::attribute_path::{AttributePath, Paths, attribute_path, path_of_step};
use super::flow::Fact;
use crate::exception::{BuiltinException, ExceptionClass};
use crate::typed::{AssignTarget, ClassId, SymbolId, TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

/// Returns true when a target assigned a value of type `ty` from `value` is not `None`
/// afterwards: the value itself, or what it wraps to fit an optional target; for a target a
/// tuple is unpacked into, or a loop's or a `with` statement's target, `value` is the whole
/// and `ty` the target's part of it, which decides.
pub(super) fn assigns_value(value: &TypedExpr, ty: &Type) -> bool {
    let held = match &value.kind {
        _ if value.ty != *ty => ty,
        TypedExprKind::Wrap(inner) => &inner.ty,
        _ => &value.ty,
    };
    !matches!(held, Type::Optional(_) | Type::NoneType | Type::Error)
}

impl BodyChecker<'_> {
    /// Returns the read of attribute `name`, of type `T | None`, as a `T` read through a
    /// check, when a test or an assignment narrowed its path; any other read as it is.
    pub(super) fn narrowed_attribute(&mut self, read: TypedExpr, name: &str) -> TypedExpr {
        let Type::Optional(inner) = &read.ty else {
            return read;
        };
        let Some(position) = attribute_path(&read).and_then(|path| self.paths.find(&path)) else {
            return read;
        };
        let narrowed = self
            .assigned
            .as_ref()
            .is_some_and(|facts| facts.contains(&Fact::PathNotNone(position)));
        if !narrowed {
            return read;
        }
        let inner = (**inner).clone();
        let span = read.span;
        // A use that does not set its own exception raises this one, where CPython would go
        // on with `None`.
        let raised = none_raised(
            BuiltinException::TypeError,
            format!("the attribute '{name}' is None"),
            span,
        );
        Self::typed(
            TypedExprKind::NoneChecked {
                value: Box::new(read),
                raised: Box::new(raised),
            },
            inner,
            span,
        )
    }

    /// Forgets what was known of the path of the attribute at `index` of `object`, an
    /// instance of `class`, and of each path reading on from it, as an assignment to the
    /// attribute ends it.
    pub(super) fn attribute_assigned(&mut self, object: &TypedExpr, step: (ClassId, usize)) {
        match path_of_step(object, step) {
            Some(target) => self.forget_paths(|path| path.starts_with(&target)),
            // An assignment through a value that is no path may reach any path through the
            // attribute.
            None => self.forget_paths(|path| path.steps.contains(&step)),
        }
    }

    /// Narrows the path `target` assigns `value` to when the value is not `None`, as mypy
    /// narrows it, so the reads that follow need no test.
    pub(super) fn narrow_assigned(&mut self, target: &AssignTarget, value: &TypedExpr, ty: &Type) {
        let AssignTarget::Attribute { object, index } = target else {
            return;
        };
        if !assigns_value(value, ty) {
            return;
        }
        let Some(path) = object
            .ty
            .class_id()
            .and_then(|class| path_of_step(object, (class, *index)))
        else {
            return;
        };
        let position = self.paths.intern(path);
        if let Some(facts) = &mut self.assigned {
            facts.insert(Fact::PathNotNone(position));
        }
    }

    /// Forgets what was known of each path read from one of `symbols`, or through an
    /// attribute named in `attributes`, as an assignment to them ends it.
    pub(super) fn forget_paths_through(
        &mut self,
        symbols: &BTreeSet<SymbolId>,
        attributes: &BTreeSet<&str>,
    ) {
        let classes = &self.program.classes;
        let through = |path: &AttributePath| {
            symbols.contains(&path.root)
                || path.steps.iter().any(|(class, index)| {
                    classes[class.0 as usize]
                        .attributes
                        .get(*index)
                        .is_some_and(|attribute| attributes.contains(attribute.name.as_str()))
                })
        };
        forget(&mut self.assigned, &self.paths, through);
    }

    /// Forgets what was known of each path `stale` picks.
    fn forget_paths(&mut self, stale: impl Fn(&AttributePath) -> bool) {
        forget(&mut self.assigned, &self.paths, stale);
    }

    /// Returns `value` raising CPython's `AttributeError` for reading `name` from `None`,
    /// when it is a checked read; any other value as it is.
    pub(super) fn checked_for_attribute(value: TypedExpr, name: &str) -> TypedExpr {
        let message = format!("'NoneType' object has no attribute '{name}'");
        checked_for(value, BuiltinException::AttributeError, message)
    }

    /// Returns `value` raising CPython's `TypeError` for going over `None`, when it is a
    /// checked read; any other value as it is.
    pub(super) fn checked_for_iteration(value: TypedExpr) -> TypedExpr {
        let message = "'NoneType' object is not iterable".to_owned();
        checked_for(value, BuiltinException::TypeError, message)
    }
}

/// Removes from `facts` what they know of each path of `paths` that `stale` picks.
fn forget(
    facts: &mut Option<BTreeSet<Fact>>,
    paths: &Paths,
    stale: impl Fn(&AttributePath) -> bool,
) {
    if let Some(facts) = facts {
        facts.retain(|fact| {
            !matches!(fact, Fact::PathNotNone(position)
                if paths.get(*position).is_some_and(&stale))
        });
    }
}

/// Returns `value` raising `class` with `message` when its check finds `None`, when it is a
/// checked read; any other value as it is.
fn checked_for(value: TypedExpr, class: BuiltinException, message: String) -> TypedExpr {
    let TypedExprKind::NoneChecked { value: read, .. } = value.kind else {
        return value;
    };
    let raised = none_raised(class, message, value.span);
    TypedExpr {
        kind: TypedExprKind::NoneChecked {
            value: read,
            raised: Box::new(raised),
        },
        ..value
    }
}

/// Returns a new exception of `class` with `message`, which a checked read raises.
fn none_raised(class: BuiltinException, message: String, span: Span) -> TypedExpr {
    let class = ExceptionClass::Builtin(class);
    BodyChecker::typed(
        TypedExprKind::NewException {
            class: class.clone(),
            arguments: vec![BodyChecker::typed(
                TypedExprKind::Constant(TypedConstant::Str(message)),
                Type::Str,
                span,
            )],
            init: None,
        },
        Type::Exception(class),
        span,
    )
}
