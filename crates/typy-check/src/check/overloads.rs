//! Gathers the `@overload` signatures of functions and methods (TYP-29, ADR-0112). Each
//! `def` decorated with `typing.overload` before the `def` of the same name without it, its
//! implementation, leaves the module or the class body and is kept by name, so the checker
//! reads its signature and no program runs it.

use std::collections::BTreeMap;

use typy_diagnostics::{Diagnostic, DiagnosticCode, Diagnostics, RuleId};
use typy_source::syntax::{Identifier, Stmt};

use super::definition::{Definition, FunctionParts};
use super::imported_name::ImportedName;
use crate::body::Program;
use crate::typed::FunctionId;

/// The signatures of the overloads of each function or method that has them, by its ID.
pub(crate) type Overloaded = Vec<(FunctionId, Vec<crate::typed::FunctionSignature>)>;

/// The overloads of one module: for each function, and each method by its class's name,
/// the `def` statements of its overloads in source order.
#[derive(Clone, Debug, Default)]
pub(crate) struct Overloads {
    functions: BTreeMap<String, Vec<Stmt>>,
    methods: BTreeMap<(String, String), Vec<Stmt>>,
    /// The overloads of each function defined inside a function, by the span of its
    /// implementation's name (TYP-35).
    pub(crate) nested: BTreeMap<typy_diagnostics::Span, Vec<Stmt>>,
}

impl Overloads {
    /// Returns the overloads of the module function `name`.
    pub(crate) fn of_function(&self, name: &str) -> &[Stmt] {
        // A decorated implementation is held under a hidden name, its own and a suffix (TYP-35).
        let name = name
            .strip_suffix(super::decorators::UNDECORATED)
            .unwrap_or(name);
        self.functions.get(name).map_or(&[], Vec::as_slice)
    }

    /// Returns the overloads of the method `name` of the class `class`.
    pub(crate) fn of_method(&self, class: &str, name: &str) -> &[Stmt] {
        self.methods
            .get(&(class.to_owned(), name.to_owned()))
            .map_or(&[], Vec::as_slice)
    }
}

/// Takes the overloads out of a module's body and of its classes' bodies, and reports an
/// overload without an implementation, and one in a form a later release gives.
pub(crate) fn gather(body: &mut Vec<Stmt>, diagnostics: &mut Diagnostics) -> Overloads {
    let names = ImportedName::of(body, "typing", "overload");
    let mut overloads = Overloads::default();
    if names.is_empty() {
        return overloads;
    }
    for (name, _, stubs) in gather_block(body, &names, diagnostics) {
        overloads.functions.insert(name, stubs);
    }
    for statement in body.iter_mut() {
        match statement {
            Stmt::ClassDef {
                name, body: inner, ..
            } => {
                let class = name.name.clone();
                for (method, _, stubs) in gather_block(inner, &names, diagnostics) {
                    overloads.methods.insert((class.clone(), method), stubs);
                }
                for member in inner.iter_mut() {
                    if let Stmt::FunctionDef { body: method, .. } = member {
                        gather_nested(method, &names, &mut overloads.nested, diagnostics);
                    }
                }
            }
            Stmt::FunctionDef { body: inner, .. } => {
                gather_nested(inner, &names, &mut overloads.nested, diagnostics);
            }
            _ => {}
        }
    }
    overloads
}

/// Takes the overloads out of a function's body, and out of the functions it defines, each
/// kept by the span of its implementation's name (TYP-35).
fn gather_nested(
    body: &mut Vec<Stmt>,
    names: &ImportedName,
    nested: &mut BTreeMap<typy_diagnostics::Span, Vec<Stmt>>,
    diagnostics: &mut Diagnostics,
) {
    for (_, span, stubs) in gather_block(body, names, diagnostics) {
        nested.insert(span, stubs);
    }
    for statement in body.iter_mut() {
        if let Stmt::FunctionDef { body: inner, .. } = statement {
            gather_nested(inner, names, nested, diagnostics);
        }
    }
}

