//! Function and method definitions and their signatures (TYP-01, CLS-01).

use std::collections::BTreeMap;

use typy_diagnostics::{Diagnostic, DiagnosticCode, Diagnostics, RuleId, Span};
use typy_source::syntax::{Constant, Expr, Identifier, Parameter, Stmt};

use super::annotation::{AnnotationScope, annotation_type};
use crate::typed::ClassId;
use crate::typed::{FunctionId, FunctionSignature, SignatureParameter, TypedConstant};
use crate::types::Type;

/// A function definition with its signature: a module-level function, or a method of a class.
#[derive(Clone, Debug)]
pub(crate) struct Definition<'tree> {
    pub(crate) name: String,
    /// The name, or for a method the class's name, a dot and the name.
    pub(crate) qualified_name: String,
    /// The class of a method.
    pub(crate) class: Option<ClassId>,
    /// Whether the first parameter is the instance: a method other than a static method or a
    /// class method.
    pub(crate) takes_instance: bool,
    /// For a copy of a class method a class inherits, the copy of the class that defines it,
    /// whose diagnostics this copy does not repeat (ADR-0025).
    pub(crate) copy_of: Option<FunctionId>,
    /// For a copy of a class method of another module, that module, whose names its body
    /// reads once every module is checked (ADR-0037).
    pub(crate) home: Option<String>,
    pub(crate) signature: FunctionSignature,
    /// The type parameters of a generic function, whose copies run in its place (GEN-01).
    pub(crate) type_parameters: Vec<crate::generic::TypeParameter>,
    /// For a class method a class inherits through a copy of a generic class, the type the
    /// generic class's parameters stand for, which its body's annotations read (GEN-15).
    pub(crate) type_arguments: Vec<(String, Type)>,
    pub(crate) parameters: Vec<(String, Span)>,
    pub(crate) body: &'tree [Stmt],
    pub(crate) span: Span,
}

/// The parts of a `def` statement a definition is built from.
pub(crate) struct FunctionParts<'tree> {
    pub(crate) name: &'tree Identifier,
    /// The decorators, of which a method may have one of CLS-06.
    pub(crate) decorators: &'tree [Expr],
    pub(crate) parameters: &'tree [Parameter],
    /// The type parameters of a generic function (GEN-01).
    pub(crate) type_parameters: &'tree [typy_source::syntax::TypeParameter],
    pub(crate) returns: Option<&'tree Expr>,
    pub(crate) body: &'tree [Stmt],
    pub(crate) span: Span,
}

/// What a decorator makes of a method (CLS-06).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum MethodKind {
    /// A method of the instance, without a decorator.
    Instance,
    /// `@staticmethod`: a function of the class, without the instance.
    Static,
    /// `@classmethod`: a function of the class, which takes it.
    Class,
    /// `@property`: read as the attribute of its name.
    Getter,
    /// `@name.setter`: called when the attribute `name` is assigned.
    Setter(String),
}

impl<'tree> FunctionParts<'tree> {
    /// Returns what the method's decorator makes of it.
    pub(super) fn method_kind(&self) -> MethodKind {
        match self.decorators.first() {
            Some(Expr::Name { id, .. }) if id == "staticmethod" => MethodKind::Static,
            Some(Expr::Name { id, .. }) if id == "classmethod" => MethodKind::Class,
            Some(Expr::Name { id, .. }) if id == "property" => MethodKind::Getter,
            Some(Expr::Attribute { value, .. }) => match value.as_ref() {
                Expr::Name { id, .. } => MethodKind::Setter(id.clone()),
                _ => MethodKind::Instance,
            },
            _ => MethodKind::Instance,
        }
    }

    /// Returns the parts of a `def` statement, or `None` for any other statement.
    pub(crate) fn of(statement: &'tree Stmt) -> Option<Self> {
        let Stmt::FunctionDef {
            name,
            parameters,
            returns,
            body,
            decorators,
            type_parameters,
            span,
            ..
        } = statement
        else {
            return None;
        };
        Some(Self {
            name,
            decorators,
            parameters,
            type_parameters,
            returns: returns.as_ref(),
            body,
            span: *span,
        })
    }
}

