//! Calls of generic functions: the type arguments are solved from the arguments, checked
//! against each parameter's bound or constraints, and the call goes to the copy for them
//! (GEN-01, GEN-02, GEN-03, ADR-0023).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Keyword};

use super::BodyChecker;
use super::binding::{Parameters, Slot};
use super::generic_copy::Requested;
use crate::generic::{TypeParameter, infer};
use crate::typed::{ClassId, FunctionId, FunctionSignature, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Checks `name(arguments)` of the generic function `function`.
    pub(super) fn generic_call(
        &mut self,
        function: FunctionId,
        name: &str,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let (target, signature) =
            match self.call_target(function, 0, name, arguments, keywords, span) {
                Ok(found) => found,
                Err(error) => return error,
            };
        match self.bind_to(&signature, 0, name, arguments, keywords, span) {
            Ok(bound) => Self::typed(
                TypedExprKind::Call {
                    function: target,
                    arguments: bound,
                    dispatch: false,
                },
                signature.returns,
                span,
            ),
            Err(error) => error,
        }
    }

    /// Returns the function a call of `function` runs, with its signature: for a generic
    /// function, the copy for the type arguments that the arguments after the first `skip`
    /// give; `function` itself for any other.
    pub(super) fn call_target(
        &mut self,
        function: FunctionId,
        skip: usize,
        name: &str,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> Result<(FunctionId, FunctionSignature), TypedExpr> {
        self.call_target_with(function, (skip, &[]), name, (arguments, keywords), span)
    }

    /// Returns the function a call of `function` runs, as `call_target` does, with the first
    /// type arguments `known`: those of the copy of a generic class whose method it is, for a
    /// method with type parameters of its own (GEN-09).
    pub(super) fn call_target_with(
        &mut self,
        function: FunctionId,
        (skip, known): (usize, &[Type]),
        name: &str,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> Result<(FunctionId, FunctionSignature), TypedExpr> {
        if self.program.generic(function).is_none() {
            return Ok((
                function,
                self.program.signatures[function.0 as usize].clone(),
            ));
        }
        let given = (arguments, keywords);
        let types = self.solved_arguments(function, (skip, known), name, given, span)?;
        // Inside a generic body a call may solve a parameter to another one; that body is
        // checked, never run, so its call goes to the generic itself.
        let target = if types.iter().any(|ty| ty.has_parameter() || ty.has_error()) {
            function
        } else {
            let class = self.make_owner_copy(function, &types);
            match self.program.request_copy(function, types.clone(), class) {
                Requested::Copy(copy) => copy,
                Requested::TooDeep => return Err(self.copies_too_deep(name, span)),
            }
        };
        let signature = self.program.instantiated(function, &types);
        self.program.make_class_copies();
        Ok((target, signature))
    }

    /// Makes the copy of the generic class whose type parameters `function` is generic over,
    /// first among its own, if it is a method of one, and returns it, so the copy of the
    /// method belongs to it (ADR-0028).
    pub(super) fn make_owner_copy(
        &mut self,
        function: FunctionId,
        types: &[Type],
    ) -> Option<ClassId> {
        let parameters = self
            .program
            .generic(function)
            .map(|generic| generic.parameters.clone())?;
        let (owner, count) = self
            .program
            .class_copies
            .borrow()
            .roots
            .iter()
            .find(|(_, generic)| parameters.starts_with(&generic.parameters))
            .map(|(class, generic)| (*class, generic.parameters.len()))?;
        let copy = self
            .program
            .class_copies
            .borrow_mut()
            .applied(owner, types[..count].to_vec());
        self.program.make_class_copies();
        copy.class_id()
    }

    /// Returns the type arguments of the generic function `function`: the first `known`, then
    /// those the arguments after the first `skip` give, each checked against its bound or
    /// constraints.
    pub(super) fn solved_arguments(
        &mut self,
        function: FunctionId,
        (skip, known): (usize, &[Type]),
        name: &str,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> Result<Vec<Type>, TypedExpr> {
        let parameters = self
            .program
            .generic(function)
            .map(|generic| generic.parameters.clone())
            .unwrap_or_default();
        let signature = self.program.signatures[function.0 as usize].clone();
        let mut solved = self.solve(&signature, skip, &parameters, (arguments, keywords));
        // A constrained parameter only a member of a union the arguments did not take names,
        // such as `S` of `int | S | PathLike[S]` given an `int`, and the result does not name,
        // takes its first constraint: no value of the call is of its type. The defaults after
        // it may name it.
        for (position, parameter) in parameters.iter().enumerate() {
            if solved.get(position).is_some_and(Option::is_none)
                && !parameter.constraints.is_empty()
                && !names_parameter(&signature.returns, parameter)
            {
                solved[position] = parameter.constraints.first().cloned();
            }
        }
        // A protocol parameter no argument solves that stands in a union, as `P` of
        // `S | P` for `S | PathLike[S]` given `str` values only, is another member of the
        // union, so the copy takes those values as they are, and `*` may unpack them.
        let mut stand_ins = vec![false; parameters.len()];
        for (position, parameter) in parameters.iter().enumerate() {
            if solved.get(position).is_some_and(Option::is_none)
                && stands_for_a_protocol(parameter)
                && let Some(partner) = self.union_partner(&signature, parameter, &solved)
            {
                solved[position] = Some(partner);
                stand_ins[position] = true;
            }
        }
        let solved = self.with_made_defaults(&parameters, solved);
        let bounded = self.solved_bounds(&parameters, &solved);
        let mut types: Vec<Type> = known.to_vec();
        for (position, (parameter, solution)) in
            bounded.iter().zip(solved).enumerate().skip(known.len())
        {
            // A stand-in was given its partner above, which needs no check of the bound.
            if stand_ins[position] {
                types.push(solution.unwrap_or(Type::Error));
                continue;
            }
            match self.type_argument(parameter, solution, name, span) {
                Some(ty) => types.push(ty),
                None => return Err(Self::invalid_call(span)),
            }
        }
        Ok(types)
    }

    /// Returns another member of a union a parameter's type holds `parameter` in, with the
    /// solutions known, or `None` when no union holds it or the other member is not solved.
    fn union_partner(
        &mut self,
        signature: &FunctionSignature,
        parameter: &TypeParameter,
        solved: &[Option<Type>],
    ) -> Option<Type> {
        let is_it = |ty: &Type| {
            matches!(ty, Type::Parameter(each)
                if each.owner == parameter.owner && each.index == parameter.index)
        };
        let mut partner = None;
        for each in &signature.parameters {
            each.ty.visit(&mut |ty| {
                // With two protocols in one union, such as `PathLike[str] | PathLike[bytes]`,
                // no member tells which the values took, so each stands for its protocol.
                if partner.is_none()
                    && let Type::Union(members) = ty
                    && members.iter().any(is_it)
                    && members
                        .iter()
                        .filter(|member| {
                            matches!(member, Type::Parameter(each) if stands_for_a_protocol(each))
                        })
                        .count()
                        == 1
                {
                    partner = members.iter().find(|member| !is_it(member)).cloned();
                }
            });
        }
        let known: Vec<Type> = solved
            .iter()
            .map(|solution| solution.clone().unwrap_or(Type::Error))
            .collect();
        let made = self.program.substitute(&partner?, parameter.owner, &known);
        (!made.has_error() && !made.has_parameter()).then_some(made)
    }

    /// Solves the type parameters from the types of the arguments, each typed once without
    /// an expected type; what that first look reports is dropped, since the call is then
    /// checked against the solved signature.
    pub(super) fn solve(
        &mut self,
        signature: &FunctionSignature,
        skip: usize,
        parameters: &[TypeParameter],
        (arguments, keywords): (&[Expr], &[Keyword]),
    ) -> Vec<Option<Type>> {
        let mut pairs: Vec<(Type, Type)> = Vec::new();
        let reported = self.diagnostics.len();
        let before = self.assigned.clone();
        // Each argument is paired with the type it must have: its parameter's, or the type of
        // each item of `*args` or `**kwargs`; a value `*` or `**` unpacks, with each type it
        // may have to fit (EXP-17, ADR-0073).
        let shape = Parameters::of(&signature.parameters[skip.min(signature.parameters.len())..]);
        // `*args: *Ts` takes the tuple of the types of the arguments it is given, a tuple of
        // a fixed length unpacked giving its items' (GEN-06); only `*Ts` makes the type of
        // `*args` a tuple of a fixed length.
        let spread = signature.parameters[skip.min(signature.parameters.len())..]
            .iter()
            .find(|parameter| {
                parameter.kind == typy_source::syntax::ParameterKind::VarPositional
                    && matches!(&parameter.ty, Type::Tuple(_))
            })
            .map(|parameter| parameter.ty.clone());
        let mut spread_types: Option<Vec<Type>> = spread.as_ref().map(|_| Vec::new());
        let mut position = 0;
        let mut tail = false;
        // A `lambda`, or a built-in function, is read once the other arguments give the types
        // of its parameters.
        let mut lambdas: Vec<(Type, Vec<Type>, &Expr)> = Vec::new();
        for argument in arguments {
            let (value, unpacked) = match argument {
                Expr::Starred { value, .. } => (value.as_ref(), true),
                other => (other, false),
            };
            if !unpacked
                && !tail
                && let Some(expected) = shape.of_position(position).and_then(Slot::expected)
                && let Some((expected, wanted)) = self.deferred(expected, value)
            {
                lambdas.push((expected, wanted, value));
                position += 1;
                continue;
            }
            if spread_types.is_some() && position >= shape.positional() {
                spread_types = self.spread_argument(value, unpacked, spread_types);
                position += 1;
                continue;
            }
            let reached: Vec<Type> = if tail || unpacked {
                shape.reached_from(position).into_iter().cloned().collect()
            } else {
                shape
                    .of_position(position)
                    .and_then(Slot::expected)
                    .into_iter()
                    .cloned()
                    .collect()
            };
            if reached.iter().all(|expected| !expected.has_parameter()) {
                position += 1;
                continue;
            }
            // A function given for a `Callable[P, R]` is read with its signature (GEN-06).
            let signed = reached.iter().any(crate::generic::holds_specification);
            let context = if signed {
                super::ValueContext::Signed
            } else {
                self.value_context
            };
            let before_context = std::mem::replace(&mut self.value_context, context);
            let ty = self.solving_type(value, &reached, unpacked);
            self.value_context = before_context;
            match (&ty, unpacked) {
                (Type::Tuple(items), true) if !tail => {
                    for item in items {
                        let expected = shape.of_position(position).and_then(Slot::expected);
                        pairs.extend(expected.map(|expected| (expected.clone(), item.clone())));
                        position += 1;
                    }
                    continue;
                }
                (_, true) => {
                    tail = true;
                    if let Some(item) = super::unpacked_arguments::iterated_type(&ty) {
                        pairs.extend(reached.into_iter().map(|expected| (expected, item.clone())));
                    }
                }
                (_, false) => {
                    pairs.extend(reached.into_iter().map(|expected| (expected, ty.clone())));
                }
            }
            position += 1;
        }
        self.keyword_pairs(&shape, keywords, &mut pairs, &mut lambdas);
        if let (Some(spread), Some(types)) = (spread, spread_types) {
            pairs.push((spread, Type::Tuple(types)));
        }
        if !lambdas.is_empty() {
            let solved = self.solve_with_protocols(parameters, pairs.clone());
            for (expected, wanted, value) in lambdas {
                if let Some(ty) = self.value_for_solving(&wanted, value, parameters, &solved) {
                    pairs.push((expected, ty));
                }
            }
        }
        self.diagnostics.truncate(reported);
        self.assigned = before;
        self.solve_with_protocols(parameters, pairs)
    }

    /// Returns the type of `value` that solves the parameters it reaches: a named tuple solves
    /// a parameter that stands alone as its own class, and any other form as the tuple of its
    /// fields.
    fn solving_type(&mut self, value: &Expr, reached: &[Type], unpacked: bool) -> Type {
        let alone = !unpacked
            && reached
                .iter()
                .all(|expected| matches!(expected, Type::Parameter(_)));
        if alone {
            self.expression(value).ty
        } else {
            self.tuple_expression(value).ty
        }
    }

    /// Adds the pairs of each keyword argument to `pairs`: its value's type with its
    /// parameter's, or for `**` each value's with the parameters it may reach; a `lambda` or a
    /// built-in function goes to `lambdas`, to be read once the other arguments are.
    fn keyword_pairs<'call>(
        &mut self,
        shape: &Parameters<'_>,
        keywords: &'call [Keyword],
        pairs: &mut Vec<(Type, Type)>,
        lambdas: &mut Vec<(Type, Vec<Type>, &'call Expr)>,
    ) {
        for keyword in keywords {
            let Some(name) = &keyword.name else {
                let ty = self.expression(&keyword.value).ty;
                if let Type::Dict(_, item) = &ty {
                    pairs.extend(
                        shape
                            .reached_by_name()
                            .into_iter()
                            .map(|expected| (expected.clone(), item.as_ref().clone())),
                    );
                }
                continue;
            };
            let Some(expected) = shape.of_keyword(&name.name).and_then(Slot::expected) else {
                continue;
            };
            if let Some((expected, wanted)) = self.deferred(expected, &keyword.value) {
                lambdas.push((expected, wanted, &keyword.value));
            } else if expected.has_parameter() {
                let value = self.expression(&keyword.value);
                pairs.push((expected.clone(), value.ty));
            }
        }
    }

    /// Returns the `Callable` type `value` is given for, with its parameter types, when it is
    /// a `lambda` or a built-in function and the result names a type parameter: it is read
    /// after the other arguments solve its parameters' types.
    fn deferred(&self, expected: &Type, value: &Expr) -> Option<(Type, Vec<Type>)> {
        let Type::Callable {
            parameters,
            returns,
        } = expected
        else {
            return None;
        };
        (returns.has_parameter()
            && (matches!(value, Expr::Lambda { .. }) || self.names_builtin(value)))
        .then(|| (expected.clone(), parameters.clone()))
    }

    /// Returns the type of `value`, a `lambda` or a built-in function, given for a `Callable`
    /// of the parameter types `wanted`, with the types `solved` gives, so its result solves the
    /// type parameters the other arguments leave open, as a function's does; `None` while the
    /// types of its parameters are open. The value is read once more when the call is bound,
    /// so what this read made is undone (ADR-0139).
    fn value_for_solving(
        &mut self,
        wanted: &[Type],
        value: &Expr,
        parameters: &[TypeParameter],
        solved: &[Option<Type>],
    ) -> Option<Type> {
        let given: Vec<Type> = parameters
            .iter()
            .zip(solved)
            .map(|(parameter, solution)| {
                solution
                    .clone()
                    .unwrap_or_else(|| Type::parameter(parameter.clone()))
            })
            .collect();
        let wanted: Vec<Type> = wanted
            .iter()
            .map(|ty| self.program.substitute_each(ty, parameters, &given))
            .collect();
        if wanted.iter().any(|ty| names_any(ty, parameters)) {
            return None;
        }
        let snapshot = self.program.snapshot(self.program.module_first_class());
        let typed = if matches!(value, Expr::Lambda { .. }) {
            Some(self.lambda(
                value,
                super::lambda::Expected {
                    parameters: Some(&wanted),
                    returns: None,
                },
            ))
        } else {
            self.builtin_as_callable(value, &wanted, None)
        };
        self.program.undo(snapshot);
        typed
            .map(|typed| typed.ty)
            .filter(|ty| !matches!(ty, Type::Error))
    }

    /// Returns the solutions with each parameter no argument solves given its default, a
    /// generic class it names made the copy for the solutions before it, as the default
    /// `PathLike[str]` of the protocol parameter of `S | PathLike[S]` is where `S` is `str`
    /// (GEN-17).
    fn with_made_defaults(
        &mut self,
        parameters: &[TypeParameter],
        solved: Vec<Option<Type>>,
    ) -> Vec<Option<Type>> {
        let unsolved: Vec<bool> = solved.iter().map(Option::is_none).collect();
        let mut solved = crate::generic::with_defaults(parameters, solved);
        for (position, parameter) in parameters.iter().enumerate() {
            let Some(default) = parameter
                .default
                .as_ref()
                .filter(|default| unsolved.get(position) == Some(&true) && default.has_parameter())
            else {
                continue;
            };
            let earlier: Vec<Type> = parameters[..position]
                .iter()
                .zip(&solved)
                .filter(|(each, _)| each.owner == parameter.owner)
                .map(|(_, solution)| solution.clone().unwrap_or(Type::Error))
                .collect();
            solved[position] = Some(self.program.substitute(default, parameter.owner, &earlier));
        }
        self.program.make_class_copies();
        solved
    }

    /// Solves `parameters` from `pairs`, then again with the pairs a class given for a
    /// generic protocol adds from the types of its own members (GEN-13).
    fn solve_with_protocols(
        &self,
        parameters: &[TypeParameter],
        mut pairs: Vec<(Type, Type)>,
    ) -> Vec<Option<Type>> {
        let solved = solve_each(parameters, &pairs);
        let members = self.protocol_member_pairs(parameters, &solved);
        if members.is_empty() {
            return solved;
        }
        pairs.extend(members);
        solve_each(parameters, &pairs)
    }

    /// Returns the types `*args: *Ts` takes with the argument `value` added: its type, or the
    /// items of a tuple of a fixed length it unpacks; `None` once an iterable of no fixed
    /// length is unpacked, which gives no number of types (GEN-06).
    fn spread_argument(
        &mut self,
        value: &Expr,
        unpacked: bool,
        types: Option<Vec<Type>>,
    ) -> Option<Vec<Type>> {
        let mut types = types?;
        match (self.tuple_expression(value).ty, unpacked) {
            (Type::Tuple(items), true) => types.extend(items),
            (_, true) => return None,
            (ty, false) => types.push(ty),
        }
        Some(types)
    }

    /// Returns the parameters with each bound that names other parameters of the definition,
    /// such as a protocol parameter's `Getter[T]`, made for their solutions, so a class is
    /// checked against the copy it must satisfy (GEN-13).
    pub(super) fn solved_bounds(
        &mut self,
        parameters: &[TypeParameter],
        solved: &[Option<Type>],
    ) -> Vec<TypeParameter> {
        let made = parameters
            .iter()
            .map(|parameter| {
                let Some(bound) = parameter
                    .bound
                    .as_ref()
                    .filter(|bound| bound.has_parameter())
                else {
                    return parameter.clone();
                };
                let given: Vec<Type> = parameters
                    .iter()
                    .zip(solved)
                    .filter(|(each, _)| each.owner == parameter.owner)
                    .map(|(each, solution)| {
                        solution
                            .clone()
                            .unwrap_or_else(|| Type::parameter(each.clone()))
                    })
                    .collect();
                TypeParameter {
                    bound: Some(self.program.substitute(bound, parameter.owner, &given)),
                    ..parameter.clone()
                }
            })
            .collect();
        // A copy a bound names is made, with the classes that satisfy it.
        self.program.make_class_copies();
        made
    }

    /// Returns, for each parameter bounded by a generic protocol whose type arguments hold
    /// type parameters and solved to a class, each pair of a member's type in the protocol,
    /// its arguments in place of its own parameters, and the same member's type in the class
    /// (GEN-13).
    fn protocol_member_pairs(
        &self,
        parameters: &[TypeParameter],
        solved: &[Option<Type>],
    ) -> Vec<(Type, Type)> {
        let mut pairs = Vec::new();
        for (parameter, solution) in parameters.iter().zip(solved) {
            // A value of a parameter bounded by a protocol, such as one declared
            // `PathLike[str]`, has the members of its bound.
            let solution = match solution {
                Some(Type::Parameter(given)) => given.bound.as_ref(),
                other => other.as_ref(),
            };
            let (Some(Type::Instance(protocol)), Some(Type::Instance(class))) =
                (&parameter.bound, solution)
            else {
                continue;
            };
            let Some((root, arguments)) = &protocol.generic else {
                continue;
            };
            if !protocol.protocol || !arguments.iter().any(Type::has_parameter) {
                continue;
            }
            let Some(owner) = self.program.class_copies.borrow().roots[root]
                .parameters
                .first()
                .map(|first| first.owner)
            else {
                continue;
            };
            let info = &self.program.classes[root.0 as usize];
            for (name, method) in &info.methods {
                let Some(own) = self.program.method(class.id, name) else {
                    continue;
                };
                let wanted = &self.program.signatures[method.0 as usize];
                let given = &self.program.signatures[own.0 as usize];
                let substitute = |ty: &Type| ty.substituted(owner, arguments);
                pairs.push((substitute(&wanted.returns), given.returns.clone()));
                for (wanted, given) in wanted.parameters.iter().zip(&given.parameters).skip(1) {
                    pairs.push((substitute(&wanted.ty), given.ty.clone()));
                }
            }
            for attribute in &info.attributes {
                let given = self.program.classes[class.id.0 as usize]
                    .attribute(&attribute.name)
                    .and_then(|index| {
                        self.program.classes[class.id.0 as usize].attributes[index]
                            .ty
                            .clone()
                    });
                if let (Some(wanted), Some(given)) = (&attribute.ty, given) {
                    pairs.push((wanted.substituted(owner, arguments), given));
                }
            }
        }
        pairs
    }

    /// Returns the type argument of `parameter`: its solution, made one of its constraints,
    /// after checking its bound; `None` after reporting one that does not fit (GEN-02).
    pub(super) fn type_argument(
        &mut self,
        parameter: &TypeParameter,
        solution: Option<Type>,
        name: &str,
        span: Span,
    ) -> Option<Type> {
        let Some(solution) = solution else {
            // An iterable of no fixed length unpacked into `*args: *Ts` gives no types, which
            // this error says rather than the unpacking (GEN-06).
            if parameter.kind == crate::generic::TypeParameterKind::TypeTuple {
                self.unpacking_calls.push(span);
            }
            // A parameter of a generic class may also be given with the class.
            let of_class = self
                .program
                .class_copies
                .borrow()
                .roots
                .values()
                .any(|generic| generic.parameters.contains(parameter));
            let help = match name.split_once('.') {
                _ if parameter.kind == crate::generic::TypeParameterKind::Parameters => {
                    "pass a function by its name; one that takes `*args` or `**kwargs` is \
                     planned for TyPy 1.0 (EXP-21)"
                        .to_owned()
                }
                _ if parameter.kind == crate::generic::TypeParameterKind::TypeTuple => {
                    "pass the values one by one, or a tuple of a fixed length unpacked".to_owned()
                }
                Some((class, method)) if of_class => {
                    format!("give the class its type arguments, as in `{class}[int].{method}(...)`")
                }
                _ => "pass a value whose type gives it".to_owned(),
            };
            self.diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(404),
                    span,
                    format!(
                        "no argument of this call of `{name}` gives its type parameter `{}`",
                        parameter.name
                    ),
                )
                .with_rule(
                    if parameter.kind == crate::generic::TypeParameterKind::Type {
                        RuleId::GEN_01
                    } else {
                        RuleId::GEN_06
                    },
                )
                .with_help(help),
            );
            return None;
        };
        if solution.has_parameter() || solution.has_error() {
            return Some(solution);
        }
        if !parameter.constraints.is_empty() {
            let constraint = parameter
                .constraints
                .iter()
                .find(|constraint| solution.is_assignable_to(constraint));
            if let Some(constraint) = constraint {
                return Some(constraint.clone());
            }
            let allowed: Vec<String> = parameter
                .constraints
                .iter()
                .map(ToString::to_string)
                .collect();
            self.unfit_argument(
                parameter,
                &solution,
                &format!("one of {}", allowed.join(", ")),
                name,
                span,
            );
            return None;
        }
        // A protocol is satisfied by any class with its members (GEN-04).
        if let Some(protocol) = parameter
            .bound
            .as_ref()
            .and_then(|bound| self.bound_protocol(bound))
        {
            if let Some(reason) = self.unsatisfied(&solution, protocol, span) {
                let protocol = self.program.classes[protocol.0 as usize].name.clone();
                self.diagnostics.push(
                    Diagnostic::new(
                        DiagnosticCode::error(404),
                        span,
                        format!(
                            "this call of `{name}` gives {}, which does not satisfy the protocol \
                             `{protocol}`: {reason}",
                            solution.with_article()
                        ),
                    )
                    .with_rule(RuleId::GEN_04),
                );
                return None;
            }
            return Some(solution);
        }
        if let Some(bound) = &parameter.bound
            && !solution.is_assignable_to(bound)
        {
            self.unfit_argument(parameter, &solution, &bound.with_article(), name, span);
            return None;
        }
        Some(solution)
    }

    /// Reports a type argument outside its parameter's bound or constraints (GEN-02).
    fn unfit_argument(
        &mut self,
        parameter: &TypeParameter,
        solution: &Type,
        wanted: &str,
        name: &str,
        span: Span,
    ) {
        self.diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(404),
                span,
                format!(
                    "the type parameter `{}` of `{name}` takes {wanted}, and this call gives {}",
                    parameter.name,
                    solution.with_article()
                ),
            )
            .with_rule(RuleId::GEN_02),
        );
    }

    /// Reports a chain of copies past `MOST_NESTED_COPIES`, which would never end (ADR-0023).
    fn copies_too_deep(&mut self, name: &str, span: Span) -> TypedExpr {
        self.error(
            Diagnostic::new(
                DiagnosticCode::error(428),
                span,
                format!(
                    "this call of `{name}` needs a copy of it inside {} others, each for a \
                     larger type, so making copies would never end",
                    super::generic_copy::MOST_NESTED_COPIES
                ),
            )
            .with_rule(RuleId::GEN_03)
            .with_help("a generic function cannot call itself with a larger type each time"),
            span,
        )
    }

    /// Returns the copy of the generic class `class` a call makes, its type arguments solved
    /// from the arguments of `__init__` as a generic function's are; `class` itself for any
    /// other class (GEN-01, ADR-0028).
    pub(super) fn class_to_call(
        &mut self,
        class: crate::typed::ClassId,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> Result<crate::typed::ClassId, TypedExpr> {
        let Some(generic) = self
            .program
            .class_copies
            .borrow()
            .roots
            .get(&class)
            .cloned()
        else {
            return Ok(class);
        };
        if let Some(copy) = self.expected_copy.take()
            && (copy == class
                || self
                    .program
                    .class_copies
                    .borrow()
                    .copy(copy)
                    .map(|made| made.root)
                    == Some(class))
        {
            self.program.make_class_copies();
            return Ok(copy);
        }
        let name = generic.instance.name.clone();
        let given = (arguments, keywords);
        let solved = match self.program.method(class, "__init__") {
            // The first overload of `__init__` that takes the arguments gives the copy
            // (ADR-0141).
            Some(init)
                if let Some(types) = self.copy_from_overloads(
                    (class, &generic.parameters),
                    init,
                    &name,
                    given,
                    span,
                ) =>
            {
                types
            }
            Some(init) => {
                let signature = self.program.signatures[init.0 as usize].clone();
                self.solve(&signature, 1, &generic.parameters, given)
            }
            None => vec![None; generic.parameters.len()],
        };
        let solved = crate::generic::with_defaults(&generic.parameters, solved);
        let mut types = Vec::new();
        for (parameter, solution) in generic.parameters.iter().zip(solved) {
            match self.type_argument(parameter, solution, &name, span) {
                Some(ty) => types.push(ty),
                None => return Err(Self::invalid_call(span)),
            }
        }
        let instance = self.program.class_copies.borrow_mut().applied(class, types);
        self.program.make_class_copies();
        Ok(instance.class_id().unwrap_or(class))
    }

    /// Returns `Class(...)` of a generic class checked as the copy of it `expected` is, so the
    /// call takes the copy's type arguments where its own arguments give none, as
    /// `defaultdict(list)` does where `defaultdict[str, list[int]]` is declared (GEN-19);
    /// `None` for any other expression.
    pub(super) fn class_call_expecting(
        &mut self,
        expression: &Expr,
        expected: Option<&Type>,
    ) -> Option<TypedExpr> {
        let Expr::Call { function, .. } = expression else {
            return None;
        };
        let Some(Type::Instance(copy)) = expected else {
            return None;
        };
        // Inside the generic class's own body its own type is the class itself.
        let root = {
            let copies = self.program.class_copies.borrow();
            match copies.copy(copy.id) {
                Some(made) => made.root,
                None if copies.roots.contains_key(&copy.id) => copy.id,
                None => return None,
            }
        };
        if self.class_a_call_makes(function) != Some(root) {
            return None;
        }
        self.expected_copy = Some(copy.id);
        let made = self.expression(expression);
        self.expected_copy = None;
        Some(made)
    }

    /// Returns the class a call of `function` makes an instance of, named alone or through
    /// its module.
    fn class_a_call_makes(&self, function: &Expr) -> Option<crate::typed::ClassId> {
        if let Some(class) = self.class_named_by(function) {
            return Some(class);
        }
        let Expr::Attribute {
            value, attribute, ..
        } = function
        else {
            return None;
        };
        let module = self.module_of(value)?;
        match self.program.named(&module, &attribute.name) {
            Some(super::import::Named::Class(class)) => Some(class),
            _ => None,
        }
    }

    /// Checks `Class[arguments](...)`: a call of the copy of a generic class for the type
    /// arguments it is given (GEN-01, ADR-0028).
    pub(super) fn applied_class_call(
        &mut self,
        function: &Expr,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        // A copy of a generic exception class is an exception class (GEN-12).
        if let ty @ (Type::Instance(_) | Type::Exception(_)) = self.annotation(function)
            && let Some(class) = ty.class_id()
        {
            return self.new_instance(class, arguments, keywords, span);
        }
        for argument in arguments {
            self.expression(argument);
        }
        Self::invalid_call(span)
    }
}

