//! Checks class definitions against the feature table: a class at the top of the module, with
//! `object` or no base, holds attribute annotations and methods (CLS-01).

use typy_diagnostics::{RuleId, Span};
use typy_source::syntax::{Constant, Expr, Stmt};

use super::feature::planned;
use super::{Place, Walker};

/// The parts of a `class` statement the subset checks.
pub(super) struct ClassParts<'tree> {
    pub(super) bases: &'tree [Expr],
    pub(super) keywords: &'tree [typy_source::syntax::Keyword],
    pub(super) body: &'tree [Stmt],
    pub(super) decorators: &'tree [Expr],
    pub(super) type_parameters: &'tree [typy_source::syntax::TypeParameter],
    pub(super) span: Span,
}

impl Walker {
    pub(super) fn class(&mut self, class: &ClassParts<'_>, place: Place) {
        if place != Place::ModuleTop {
            self.report(
                class.span,
                planned(
                    "classes defined inside functions, classes or blocks",
                    "1.0",
                    RuleId::CLS_55,
                ),
            );
        }
        // `@dataclass` is taken off the class before this walk (CLS-05). Another class
        // decorator that returns the class it is given is planned (CLS-38); one that may
        // return anything else changes the class, which TyPy excludes (SRS 6.1).
        if let Some(decorator) = class.decorators.first() {
            self.report(
                decorator.span(),
                planned(
                    "class decorators other than `@dataclass`",
                    "1.0",
                    RuleId::CLS_38,
                ),
            );
        }
        if !class.type_parameters.is_empty() {
            self.type_parameters(class.type_parameters);
        }
        // One base is resolved with the other classes, which reports one that is not
        // `object`, an exception class or a class of the program (CLS-03, CLS-04).
        match class.bases {
            [] | [_] => {}
            [_, second, ..] => self.report(
                second.span(),
                planned("classes with several bases", "2.0", RuleId::CLS_59),
            ),
        }
        // `total` says whether a `TypedDict` class's keys are required, which the checker reads
        // (TYP-32); any other keyword is planned.
        let others = class.keywords.iter().any(|keyword| {
            keyword
                .name
                .as_ref()
                .is_none_or(|name| name.name != "total")
        });
        if others {
            self.report(
                class.span,
                planned("class keywords such as `metaclass`", "2.0", RuleId::CLS_63),
            );
        }
        for statement in class.body {
            self.class_statement(statement);
        }
    }

    fn class_statement(&mut self, statement: &Stmt) {
        match statement {
            Stmt::FunctionDef { .. } | Stmt::TypeAlias { .. } => {
                self.statement(statement, Place::Class);
            }
            // A name declared with or without a value, and a value given to one name, which
            // the checker reads as a class variable or the default of an attribute (CLS-11).
            Stmt::AnnAssign {
                target: Expr::Name { .. },
                annotation,
                value,
                ..
            } => {
                self.annotation(annotation);
                if let Some(value) = value {
                    self.expression(value);
                }
            }
            Stmt::Assign { targets, value, .. }
                if matches!(targets.as_slice(), [Expr::Name { .. }]) =>
            {
                self.expression(value);
            }
            Stmt::AnnAssign { span, .. } | Stmt::Assign { span, .. } => {
                self.report(
                    *span,
                    planned(
                        "assignments in a class body to anything but one name",
                        "1.0",
                        RuleId::CLS_54,
                    ),
                );
            }
            Stmt::Expr {
                value:
                    Expr::Constant {
                        value: Constant::Str(_),
                        ..
                    },
                ..
            }
            | Stmt::Pass { .. } => {}
            other => self.report(
                other.span(),
                planned(
                    "statements other than attribute annotations and methods in a class body",
                    "1.0",
                    RuleId::CLS_54,
                ),
            ),
        }
    }
}