/// Reports a second definition of a name; TyPy keeps one definition per name.
pub(super) fn defined_twice(name: &Identifier) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::error(202),
        name.span,
        format!(
            "`{}` is defined more than once; TyPy keeps one definition per name",
            name.name
        ),
    )
    .with_rule(RuleId::STD_04)
}

/// What a module's function signatures may name: its classes, with the type of their
/// instances, the names its imports give, and the generic classes and their copies.
#[derive(Clone, Copy)]
pub(super) struct FunctionScope<'known> {
    pub(super) classes: &'known BTreeMap<String, ClassId>,
    pub(super) instances: &'known BTreeMap<ClassId, Type>,
    pub(super) names: &'known crate::check::ImportedNames,
    pub(super) copies: &'known std::cell::RefCell<crate::body::ClassCopies>,
}

/// Collects the module's functions in source order, with their signatures (TYP-01), and the
/// signatures of the overloads of each that has them, by its ID (TYP-29). Each signature may
/// name the classes whose `class` statements come before its `def`, and the classes of the
/// modules checked before it, numbered below `first_class`.
pub(super) fn collect_functions<'tree>(
    statements: &'tree [Stmt],
    (first_class, first_function): (usize, usize),
    known: &FunctionScope<'_>,
    (floor_defers, stubs): (bool, &super::overloads::Overloads),
    diagnostics: &mut Diagnostics,
) -> (Vec<Definition<'tree>>, super::overloads::Overloaded) {
    let FunctionScope {
        classes,
        instances,
        names,
        copies,
    } = *known;
    let mut functions: Vec<Definition<'tree>> = Vec::new();
    let mut overloads = Vec::new();
    let mut classes_before = u32::try_from(first_class).unwrap_or(u32::MAX);
    for statement in statements {
        if matches!(statement, Stmt::ClassDef { .. }) {
            classes_before += 1;
        }
        let Some(parts) = FunctionParts::of(statement) else {
            continue;
        };
        if functions
            .iter()
            .any(|existing| existing.name == parts.name.name)
        {
            diagnostics.push(defined_twice(parts.name));
            continue;
        }
        let mut scope = AnnotationScope {
            classes,
            instances,
            modules: &names.modules,
            module_aliases: &names.module_aliases,
            imported_aliases: &names.aliases,
            names: &names.names,
            standard: &names.standard,
            structures: &names.structures,
            parameters: &super::annotation::NO_PARAMETERS,
            copies,
            bound: if floor_defers {
                u32::MAX
            } else {
                classes_before
            },
        };
        let type_parameters = type_parameters(&parts, &scope, diagnostics);
        let in_scope: BTreeMap<String, Type> = type_parameters
            .iter()
            .map(|parameter| (parameter.name.clone(), Type::parameter(parameter.clone())))
            .collect();
        scope.parameters = &in_scope;
        // A function of the module without a result annotation takes the result its
        // `return` statements give, which `inference` finds before any call is checked
        // (TYP-26, ADR-0092).
        let mut made = definition(&parts, (None, true), &scope, diagnostics);
        made.type_parameters = type_parameters;
        super::protocol::protocol_parameters(&mut made, false);
        let signatures =
            overload_signatures(stubs.of_function(&made.name), None, &scope, diagnostics);
        if !signatures.is_empty() {
            let id =
                FunctionId(u32::try_from(first_function + functions.len()).unwrap_or(u32::MAX));
            overloads.push((id, signatures));
        }
        functions.push(made);
    }
    (functions, overloads)
}

