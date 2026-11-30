//! Reads the methods and class variables of a structure or union class: each becomes a module
//! function or variable under a hidden name, `<structure N> name`, which a read or a call
//! through the class or its objects reaches (FFI-11).

use typy_diagnostics::{Diagnostic, DiagnosticCode, Diagnostics, RuleId, Span};
use typy_source::syntax::{Expr, Stmt};

use super::structure::{hidden_name, planned};
use crate::ctypes::{MemberKind, StructureClass, StructureMember};

/// The special methods a structure class may define, which `repr`, `str` and a call of the
/// class call.
const SPECIAL: [&str; 3] = ["__init__", "__repr__", "__str__"];

/// What a structure class body defines besides its layout.
pub(super) struct Members {
    /// Each method, property and class variable, in order.
    pub(super) table: Vec<StructureMember>,
    /// The module statements that define them under their hidden names.
    pub(super) statements: Vec<Stmt>,
}

/// Returns what the decorator of a method makes of it, or `None` for a decorator a structure
/// class does not take.
fn decorated(decorators: &[Expr], name: &str) -> Option<MemberKind> {
    match decorators {
        [] => Some(MemberKind::Method),
        [Expr::Name { id, .. }] if id == "staticmethod" => Some(MemberKind::Static),
        [Expr::Name { id, .. }] if id == "classmethod" => Some(MemberKind::Class),
        [Expr::Name { id, .. }] if id == "property" => Some(MemberKind::Property { setter: false }),
        [
            Expr::Attribute {
                value, attribute, ..
            },
        ] if attribute.name == "setter"
            && matches!(value.as_ref(), Expr::Name { id, .. } if id == name) =>
        {
            Some(MemberKind::Property { setter: true })
        }
        _ => None,
    }
}

/// Returns the annotation of the first parameter of a member of kind `kind` of class `id`: the
/// class's objects for a method or a property, the class itself for a class method.
fn first_annotation(id: u32, kind: MemberKind, span: Span) -> Option<Expr> {
    let class = Expr::Name {
        id: hidden_name(id),
        span,
    };
    match kind {
        MemberKind::Method | MemberKind::Property { .. } => Some(class),
        MemberKind::Class => Some(Expr::Subscript {
            value: Box::new(Expr::Name {
                id: "type".to_owned(),
                span,
            }),
            index: Box::new(class),
            span,
        }),
        MemberKind::Static | MemberKind::Variable => None,
    }
}

/// Returns the error for a form of a structure class body TyPy refuses with `message`.
fn refused(span: Span, message: String, help: &str) -> Diagnostic {
    Diagnostic::new(DiagnosticCode::error(430), span, message)
        .with_rule(RuleId::FFI_11)
        .with_help(help.to_owned())
}

/// Returns the members `statements` of the class body of `class`, numbered `id`, define, after
/// reporting each statement a structure class body does not take.
pub(super) fn members(
    (id, base): (u32, Option<&StructureClass>),
    statements: &[&Stmt],
    diagnostics: &mut Diagnostics,
) -> Members {
    let mut members = Members {
        table: Vec::new(),
        statements: Vec::new(),
    };
    for statement in statements {
        let Some((name, kind, span)) = member_of(statement, diagnostics) else {
            continue;
        };
        if name.starts_with("__") && name.ends_with("__") && !SPECIAL.contains(&name.as_str()) {
            diagnostics.push(planned(
                span,
                &format!("the special method `{name}` of a structure class"),
            ));
            continue;
        }
        if base.and_then(|base| base.member(&name)).is_some() {
            diagnostics.push(planned(
                span,
                &format!("`{name}` defined again in a class derived from a structure"),
            ));
            continue;
        }
        if let MemberKind::Property { setter: true } = kind {
            let getter = members.table.iter_mut().find(|member| {
                member.name == name && member.kind == (MemberKind::Property { setter: false })
            });
            let Some(getter) = getter else {
                diagnostics.push(refused(
                    span,
                    format!("the setter of `{name}` comes before its property"),
                    "define the property with `@property` first",
                ));
                continue;
            };
            getter.kind = kind;
        } else if members.table.iter().any(|member| member.name == name) {
            diagnostics.push(planned(
                span,
                &format!("`{name}` defined twice in a structure class"),
            ));
            continue;
        } else {
            members.table.push(StructureMember {
                name: name.clone(),
                kind,
            });
        }
        members
            .statements
            .push(hidden_statement(statement, (id, &name, kind)));
    }
    members
}

