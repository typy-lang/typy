//! Checks what a program reads of a library value: `_name`, and a C function its declarations
//! declare, read as a value, which is a hidden function of the module that makes the call, as
//! a `Callable` of the types its context expects or that its `argtypes` take (FFI-09,
//! ADR-0164).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Identifier};

use super::BodyChecker;
use super::builtin_value::Called;
use crate::ctypes::{CData, CType};
use crate::typed::{CDataExpr, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Checks `library.attribute` read as a value: `_name`, the name the declaration gives or
    /// `None`, or a C function of the library as a `Callable`.
    pub(super) fn library_attribute(
        &mut self,
        object: TypedExpr,
        attribute: &Identifier,
        span: Span,
    ) -> TypedExpr {
        if attribute.name == "_name" {
            return Self::typed(
                TypedExprKind::CData(CDataExpr::LibraryName(Box::new(object))),
                Type::optional(Type::Str),
                span,
            );
        }
        if matches!(
            attribute.name.as_str(),
            "_handle" | "_func_flags_" | "_FuncPtr"
        ) {
            return self.error(planned(attribute, "of a library"), span);
        }
        let Type::ForeignLibrary(Some(library)) = object.ty else {
            let what = "read as a value through a `ctypes.CDLL` value";
            return self.error(planned(attribute, what), span);
        };
        let whole = self
            .program
            .foreign
            .declared(library, &attribute.name)
            .is_some_and(|declared| declared.parameters.is_some() && declared.result.is_some());
        let value = if whole {
            match self.declared_call(library, &attribute.name, span) {
                Ok((_, _, parameters, result)) => self.foreign_function_value(
                    (library, attribute),
                    &parameters,
                    result.as_ref(),
                    span,
                ),
                Err(refused) => self.error(*refused, span),
            }
        } else {
            let (_, variable) = self
                .program
                .foreign
                .site(library)
                .cloned()
                .unwrap_or_default();
            self.error(
                Diagnostic::new(
                    DiagnosticCode::error(430),
                    span,
                    format!(
                        "`{variable}.{}` is read without both its `argtypes` and its `restype`",
                        attribute.name
                    ),
                )
                .with_rule(RuleId::FFI_02)
                .with_help("assign `argtypes` and `restype` at module level before the first use"),
                span,
            )
        };
        Self::after_receiver(object, value)
    }

    /// Returns E0201 for `library.function.argtypes`, `restype` or `errcheck` read outside the
    /// declarations, which is planned for 1.0 (FFI-16); `None` for any other read.
    pub(super) fn declaration_read(
        &mut self,
        value: &Expr,
        attribute: &Identifier,
        span: Span,
    ) -> Option<TypedExpr> {
        if !matches!(attribute.name.as_str(), "argtypes" | "restype" | "errcheck") {
            return None;
        }
        let Expr::Attribute { value: library, .. } = value else {
            return None;
        };
        if !self.reads_library(library) {
            return None;
        }
        let what = "of a C function read as a value";
        Some(self.error(planned(attribute, what), span))
    }

    /// Reports `library.function.argtypes = ...`, `restype` or `errcheck` assigned other than
    /// by the declarations at module level, and returns true then (FFI-02).
    pub(super) fn declaration_target(&mut self, value: &Expr, attribute: &Identifier) -> bool {
        if !matches!(attribute.name.as_str(), "argtypes" | "restype" | "errcheck") {
            return false;
        }
        let Expr::Attribute { value: library, .. } = value else {
            return false;
        };
        if !self.reads_library(library) {
            return false;
        }
        self.diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(430),
                attribute.span,
                format!(
                    "`{}` of a C function is declared at module level, through the variable the \
                     library is bound to",
                    attribute.name
                ),
            )
            .with_rule(RuleId::FFI_02)
            .with_help("move the assignment to module level, after the library's declaration"),
        );
        true
    }

    /// Returns true when `expression` is a name that reads a library.
    pub(super) fn reads_library(&self, expression: &Expr) -> bool {
        let Expr::Name { id, .. } = expression else {
            return false;
        };
        let ty = self.peek_type(expression).or_else(|| {
            let symbol = self.program.module_symbols.get(id)?;
            Some(self.program.symbol_type(*symbol).clone())
        });
        matches!(ty, Some(Type::ForeignLibrary(_)))
    }

    /// Returns C function `attribute` of library `library`, declared with `parameters` and
    /// `result`, read at `span`, as the value of a hidden function: of the `Callable` the
    /// context expects of the read, or else of the types its `argtypes` take, when each takes
    /// one.
    fn foreign_function_value(
        &mut self,
        (library, attribute): (u32, &Identifier),
        parameters: &[CData],
        result: Option<&CData>,
        span: Span,
    ) -> TypedExpr {
        let expected = self.expected_method.take().filter(|(at, ..)| *at == span);
        let hidden = super::foreign_call::hidden_library(library);
        let (_, variable) = self
            .program
            .foreign
            .site(library)
            .cloned()
            .unwrap_or_default();
        let written = format!("{variable}.{}", attribute.name);
        let called = Called::Foreign {
            library: &hidden,
            function: &attribute.name,
            written: &written,
        };
        if let Some((_, given, returns)) = expected {
            return self.builtin_value(called, span, &given, returns.as_ref());
        }
        let natural: Option<Vec<Type>> = parameters.iter().map(CData::value_parameter).collect();
        let Some(natural) = natural else {
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(203),
                    span,
                    format!(
                        "`{}` takes arguments of more than one type, so as a value it needs the \
                         `Callable` type its context expects",
                        attribute.name
                    ),
                )
                .with_rule(RuleId::FFI_09)
                .with_help(format!(
                    "annotate the variable with the types you call it with, such as \
                     `{name}: Callable[[int, int], int] = {written}`",
                    name = attribute.name
                )),
                span,
            );
        };
        let returns = result.map_or(Type::NoneType, CData::result_type);
        self.builtin_value(called, span, &natural, Some(&returns))
    }
}

/// Returns the error for a member of a library planned for 1.0 (FFI-16).
fn planned(attribute: &Identifier, what: &str) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::error(201),
        attribute.span,
        format!(
            "`{}` {what} is planned for TyPy 1.0 (FFI-16)",
            attribute.name
        ),
    )
    .with_rule(RuleId::FFI_16)
}

impl CData {
    /// Returns the one type the C function value of a parameter of this type takes, or
    /// `None` when its `ctypes` type takes values of more than one: `c_bool`, `c_void_p`,
    /// pointers and arrays.
    #[must_use]
    pub(crate) fn value_parameter(&self) -> Option<Type> {
        match self {
            Self::Scalar(CType::Float | CType::Double) => Some(Type::Float),
            Self::Scalar(CType::Bool | CType::VoidPointer) | Self::Pointer(_) | Self::Array(..) => {
                None
            }
            Self::Scalar(CType::CharPointer) => Some(Type::optional(Type::Bytes)),
            Self::Scalar(CType::WideCharPointer) => Some(Type::optional(Type::Str)),
            Self::Scalar(CType::Char) => Some(Type::Bytes),
            Self::Scalar(CType::WideChar) => Some(Type::Str),
            Self::Scalar(_) => Some(Type::Int),
            Self::Structure(_) => Some(Type::CData(self.clone())),
            // A function pointer takes one of its prototype, or `None` (FFI-06).
            Self::Function(_) => Some(Type::optional(Type::CData(self.clone()))),
        }
    }
}