/// Solves `parameters` from each pair of a parameter's type and its argument's: the parameters
/// of each definition apart, as a method of a generic class with type parameters of its own has
/// two (GEN-09).
pub(super) fn solve_each(
    parameters: &[TypeParameter],
    pairs: &[(Type, Type)],
) -> Vec<Option<Type>> {
    let mut solved = vec![None; parameters.len()];
    let mut owners: Vec<Span> = Vec::new();
    for parameter in parameters {
        if !owners.contains(&parameter.owner) {
            owners.push(parameter.owner);
        }
    }
    for owner in owners {
        let count = parameters
            .iter()
            .filter(|parameter| parameter.owner == owner)
            .count();
        let mut found = vec![None; count];
        for (parameter, argument) in pairs {
            infer(parameter, argument, owner, &mut found);
        }
        for (position, parameter) in parameters.iter().enumerate() {
            if parameter.owner == owner {
                solved[position] = found.get_mut(parameter.index).and_then(Option::take);
            }
        }
    }
    solved
}

/// Returns true when `ty` names one of `parameters`.
fn names_any(ty: &Type, parameters: &[TypeParameter]) -> bool {
    let mut found = false;
    ty.visit(&mut |each| {
        found |= matches!(each, Type::Parameter(parameter) if parameters.contains(parameter));
    });
    found
}

/// Returns true when `ty` names the type parameter `parameter`.
fn names_parameter(ty: &Type, parameter: &TypeParameter) -> bool {
    let mut found = false;
    ty.visit(&mut |each| {
        if let Type::Parameter(named) = each
            && named.owner == parameter.owner
            && named.index == parameter.index
        {
            found = true;
        }
    });
    found
}

/// Returns true for the parameter a protocol in a parameter's type makes, which stands for
/// the protocol when no other type is given (GEN-17).
fn stands_for_a_protocol(parameter: &TypeParameter) -> bool {
    matches!(&parameter.bound, Some(Type::Instance(bound)) if bound.protocol)
        && parameter.default == parameter.bound
}
