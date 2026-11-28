//! Protocols: a class satisfies a protocol when it has each of the protocol's methods with a
//! signature that takes every call the protocol's takes, and each of its attributes with the
//! same type, checked when a type argument is given for a parameter the protocol bounds
//! (GEN-04, ADR-0023).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId};

use super::{BodyChecker, Program};
use crate::typed::{ClassId, FunctionSignature, TypedExpr};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Refuses a call of a protocol, which has no instances; CPython raises `TypeError`.
    pub(super) fn protocol_called(
        &mut self,
        class: ClassId,
        arguments: &[typy_source::syntax::Expr],
        span: typy_diagnostics::Span,
    ) -> Option<TypedExpr> {
        if !self.program.is_protocol(class) {
            return None;
        }
        for argument in arguments {
            self.expression(argument);
        }
        let name = &self.program.classes[class.0 as usize].name;
        let diagnostic = Diagnostic::new(
            DiagnosticCode::error(401),
            span,
            format!("`{name}` is a protocol, which has no instances; CPython raises `TypeError`"),
        )
        .with_rule(RuleId::GEN_04)
        .with_help("make an instance of a class that satisfies it");
        Some(self.error(diagnostic, span))
    }

    /// Returns the protocol a bound names, if it names one.
    pub(super) fn bound_protocol(&self, bound: &Type) -> Option<ClassId> {
        bound
            .class_id()
            .filter(|class| self.program.is_protocol(*class))
    }

    /// Returns why a value of type `ty` does not satisfy `protocol`, or `None` when it does.
    pub(super) fn unsatisfied(
        &mut self,
        ty: &Type,
        protocol: ClassId,
        span: typy_diagnostics::Span,
    ) -> Option<String> {
        match ty {
            Type::Error => None,
            // An attribute whose type is not known yet is taken to fit, as it is checked
            // where its value is assigned.
            Type::Instance(class) => self
                .program
                .class_unsatisfied(class.id, protocol)
                .filter(|(_, settled)| *settled)
                .map(|(reason, _)| reason),
            Type::Union(members) => members
                .iter()
                .find_map(|member| self.unsatisfied(member, protocol, span)),
            // A type parameter stands for any type its bound takes.
            Type::Parameter(parameter) => match &parameter.bound {
                Some(bound) => self.unsatisfied(bound, protocol, span),
                None => Some(format!(
                    "a value of type {} may be of any type",
                    parameter.name
                )),
            },
            // A value of a built-in type satisfies a protocol whose members it has (GEN-17).
            other if super::builtin_protocol::is_builtin_value(other) => {
                self.builtin_unsatisfied(other, protocol, span)
            }
            other => Some(format!(
                "{} is not an instance of a class",
                other.with_article()
            )),
        }
    }
}

impl Program {
    /// Returns the first member of `protocol` that `class` lacks or has with another type, and
    /// whether every attribute type the check read was known: a class whose `__init__` is not
    /// checked yet may satisfy the protocol once it is.
    pub(crate) fn class_unsatisfied(
        &self,
        class: ClassId,
        protocol: ClassId,
    ) -> Option<(String, bool)> {
        if class == protocol {
            return None;
        }
        let wanted = &self.classes[protocol.0 as usize];
        let name = &self.classes[class.0 as usize].name;
        for (method, wanted_id) in &wanted.methods {
            // A property, a static method and its setter are members of their own kinds.
            if wanted.properties.contains(method)
                || wanted.static_methods.contains(method)
                || method.ends_with(".setter")
            {
                continue;
            }
            let Some(found) = self
                .method(class, method)
                .filter(|_| !self.static_in_chain(class, method))
                .filter(|_| self.property_owner(class, method).is_none())
            else {
                return Some((format!("`{name}` has no method `{method}`"), true));
            };
            let signature = &self.signatures[found.0 as usize];
            let protocol_signature = &self.signatures[wanted_id.0 as usize];
            let candidate = self.instance_type(class);
            if let Some(reason) = incompatible(signature, protocol_signature, &candidate) {
                return Some((format!("its method `{name}.{method}` {reason}"), true));
            }
        }
        if let Some(unmet) = self.other_members_unmet(class, protocol) {
            return Some(unmet);
        }
        let info = &self.classes[class.0 as usize];
        for attribute in &wanted.attributes {
            // A class holds the attributes of its bases as its own.
            let Some(index) = info.attribute(&attribute.name) else {
                return Some((
                    format!("`{name}` has no attribute `{}`", attribute.name),
                    true,
                ));
            };
            // `Self` on either side is the class checked (TYP-36).
            let candidate = self.instance_type(class);
            let found = self
                .attribute_ty(class, index)
                .map(|found| found.with_self(Some(&candidate)));
            let wanted = attribute
                .ty
                .as_ref()
                .map(|wanted| wanted.with_self(Some(&candidate)));
            match (found, &wanted) {
                (Some(found), Some(wanted)) if !found.matches(wanted) => {
                    return Some((
                        format!(
                            "its attribute `{name}.{}` is {}, and the protocol's is {}",
                            attribute.name,
                            found.with_article(),
                            wanted.with_article()
                        ),
                        true,
                    ));
                }
                (None, _) => {
                    return Some((
                        format!("the type of `{name}.{}` is not known yet", attribute.name),
                        false,
                    ));
                }
                _ => {}
            }
        }
        None
    }