/// Returns the signature of each overload `stubs` defines, read in `scope`, of a method of
/// `owner` when there is one (TYP-29).
pub(super) fn overload_signatures(
    stubs: &[Stmt],
    owner: Option<&Owner>,
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Vec<FunctionSignature> {
    stubs
        .iter()
        .filter_map(FunctionParts::of)
        .map(|parts| {
            // An overload's own type parameters stand in its annotations, which each call
            // solves (TYP-35).
            let own =
                resolve_type_parameters(parts.type_parameters, parts.span, scope, diagnostics);
            let mut in_scope = scope.parameters.clone();
            in_scope.extend(
                own.iter()
                    .map(|parameter| (parameter.name.clone(), Type::parameter(parameter.clone()))),
            );
            let scope = AnnotationScope {
                parameters: &in_scope,
                ..*scope
            };
            // An overload of `__init__` may name the copy of its generic class that its calls
            // make (ADR-0141).
            let named = owner
                .and_then(|owner| named_copy(&parts, owner, &scope))
                .map(|(owner, instance)| Owner {
                    id: owner.id,
                    instance,
                    takes_instance: true,
                });
            let owner = named.as_ref().or(owner);
            let mut signature = definition(&parts, (owner, false), &scope, diagnostics).signature;
            // An overload's default, often `...`, only says a call may leave the parameter
            // out; the implementation's default is the value.
            for (parameter, written) in signature.parameters.iter_mut().zip(parts.parameters) {
                if written.default.is_some()
                    && parameter.default.is_none()
                    && parameter.default_call.is_none()
                {
                    parameter.default = Some(TypedConstant::None);
                }
            }
            signature
        })
        .collect()
}

/// Returns the type of the copy of the generic class `owner` that the `self` of an
/// overload of `__init__`, `parts`, names, with its owner, or `None` for any other overload.
fn named_copy<'owner>(
    parts: &FunctionParts<'_>,
    owner: &'owner Owner,
    scope: &AnnotationScope<'_>,
) -> Option<(&'owner Owner, Type)> {
    if parts.name.name != "__init__" {
        return None;
    }
    let annotation = parts.parameters.first()?.annotation.as_ref()?;
    // The annotation is read again with the signature, which reports what is wrong in it.
    let named = annotation_type(annotation, scope, &mut Diagnostics::new());
    match &named {
        Type::Instance(copy)
            if copy.id != owner.id
                && copy
                    .generic
                    .as_ref()
                    .is_some_and(|(root, _)| *root == owner.id) =>
        {
            Some((owner, named))
        }
        _ => None,
    }
}

