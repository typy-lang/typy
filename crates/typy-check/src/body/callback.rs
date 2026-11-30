//! Checks `ctypes.CFUNCTYPE` (FFI-06, ADR-0165): the class of pointers to C functions of a
//! prototype, a callback made of a function of the program, which C calls through a wrapper
//! the compiler writes, and a call through a function pointer object.

use typy_diagnostics::{Diagnostic, DiagnosticCode, Diagnostics, RuleId, Span};
use typy_source::syntax::{Constant, Expr, Identifier, Keyword, ParameterKind, Stmt};

use super::BodyChecker;
use super::builtin_value::{hidden_parameters, hidden_signature};
use crate::check::Definition;
use crate::ctypes::{CData, CType, ForeignCallback, Prototype};
use crate::typed::{CDataExpr, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Checks `ctypes.CFUNCTYPE(restype, *argtypes)`: the class of pointers to C functions
    /// whose result and parameters have those `ctypes` types, `None` for a `void` result.
    pub(super) fn function_type(
        &mut self,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        if let Some(keyword) = keywords.first() {
            for argument in arguments {
                self.expression_or_class(argument);
            }
            let message = format!(
                "`{}` of `ctypes.CFUNCTYPE` is planned for TyPy 1.0 (FFI-16)",
                keyword
                    .name
                    .as_ref()
                    .map_or("**", |name| name.name.as_str())
            );
            return self.error(planned(keyword.span, message), span);
        }
        let Some((restype, argtypes)) = arguments.split_first() else {
            let message = "`ctypes.CFUNCTYPE` takes the result's type, or `None`, then each \
                           parameter's type"
                .to_owned();
            return self.error(mismatch(span, message), span);
        };
        let result = match restype {
            Expr::Constant {
                value: Constant::None,
                ..
            } => Ok(None),
            other => self.prototype_class(other).map(Some),
        };
        let parameters: Vec<Result<CData, ()>> = argtypes
            .iter()
            .map(|argument| self.prototype_class(argument))
            .collect();
        let (Ok(result), Some(parameters)) = (
            result,
            parameters.into_iter().collect::<Result<Vec<_>, ()>>().ok(),
        ) else {
            return Self::typed(
                TypedExprKind::Constant(crate::typed::TypedConstant::None),
                Type::Error,
                span,
            );
        };
        let prototype = Prototype { result, parameters };
        Self::cdata_class(CData::Function(Box::new(prototype)), span)
    }

    /// Returns the class a prototype names for a result or a parameter, after reporting
    /// anything else: a class known when the program compiles, other than an array.
    fn prototype_class(&mut self, written: &Expr) -> Result<CData, ()> {
        let class = self.expression_or_class(written);
        match class.ty {
            Type::CDataClass(class) if class.is_static() && !matches!(class, CData::Array(..)) => {
                Ok(class)
            }
            Type::Error => Err(()),
            other => {
                let message = format!(
                    "a prototype of `ctypes.CFUNCTYPE` takes `ctypes` classes other than arrays, \
                     and {} is given",
                    other.with_article()
                );
                self.diagnostics.push(mismatch(written.span(), message));
                Err(())
            }
        }
    }

    /// Checks `Prototype(arguments)`: with no argument, a null function pointer; with a
    /// function of the program, a callback C calls through a wrapper the compiler writes.
    pub(super) fn function_pointer_new(
        &mut self,
        prototype: &Prototype,
        arguments: &[Expr],
        span: Span,
    ) -> TypedExpr {
        let class = CData::Function(Box::new(prototype.clone()));
        match arguments {
            [] => Self::typed(
                TypedExprKind::CData(CDataExpr::New(Vec::new())),
                Type::CData(class),
                span,
            ),
            [function] => self.callback(prototype, function, span),
            _ => self.ctypes_arity("CFunctionType", "0 or 1", arguments, &[], span),
        }
    }

    /// Returns the callback of `function` for `prototype`: a hidden function that takes the
    /// values C passes, as a C function's results are, and calls `function` with them.
    fn callback(&mut self, prototype: &Prototype, function: &Expr, span: Span) -> TypedExpr {
        if let Err(refused) = callback_types(prototype, span) {
            return self.error(*refused, span);
        }
        let class = Type::CData(CData::Function(Box::new(prototype.clone())));
        // A body checked again makes the callback it made before.
        if let Some(index) = self.program.foreign.callback_at(&self.program.module, span) {
            return Self::typed(
                TypedExprKind::CData(CDataExpr::Callback(index)),
                class,
                span,
            );
        }
        if let Some(refused) = self.runs_with_locals(function) {
            return self.error(refused, span);
        }
        let parameters: Vec<Type> = prototype
            .parameters
            .iter()
            .map(CData::result_type)
            .collect();
        let (names, called, written) = match function {
            Expr::Lambda {
                parameters: own,
                body,
                ..
            } => {
                if own.len() != parameters.len()
                    || own
                        .iter()
                        .any(|each| each.default.is_some() || each.kind != ParameterKind::Normal)
                {
                    let message = format!(
                        "this `lambda` takes {} parameters, and the prototype passes {} \
                         arguments by position",
                        own.len(),
                        parameters.len()
                    );
                    return self.error(mismatch(function.span(), message), span);
                }
                let names: Vec<String> = own.iter().map(|each| each.name.name.clone()).collect();
                (names, body.as_ref().clone(), "<lambda>".to_owned())
            }
            other => {
                let names = hidden_parameters(parameters.len());
                let call = Expr::Call {
                    function: Box::new(other.clone()),
                    arguments: names
                        .iter()
                        .map(|each| Expr::Name {
                            id: each.clone(),
                            span,
                        })
                        .collect(),
                    keywords: Vec::new(),
                    span,
                };
                (names, call, written_name(other))
            }
        };
        let returns = callback_result(prototype.result.as_ref());
        let Some(callback) =
            self.callback_function((&names, &parameters), (called, &returns), &written, span)
        else {
            return Self::typed(
                TypedExprKind::Constant(crate::typed::TypedConstant::None),
                Type::Error,
                span,
            );
        };
        let module = self.program.module.clone();
        let index = self.program.foreign.add_callback(
            ForeignCallback {
                function: callback,
                prototype: prototype.clone(),
                name: written,
            },
            (&module, span),
        );
        Self::typed(
            TypedExprKind::CData(CDataExpr::Callback(index)),
            class,
            span,
        )
    }

    /// Returns E0201 for a callback of a function that reads a variable of the function the
    /// callback is made in, or of a value known only when the program runs: C passes it no
    /// place to find them, which a trampoline made while running would give (FFI-16).
    fn runs_with_locals(&self, function: &Expr) -> Option<Diagnostic> {
        let local = |id: &str, span: Span| {
            self.in_function()
                && ((self.locals.contains_key(id) && !self.global_names.contains(id))
                    || self.closure_read(id, span).is_some())
        };
        // A function, a class or a built-in the module binds is one object whatever runs.
        let known = |id: &str| {
            self.program.function_ids.contains_key(id)
                || self.program.class_ids.contains_key(id)
                || self.program.module_functions.contains_key(id)
                || crate::builtin::Builtin::named(id).is_some()
        };
        let fixed = match function {
            Expr::Lambda { span, .. } => {
                !self.in_function() || self.captured_names(*span).is_empty()
            }
            Expr::Name { id, span } => known(id) && !local(id, *span),
            // A function of a module, a class's static method, or a C function (FFI-09).
            Expr::Attribute { value, .. } => match value.as_ref() {
                Expr::Name { id, span } => {
                    !local(id, *span)
                        && (self.module_of(value).is_some()
                            || self.program.class_ids.contains_key(id)
                            || self.reads_library(value))
                }
                _ => false,
            },
            _ => false,
        };
        (!fixed).then(|| {
            planned(
                function.span(),
                "a callback of a function that captures variables, a bound method or a \
                 function value is planned for TyPy 1.0 (FFI-16)"
                    .to_owned(),
            )
            .with_help(
                "make the callback of a function defined at module level, or of a `lambda` \
                 that reads no variable of the function around it",
            )
        })
    }

    /// Checks the hidden function of a callback: `names` of `parameters`, whose body returns
    /// `called` as `returns`, or evaluates it for a `void` result; reports what the body
    /// refuses and returns `None` then.
    fn callback_function(
        &mut self,
        (names, parameters): (&[String], &[Type]),
        (called, returns): (Expr, &Type),
        written: &str,
        span: Span,
    ) -> Option<crate::typed::FunctionId> {
        let function = self.program.next_function();
        let mut signature = hidden_signature(names, parameters);
        signature.returns = returns.clone();
        self.program.signatures.push(signature.clone());
        self.program.functions.push(None);
        // A `c_bool` result takes any value with a truth, as `ctypes` converts it.
        let value = if *returns == Type::Bool {
            Expr::Call {
                function: Box::new(Expr::Name {
                    id: "bool".to_owned(),
                    span,
                }),
                arguments: vec![called],
                keywords: Vec::new(),
                span,
            }
        } else {
            called
        };
        let statements = if *returns == Type::NoneType {
            vec![Stmt::Expr { value, span }]
        } else {
            vec![Stmt::Return {
                value: Some(value),
                span,
            }]
        };
        // A name no program writes keeps the hidden function out of tracebacks.
        let definition = Definition {
            name: "<callback>".to_owned(),
            qualified_name: format!("<callback {written}>"),
            class: None,
            takes_instance: false,
            copy_of: None,
            home: None,
            signature,
            type_parameters: Vec::new(),
            type_arguments: Vec::new(),
            parameters: names.iter().map(|each| (each.clone(), span)).collect(),
            body: &statements,
            span,
        };
        let mut found = Diagnostics::new();
        Self::check_body_of(self.program, function, &definition, None, &mut found);
        if !found.is_empty() {
            for diagnostic in found.iter() {
                self.diagnostics.push(diagnostic.clone());
            }
            return None;
        }
        Some(function)
    }

    /// Checks `pointer(arguments)` of a function pointer object: a call of the C function at
    /// the address it holds, with the conversions of its prototype.
    pub(super) fn function_pointer_call(
        &mut self,
        callee: TypedExpr,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let Type::CData(CData::Function(prototype)) = callee.ty.clone() else {
            unreachable!("the caller gives a function pointer object")
        };
        let typed: Vec<TypedExpr> = arguments
            .iter()
            .map(|argument| self.foreign_argument(argument))
            .collect();
        if let Some(keyword) = keywords.first() {
            let message =
                "a `CFunctionType` is a C function, which takes positional arguments only";
            return self.error(mismatch(keyword.span, message.to_owned()), span);
        }
        let wanted = prototype.parameters.len();
        if typed.len() != wanted {
            let message = format!(
                "this `CFunctionType` takes {wanted} argument{}, as its prototype declares, and \
                 {} {} given",
                if wanted == 1 { "" } else { "s" },
                typed.len(),
                if typed.len() == 1 { "was" } else { "were" }
            );
            return self.error(mismatch(span, message), span);
        }
        self.foreign_arguments("CFunctionType", &typed, &prototype.parameters);
        let ty = prototype
            .result
            .as_ref()
            .map_or(Type::NoneType, CData::result_type);
        let function = self.program.foreign.indirect_function(&prototype);
        Self::typed(
            TypedExprKind::ForeignCall {
                function,
                arguments: std::iter::once(callee).chain(typed).collect(),
            },
            ty,
            span,
        )
    }

    /// Returns `object.name(arguments)` of a structure object whose field `name` is a function
    /// pointer: a call through the field (FFI-06); gives back the object for any other.
    pub(super) fn field_pointer_call(
        &mut self,
        object: TypedExpr,
        name: &Identifier,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> Result<TypedExpr, TypedExpr> {
        let Type::CData(CData::Structure(structure)) = &object.ty else {
            return Err(object);
        };
        let is_pointer = structure
            .field(&name.name)
            .is_some_and(|(_, field)| matches!(field.class(), CData::Function(_)));
        if !is_pointer {
            return Err(object);
        }
        let class = CData::Structure(std::sync::Arc::clone(structure));
        let field = self.cdata_attribute((object, class), name, name.span);
        Ok(self.function_pointer_call(field, arguments, keywords, span))
    }
}

/// Returns the error for a prototype a callback cannot have yet: a structure passed by value,
/// or a result other than a number, a `bool` or `c_void_p`.
fn callback_types(prototype: &Prototype, span: Span) -> Result<(), Box<Diagnostic>> {
    let result_fits = match &prototype.result {
        None => true,
        Some(CData::Scalar(scalar)) => !matches!(
            scalar,
            CType::CharPointer | CType::WideCharPointer | CType::Char | CType::WideChar
        ),
        Some(_) => false,
    };
    let parameters_fit = prototype.parameters.iter().all(|each| {
        matches!(
            each,
            CData::Scalar(_) | CData::Pointer(_) | CData::Function(_)
        )
    });
    if result_fits && parameters_fit {
        return Ok(());
    }
    Err(Box::new(planned(
        span,
        "a callback that takes a structure, or returns a structure, a pointer, a string or a \
         character, is planned for TyPy 1.0 (FFI-16)"
            .to_owned(),
    )))
}

/// Returns the type the hidden function of a callback returns for `result`: what the wrapper
/// converts to the C result without a test.
fn callback_result(result: Option<&CData>) -> Type {
    match result {
        None => Type::NoneType,
        Some(CData::Scalar(CType::Float | CType::Double)) => Type::Float,
        Some(CData::Scalar(CType::Bool)) => Type::Bool,
        Some(CData::Scalar(CType::VoidPointer)) => Type::optional(Type::Int),
        Some(_) => Type::Int,
    }
}

/// Returns the name a message about a callback's function gives it.
fn written_name(function: &Expr) -> String {
    match function {
        Expr::Name { id, .. } => id.clone(),
        Expr::Attribute { attribute, .. } => attribute.name.clone(),
        _ => "<lambda>".to_owned(),
    }
}

fn mismatch(span: Span, message: String) -> Diagnostic {
    Diagnostic::new(DiagnosticCode::error(404), span, message).with_rule(RuleId::FFI_06)
}

fn planned(span: Span, message: String) -> Diagnostic {
    Diagnostic::new(DiagnosticCode::error(201), span, message).with_rule(RuleId::FFI_16)
}
