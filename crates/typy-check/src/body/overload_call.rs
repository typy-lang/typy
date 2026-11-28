//! Calls of a function or method with `@overload` signatures (TYP-29, ADR-0112): a call is
//! checked against each overload in order, and the first that takes its arguments gives the
//! types they are checked with and the call's result. The implementation runs, given each
//! argument as its own parameter holds it, and its result is read as the overload's, which
//! the body's check against that overload shows it is.

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Severity, Span};
use typy_source::syntax::{Expr, Keyword};

use super::BodyChecker;
use crate::check::overload_fit;
use crate::typed::{Argument, FunctionId, FunctionSignature, TypedExpr, TypedExprKind};
use crate::types::Type;

/// What a call of a function with overloads runs: the function, the arguments bound to its
/// parameters, and the result of the overload that takes them.
type OverloadedCall = (FunctionId, Vec<Argument>, Type);

impl BodyChecker<'_> {
    /// Returns the function a call of `function` runs, with its arguments bound to that
    /// function's parameters after the first `skip`, and the result the overload that takes
    /// them gives: the implementation, or for a call that unpacks with `*` or `**` the
    /// overload's adapter; `None` when the function has no overloads, and the error expression
    /// after reporting a call no overload takes.
    pub(super) fn overloaded_call(
        &mut self,
        function: FunctionId,
        skip: usize,
        name: &str,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> Option<Result<OverloadedCall, TypedExpr>> {
        let overloads = self.program.overloads_of(function)?.clone();
        if let Some(added) = self.added_arguments(function, skip, (arguments, keywords), span) {
            return Some(Err(added));
        }
        let unpacks = super::call_expression::unpacking(arguments, keywords).is_some();
        for (index, overload) in overloads.iter().enumerate() {
            // An overload with type parameters of its own takes the types the arguments give
            // them, and a generic implementation runs as the copy for the types the overload
            // then gives its own (TYP-35).
            let given = (arguments, keywords);
            let Some(overload) = self.solved_overload(overload, skip, given) else {
                continue;
            };
            let (types, held) = self.implementation_types(function, &overload);
            let Ok(view) = overload_fit::fit(&overload, &held) else {
                continue;
            };
            let mark = self.diagnostics.len();
            let bound = self.bind_to(&view.signature, skip, name, arguments, keywords, span);
            let fits = self
                .diagnostics
                .iter()
                .skip(mark)
                .all(|diagnostic| diagnostic.severity() != Severity::Error);
            // Only the overload that takes the call gets a copy of the implementation.
            let taken = match bound {
                Ok(bound) if fits => self
                    .implementation_copy(function, types, &view, held, skip)
                    .map(|runs| (bound, runs)),
                _ => None,
            };
            let Some((bound, (runs, held))) = taken else {
                self.diagnostics.truncate(mark);
                continue;
            };
            // An `Any` value another overload takes too may be either's when the program
            // runs, as CPython runs the implementation, so the call runs the implementation
            // with the value and gives `Any`, as type checkers read it (TYP-25).
            if !unpacks
                && bound.iter().any(|argument| from_any(&argument.value))
                && self.program.generic(function).is_none()
                && self.later_fits(
                    &overloads[index + 1..],
                    skip,
                    name,
                    (arguments, keywords),
                    span,
                )
            {
                let signature = self.program.signatures[function.0 as usize].clone();
                let mark = self.diagnostics.len();
                if let Ok(through) = self.bind_to(&signature, skip, name, arguments, keywords, span)
                    && self.diagnostics.len() == mark
                {
                    return Some(Ok((function, through, Type::Any)));
                }
                self.diagnostics.truncate(mark);
            }
            // A call that unpacks with `*` or `**` passes each value as it is, so it goes
            // through the adapter with the overload's own parameter types (TYP-35).
            if unpacks {
                let adapter = self.program.overload_adapter((runs, index), &view, span);
                return Some(Ok((adapter, bound, view.signature.returns.clone())));
            }
            let bound = retargeted(bound, &view.positions, &held);
            return Some(Ok((runs, bound, view.signature.returns.clone())));
        }
        for argument in arguments {
            self.expression(argument);
        }
        for keyword in keywords {
            self.expression(&keyword.value);
        }
        let shown: Vec<String> = overloads
            .iter()
            .map(|overload| format!("`{}`", written(name, overload, skip)))
            .collect();
        Some(Err(self.error(
            Diagnostic::new(
                DiagnosticCode::error(432),
                span,
                format!("no overload of `{name}` takes these arguments"),
            )
            .with_rule(RuleId::TYP_29)
            .with_help(format!("its overloads are {}", shown.join(", "))),
            span,
        )))
    }

    /// Returns true when one of `overloads` takes the call too.
    fn later_fits(
        &mut self,
        overloads: &[FunctionSignature],
        skip: usize,
        name: &str,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> bool {
        for overload in overloads {
            let Some(overload) = self.solved_overload(overload, skip, (arguments, keywords)) else {
                continue;
            };
            let mark = self.diagnostics.len();
            let bound = self.bind_to(&overload, skip, name, arguments, keywords, span);
            let fits = bound.is_ok()
                && self
                    .diagnostics
                    .iter()
                    .skip(mark)
                    .all(|diagnostic| diagnostic.severity() != Severity::Error);
            self.diagnostics.truncate(mark);
            if fits {
                return true;
            }
        }
        false
    }

    /// Returns the call of the overloaded method `target`, with the instance argument
    /// `bound`, read as the result of the overload that takes the arguments; `None` when the
    /// method has no overloads.
    pub(super) fn overloaded_method_call(
        &mut self,
        (target, signature): (FunctionId, &FunctionSignature),
        mut bound: Vec<Argument>,
        name: &str,
        given: (&[Expr], &[Keyword]),
        span: Span,
    ) -> Option<TypedExpr> {
        let (runs, arguments, result) = match self.overloaded_call(target, 1, name, given, span)? {
            Ok(found) => found,
            Err(error) => return Some(error),
        };
        bound.extend(arguments);
        let returns = self.program.signatures[runs.0 as usize].returns.clone();
        let call = Self::typed(
            TypedExprKind::Call {
                function: runs,
                arguments: bound,
                dispatch: runs == target,
            },
            if runs == target {
                signature.returns.clone()
            } else {
                returns
            },
            span,
        );
        Some(Self::overload_result(call, &result))
    }

    /// Returns `overload` with each type parameter it names, other than a generic class's,
    /// given the type the arguments solve it to, or its default; `None` when one is left
    /// without a type (TYP-35).
    fn solved_overload(
        &mut self,
        overload: &FunctionSignature,
        skip: usize,
        given: (&[Expr], &[Keyword]),
    ) -> Option<FunctionSignature> {
        let (owner, types) = self.overload_types(overload, skip, given)?;
        Some(substituted(overload, owner, &types))
    }

    /// Returns the types the arguments give the type parameters `overload` names, other than a
    /// generic class's, with the definition that owns them, which no parameter has for an
    /// overload without type parameters of its own; `None` when one is left without a type.
    pub(super) fn overload_types(
        &mut self,
        overload: &FunctionSignature,
        skip: usize,
        given: (&[Expr], &[Keyword]),
    ) -> Option<(Span, Vec<Type>)> {
        let own = self.own_parameters(overload);
        let Some(owner) = own.first().map(|parameter| parameter.owner) else {
            return Some((overload_span(), Vec::new()));
        };
        let solved = self.solve(overload, skip, &own, given);
        let types = crate::generic::with_defaults(&own, solved)
            .into_iter()
            .collect::<Option<Vec<Type>>>()?;
        Some((owner, types))
    }

    /// Returns the type parameters `overload` names other than a generic class's: those of
    /// the overload, or of a generic implementation, which an overload names as its own.
    pub(super) fn own_parameters(
        &self,
        overload: &FunctionSignature,
    ) -> Vec<crate::generic::TypeParameter> {
        parameters_of(overload)
            .into_iter()
            .filter(|parameter| {
                !self
                    .program
                    .class_copies
                    .borrow()
                    .roots
                    .values()
                    .any(|generic| generic.parameters.contains(parameter))
            })
            .collect()
    }

    /// Returns the types the copy of a generic implementation that `overload`'s calls run
    /// takes, with the signature the overload is read against: the copy's for those types,
    /// `object` for a type parameter the overload gives none. The types are `None` for an
    /// implementation that is not generic, and for a call in a generic function's own body,
    /// which no copy compiles: it is checked with the types it gives, and each copy checks
    /// it again with its own (TYP-35).
    fn implementation_types(
        &self,
        function: FunctionId,
        overload: &FunctionSignature,
    ) -> (Option<Vec<Type>>, FunctionSignature) {
        let implementation = self.program.signatures[function.0 as usize].clone();
        let Some(generic) = self.program.generic(function) else {
            return (None, implementation);
        };
        let mut pairs = overload_fit::typed_pairs(overload, &implementation);
        pairs.push((implementation.returns.clone(), overload.returns.clone()));
        let solved = super::generic_call::solve_each(&generic.parameters, &pairs);
        // A type parameter of a generic class that the overload leaves open stays the class's
        // own: the call is in the class's body, which is checked and never run, so it makes no
        // copy of the class for `object` (GEN-19).
        let copies = self.program.class_copies.borrow();
        let types: Vec<Type> = crate::generic::with_defaults(&generic.parameters, solved)
            .into_iter()
            .zip(&generic.parameters)
            .map(|(solution, parameter)| {
                solution.unwrap_or_else(|| {
                    if copies
                        .roots
                        .values()
                        .any(|root| root.parameters.contains(parameter))
                    {
                        Type::parameter(parameter.clone())
                    } else {
                        Type::Object
                    }
                })
            })
            .collect();
        drop(copies);
        let signature = self.program.instantiated(function, &types);
        if types.iter().any(Type::has_parameter) {
            return (None, signature);
        }
        (Some(types), signature)
    }

    /// Returns the function a call that `view` reads runs, with its signature: for a generic
    /// implementation, the copy for `types`, which for a function that is not a method takes
    /// the overload's parameter types where they are narrower than `held`'s, so
    /// a test of a parameter they decide rules out the code for other overloads' calls;
    /// `None` when the copies would nest too deep (TYP-35, TYP-34).
    fn implementation_copy(
        &mut self,
        function: FunctionId,
        types: Option<Vec<Type>>,
        view: &overload_fit::OverloadView,
        held: FunctionSignature,
        skip: usize,
    ) -> Option<(FunctionId, FunctionSignature)> {
        let Some(types) = types else {
            return Some((function, held));
        };
        let narrowed = FunctionSignature {
            parameters: overload_fit::body_signature(view, &held).parameters,
            returns: held.returns.clone(),
        };
        let (requested, signature) = if skip == 0 && narrowed != held {
            let requested = self
                .program
                .request_overload_copy(function, types, narrowed.clone());
            (requested, narrowed)
        } else {
            (self.program.request_copy(function, types, None), held)
        };
        match requested {
            super::generic_copy::Requested::Copy(copy) => Some((copy, signature)),
            super::generic_copy::Requested::TooDeep => None,
        }
    }

    /// Returns the call of `target` through a parameter whose annotation names a protocol, in a
    /// copy made for a class that satisfies it, read as the result of the protocol's overload
    /// that takes the arguments, as a call through the protocol is; `None` for any other call
    /// (TYP-35).
    pub(super) fn protocol_overloaded_call(
        &mut self,
        (target, signature): (FunctionId, &FunctionSignature),
        mut bound: Vec<Argument>,
        name: &str,
        given: (&[Expr], &[Keyword]),
        span: Span,
    ) -> Option<TypedExpr> {
        let receiver = bound.first().map(|argument| &argument.value)?;
        let receiver = match &receiver.kind {
            TypedExprKind::Upcast(inner) => inner.as_ref(),
            _ => receiver,
        };
        let TypedExprKind::Local(symbol) = receiver.kind else {
            return None;
        };
        let parameter = &self.program.symbols[symbol.0 as usize].name;
        let protocol = *self.protocol_parameters.get(parameter)?;
        // The call is named as its class's method; the protocol's member is named alone.
        let member = name.rsplit_once('.').map_or(name, |(_, member)| member);
        let dispatcher = self.program.dispatcher(protocol, member)?;
        self.program.overloads_of(dispatcher)?;
        let result = match self.overloaded_call(dispatcher, 1, name, given, span)? {
            Ok((_, _, result)) => result,
            Err(error) => return Some(error),
        };
        let (arguments, keywords) = given;
        match self.bind_to(signature, 1, name, arguments, keywords, span) {
            Ok(arguments) => bound.extend(arguments),
            Err(error) => return Some(error),
        }
        let call = Self::typed(
            TypedExprKind::Call {
                function: target,
                arguments: bound,
                dispatch: true,
            },
            signature.returns.clone(),
            span,
        );
        Some(Self::overload_result(call, &result))
    }

    /// Returns the result of the first overload of `method` whose parameters after the
    /// instance take values of types `operands`, for a special method an operator, a
    /// subscript or `in` calls; `None` for a method without overloads, or when none takes
    /// them (TYP-35).
    pub(super) fn special_overload_result(
        &self,
        method: FunctionId,
        operands: &[Type],
    ) -> Option<Type> {
        let implementation = &self.program.signatures[method.0 as usize];
        self.program
            .overloads_of(method)?
            .iter()
            .find_map(|overload| {
                let view = overload_fit::fit(overload, implementation).ok()?;
                let takes = view.signature.parameters.len() == operands.len() + 1
                    && view
                        .signature
                        .parameters
                        .iter()
                        .skip(1)
                        .zip(operands)
                        .all(|(parameter, operand)| operand.is_assignable_to(&parameter.ty));
                takes.then(|| view.signature.returns.clone())
            })
    }

    /// Returns a call of an overloaded function read as the overload's result. The check of
    /// the body against the overload shows the implementation returns one, and a test when
    /// the program runs keeps a value of another type from being read as one, raising
    /// `TypeError` instead, so a mistake in what a type claims never reads memory wrongly.
    pub(super) fn overload_result(call: TypedExpr, result: &Type) -> TypedExpr {
        let wanted = result.value_type();
        if call.ty.has_error() || call.ty == wanted {
            return call;
        }
        // A call in a generic function's own body, which is checked and never compiled, has
        // the overload's result as it is (TYP-35).
        if call.ty.has_parameter() {
            return TypedExpr { ty: wanted, ..call };
        }
        let span = call.span;
        let kept = call.clone();
        Self::tested_as(call, &wanted, span).unwrap_or(kept)
    }
}

/// Returns arguments bound to an overload's view as arguments of the implementation: each at
/// the implementation's position of its parameter, held as that parameter holds it.
fn retargeted(
    bound: Vec<Argument>,
    positions: &[usize],
    implementation: &FunctionSignature,
) -> Vec<Argument> {
    bound
        .into_iter()
        .map(|argument| {
            let at = positions[argument.parameter];
            let held = overload_fit::held_type(&implementation.parameters[at]);
            Argument {
                parameter: at,
                passed: argument.passed,
                value: BodyChecker::converted(argument.value, Some(held)),
            }
        })
        .collect()
}

/// Returns an overload as a call of it is written, `name(x: int) -> int`, without the
/// parameters the instance fills.
fn written(name: &str, overload: &FunctionSignature, skip: usize) -> String {
    let parameters: Vec<String> = overload.parameters[skip.min(overload.parameters.len())..]
        .iter()
        .map(|parameter| format!("{}: {}", parameter.name, parameter.ty))
        .collect();
    format!("{name}({}) -> {}", parameters.join(", "), overload.returns)
}

/// Returns the type parameters a signature's types name, each once.
fn parameters_of(signature: &FunctionSignature) -> Vec<crate::generic::TypeParameter> {
    let mut found: Vec<crate::generic::TypeParameter> = Vec::new();
    for ty in signature
        .parameters
        .iter()
        .map(|parameter| &parameter.ty)
        .chain(std::iter::once(&signature.returns))
    {
        ty.visit(&mut |each| {
            if let Type::Parameter(parameter) = each
                && !found.contains(parameter.as_ref())
            {
                found.push(parameter.as_ref().clone());
            }
        });
    }
    found.sort_by_key(|parameter| parameter.index);
    found
}

/// Returns a span that owns no type parameter, which a substitution with it leaves alone.
fn overload_span() -> Span {
    Span::empty(typy_diagnostics::FileId(0), typy_diagnostics::TextOffset(0))
}

/// Returns `signature` with each type parameter of `owner` given its argument.
pub(super) fn substituted(
    signature: &FunctionSignature,
    owner: Span,
    types: &[Type],
) -> FunctionSignature {
    FunctionSignature {
        parameters: signature
            .parameters
            .iter()
            .map(|parameter| crate::typed::SignatureParameter {
                ty: parameter.ty.substituted(owner, types),
                ..parameter.clone()
            })
            .collect(),
        returns: signature.returns.substituted(owner, types),
    }
}

/// Returns true for an argument that is an `Any` value converted to its parameter's type,
/// which the value's type decides only when the program runs (TYP-25).
fn from_any(value: &TypedExpr) -> bool {
    match &value.kind {
        TypedExprKind::Cast(check) => check.from_any,
        TypedExprKind::AnyToContainer { .. } => true,
        _ => false,
    }
}