/// Returns the signatures of the overloads of a function, `stubs`, as `overload_signatures`
/// reads them for a function that is no method (TYP-35).
pub(crate) fn function_overload_signatures(
    stubs: &[Stmt],
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Vec<FunctionSignature> {
    overload_signatures(stubs, None, scope, diagnostics)
}

/// Returns the type parameters of a generic function, each with its bound or its
/// constraints (GEN-01, GEN-02).
fn type_parameters(
    parts: &FunctionParts<'_>,
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Vec<crate::generic::TypeParameter> {
    resolve_type_parameters(parts.type_parameters, parts.span, scope, diagnostics)
}

/// Returns the type parameters a list declares for the definition at `owner`, each with its
/// bound or its constraints (GEN-01, GEN-02).
pub(crate) fn resolve_type_parameters(
    parameters: &[typy_source::syntax::TypeParameter],
    owner: Span,
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Vec<crate::generic::TypeParameter> {
    let mut made: Vec<crate::generic::TypeParameter> = Vec::new();
    for (index, parameter) in parameters.iter().enumerate() {
        // A default may name a parameter before it, as in `[A, B = A]` (GEN-06).
        let earlier: BTreeMap<String, Type> = made
            .iter()
            .map(|each| (each.name.clone(), Type::parameter(each.clone())))
            .collect();
        let with_earlier = AnnotationScope {
            parameters: &earlier,
            ..*scope
        };
        let default = parameter
            .default
            .as_ref()
            .map(|default| annotation_type(default, &with_earlier, diagnostics));
        let (bound, constraints) = match &parameter.bound {
            Some(Expr::Tuple { elements, .. }) => (
                None,
                elements
                    .iter()
                    .map(|each| annotation_type(each, scope, diagnostics))
                    .collect(),
            ),
            Some(bound) => (Some(annotation_type(bound, scope, diagnostics)), Vec::new()),
            None => (None, Vec::new()),
        };
        made.push(crate::generic::TypeParameter {
            owner,
            index,
            name: parameter.name.name.clone(),
            bound,
            constraints,
            default,
            kind: parameter.kind,
        });
    }
    made
}

/// The class a method belongs to, which types its first parameter.
pub(super) struct Owner {
    pub(super) id: ClassId,
    /// The type of the class's instances.
    pub(super) instance: Type,
    /// Whether the first parameter is the instance: false for a static method (CLS-06).
    pub(super) takes_instance: bool,
}

/// Returns the type of a method's first parameter, the instance, after reporting an
/// annotation that names another type.
fn instance_parameter(
    owner: &Owner,
    annotation: Option<&Expr>,
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Type {
    let instance = owner.instance.clone();
    // A class method's first parameter is the class each copy is made for (ADR-0025).
    if let Some(annotation) = annotation.filter(|_| !matches!(instance, Type::TypeObject(_))) {
        let annotated = annotation_type(annotation, scope, diagnostics);
        if !annotated.matches(&instance) {
            diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(404),
                    annotation.span(),
                    format!(
                        "the first parameter of a method is the instance, {}",
                        instance.with_article()
                    ),
                )
                .with_rule(RuleId::CLS_01),
            );
        }
    }
    instance
}

/// Returns the definition of a nested function, its annotations read in `scope` (FUN-04). A
/// missing result annotation leaves the error type, which the result its body gives replaces
/// (TYP-33).
pub(crate) fn function_definition<'tree>(
    parts: &FunctionParts<'tree>,
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Definition<'tree> {
    definition(parts, (None, true), scope, diagnostics)
}

/// Returns the definition of a function, or of a method of `owner`. A function whose result
/// may be inferred, `infers`, takes the error type for a missing result annotation, which the
/// inference replaces; any other is E0204 without one.
pub(super) fn definition<'tree>(
    parts: &FunctionParts<'tree>,
    (owner, infers): (Option<&Owner>, bool),
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Definition<'tree> {
    let made = signed_definition(parts, (owner, infers), scope, diagnostics);
    let signature = &made.signature;
    refuse_unheld_target(
        (&signature.returns, owner),
        (&signature.parameters, parts),
        diagnostics,
    );
    made
}

