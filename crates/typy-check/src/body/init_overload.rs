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
            // The overload's own type parameters and the class's are solved together, so a
            // `lambda` typed by one reads the arguments that give it (ADR-0139).
            let own = self.own_parameters(overload);
            let mut all = own.clone();
            all.extend(parameters.iter().cloned());
            let solved = self.solve(&own_copy_named(overload, class, parameters), 1, &all, given);
            let solved = crate::generic::with_defaults(&all, solved);
            let (own_types, class_types) = solved.split_at(own.len());
            let Some(own_types) = own_types.iter().cloned().collect::<Option<Vec<Type>>>() else {
                continue;
            };
            let owner = own
                .first()
                .map_or(class_owner(parameters), |first| first.owner);
            let signature = substituted(overload, owner, &own_types);
            let types: Vec<Option<Type>> = match named_copy(overload, class) {
                // A type parameter of the class the copy `self` names leaves open takes what
                // the arguments give it, as `V` does in `self: "OrderedDict[str, V]"`.
                Some(items) => {
                    let given: Vec<Type> = parameters
                        .iter()
                        .zip(class_types)
                        .map(|(parameter, ty)| {
                            ty.clone()
                                .unwrap_or_else(|| Type::parameter(parameter.clone()))
                        })
                        .collect();
                    items
                        .iter()
                        .map(|item| {
                            let item = item
                                .substituted(owner, &own_types)
                                .substituted(class_owner(parameters), &given);
                            (!item.has_parameter()).then_some(item)
                        })
                        .collect()
                }
                None => class_types.to_vec(),
            };
            if self.takes(&signature, (class, parameters, &types), name, given, span) {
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
        (class, parameters, types): (ClassId, &[TypeParameter], &[Option<Type>]),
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
        // A parameter of the class's own type takes the copy the call makes.
        let made = self
            .program
            .class_copies
            .borrow()
            .copies
            .iter()
            .find(|copy| copy.root == class && copy.arguments == given)
            .map(|copy| copy.instance.clone());
        let signature = match made {
            Some(made) => own_type_as(&signature, class, &made),
            None => signature,
        };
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

/// Returns `signature` with each parameter of its class's own type, `class` inside its body,
/// written as `made`, the copy a call makes.
fn own_type_as(signature: &FunctionSignature, class: ClassId, made: &Type) -> FunctionSignature {
    let mut written = signature.clone();
    for parameter in written.parameters.iter_mut().skip(1) {
        parameter.ty = parameter
            .ty
            .substituted_with(class_owner(&[]), &[], &mut |instance| {
                (instance.id == class && instance.generic.is_none()).then(|| made.clone())
            });
    }
    written
}

/// Returns `overload` with each parameter of its class's own type, `class` inside its body,
/// written as the copy for the class's own type parameters, so an argument of a copy, such as
/// a `Counter[str]` where `Counter[T]` is declared, gives them their types.
fn own_copy_named(
    overload: &FunctionSignature,
    class: ClassId,
    parameters: &[TypeParameter],
) -> FunctionSignature {
    let own: Vec<Type> = parameters.iter().cloned().map(Type::parameter).collect();
    let mut named = overload.clone();
    for parameter in named.parameters.iter_mut().skip(1) {
        parameter.ty = parameter
            .ty
            .substituted_with(class_owner(&[]), &[], &mut |instance| {
                (instance.id == class && instance.generic.is_none()).then(|| {
                    Type::instance(crate::class_type::InstanceClass {
                        generic: Some((class, own.clone())),
                        ..instance.clone()
                    })
                })
            });
    }
    named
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

/// Returns the owner of the class's type parameters, which an overload without type
/// parameters of its own substitutes nothing of its own with.
fn class_owner(parameters: &[TypeParameter]) -> Span {
    parameters.first().map_or_else(
        || Span::empty(typy_diagnostics::FileId(0), typy_diagnostics::TextOffset(0)),
        |first| first.owner,
    )
}
