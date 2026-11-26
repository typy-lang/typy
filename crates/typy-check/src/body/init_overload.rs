//! The copy of a generic class a call makes through the overloads of its `__init__`
//! (TYP-35, ADR-0141): the first overload that takes the arguments gives the copy, either the
//! one its `self` names, such as `self: "Pairs[tuple[A, B]]"`, or the one whose type
//! arguments the arguments give the overload's parameter types.

use typy_diagnostics::{Severity, Span};
use typy_source::syntax::{Expr, Keyword};

use super::BodyChecker;
use super::overload_call::substituted;
use crate::generic::TypeParameter;
use crate::typed::{ClassId, FunctionId, FunctionSignature};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns the type arguments of the copy of the generic class `class`, whose type
    /// parameters are `parameters`, that a call makes through the first overload of its
    /// `__init__`, `init`, that takes the arguments; `None` when `__init__` has no overloads or
    /// none takes them.
    pub(super) fn copy_from_overloads(
        &mut self,
        (class, parameters): (ClassId, &[TypeParameter]),
        init: FunctionId,
        name: &str,
        given: (&[Expr], &[Keyword]),
        span: Span,
    ) -> Option<Vec<Option<Type>>> {
        let overloads = self.program.overloads_of(init)?.clone();
        for overload in &overloads {
            let Some((owner, own)) = self.overload_types(overload, 1, given) else {
                continue;
            };
            let solved = substituted(overload, owner, &own);
            let types: Vec<Option<Type>> = match named_copy(overload, class) {
                Some(items) => items
                    .iter()
                    .map(|item| Some(item.substituted(owner, &own)))
                    .collect(),
                None => self.solve(&solved, 1, parameters, given),
            };
            if self.takes(&solved, (parameters, &types), name, given, span) {
                return Some(types);
            }
        }
        None
    }

    /// Returns true when the overload `signature`, with the class's type parameters
    /// `parameters` given `types`, takes the call's arguments.
    fn takes(
        &mut self,
        signature: &FunctionSignature,
        (parameters, types): (&[TypeParameter], &[Option<Type>]),
        name: &str,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> bool {
        let given: Vec<Type> = parameters
            .iter()
            .zip(types)
            .map(|(parameter, ty)| {
                ty.clone()
                    .unwrap_or_else(|| Type::parameter(parameter.clone()))
            })
            .collect();
        // A generic class has a type parameter, whose owner is the class's.
        let signature = parameters.first().map_or_else(
            || signature.clone(),
            |first| substituted(signature, first.owner, &given),
        );
        let mark = self.diagnostics.len();
        let before = self.assigned.clone();
        let bound = self.bind_to(&signature, 1, name, arguments, keywords, span);
        let fits = bound.is_ok()
            && self
                .diagnostics
                .iter()
                .skip(mark)
                .all(|diagnostic| diagnostic.severity() != Severity::Error);
        self.diagnostics.truncate(mark);
        self.assigned = before;
        fits
    }
}

/// Returns the type arguments of the copy of `class` an overload's `self` names, or `None`
/// for an overload whose `self` is the class itself.
fn named_copy(overload: &FunctionSignature, class: ClassId) -> Option<&[Type]> {
    match overload.parameters.first().map(|parameter| &parameter.ty) {
        Some(Type::Instance(copy)) if copy.id != class => copy
            .generic
            .as_ref()
            .filter(|(root, _)| *root == class)
            .map(|(_, items)| items.as_slice()),
        _ => None,
    }
}