/// Returns the name, kind and place of the member `statement` defines, or `None` after
/// reporting a statement that defines none.
fn member_of(
    statement: &Stmt,
    diagnostics: &mut Diagnostics,
) -> Option<(String, MemberKind, Span)> {
    match statement {
        Stmt::FunctionDef {
            name,
            decorators,
            parameters,
            span,
            ..
        } => {
            let Some(kind) = decorated(decorators, &name.name) else {
                diagnostics.push(planned(
                    *span,
                    "a decorator other than `staticmethod`, `classmethod`, `property` and a \
                     property's `setter` on a method of a structure class",
                ));
                return None;
            };
            if kind != MemberKind::Static && parameters.is_empty() {
                diagnostics.push(refused(
                    *span,
                    format!("the method `{}` takes no object or class first", name.name),
                    "name the object first, as `self`, or the class, as `cls`",
                ));
                return None;
            }
            Some((name.name.clone(), kind, *span))
        }
        Stmt::Assign { targets, span, .. } if let [Expr::Name { id, .. }] = targets.as_slice() => {
            Some((id.clone(), MemberKind::Variable, *span))
        }
        Stmt::AnnAssign {
            target: Expr::Name { id, .. },
            value: Some(_),
            span,
            ..
        } => Some((id.clone(), MemberKind::Variable, *span)),
        other => {
            diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(201),
                    other.span(),
                    "a statement other than a `def` or an assignment to one name in a \
                     structure class body is planned for TyPy 1.0 (CLS-54)",
                )
                .with_rule(RuleId::CLS_54),
            );
            None
        }
    }
}

/// Returns the module statement that defines the member `name` of kind `kind` of class `id`:
/// the method under its hidden name, with its first parameter annotated as the class's objects
/// or the class, or the class variable's assignment to its hidden name.
fn hidden_statement(statement: &Stmt, (id, name, kind): (u32, &str, MemberKind)) -> Stmt {
    let mut hidden = statement.clone();
    // A property's setter is a function of its own, beside the getter.
    let suffix = if kind == (MemberKind::Property { setter: true }) {
        "="
    } else {
        ""
    };
    let hidden_name = format!("{}{suffix}", StructureClass::member_name(id, name));
    match &mut hidden {
        Stmt::FunctionDef {
            name: defined,
            parameters,
            decorators,
            span,
            ..
        } => {
            defined.name = hidden_name;
            decorators.clear();
            if let (Some(first), Some(annotation)) =
                (parameters.first_mut(), first_annotation(id, kind, *span))
            {
                first.annotation = Some(annotation);
            }
        }
        // `member_of` takes an assignment to one name only.
        Stmt::Assign { targets, span, .. } => {
            *targets = vec![Expr::Name {
                id: hidden_name,
                span: *span,
            }];
        }
        Stmt::AnnAssign {
            target, annotation, ..
        } => {
            *target = Expr::Name {
                id: hidden_name,
                span: target.span(),
            };
            // `ClassVar[T]` of a class body is `T` at module level.
            if let Expr::Subscript { value, index, .. } = annotation
                && (matches!(value.as_ref(), Expr::Name { id, .. } if id == "ClassVar")
                    || matches!(value.as_ref(),
                        Expr::Attribute { attribute, .. } if attribute.name == "ClassVar"))
            {
                *annotation = index.as_ref().clone();
            }
        }
        _ => {}
    }
    hidden
}