/// Returns the definition `definition` gives, without the checks that read its signature
/// whole.
fn signed_definition<'tree>(
    parts: &FunctionParts<'tree>,
    (owner, infers): (Option<&Owner>, bool),
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Definition<'tree> {
    let name = &parts.name.name;
    let mut signature_parameters = Vec::new();
    let mut parameter_names = Vec::new();
    for (index, parameter) in parts.parameters.iter().enumerate() {
        let ty = match (owner, &parameter.annotation) {
            (Some(owner), annotation) if index == 0 && owner.takes_instance => {
                instance_parameter(owner, annotation.as_ref(), scope, diagnostics)
            }
            // `*args: *Ts`, `*args: P.args` and `**kwargs: P.kwargs` name the whole (GEN-06).
            (_, Some(annotation)) => super::spread_annotation::variadic_parameter(
                (annotation, parameter.kind),
                scope,
                diagnostics,
            )
            .unwrap_or_else(|| annotation_type(annotation, scope, diagnostics)),
            // The parameters of `__exit__` have the types CPython gives them (CST-10).
            (Some(owner), None)
                if owner.takes_instance && name == "__exit__" && (1..=3).contains(&index) =>
            {
                exit_parameter(index)
            }
            (_, None) => {
                diagnostics.push(
                    Diagnostic::new(
                        DiagnosticCode::error(203),
                        parameter.span,
                        format!("parameter `{}` has no type annotation", parameter.name.name),
                    )
                    .with_rule(RuleId::TYP_01)
                    .with_help(format!(
                        "write `{}: int`, or the type it holds",
                        parameter.name.name
                    )),
                );
                Type::Error
            }
        };
        // `*args: T` holds a `tuple[T, ...]` and `**kwargs: T` a `dict[str, T]` (EXP-17);
        // `*Ts` and `P` already name what the parameter holds (GEN-06).
        let ty =
            super::spread_annotation::packed(ty, parameter.kind, parameter.annotation.as_ref());
        let default_call = parameter.default.as_ref().and_then(factory_call);
        let default = parameter
            .default
            .as_ref()
            .filter(|_| default_call.is_none())
            .and_then(|default| default_value(default, &ty, diagnostics));
        // A guard is a function's result, not a parameter's type (TYP-31).
        let ty = if let Type::Guard(guard) = &ty {
            diagnostics.push(misplaced_guard(guard.kind, parameter.name.span));
            Type::Error
        } else {
            ty
        };
        signature_parameters.push(SignatureParameter {
            name: parameter.name.name.clone(),
            ty,
            default,
            default_call,
            kind: parameter.kind,
        });
        parameter_names.push((parameter.name.name.clone(), parameter.name.span));
    }
    let initializer = owner.is_some() && name == "__init__";
    let returns = match parts.returns {
        Some(annotation) => annotation_type(annotation, scope, diagnostics),
        // `__init__` returns `None`, so it may leave its return annotation out, as mypy allows.
        None if initializer => Type::NoneType,
        None if infers => Type::Error,
        None => missing_result(name, parts.name.span, None, diagnostics),
    };
    if initializer && !returns.matches(&Type::NoneType) {
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(405),
                parts.returns.map_or(parts.name.span, Expr::span),
                "`__init__` returns `None`",
            )
            .with_rule(RuleId::CLS_01),
        );
    }
    Definition {
        name: name.clone(),
        qualified_name: owner.map_or_else(
            || name.clone(),
            |owner| format!("{}.{name}", owner.instance),
        ),
        class: owner.map(|owner| owner.id),
        takes_instance: owner.is_some_and(|owner| owner.takes_instance)
            && !matches!(
                owner.map(|owner| &owner.instance),
                Some(Type::TypeObject(_))
            ),
        copy_of: None,
        home: None,
        type_parameters: Vec::new(),
        type_arguments: Vec::new(),
        signature: FunctionSignature {
            parameters: signature_parameters,
            returns,
        },
        parameters: parameter_names,
        body: parts.body,
        span: parts.span,
    }
}

