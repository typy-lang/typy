//! Checks calls of program functions and classes: arity, keywords, defaults and argument
//! types.

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Keyword};

use super::BodyChecker;
use super::binding::{Parameters, Slot};
use super::unpacked_arguments::{Reach, Tail};
use crate::builtin::Builtin;
use crate::exception::BuiltinException;
use crate::typed::{Argument, FunctionId, Passed, TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns the call of `read`, a variable's value, when it holds what `ctypes` calls: a
    /// class the program makes as it runs, which the call reads from the value, or a function
    /// of `ctypes`, called as the function (FFI-10); otherwise gives `read` back.
    fn held_ctypes_call(
        &mut self,
        read: TypedExpr,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> Result<TypedExpr, TypedExpr> {
        match &read.ty {
            // A structure class value may hold a class derived from it (FFI-11).
            Type::CDataClass(class)
                if !class.is_static() || matches!(class, crate::ctypes::CData::Structure(_)) =>
            {
                Ok(self.cdata_new_value(read, arguments, keywords, span))
            }
            Type::CtypesFunction(function) => {
                let function = *function;
                Ok(self.ctypes_call(function, arguments, keywords, span))
            }
            // A function pointer object calls the C function it points to (FFI-06).
            Type::CData(crate::ctypes::CData::Function(_)) => {
                Ok(self.function_pointer_call(read, arguments, keywords, span))
            }
            _ => Err(read),
        }
    }

    /// Returns the call of a variable that holds a class: a variable of `type[C]` holds the
    /// type object of `C` itself, such as `cls` in a copy of a class method, so calling it
    /// makes an instance of `C` (ADR-0025); one bound to a `ctypes` class makes an object of
    /// it (FFI-03). Returns `None` for a variable of any other type.
    fn call_class_value(
        &mut self,
        (ty, exact): (&Type, bool),
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> Option<TypedExpr> {
        match ty {
            Type::TypeObject(Some(of)) => {
                let class = Self::program_class(of)?;
                // A `type[C]` may hold a class derived from `C`, whose `__init__` may take
                // other arguments (CLS-39, ADR-0084).
                if !exact && self.program.has_derived_class(class) {
                    for argument in arguments {
                        self.expression(argument);
                    }
                    return Some(self.not_callable((None, span), &Type::TypeObject(None), span));
                }
                if let Some(refused) = self.protocol_called(class, arguments, span) {
                    return Some(refused);
                }
                // CPython tests for abstract methods when the program runs (CLS-45).
                let made = self.instance_made(class, arguments, keywords, span);
                Some(self.abstract_made(class, made))
            }
            Type::CDataClass(class) => {
                let class = Self::cdata_class(class.clone(), span);
                Some(self.cdata_new_value(class, arguments, keywords, span))
            }
            _ => None,
        }
    }

    /// Returns the call of `callee`, the value the name `name` holds, read as the result of
    /// the overload the arguments fit when it holds a decorated function with overloads
    /// (TYP-35).
    fn call_named_value(
        &mut self,
        name: &str,
        callee: TypedExpr,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> TypedExpr {
        let hidden = format!("{name}{}", crate::check::decorators::UNDECORATED);
        // A nested decorated function is held by a variable of its own (FUN-06).
        let undecorated = self
            .program
            .function_ids
            .get(&hidden)
            .copied()
            .or_else(|| self.function_held(&hidden));
        if let Some(function) =
            undecorated.filter(|function| self.program.overloads_of(*function).is_some())
        {
            match self.overloaded_call(function, 0, name, (arguments, keywords), span) {
                Some(Ok((_, _, result))) => {
                    let call = self.call_value(callee, arguments, keywords, span);
                    return Self::overload_result(call, &result);
                }
                Some(Err(error)) => return error,
                None => {}
            }
        }
        self.call_value(callee, arguments, keywords, span)
    }

    pub(super) fn call(
        &mut self,
        name: &str,
        name_span: Span,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        // A nested function in reach is called directly by its name (FUN-04).
        if let Some(call) = self.nested_call(name, name_span, arguments, keywords, span) {
            return call;
        }
        if let Some(made) = self.enum_member_made(name, arguments, keywords, span) {
            return made;
        }
        if let Some(symbol) = self.locals.get(name).copied() {
            return self.call_local(symbol, (name, name_span), arguments, keywords, span);
        }
        // A captured variable that holds a function value is called through it.
        if let Some(callee) = self.closure_read(name, name_span) {
            if let Type::Callable { .. } | Type::SignedCallable { .. } = callee.ty {
                return self.call_named_value(name, callee, (arguments, keywords), span);
            }
            if callee.ty == Type::Any {
                return self.any_call(callee, arguments, keywords, span);
            }
            for argument in arguments {
                self.expression(argument);
            }
            return self.not_callable((Some(name), name_span), &callee.ty, span);
        }
        if let Some(call) = self.rebound_call(name, arguments, keywords, span) {
            return call;
        }
        if let ("<hash>", [value]) = (name, arguments) {
            return self.hash_of(value, span);
        }
        // A boxed entry binds its call, and converts `*args` and `**kwargs`, through names only
        // the compiler writes (ADR-0128).
        if let Some(call) = self.hidden_entry_call(name, (arguments, keywords), span) {
            return call;
        }
        // A hidden function calls the method it adapts directly (FUN-19).
        if let Some((function, shown)) = super::builtin_value::direct_function(name) {
            return self.call_function(function, shown, arguments, keywords, span);
        }
        if let Some(function) = self.program.function_ids.get(name).copied() {
            let call = self.call_function(function, name, arguments, keywords, span);
            return self.through_lazy(name, call);
        }
        if let Some(function) = self.program.module_functions.get(name).copied() {
            let call = self.module_function_call(function, arguments, keywords, span);
            return self.through_lazy(name, call);
        }
        if let Some(class) = self.program.class_ids.get(name).copied() {
            let instance = self.new_instance(class, arguments, keywords, span);
            return self.through_lazy(name, instance);
        }
        if let Some(call) = self.map_filter_call(name, (arguments, keywords), span) {
            return call;
        }
        if let Some(builtin) = Builtin::named(name) {
            return self.call_builtin(builtin, arguments, keywords, span);
        }
        if let Some(class) = BuiltinException::named(name) {
            return self.new_exception(class, arguments, keywords, span);
        }
        // A type alias is a `typing.TypeAliasType`, which CPython does not call (SMT-12).
        if let Some(alias) = self.type_alias_value(name, name_span) {
            for argument in arguments {
                self.expression(argument);
            }
            if alias.ty == Type::Error {
                return TypedExpr { span, ..alias };
            }
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(401),
                    name_span,
                    "'typing.TypeAliasType' object is not callable: CPython raises `TypeError`",
                )
                .with_rule(RuleId::SMT_12),
                span,
            );
        }
        // A module variable a function reads holds a value, which TyPy calls only when it is
        // a class's type object; CPython raises `TypeError` for an `int` or a `str`.
        if self.in_function() && self.program.module_variables.contains(name) {
            let read = self.name(name, name_span);
            let read = match self.held_ctypes_call(read, arguments, keywords, span) {
                Ok(made) => return made,
                Err(read) => read,
            };
            let held = (&read.ty, false);
            if let Some(made) = self.call_class_value(held, arguments, keywords, span) {
                return made;
            }
            if let Type::Callable { .. } | Type::SignedCallable { .. } = read.ty {
                return self.call_named_value(name, read, (arguments, keywords), span);
            }
            if read.ty == Type::Any {
                return self.any_call(read, arguments, keywords, span);
            }
            for argument in arguments {
                self.expression(argument);
            }
            if read.ty == Type::Error {
                return TypedExpr { span, ..read };
            }
            return self.not_callable((Some(name), name_span), &read.ty, span);
        }
        let result = self.unknown_name(name, name_span);
        for argument in arguments {
            self.expression(argument);
        }
        TypedExpr { span, ..result }
    }

    /// Returns the call of the local variable `symbol`, named `name`: of the class it holds,
    /// or through the function value it holds, which a test may have narrowed it to from an
    /// optional value; E0401 for any other value.
    fn call_local(
        &mut self,
        symbol: crate::typed::SymbolId,
        (name, name_span): (&str, Span),
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        // A variable called before an assignment gives it a type is read before it is
        // assigned, which the read reports (TYP-12).
        let Some(ty) = self.types.get(&symbol).cloned() else {
            let read = self.name(name, name_span);
            for argument in arguments {
                self.expression(argument);
            }
            return TypedExpr { span, ..read };
        };
        // `cls` of a class method holds its class exactly, as each class has its own copy
        // of the method (ADR-0025).
        let exact = self.is_class_method_class(symbol);
        if matches!(&ty, Type::CDataClass(class)
            if !class.is_static() || matches!(class, crate::ctypes::CData::Structure(_)))
            || matches!(
                ty,
                Type::CtypesFunction(_) | Type::CData(crate::ctypes::CData::Function(_))
            )
        {
            let read = self.name(name, name_span);
            if let Ok(made) = self.held_ctypes_call(read, arguments, keywords, span) {
                return made;
            }
        }
        if let Some(made) = self.call_class_value((&ty, exact), arguments, keywords, span) {
            return made;
        }
        if matches!(
            ty,
            Type::Callable { .. }
                | Type::SignedCallable { .. }
                | Type::Optional(_)
                | Type::Union(_)
        ) {
            let callee = self.name(name, name_span);
            if let Type::Callable { .. } | Type::SignedCallable { .. } = callee.ty {
                return self.call_named_value(name, callee, (arguments, keywords), span);
            }
        }
        // An `Any` value is called through the boxed entry of the function it holds
        // (ADR-0128).
        if ty == Type::Any {
            let callee = self.name(name, name_span);
            return self.any_call(callee, arguments, keywords, span);
        }
        // A variable whose type is an error was reported where the error arose.
        if ty.has_error() {
            for argument in arguments {
                self.expression(argument);
            }
            return Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::Error,
                span,
            );
        }
        self.not_callable((Some(name), name_span), &ty, span)
    }

    /// Returns the error for a call of `callee`, named or not, a value of type `ty` that is no
    /// function: E0201 for a class known only when the program runs, whose call CLS-39 plans,
    /// and E0401 for any other value.
    pub(super) fn not_callable(
        &mut self,
        (callee, at): (Option<&str>, Span),
        ty: &Type,
        span: Span,
    ) -> TypedExpr {
        let held_derived = match ty {
            Type::TypeObject(Some(of)) => {
                Self::program_class(of).is_some_and(|class| self.program.has_derived_class(class))
            }
            _ => false,
        };
        if *ty == Type::TypeObject(None) || held_derived {
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(201),
                    at,
                    "calling a class known only when the program runs, such as `type(x)` of an \
                     instance whose class has subclasses or a `type[C]` value that may hold a \
                     class derived from `C`, is planned for TyPy 0.14 (CLS-39)",
                )
                .with_rule(RuleId::CLS_39),
                span,
            );
        }
        // A type alias is a `typing.TypeAliasType`, which CPython does not call (SMT-12).
        if let Type::TypeAlias(_) = ty {
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(401),
                    at,
                    "'typing.TypeAliasType' object is not callable: CPython raises `TypeError`",
                )
                .with_rule(RuleId::SMT_12),
                span,
            );
        }
        let message = match callee {
            Some(name) => format!("`{name}` is {} and cannot be called", ty.with_article()),
            None => format!("{} cannot be called", ty.with_article()),
        };
        self.error(
            Diagnostic::new(DiagnosticCode::error(401), at, message).with_rule(RuleId::EXP_02),
            span,
        )
    }

    pub(super) fn call_function(
        &mut self,
        function: FunctionId,
        name: &str,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        if self.program.generic(function).is_some() && self.program.overloads_of(function).is_none()
        {
            return self.generic_call(function, name, arguments, keywords, span);
        }
        // A function with overloads takes the arguments the first that fits takes, and
        // gives that overload's result (TYP-29), a generic one running as its copy (TYP-35).
        if let Some(overloaded) =
            self.overloaded_call(function, 0, name, (arguments, keywords), span)
        {
            return match overloaded {
                Ok((runs, bound, result)) => {
                    let call = Self::typed(
                        TypedExprKind::Call {
                            function: runs,
                            arguments: bound,
                            dispatch: false,
                        },
                        self.program.signatures[runs.0 as usize].returns.clone(),
                        span,
                    );
                    Self::overload_result(call, &result)
                }
                Err(error) => error,
            };
        }
        match self.bind_arguments(function, 0, name, arguments, keywords, span) {
            Ok(bound) => {
                let returns = self.program.signatures[function.0 as usize].returns.clone();
                let call = Self::typed(
                    TypedExprKind::Call {
                        function,
                        arguments: bound,
                        dispatch: false,
                    },
                    returns.clone(),
                    span,
                );
                // A guard's call narrows its first argument where it is tested (TYP-31).
                self.guarded_call(call, (name, 0), &returns)
            }
            Err(error) => error,
        }
    }

    /// Binds the arguments of a call of `function` to its parameters after the first `skip`,
    /// which a method's instance fills; returns the bound arguments, or the error expression
    /// after reporting what does not fit.
    /// Returns the hash of `value`, which the `__hash__` of a dataclass returns (CLS-16).
    fn hash_of(&mut self, value: &Expr, span: Span) -> TypedExpr {
        let value = self.expression(value);
        if !value.ty.has_error() && !value.ty.is_hashable() {
            return self.error(crate::check::unhashable(&value.ty, span), span);
        }
        Self::typed(TypedExprKind::Hash(Box::new(value)), Type::Int, span)
    }

    /// Returns the call of the function that gives a left-out argument its default each
    /// time, a dataclass field's `default_factory` (CLS-15). The function is of the module
    /// that defines the dataclass, by a name no other function has.
    pub(super) fn default_call(&mut self, factory: &str, ty: &Type, span: Span) -> TypedExpr {
        // A parameter that takes the place of its caller is given the place of this call
        // (LIB-38, ADR-0156).
        if factory == super::place::CALLER_PLACE {
            return self.call_place.take().unwrap_or_else(|| self.place(span));
        }
        let function = self.program.function_ids.get(factory).copied().or_else(|| {
            self.program
                .scopes
                .values()
                .find_map(|scope| scope.function_ids.get(factory).copied())
        });
        let Some(function) = function else {
            return Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::Error,
                span,
            );
        };
        let call = Self::typed(
            TypedExprKind::Call {
                function,
                arguments: Vec::new(),
                dispatch: false,
            },
            self.program.signatures[function.0 as usize].returns.clone(),
            span,
        );
        Self::converted(call, Some(ty))
    }

    pub(super) fn bind_arguments(
        &mut self,
        function: FunctionId,
        skip: usize,
        name: &str,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> Result<Vec<Argument>, TypedExpr> {
        if let Some(added) = self.added_arguments(function, skip, (arguments, keywords), span) {
            return Err(added);
        }
        let signature = self.program.signatures[function.0 as usize].clone();
        // A call of `warnings.warn` may name another place than its own (LIB-38).
        let place = self.warn_place(function, arguments, keywords)?;
        let outer = std::mem::replace(&mut self.call_place, place);
        let bound = self.bind_to(&signature, skip, name, arguments, keywords, span);
        self.call_place = outer;
        bound
    }

    /// Binds the arguments of a call to the parameters of `signature` after the first `skip`:
    /// each positional argument to the next parameter that takes one by position, then to
    /// `*args`, and each keyword argument to the parameter it names that is not
    /// positional-only, then to `**kwargs`, as CPython binds them (FUN-03, EXP-17). The
    /// items of a fixed tuple `*` unpacks bind as positional arguments; from the first
    /// `*iterable` of unknown length on, the positional values, and the entries of each
    /// `**dict`, bind when the call runs (ADR-0073).
    pub(super) fn bind_to(
        &mut self,
        signature: &crate::typed::FunctionSignature,
        skip: usize,
        name: &str,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> Result<Vec<Argument>, TypedExpr> {
        // The call takes what it unpacks, so its own errors stand (ADR-0073).
        if super::call_expression::unpacking(arguments, keywords).is_some() {
            self.unpacking_calls.push(span);
        }
        // A call not made through an instance, such as one through the class or `super()`,
        // reads `Self` as the method's own class (TYP-30).
        let own = super::self_call::through_own_class(signature);
        let signature = own.as_ref().unwrap_or(signature);
        let parameters = &signature.parameters[skip.min(signature.parameters.len())..];
        let shape = Parameters::of(parameters);
        let mut bound: Vec<Argument> = Vec::new();
        let mut filled = vec![false; parameters.len()];
        let mut position = 0;
        let mut tail: Option<Tail> = None;
        for argument in arguments {
            if let Some(tail) = &mut tail {
                self.add_to_tail(tail, argument);
                continue;
            }
            if let Expr::Starred { value, .. } = argument {
                let value = self.tuple_expression(value);
                if let Type::Tuple(items) = &value.ty {
                    let count = items.len();
                    let shapes = (&shape, parameters);
                    let argument =
                        self.bind_items(shapes, (value, position), (&mut filled, skip), name)?;
                    bound.push(argument);
                    position += count;
                } else {
                    tail = Some(self.start_tail(parameters, position, value));
                }
                continue;
            }
            let index = position;
            position += 1;
            let slot = shape.of_position(index);
            let value = self.expression_expecting(argument, slot.and_then(Slot::expected));
            let Some(slot) = slot else {
                let (positional, keyword_only) = (shape.positional(), shape.has_keyword_only());
                return Err(self.too_many_positional(name, positional, keyword_only, &value, span));
            };
            if let Slot::Named(index, _) = slot {
                filled[index] = true;
            }
            bound.push(self.bound_argument(slot, None, value, (parameters, skip)));
        }
        let mut reach = Reach {
            tail_from: tail.as_ref().map(Tail::start),
            entries: false,
        };
        if let Some(tail) = tail {
            bound.push(self.finish_tail(tail, parameters, skip));
        }
        let mut entries = None;
        for keyword in keywords {
            let Some(keyword_name) = &keyword.name else {
                bound.extend(self.bind_entries(&keyword.value, &mut entries));
                reach.entries = true;
                continue;
            };
            let slot = shape.of_keyword(&keyword_name.name);
            let value = self.expression_expecting(&keyword.value, slot.and_then(Slot::expected));
            let message = match slot {
                None => format!("`{name}` has no parameter named `{}`", keyword_name.name),
                Some(Slot::PositionalOnly(_)) => {
                    let message = format!(
                        "`{name}` takes `{}` by position only, not by keyword",
                        keyword_name.name
                    );
                    return Err(self.error(
                        Diagnostic::new(DiagnosticCode::error(404), keyword_name.span, message)
                            .with_rule(RuleId::FUN_03),
                        span,
                    ));
                }
                Some(Slot::Named(index, _)) if filled[index] => {
                    format!("argument `{}` is given more than once", keyword_name.name)
                }
                Some(slot) => {
                    if let Slot::Named(index, _) = slot {
                        filled[index] = true;
                    }
                    let keyword = Some(keyword_name.name.as_str());
                    bound.push(self.bound_argument(slot, keyword, value, (parameters, skip)));
                    continue;
                }
            };
            return Err(self.error(
                Diagnostic::new(DiagnosticCode::error(404), keyword_name.span, message)
                    .with_rule(RuleId::TYP_01),
                span,
            ));
        }
        if let Some(item) = &entries {
            self.check_entries_reach(item, parameters, &filled, span);
        }
        self.bind_defaults((parameters, &filled, reach), skip, name, span, &mut bound)?;
        Ok(bound)
    }

    /// Returns the argument `value` bound to `slot`, after checking its type: an argument
    /// `*args` or `**kwargs` takes is held as the parameter's items are, and keeps its
    /// keyword.
    fn bound_argument(
        &mut self,
        slot: Slot<'_>,
        keyword: Option<&str>,
        value: TypedExpr,
        (parameters, skip): (&[crate::typed::SignatureParameter], usize),
    ) -> Argument {
        match slot {
            Slot::Named(index, ty) => {
                let value =
                    self.expected(value, ty, &format!("argument `{}`", parameters[index].name));
                Argument {
                    parameter: index + skip,
                    passed: if keyword.is_some() {
                        Passed::Name
                    } else {
                        Passed::Position
                    },
                    value,
                }
            }
            Slot::Packed(index, item) => {
                let value = Self::converted(value, Some(item));
                let what = keyword.map_or_else(
                    || format!("an argument for `*{}`", parameters[index].name),
                    |keyword| format!("argument `{keyword}`"),
                );
                let value = self.expected(value, item, &what);
                Argument {
                    parameter: index + skip,
                    passed: keyword.map_or(Passed::Position, |keyword| {
                        Passed::Keyword(keyword.to_owned())
                    }),
                    value,
                }
            }
            Slot::PositionalOnly(_) => {
                unreachable!("a keyword for a positional-only parameter is reported")
            }
        }
    }

    /// Adds to `bound` the argument of each parameter no argument filled whose default a
    /// call gives each time, and reports a parameter that has no default and that no
    /// unpacked argument may fill when the call runs; `*args` and `**kwargs` take what is
    /// left, or nothing.
    fn bind_defaults(
        &mut self,
        (parameters, filled, reach): (&[crate::typed::SignatureParameter], &[bool], Reach),
        skip: usize,
        name: &str,
        span: Span,
        bound: &mut Vec<Argument>,
    ) -> Result<(), TypedExpr> {
        for (index, (parameter, is_filled)) in parameters.iter().zip(filled).enumerate() {
            if *is_filled || parameter.kind.is_variadic() {
                continue;
            }
            if let Some(factory) = &parameter.default_call {
                let value = self.default_call(factory, &parameter.ty, span);
                bound.push(Argument {
                    parameter: index + skip,
                    passed: Passed::Default,
                    value,
                });
                continue;
            }
            if parameter.default.is_none() && !reach.reaches(index, parameter.kind) {
                return Err(self.error(
                    Diagnostic::new(
                        DiagnosticCode::error(404),
                        span,
                        format!("`{name}` is missing the argument `{}`", parameter.name),
                    )
                    .with_rule(RuleId::TYP_01),
                    span,
                ));
            }
        }
        Ok(())
    }

    /// Returns the error of a positional argument, `value`, past the `positional` parameters
    /// of `name` that take one: those of a function whose other parameters are keyword-only
    /// (FUN-03), or all of them.
    fn too_many_positional(
        &mut self,
        name: &str,
        positional: usize,
        keyword_only: bool,
        value: &TypedExpr,
        span: Span,
    ) -> TypedExpr {
        let plural = if positional == 1 { "" } else { "s" };
        let (message, rule) = if keyword_only {
            (
                format!(
                    "`{name}` takes {positional} positional argument{plural}, and more are \
                     given; the rest are keyword-only"
                ),
                RuleId::FUN_03,
            )
        } else {
            (
                format!("`{name}` takes {positional} argument{plural}, and more are given"),
                RuleId::TYP_01,
            )
        };
        self.error(
            Diagnostic::new(DiagnosticCode::error(404), value.span, message).with_rule(rule),
            span,
        )
    }
}
