//! Checks a method that overrides a base's method against it, by the rules of PEP 484 type
//! checkers, so a call through the base's type is valid for the override (CLS-04, ADR-0021).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};

use typy_source::syntax::ParameterKind;

use crate::typed::FunctionSignature;
use crate::types::Type;

/// A method and the base method it overrides, each by its qualified name.
pub(crate) struct Override<'signatures> {
    pub(crate) name: &'signatures str,
    pub(crate) signature: &'signatures FunctionSignature,
    pub(crate) base_name: &'signatures str,
    pub(crate) base: &'signatures FunctionSignature,
    pub(crate) span: Span,
}

/// How an override fits its base method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fit {
    /// Each parameter and the result are held as the base's are.
    Exact,
    /// A parameter or the result is held otherwise, such as `int | None` for `int`, so a call
    /// through the base reaches the override through an adapter (CLS-04).
    Adapted,
}

impl Override<'_> {
    /// Returns how the override fits its base method, or why it does not: it takes the
    /// base's parameters in the same order with the same names, but for those the base takes
    /// by position only, which no call names, each of a type that accepts
    /// the base's and with a default where the base has one, then any more with defaults,
    /// and returns a type the base's return type accepts. The instance, the first parameter,
    /// is not compared.
    pub(crate) fn check(&self) -> Result<Fit, Box<Diagnostic>> {
        let (own, base) = (&self.signature.parameters, &self.base.parameters);
        let mut fit = Fit::Exact;
        // Parameters after the base's, each with a default or variadic, take what a call
        // through the base leaves out, through the adapter (CLS-52).
        let extra = own.get(base.len()..).unwrap_or_default();
        let defaulted = extra
            .iter()
            .all(|parameter| parameter.default.is_some() || parameter.kind.is_variadic());
        if own.len() < base.len() || !defaulted {
            return Err(self.mismatch(format!(
                "`{}` takes {} parameters, but `{}`, which it overrides, takes {}",
                self.name,
                own.len(),
                self.base_name,
                base.len()
            )));
        }
        if !extra.is_empty() {
            fit = Fit::Adapted;
        }
        for (own, base) in own.iter().zip(base).skip(1) {
            // A call through the base packs the arguments of `*args` and `**kwargs` as the
            // base's parameters say (EXP-17).
            if own.kind != base.kind && (own.kind.is_variadic() || base.kind.is_variadic()) {
                return Err(self.mismatch(format!(
                    "`{}` takes `{}` where `{}`, which it overrides, takes `{}`",
                    self.name,
                    written(own),
                    self.base_name,
                    written(base)
                )));
            }
            // A caller cannot name a parameter the base takes by position only, so the
            // override may name it as it likes, as CPython and type checkers allow.
            if own.name != base.name && base.kind != ParameterKind::PositionalOnly {
                return Err(self.mismatch(format!(
                    "`{}` names a parameter `{}` where `{}`, which it overrides, names it `{}`",
                    self.name, own.name, self.base_name, base.name
                )));
            }
            // A call through the base passes the argument as the base takes it, and CPython
            // gives it to the override as it was passed.
            let positional =
                |kind| matches!(kind, ParameterKind::PositionalOnly | ParameterKind::Normal);
            let keyword = |kind| matches!(kind, ParameterKind::Normal | ParameterKind::KeywordOnly);
            if (positional(base.kind) && !positional(own.kind))
                || (keyword(base.kind) && !keyword(own.kind))
            {
                return Err(self.mismatch(format!(
                    "`{}` takes `{}` {}, where `{}`, which it overrides, takes it {}",
                    self.name,
                    own.name,
                    passed(own.kind),
                    self.base_name,
                    passed(base.kind)
                )));
            }
            if !base.ty.is_assignable_to(&own.ty) {
                return Err(self.mismatch(format!(
                    "`{}` takes {} for `{}`, which does not accept the {} `{}` takes",
                    self.name, own.ty, own.name, base.ty, self.base_name
                )));
            }
            if base.default.is_some() && own.default.is_none() {
                return Err(self.mismatch(format!(
                    "`{}` has no default for `{}`, but `{}`, which it overrides, has one",
                    self.name, own.name, self.base_name
                )));
            }
            // A call through the base that leaves the argument out takes the default of the
            // object's class, which the lowering decides (CLS-04).
            if !same_representation(&base.ty, &own.ty) {
                // A call through the base that leaves the argument out passes the default the
                // base's place holds, which another default of the override may not fit.
                if own.default != base.default {
                    return Err(Box::new(
                        Diagnostic::new(
                            DiagnosticCode::error(201),
                            self.span,
                            format!(
                                "an override that takes {} for `{}` where `{}` takes {}, with a \
                             default of its own, is planned for TyPy 0.14 (CLS-34)",
                                own.ty, own.name, self.base_name, base.ty
                            ),
                        )
                        .with_rule(RuleId::CLS_34)
                        .with_help("give the parameter the base's default"),
                    ));
                }
                fit = Fit::Adapted;
            }
        }
        let (returns, base_returns) = (&self.signature.returns, &self.base.returns);
        if !returns.is_assignable_to(base_returns) {
            return Err(self.mismatch(format!(
                "`{}` returns {returns}, which the {base_returns} of `{}` does not accept",
                self.name, self.base_name
            )));
        }
        if !same_representation(returns, base_returns) {
            fit = Fit::Adapted;
        }
        Ok(fit)
    }

    fn mismatch(&self, message: String) -> Box<Diagnostic> {
        Box::new(
            Diagnostic::new(DiagnosticCode::error(404), self.span, message)
                .with_rule(RuleId::CLS_04),
        )
    }
}

/// Returns a parameter as its definition writes it: `*args`, `**kwargs` or its name.
/// Returns how a parameter of `kind` takes its argument.
const fn passed(kind: ParameterKind) -> &'static str {
    match kind {
        ParameterKind::PositionalOnly => "by position only",
        ParameterKind::KeywordOnly => "by keyword only",
        _ => "by position or by keyword",
    }
}

fn written(parameter: &crate::typed::SignatureParameter) -> String {
    let stars = match parameter.kind {
        ParameterKind::VarPositional => "*",
        ParameterKind::VarKeyword => "**",
        _ => "",
    };
    format!("{stars}{}", parameter.name)
}

/// Returns true when a value of one type is held as one of the other: the same type, or two
/// instances or exceptions, optional or not, which are each an address.
fn same_representation(one: &Type, other: &Type) -> bool {
    one == other || (is_address(one) && is_address(other))
}

fn is_address(ty: &Type) -> bool {
    match ty {
        Type::Optional(inner) => matches!(inner.as_ref(), Type::Instance(_) | Type::Exception(_)),
        Type::Instance(_) | Type::Exception(_) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests;
