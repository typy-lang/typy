//! Checks calls of exception classes and `raise` statements (SMT-06, EXC-07, EXC-12,
//! ADR-0013).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Constant, ExceptHandler, Expr, Keyword, Stmt, WithItem};

use super::BodyChecker;
use super::flow::{Fact, meet};
use crate::exception::{BuiltinException, ExceptionClass};
use crate::typed::{
    RaiseCause, SymbolKind, TypedConstant, TypedExpr, TypedExprKind, TypedHandler, TypedStmt,
    WithProtocol,
};
use crate::types::{Type, TypeObjectOf};

impl BodyChecker<'_> {
    /// Checks a call of a built-in exception class: positional arguments of any type, which
    /// the exception keeps.
    pub(super) fn new_exception(
        &mut self,
        class: BuiltinException,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        if !class.can_be_called() {
            for argument in arguments {
                self.expression(argument);
            }
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(417),
                    span,
                    format!(
                        "`{}` cannot be called in TyPy; its five arguments are not checked",
                        class.name()
                    ),
                )
                .with_rule(RuleId::EXC_12)
                .with_help("raise `ValueError` or a class of your own, and catch this one"),
                span,
            );
        }
        self.exception_with_arguments(ExceptionClass::Builtin(class), arguments, keywords, span)
    }

    /// Checks a call of an exception class without `__init__` of the program's: positional
    /// arguments of any type, which the exception keeps, unpacked or not (EXP-22).
    pub(super) fn exception_with_arguments(
        &mut self,
        class: ExceptionClass,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        if super::call_expression::unpacking(arguments, keywords).is_some() {
            return self.exception_unpacked(class, arguments, keywords, span);
        }
        let values: Vec<TypedExpr> = arguments
            .iter()
            .map(|value| self.expression(value))
            .collect();
        if let Some(keyword) = keywords.first() {
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(404),
                    keyword.span,
                    format!("`{}` takes positional arguments only", class.name()),
                )
                .with_rule(RuleId::EXC_01),
                span,
            );
        }
        if let Some(error) = self.os_error_arguments(&class, &values, span) {
            return error;
        }
        let types: Vec<Type> = values.iter().map(|value| value.ty.clone()).collect();
        self.program.record_creation(&class, &types);
        Self::typed(
            TypedExprKind::NewException {
                class: class.clone(),
                arguments: values,
                init: None,
            },
            Type::Exception(class),
            span,
        )
    }

    /// Checks `raise`, `raise exception` and `raise exception from cause`. Nothing after it
    /// runs, so the point after it cannot be reached.
    pub(super) fn raise_statement(
        &mut self,
        exception: Option<&Expr>,
        cause: Option<&Expr>,
        span: Span,
    ) -> TypedStmt {
        let Some(exception) = exception else {
            if self.handling == 0 {
                self.diagnostics.push(
                    Diagnostic::new(
                        DiagnosticCode::error(416),
                        span,
                        "a bare `raise` is accepted only inside an `except` clause",
                    )
                    .with_rule(RuleId::EXC_07)
                    .with_help("name the exception to raise, such as `raise ValueError(...)`"),
                );
            }
            self.assigned = None;
            return TypedStmt::Raise {
                exception: None,
                cause: RaiseCause::Absent,
                span,
            };
        };
        let exception = self.exception_operand(exception, "`raise`");
        let cause = match cause {
            None => RaiseCause::Absent,
            Some(Expr::Constant {
                value: Constant::None,
                ..
            }) => RaiseCause::None,
            Some(cause) => RaiseCause::Exception(self.exception_operand(cause, "`from`")),
        };
        self.assigned = None;
        TypedStmt::Raise {
            exception: Some(exception),
            cause,
            span,
        }
    }

    /// Checks what `raise` or `from` names: an exception, or an exception class, which is
    /// called with no arguments, as CPython does.
    pub(super) fn exception_operand(&mut self, operand: &Expr, what: &str) -> TypedExpr {
        let value = self.expression(operand);
        let value = self.through_union_base(value);
        match &value.ty {
            Type::Exception(_) | Type::Error => value,
            Type::TypeObject(Some(of)) if let TypeObjectOf::Exception(class) = &**of => {
                self.called_class(class, value.span)
            }
            other => {
                let message = format!(
                    "{what} takes an exception or an exception class, and this is {}",
                    other.with_article()
                );
                self.error(
                    Diagnostic::new(DiagnosticCode::error(415), value.span, message)
                        .with_rule(RuleId::SMT_06),
                    value.span,
                )
            }
        }
    }

    /// Returns a new exception of `class`, called with no arguments, in place of the class.
    fn called_class(&mut self, class: &ExceptionClass, span: Span) -> TypedExpr {
        match class {
            ExceptionClass::Builtin(builtin) => self.new_exception(*builtin, &[], &[], span),
            ExceptionClass::Class(class) => self.new_instance(class.id, &[], &[], span),
        }
    }

    /// Checks `try` with its `except` clauses, its `else` block and its `finally` block. The
    /// body may stop at any statement, so each clause starts from what held before the body,
    /// less what the body may have set to `None`; `else` follows the body. `finally` runs on
    /// every way out, so it starts from what held before the `try`, and what it assigns holds
    /// after the `try` too.
    pub(super) fn try_statement(
        &mut self,
        body: &[Stmt],
        handlers: &[ExceptHandler],
        orelse: &[Stmt],
        finalbody: &[Stmt],
        span: Span,
    ) -> TypedStmt {
        let before = self.assigned.clone();
        let typed_body = self.block(body);
        let orelse_typed = self.block(orelse);
        let mut ends = self.assigned.take();
        let mut typed_handlers = Vec::new();
        for handler in handlers {
            self.assigned.clone_from(&before);
            self.forget_not_none(body);
            typed_handlers.push(self.handler(handler));
            ends = meet(ends, self.assigned.take());
        }
        self.assigned.clone_from(&before);
        for block in [body, orelse] {
            self.forget_not_none(block);
        }
        for handler in handlers {
            self.forget_not_none(&handler.body);
        }
        self.finally_loops.push(self.breaks.len());
        let finalbody = self.block(finalbody);
        self.finally_loops.pop();
        let after_finally = self.assigned.take();
        self.assigned = match (ends, after_finally, before) {
            // A `finally` that always raises leaves nothing after the `try` reachable.
            (_, None, _) => None,
            (Some(ends), Some(finally), Some(before)) => {
                Some(ends.union(&(&finally - &before)).copied().collect())
            }
            (ends, _, _) => ends,
        };
        TypedStmt::Try {
            body: typed_body,
            handlers: typed_handlers,
            orelse: orelse_typed,
            finalbody,
            span,
        }
    }

    /// Reports a `return`, `break` or `continue` that would leave a `finally` block, which
    /// would drop an exception on its way out (EXC-06).
    pub(super) fn check_stays_in_finally(&mut self, statement: &str, span: Span) {
        let Some(loops) = self.finally_loops.last() else {
            return;
        };
        if statement != "return" && *loops < self.breaks.len() {
            return;
        }
        self.diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(419),
                span,
                format!("`{statement}` cannot leave a `finally` block"),
            )
            .with_rule(RuleId::EXC_06)
            .with_help("move it after the `try` statement, as CPython 3.14 warns about it"),
        );
    }

    /// Checks one `except` clause. Its name is a variable of the clause alone, as CPython
    /// deletes it when the clause ends, so a variable of that name outside is unassigned after.
    fn handler(&mut self, handler: &ExceptHandler) -> TypedHandler {
        let classes = self.handler_classes(handler.class.as_ref());
        if let Some(name) = &handler.name {
            self.deletes_shared_variable(&name.name, name.span);
        }
        let bound = handler.name.as_ref().map(|name| {
            // The name holds one of the classes, as type checkers read it (TYP-14), and for a
            // generic exception class some copy of it (GEN-12).
            let ty = Type::union(
                classes
                    .iter()
                    .map(|class| {
                        class
                            .class_id()
                            .and_then(|id| self.program.copy_view(id))
                            .unwrap_or_else(|| Type::Exception(class.clone()))
                    })
                    .collect(),
            );
            let symbol =
                self.program
                    .add_symbol(&name.name, SymbolKind::Local, ty.clone(), name.span);
            self.local_order.push(symbol);
            self.types.insert(symbol, ty);
            if let Some(known) = &mut self.assigned {
                known.insert(Fact::Assigned(symbol));
            }
            let outer = self.locals.insert(name.name.clone(), symbol);
            (name.name.clone(), symbol, outer)
        });
        self.handling += 1;
        let body = self.block(&handler.body);
        self.handling -= 1;
        let name = bound.map(|(name, symbol, outer)| {
            match outer {
                Some(outer) => {
                    self.locals.insert(name, outer);
                    if let Some(known) = &mut self.assigned {
                        known.remove(&Fact::Assigned(outer));
                    }
                }
                None => {
                    self.locals.remove(&name);
                }
            }
            symbol
        });
        TypedHandler {
            classes,
            name,
            body,
            span: handler.span,
        }
    }

    /// Reports E0202 when the name of an `except` clause, which CPython deletes when the clause
    /// ends, is a variable that another function reads or assigns: one declared `global` or
    /// `nonlocal`, or one of this function outside the clause that a nested function shares.
    /// TyPy gives the clause a variable of its own, which no other function would see.
    fn deletes_shared_variable(&mut self, name: &str, span: Span) {
        let shared = if self.global_names.contains(name) {
            "is declared `global`"
        } else if self.nonlocal_names.contains_key(name) {
            "is declared `nonlocal`"
        } else if self.cell_symbol(name).is_some() {
            "is shared with a nested function"
        } else {
            return;
        };
        self.diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(202),
                span,
                format!(
                    "`{name}` {shared}, and `except ... as {name}` deletes it when the clause ends"
                ),
            )
            .with_rule(RuleId::STD_04)
            .with_help("name the exception with a variable of its own"),
        );
    }

    /// Returns the classes an `except` clause names: one, a tuple of them, or `BaseException`
    /// for a bare `except`. Anything else is E0418 (EXC-09).
    fn handler_classes(&mut self, class: Option<&Expr>) -> Vec<ExceptionClass> {
        let Some(class) = class else {
            return vec![ExceptionClass::Builtin(BuiltinException::BaseException)];
        };
        let named: Vec<&Expr> = match class {
            Expr::Tuple { elements, .. } => elements.iter().collect(),
            other => vec![other],
        };
        named
            .into_iter()
            .filter_map(|expression| {
                let value = self.expression(expression);
                if let Type::TypeObject(Some(of)) = &value.ty
                    && let TypeObjectOf::Exception(class) = of.as_ref()
                {
                    return Some(class.clone());
                }
                if value.ty == Type::Error {
                    return None;
                }
                let message = format!(
                    "an `except` clause names exception classes, and this is {}",
                    value.ty.with_article()
                );
                self.diagnostics.push(
                    Diagnostic::new(DiagnosticCode::error(418), value.span, message)
                        .with_rule(RuleId::EXC_09)
                        .with_help("name a class such as `ValueError`, or a tuple of classes"),
                );
                None
            })
            .collect()
    }

    /// Checks `assert test, message`, which raises `AssertionError(message)` when the test is
    /// false, in every build mode (SMT-04). What the test shows holds after it, as it does for
    /// an `if` whose other branch raises.
    pub(super) fn assert_statement(
        &mut self,
        test: &Expr,
        message: Option<&Expr>,
        span: Span,
    ) -> TypedStmt {
        let test = self.truth_test(test);
        let (holds, _) = self.test_facts(&test);
        let exception = self.new_exception(
            BuiltinException::AssertionError,
            message.map(std::slice::from_ref).unwrap_or_default(),
            &[],
            span,
        );
        self.add_facts(holds);
        // An `assert` whose test never holds always raises (TYP-34).
        if !super::flow::test_reach(&test, self.program.overload_look).0 {
            self.assigned = None;
        }
        TypedStmt::Assert {
            test,
            exception,
            span,
        }
    }

    /// Checks `with item, ...: body` as nested `with` statements of one item each (CST-05).
    pub(super) fn with_statement(
        &mut self,
        items: &[WithItem],
        body: &[Stmt],
        span: Span,
    ) -> Option<TypedStmt> {
        let (first, rest) = items.split_first()?;
        let manager = self.expression(&first.context);
        if manager.ty.is_file() {
            // Leaving the block closes the file, which may be `sys.stdout` (LIB-14).
            if manager.ty == Type::TextFile {
                self.program.closes_text_files = true;
            }
            let file = manager.ty.clone();
            return self.with_body(
                manager,
                WithProtocol::TextFile,
                file,
                false,
                first,
                rest,
                body,
                span,
            );
        }
        let methods = manager.ty.class_id().and_then(|class| {
            Some((
                self.program.method(class, "__enter__")?,
                self.program.method(class, "__exit__")?,
            ))
        });
        let Some((enter, exit)) = methods else {
            if !manager.ty.has_error() {
                let message = format!(
                    "`with` needs `__enter__` and `__exit__`, and {} has no such methods",
                    manager.ty.with_article()
                );
                self.diagnostics.push(
                    Diagnostic::new(DiagnosticCode::error(420), manager.span, message)
                        .with_rule(RuleId::CST_05),
                );
            }
            return None;
        };
        let entered = self.program.signatures[enter.0 as usize].returns.clone();
        let suppresses = self.program.signatures[exit.0 as usize].returns != Type::NoneType;
        self.with_body(
            manager,
            WithProtocol::Methods { enter, exit },
            entered,
            suppresses,
            first,
            rest,
            body,
            span,
        )
    }

    /// Checks the target and the body of a `with` whose manager is checked.
    #[allow(
        clippy::too_many_arguments,
        reason = "the parts of one `with` item and its body, each used once"
    )]
    fn with_body(
        &mut self,
        manager: TypedExpr,
        protocol: WithProtocol,
        entered: Type,
        suppresses: bool,
        first: &WithItem,
        rest: &[WithItem],
        body: &[Stmt],
        span: Span,
    ) -> Option<TypedStmt> {
        let binding = Self::typed(
            TypedExprKind::Constant(TypedConstant::None),
            entered.clone(),
            manager.span,
        );
        let target = match &first.target {
            Some(target) => Some(self.assign_target(target, entered, &binding)?),
            None => None,
        };
        // An exception that `__exit__` suppresses may stop the body anywhere.
        self.forget_not_none(body);
        let before = self.assigned.clone();
        let body = if rest.is_empty() {
            self.block(body)
        } else {
            vec![self.with_statement(rest, body, span)?]
        };
        if suppresses {
            self.assigned = meet(self.assigned.take(), before);
        }
        Some(TypedStmt::With {
            manager,
            protocol,
            suppresses,
            target,
            body,
            span,
        })
    }
}
