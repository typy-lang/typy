//! The place of a call, where `warnings.warn` reports a warning: the module's file as a
//! traceback writes it, the line, the module's name and the line's text without its
//! indentation, joined with NUL characters into one `str` constant (LIB-38, ADR-0156).

use std::collections::BTreeMap;
use std::sync::Arc;

use typy_diagnostics::{Diagnostic, DiagnosticCode, Diagnostics, FileId, RuleId, Span};
use typy_source::syntax::{Expr, Keyword};

use super::{BodyChecker, Program};
use crate::check::{CALLER_PLACE_PARAMETER, constant_int, stacklevel};
use crate::exception::{BuiltinException, ExceptionClass};
use crate::typed::{FunctionId, TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

/// The default a standard library function's parameter takes for the place of each call
/// that leaves it out, written `_typy.caller_place()` in its source.
pub(crate) const CALLER_PLACE: &str = "<caller place>";

/// The source files of the program, by their IDs, which give a place its line's text.
pub(crate) type Sources = Arc<BTreeMap<FileId, typy_source::SourceFile>>;

impl Program {
    /// Reports each warning category of a program that imports `warnings` that `warn` could
    /// not make from a message: one with an `__init__` or attributes of its own, which
    /// `_typy.warning` neither runs nor gives, until a class held as a value can be called
    /// (CLS-39).
    pub(crate) fn refuse_unmade_warnings(&self, diagnostics: &mut Diagnostics) {
        if !self.loaded.contains("warnings") {
            return;
        }
        let warning = ExceptionClass::Builtin(BuiltinException::Warning);
        for info in &self.classes {
            let category = info
                .exception
                .as_ref()
                .is_some_and(|exception| exception.derives_from(&warning));
            if !category || (info.init.is_none() && info.attributes.is_empty()) {
                continue;
            }
            diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(201),
                    info.span,
                    format!(
                        "the warning category `{}` has an `__init__` or attributes of its own, \
                         which `warnings.warn` does not give a warning it makes from a message; \
                         such a category is planned for TyPy 0.14 (CLS-39)",
                        info.name
                    ),
                )
                .with_rule(RuleId::CLS_39),
            );
        }
    }

    /// Returns the text of the place `span` starts at, in the module being checked.
    pub(crate) fn place_text(&self, span: Span) -> String {
        let Some(file) = self.sources.get(&span.file()) else {
            return format!("\0{}\0{}\0", 0, self.module);
        };
        let line = file.position(span.start()).line;
        let text = file.lines().line_text(file.text(), line).trim();
        format!("{}\0{line}\0{}\0{text}", file.path(), self.module)
    }
}

impl BodyChecker<'_> {
    /// Returns the place `span` starts at as a `str` constant.
    pub(super) fn place(&self, span: Span) -> TypedExpr {
        Self::typed(
            TypedExprKind::Constant(TypedConstant::Str(self.program.place_text(span))),
            Type::Str,
            span,
        )
    }
}

impl BodyChecker<'_> {
    /// Returns the place a call of `function` gives the `_place` of `warnings.warn` when it is
    /// not the call's own: with `stacklevel=2`, the place of the call of the function the call
    /// is in, or at module level the place CPython names for the program's floor. Returns
    /// `None` for any other call, and the error of a `stacklevel` or a `skip_file_prefixes`
    /// that is planned (LIB-38, LIB-50).
    pub(super) fn warn_place(
        &mut self,
        function: FunctionId,
        arguments: &[Expr],
        keywords: &[Keyword],
    ) -> Result<Option<TypedExpr>, TypedExpr> {
        let warn = self
            .program
            .scopes
            .get("warnings")
            .and_then(|scope| scope.function_ids.get("warn"));
        if warn != Some(&function) {
            return Ok(None);
        }
        if let Some(keyword) = keywords.iter().find(|keyword| {
            keyword
                .name
                .as_ref()
                .is_some_and(|name| name.name == "skip_file_prefixes")
        }) {
            return Err(self.planned_place("`skip_file_prefixes` of `warnings.warn`", keyword.span));
        }
        let Some(level) = stacklevel(arguments, keywords) else {
            return Ok(None);
        };
        match constant_int(level) {
            Some(level) if level <= 1 => Ok(None),
            Some(2) => self.caller_place(level.span()).map(Some),
            _ => Err(self.planned_place(
                "a `stacklevel` of `warnings.warn` other than 1 or 2, or one computed when the \
                 program runs,",
                level.span(),
            )),
        }
    }

    /// Returns the place of the call of the function the code being checked is in, which its
    /// parameter `<caller place>` holds, or the place CPython names at module level: `sys`,
    /// line 1, for the Python floor 3.12, and `<sys>`, line 0, from 3.13.
    fn caller_place(&mut self, span: Span) -> Result<TypedExpr, TypedExpr> {
        if let Some(symbol) = self.locals.get(CALLER_PLACE_PARAMETER).copied() {
            return Ok(Self::typed(TypedExprKind::Local(symbol), Type::Str, span));
        }
        if !self.in_function() {
            let (file, line) = if self.program.floor >= 13 {
                ("<sys>", "0")
            } else {
                ("sys", "1")
            };
            let text = [file, line, "sys", ""].join("\0");
            return Ok(Self::typed(
                TypedExprKind::Constant(TypedConstant::Str(text)),
                Type::Str,
                span,
            ));
        }
        Err(self.planned_place(
            "`stacklevel=2` of a `warnings.warn` call in a `lambda`, or reached through a name \
             other than an import of `warnings` gives,",
            span,
        ))
    }

    /// Returns the error of a form of `warnings.warn` that is planned (LIB-50).
    fn planned_place(&mut self, what: &str, span: Span) -> TypedExpr {
        self.error(
            Diagnostic::new(
                DiagnosticCode::error(201),
                span,
                format!("{what} is planned for TyPy 1.0 (LIB-50)"),
            )
            .with_rule(RuleId::LIB_50),
            span,
        )
    }
}

impl BodyChecker<'_> {
    /// Returns E0201 when `function`, named `name`, takes the place of its call, as
    /// `warnings.warn` and a function that warns for its caller do: a call through a value is
    /// not known when the program is compiled, so its place is not either (LIB-50).
    pub(super) fn refused_placed_value(
        &mut self,
        function: FunctionId,
        name: &str,
        span: Span,
    ) -> Option<TypedExpr> {
        let placed = self.program.signatures[function.0 as usize]
            .parameters
            .iter()
            .any(|parameter| parameter.default_call.as_deref() == Some(CALLER_PLACE));
        if !placed {
            return None;
        }
        Some(self.planned_place(
            &format!("`{name}`, which takes the place of its call, read as a value,"),
            span,
        ))
    }
}