/// Reports a guard whose narrowed parameter, the first after a method's instance, never
/// holds the guard's container as the same object (TYP-37, ADR-0159).
fn refuse_unheld_target(
    (returns, owner): (&Type, Option<&Owner>),
    (parameters, parts): (&[SignatureParameter], &FunctionParts<'_>),
    diagnostics: &mut Diagnostics,
) {
    let Type::Guard(guard) = returns else {
        return;
    };
    let narrowed = usize::from(owner.is_some_and(|owner| owner.takes_instance));
    if let (Some(parameter), Some(given)) =
        (parameters.get(narrowed), parts.parameters.get(narrowed))
        && let Some(refused) =
            crate::guard_type::never_the_same(&guard.target, &parameter.ty, given.name.span)
    {
        diagnostics.push(refused);
    }
}

/// Returns the name of the function a dataclass's `__init__` calls for a field with a
/// `default_factory`, when `default` is its call (CLS-15). Its name holds `<`, so no
/// program can write it.
pub(crate) fn factory_call(default: &Expr) -> Option<String> {
    let Expr::Call {
        function,
        arguments,
        keywords,
        ..
    } = default
    else {
        return None;
    };
    if !arguments.is_empty() || !keywords.is_empty() {
        return None;
    }
    match function.as_ref() {
        Expr::Name { id, .. } if id.starts_with("<default ") => Some(id.clone()),
        // `_typy.caller_place()`, which only a standard library module can read, gives each
        // call the place of the call (LIB-38, ADR-0156).
        Expr::Attribute {
            value, attribute, ..
        } if attribute.name == "caller_place"
            && matches!(value.as_ref(), Expr::Name { id, .. } if id == "_typy") =>
        {
            Some(crate::body::CALLER_PLACE.to_owned())
        }
        _ => None,
    }
}

/// Returns the constant of a default value, checked against the parameter's type (TYP-09).
/// Returns the constant an expression writes, when it is a constant TyPy holds.
pub(super) fn constant_of(default: &Expr) -> Option<TypedConstant> {
    let Expr::Constant { value, .. } = default else {
        return None;
    };
    Some(match value {
        Constant::None => TypedConstant::None,
        Constant::Bool(value) => TypedConstant::Bool(*value),
        Constant::Int(digits) => TypedConstant::Int(digits.clone()),
        Constant::Float(value) => TypedConstant::Float(*value),
        Constant::Str(value) => TypedConstant::Str(value.clone()),
        Constant::StrPoints(points) => TypedConstant::StrPoints(points.clone()),
        Constant::Bytes(value) => TypedConstant::Bytes(value.clone()),
        Constant::Complex { .. } | Constant::Ellipsis => return None,
    })
}

fn default_value(
    default: &Expr,
    ty: &Type,
    diagnostics: &mut Diagnostics,
) -> Option<TypedConstant> {
    let constant = constant_of(default)?;
    let span = default.span();
    let span = &span;
    if !constant.ty().is_assignable_to(ty) {
        let mut diagnostic = Diagnostic::new(
            DiagnosticCode::error(404),
            *span,
            format!(
                "the default value is {}, but the parameter is {}",
                constant.ty().with_article(),
                ty.with_article()
            ),
        )
        .with_rule(if *ty == Type::Float {
            RuleId::TYP_09
        } else {
            RuleId::TYP_03
        });
        if let (TypedConstant::Int(digits), Type::Float) = (&constant, ty) {
            diagnostic = diagnostic.with_fix(*span, format!("{digits}.0"));
        }
        diagnostics.push(diagnostic);
    } else if ty.has_literal()
        && let Some(value) = crate::literal_type::LiteralValue::of_constant(&constant)
        && !Type::literal(value.clone()).takes_literals_of(ty)
    {
        // A parameter of literal types takes only their values (TYP-28).
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(431),
                *span,
                format!("the default value is `{value}`, and the parameter is {ty}"),
            )
            .with_rule(RuleId::TYP_28),
        );
    }
    Some(constant)
}

/// Returns the type of parameter `index` of `__exit__` after `self`: the class of the
/// exception, the exception and its traceback, each `None` when the block raised nothing
/// (CST-10).
pub(crate) fn exit_parameter(index: usize) -> Type {
    use crate::exception::{BuiltinException, ExceptionClass};
    Type::optional(match index {
        // The class of an exception is known only when the program runs; `type[BaseException]`
        // holds it, as it does in an annotation.
        1 => Type::TypeObject(Some(Box::new(crate::types::TypeObjectOf::Exception(
            ExceptionClass::Builtin(BuiltinException::BaseException),
        )))),
        2 => Type::Exception(ExceptionClass::Builtin(BuiltinException::BaseException)),
        _ => Type::Traceback,
    })
}

/// Returns the error type after reporting a function without a result annotation whose
/// result is not inferred, with the reason and the help when one is given (TYP-26,
/// ADR-0092).
pub(crate) fn missing_result(
    name: &str,
    span: Span,
    reason: Option<(&str, &str)>,
    diagnostics: &mut Diagnostics,
) -> Type {
    let message = match reason {
        Some((reason, _)) => {
            format!("function `{name}` has no return annotation, and {reason}")
        }
        None => format!("function `{name}` has no return annotation"),
    };
    let help = match reason {
        Some((_, help)) => help,
        None => {
            "write its result type, such as `-> int`; TyPy infers the result of a function \
             defined at module level and of an instance method, not of this one"
        }
    };
    diagnostics.push(
        Diagnostic::new(DiagnosticCode::error(204), span, message)
            .with_rule(RuleId::TYP_01)
            .with_help(help),
    );
    Type::Error
}

/// Returns E0408 for `TypeGuard[T]` or `TypeIs[T]` written other than as a function's result.
fn misplaced_guard(kind: crate::guard_type::GuardKind, span: Span) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::error(408),
        span,
        format!(
            "`{}[...]` is written as a function's result, which narrows its first argument",
            kind.name()
        ),
    )
    .with_rule(RuleId::TYP_31)
}