    /// Returns true when the nearest class from `class` up that defines `name` defines it as a
    /// static method.
    pub(super) fn static_in_chain(&self, class: ClassId, name: &str) -> bool {
        std::iter::successors(Some(class), |each| self.classes[each.0 as usize].base)
            .map(|each| &self.classes[each.0 as usize])
            .find(|info| info.method(name).is_some())
            .is_some_and(|info| info.static_methods.iter().any(|method| method == name))
    }
}

/// Returns why a method of the class whose instances are `candidate`, with `own`, cannot take
/// every call that a protocol's method with `wanted` takes, if it cannot: the same parameters
/// after the instance, by name, each accepting the protocol's type and with a default where
/// the protocol's has one, then only parameters with a default, and a result the protocol's
/// accepts. `Self` on either side is the candidate class (TYP-36). A copy binds each call to
/// the class's own method, so a default the protocol's method lacks fills its parameter.
pub(super) fn incompatible(
    own: &FunctionSignature,
    wanted: &FunctionSignature,
    candidate: &Type,
) -> Option<String> {
    let own = &self_as(own, candidate);
    let wanted = &self_as(wanted, candidate);
    if own.parameters.len() < wanted.parameters.len() {
        return Some(format!(
            "takes {} parameters, and the protocol's takes {}",
            own.parameters.len(),
            wanted.parameters.len()
        ));
    }
    if let Some(extra) = own.parameters[wanted.parameters.len()..]
        .iter()
        .find(|parameter| parameter.default.is_none())
    {
        return Some(format!(
            "takes `{}`, which the protocol's does not, without a default",
            extra.name
        ));
    }
    for (own, wanted) in own.parameters.iter().zip(&wanted.parameters).skip(1) {
        if own.name != wanted.name {
            return Some(format!(
                "names a parameter `{}` where the protocol's names `{}`",
                own.name, wanted.name
            ));
        }
        // A parameter that names a protocol takes any value its bound takes, each call
        // making a copy for it (GEN-04).
        let takes = match &own.ty {
            Type::Parameter(parameter) => parameter.bound.as_ref().unwrap_or(&own.ty),
            other => other,
        };
        if !wanted.ty.is_assignable_to(takes) {
            return Some(format!(
                "takes {} for `{}`, which does not accept the protocol's {}",
                own.ty, own.name, wanted.ty
            ));
        }
        if wanted.default.is_some() && own.default.is_none() {
            return Some(format!(
                "has no default for `{}`, and the protocol's has one",
                own.name
            ));
        }
    }
    if !own.returns.is_assignable_to(&wanted.returns) {
        return Some(format!(
            "returns {}, which the protocol's {} does not accept",
            own.returns, wanted.returns
        ));
    }
    None
}

/// Returns `signature` with `Self` read as `candidate`, the class a protocol is checked
/// against.
fn self_as(signature: &FunctionSignature, candidate: &Type) -> FunctionSignature {
    FunctionSignature {
        parameters: signature
            .parameters
            .iter()
            .map(|parameter| crate::typed::SignatureParameter {
                ty: parameter.ty.with_self(Some(candidate)),
                ..parameter.clone()
            })
            .collect(),
        returns: signature.returns.with_self(Some(candidate)),
    }
}