/// Takes the overloads out of one block, a module's or a class's body, and returns them by
/// the name of their implementation, which must follow them.
fn gather_block(
    body: &mut Vec<Stmt>,
    names: &ImportedName,
    diagnostics: &mut Diagnostics,
) -> Vec<(String, typy_diagnostics::Span, Vec<Stmt>)> {
    let mut gathered = Vec::new();
    let mut waiting: Vec<Stmt> = Vec::new();
    for mut statement in std::mem::take(body) {
        if let Stmt::FunctionDef {
            name, decorators, ..
        } = &mut statement
            && decorators.iter().any(|decorator| names.names(decorator))
        {
            // `@staticmethod` and `@classmethod` stay, which say how the overload's
            // signature is read (TYP-35).
            decorators.retain(|decorator| !names.names(decorator));
            let others = decorators
                .iter()
                .filter(|decorator| !is_method_kind(decorator))
                .count();
            check_stub((name, others), diagnostics);
            let stub = statement;
            if waiting
                .first()
                .is_some_and(|first| name_of(first) != name_of(&stub))
            {
                diagnostics.push(no_implementation(&waiting[0]));
                waiting.clear();
            }
            waiting.push(stub);
            continue;
        }
        if let Some(first) = waiting.first() {
            if let Some(parts) =
                FunctionParts::of(&statement).filter(|parts| parts.name.name == name_of(first))
            {
                gathered.push((
                    name_of(first).to_owned(),
                    parts.name.span,
                    std::mem::take(&mut waiting),
                ));
            } else {
                diagnostics.push(no_implementation(first));
                waiting.clear();
            }
        }
        body.push(statement);
    }
    if let Some(first) = waiting.first() {
        diagnostics.push(no_implementation(first));
    }
    gathered
}

/// Reports an overload with a decorator other than `@staticmethod` or `@classmethod`, which
/// would change the signature it says calls take; an implementation may have any (TYP-35).
fn check_stub((name, others): (&Identifier, usize), diagnostics: &mut Diagnostics) {
    if others > 0 {
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(404),
                name.span,
                format!(
                    "the overload `{}` has a decorator other than `@staticmethod` or \
                     `@classmethod`, which would change the signature it says calls take",
                    name.name
                ),
            )
            .with_rule(RuleId::TYP_35)
            .with_help("decorate the implementation instead, which every call runs"),
        );
    }
}

/// Returns whether a decorator is `@staticmethod` or `@classmethod`, which an overload and its
/// implementation share (TYP-35).
fn is_method_kind(decorator: &typy_source::syntax::Expr) -> bool {
    matches!(decorator, typy_source::syntax::Expr::Name { id, .. }
        if id == "staticmethod" || id == "classmethod")
}

fn name_of(statement: &Stmt) -> &str {
    match statement {
        Stmt::FunctionDef { name, .. } => &name.name,
        _ => "",
    }
}

/// Returns E0432 for overloads that no implementation follows.
fn no_implementation(first: &Stmt) -> Diagnostic {
    let (name, span) = match first {
        Stmt::FunctionDef { name, .. } => (name.name.as_str(), name.span),
        other => ("", other.span()),
    };
    Diagnostic::new(
        DiagnosticCode::error(432),
        span,
        format!("the overloads of `{name}` have no implementation"),
    )
    .with_rule(RuleId::TYP_29)
    .with_help(format!(
        "after the `@overload` definitions, write `def {name}(...)` without `@overload`, \
         whose body runs for every call"
    ))
}

/// Reports each overload its implementation does not fit, and one whose result no test tells
/// apart from the implementation's others (TYP-29).
pub(super) fn check_fits(
    program: &Program,
    definitions: &[Definition<'_>],
    first_function: usize,
    diagnostics: &mut Diagnostics,
) {
    for (index, definition) in definitions.iter().enumerate() {
        let id = FunctionId(u32::try_from(first_function + index).unwrap_or(u32::MAX));
        for (position, overload) in program.overloads.get(&id).into_iter().flatten().enumerate() {
            let fitted = super::overload_fit::fit_generic(
                overload,
                &definition.signature,
                &definition.type_parameters,
            );
            let reason = match fitted {
                Err(reason) => reason,
                // A generic overload's result is tested as the copy a call makes gives it.
                Ok(_)
                    if !overload.returns.has_parameter()
                        && !crate::body::can_test(
                            &definition.signature.returns.value_type(),
                            &overload.returns.value_type(),
                        ) =>
                {
                    format!(
                        "no test tells its result, {}, from the implementation's others when \
                         the program runs",
                        overload.returns
                    )
                }
                Ok(_) => continue,
            };
            diagnostics.push(super::overload_fit::unfit(
                &definition.name,
                position,
                &reason,
                definition.span,
            ));
        }
    }
}
