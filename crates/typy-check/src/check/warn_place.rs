//! Gives each function that warns for its caller, by calling `warnings.warn` with the
//! constant `stacklevel=2`, a keyword-only parameter that takes the place of each call of
//! the function, which its warning names (LIB-38, ADR-0156). The parameter's default is
//! `_typy.caller_place()`, so each call that leaves it out, as every call does, passes its
//! own place. The names that reach `warnings.warn` are those the module's imports, and the
//! function's own, bind to `warnings` and to its `warn`.

use std::collections::BTreeSet;

use typy_diagnostics::Span;
use typy_source::syntax::{Constant, Expr, Identifier, Keyword, Parameter, ParameterKind, Stmt};

/// The name of the parameter, which no program can write.
pub(crate) const CALLER_PLACE_PARAMETER: &str = "<caller place>";

/// The names imports bind to `warnings` and to `warnings.warn`.
#[derive(Clone, Debug, Default)]
struct WarnNames {
    modules: BTreeSet<String>,
    functions: BTreeSet<String>,
}

impl WarnNames {
    /// Returns these names with those the imports of `body` bind, in its blocks too, outside
    /// its definitions.
    fn with(&self, body: &[Stmt]) -> Self {
        let mut names = self.clone();
        names.add_imports(body);
        names
    }

    fn add_imports(&mut self, body: &[Stmt]) {
        let names = self;
        for statement in body {
            match statement {
                Stmt::Import { names: aliases, .. } => {
                    for alias in aliases.iter().filter(|alias| alias.name.name == "warnings") {
                        let bound = alias.as_name.as_ref().unwrap_or(&alias.name);
                        names.modules.insert(bound.name.clone());
                    }
                }
                Stmt::ImportFrom {
                    module: Some(module),
                    names: aliases,
                    level: 0,
                    ..
                } if module.name == "warnings" => {
                    for alias in aliases.iter().filter(|alias| alias.name.name == "warn") {
                        let bound = alias.as_name.as_ref().unwrap_or(&alias.name);
                        names.functions.insert(bound.name.clone());
                    }
                }
                Stmt::If { body, orelse, .. }
                | Stmt::For { body, orelse, .. }
                | Stmt::While { body, orelse, .. } => {
                    names.add_imports(body);
                    names.add_imports(orelse);
                }
                Stmt::With { body, .. } => names.add_imports(body),
                Stmt::Try {
                    body,
                    handlers,
                    orelse,
                    finalbody,
                    ..
                } => {
                    names.add_imports(body);
                    for handler in handlers {
                        names.add_imports(&handler.body);
                    }
                    names.add_imports(orelse);
                    names.add_imports(finalbody);
                }
                Stmt::Match { cases, .. } => {
                    for case in cases {
                        names.add_imports(&case.body);
                    }
                }
                _ => {}
            }
        }
    }

    /// Returns true when `function` names `warnings.warn` through these names.
    fn calls_warn(&self, function: &Expr) -> bool {
        match function {
            Expr::Name { id, .. } => self.functions.contains(id),
            Expr::Attribute {
                value, attribute, ..
            } => {
                attribute.name == "warn"
                    && matches!(value.as_ref(), Expr::Name { id, .. } if self.modules.contains(id))
            }
            _ => false,
        }
    }
}

/// Returns the `stacklevel` a call of `warn` gives: its third positional argument or the
/// keyword of that name.
pub(crate) fn stacklevel<'call>(
    arguments: &'call [Expr],
    keywords: &'call [Keyword],
) -> Option<&'call Expr> {
    keywords
        .iter()
        .find(|keyword| {
            keyword
                .name
                .as_ref()
                .is_some_and(|name| name.name == "stacklevel")
        })
        .map(|keyword| &keyword.value)
        .or_else(|| {
            arguments
                .get(2)
                .filter(|argument| !matches!(argument, Expr::Starred { .. }))
        })
}

/// Returns the value of a constant `int`, such as a `stacklevel` of 2.
pub(crate) fn constant_int(value: &Expr) -> Option<i64> {
    match value {
        Expr::Constant {
            value: Constant::Int(digits),
            ..
        } => digits.parse().ok(),
        _ => None,
    }
}

/// Gives each function of `body` that warns for its caller the parameter of its caller's
/// place, in the module, in classes and in other functions.
pub(crate) fn expand(body: &mut [Stmt]) {
    let names = WarnNames::default().with(body);
    expand_in(body, &names);
}

fn expand_in(body: &mut [Stmt], names: &WarnNames) {
    for statement in body {
        match statement {
            Stmt::FunctionDef {
                parameters,
                body,
                span,
                ..
            } => {
                let own = names.with(body);
                if warns_for_caller(body, &own) {
                    add_caller_place(parameters, *span);
                }
                expand_in(body, &own);
            }
            Stmt::ClassDef { body, .. } | Stmt::With { body, .. } => expand_in(body, names),
            Stmt::If { body, orelse, .. }
            | Stmt::For { body, orelse, .. }
            | Stmt::While { body, orelse, .. } => {
                expand_in(body, names);
                expand_in(orelse, names);
            }
            Stmt::Try {
                body,
                handlers,
                orelse,
                finalbody,
                ..
            } => {
                expand_in(body, names);
                for handler in handlers {
                    expand_in(&mut handler.body, names);
                }
                expand_in(orelse, names);
                expand_in(finalbody, names);
            }
            Stmt::Match { cases, .. } => {
                for case in cases {
                    expand_in(&mut case.body, names);
                }
            }
            _ => {}
        }
    }
}

/// Returns true when `body`, outside its definitions, calls `warnings.warn` with the constant
/// `stacklevel=2`.
fn warns_for_caller(body: &[Stmt], names: &WarnNames) -> bool {
    let mut found = false;
    for statement in body {
        super::visit::visit_statement(statement, &mut |expression| {
            if let Expr::Call {
                function,
                arguments,
                keywords,
                ..
            } = expression
                && names.calls_warn(function)
                && stacklevel(arguments, keywords).and_then(constant_int) == Some(2)
            {
                found = true;
            }
        });
    }
    found
}

/// Adds the keyword-only parameter `<caller place>: str = _typy.caller_place()`, before
/// `**kwargs` if the function has it.
fn add_caller_place(parameters: &mut Vec<Parameter>, span: Span) {
    let name = |id: &str| Expr::Name {
        id: id.to_owned(),
        span,
    };
    let default = Expr::Call {
        function: Box::new(Expr::Attribute {
            value: Box::new(name("_typy")),
            attribute: Identifier {
                name: "caller_place".to_owned(),
                span,
            },
            span,
        }),
        arguments: Vec::new(),
        keywords: Vec::new(),
        span,
    };
    let parameter = Parameter {
        name: Identifier {
            name: CALLER_PLACE_PARAMETER.to_owned(),
            span,
        },
        annotation: Some(name("str")),
        default: Some(default),
        kind: ParameterKind::KeywordOnly,
        span,
    };
    let at = parameters
        .iter()
        .position(|each| each.kind == ParameterKind::VarKeyword)
        .unwrap_or(parameters.len());
    parameters.insert(at, parameter);
}
