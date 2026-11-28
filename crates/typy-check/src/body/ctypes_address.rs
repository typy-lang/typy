//! Checks the functions of `ctypes` that work with addresses: `byref` as a value, `cast`,
//! `addressof` and `create_string_buffer`, each taking what CPython's takes without raising
//! (FFI-10).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Keyword};

use super::BodyChecker;
use crate::ctypes::{CData, CType};
use crate::typed::{CDataExpr, TypedExpr, TypedExprKind};
use crate::types::Type;

/// Returns the error for a `ctypes` call given what its function does not take, as CPython's
/// `TypeError` or `ctypes.ArgumentError`.
fn mismatch(span: Span, message: String) -> Diagnostic {
    Diagnostic::new(DiagnosticCode::error(404), span, message).with_rule(RuleId::FFI_10)
}

/// Returns whether a value of class `class` stands for an address `cast` reads: a pointer, an
/// array, or a `c_void_p`, `c_char_p` or `c_wchar_p`.
fn holds_address(class: &CData) -> bool {
    matches!(
        class,
        CData::Pointer(_)
            | CData::Array(..)
            | CData::Scalar(CType::VoidPointer | CType::CharPointer | CType::WideCharPointer)
    )
}

/// Returns whether `ty`, the type of `cast`'s first argument, is one `ctypes` reads as an
/// address: such a `ctypes` object or `byref` of one, `bytes`, an `int`, or `None`, each also
/// optional.
fn castable(ty: &Type) -> bool {
    match ty {
        Type::CData(class) => holds_address(class),
        Type::CtypesReference(_) | Type::Bytes | Type::Int | Type::Bool | Type::NoneType => true,
        Type::Optional(held) => {
            matches!(held.as_ref(), Type::Bytes | Type::Int)
                || matches!(held.as_ref(), Type::CData(class) if holds_address(class))
        }
        _ => false,
    }
}

impl BodyChecker<'_> {
    /// Returns the arguments of a call of the `ctypes` function `name`, whose parameters are
    /// `parameters` and whose first `required` must be given, each by position or by its
    /// name; or the error, after checking every argument.
    fn bound_arguments<'call>(
        &mut self,
        (name, parameters, required): (&str, &[&str], usize),
        arguments: &'call [Expr],
        keywords: &'call [Keyword],
        span: Span,
    ) -> Result<Vec<Option<&'call Expr>>, TypedExpr> {
        let mut bound: Vec<Option<&Expr>> = vec![None; parameters.len()];
        let mut fault = None;
        if arguments.len() > parameters.len() {
            fault = Some(format!(
                "`ctypes.{name}` takes at most {} arguments, and {} are given",
                parameters.len(),
                arguments.len()
            ));
        }
        for (slot, argument) in bound.iter_mut().zip(arguments) {
            *slot = Some(argument);
        }
        for keyword in keywords {
            let given = keyword
                .name
                .as_ref()
                .map_or("**", |identifier| identifier.name.as_str());
            match parameters.iter().position(|parameter| *parameter == given) {
                Some(position) if bound[position].is_none() => {
                    bound[position] = Some(&keyword.value);
                }
                Some(_) => fault = Some(format!("`ctypes.{name}` is given `{given}` twice")),
                None => fault = Some(format!("`ctypes.{name}` has no parameter `{given}`")),
            }
        }
        if let Some(missing) = bound[..required].iter().position(Option::is_none) {
            fault = Some(format!(
                "`ctypes.{name}` needs its argument `{}`",
                parameters[missing]
            ));
        }
        let Some(message) = fault else {
            return Ok(bound);
        };
        for argument in arguments
            .iter()
            .chain(keywords.iter().map(|keyword| &keyword.value))
        {
            self.expression(argument);
        }
        Err(self.error(mismatch(span, message), span))
    }

    /// Checks `ctypes.byref(object)` or `ctypes.byref(object, offset)` as a value: a
    /// `CArgObject` of the object's address, which a C function takes as a pointer.
    pub(super) fn reference_value(
        &mut self,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let parts = if keywords.is_empty() {
            match arguments {
                [object] => Some((object, None)),
                [object, offset] => Some((object, Some(offset))),
                _ => None,
            }
        } else {
            None
        };
        let Some((object, offset)) = parts else {
            for argument in arguments
                .iter()
                .chain(keywords.iter().map(|keyword| &keyword.value))
            {
                self.expression(argument);
            }
            let message =
                "`ctypes.byref` takes an object and an offset, by position only".to_owned();
            return self.error(mismatch(span, message), span);
        };
        let object = self.expression(object);
        let offset = offset.map(|offset| {
            let offset = self.expression(offset);
            Box::new(self.expected(offset, &Type::Int, "the offset of `ctypes.byref`"))
        });
        let Type::CData(class) = object.ty.clone() else {
            if object.ty.has_error() {
                return object;
            }
            let message = format!(
                "`ctypes.byref` takes a `ctypes` object, and {} is given",
                object.ty.with_article()
            );
            return self.error(mismatch(object.span, message), span);
        };
        Self::typed(
            TypedExprKind::CData(CDataExpr::ReferenceValue {
                object: Box::new(object),
                offset,
            }),
            Type::CtypesReference(Box::new(class)),
            span,
        )
    }

    /// Checks `ctypes.cast(obj, typ)`: a new object of `typ`, a pointer class, `c_void_p`,
    /// `c_char_p` or `c_wchar_p`, over the address `obj` stands for.
    pub(super) fn ctypes_cast(
        &mut self,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let bound =
            match self.bound_arguments(("cast", &["obj", "typ"], 2), arguments, keywords, span) {
                Ok(bound) => bound,
                Err(error) => return error,
            };
        let (Some(object), Some(class)) = (bound[0], bound[1]) else {
            unreachable!("both arguments are required")
        };
        let object = self.expression(object);
        let class = self.expression_or_class(class);
        if object.ty.has_error() || class.ty.has_error() {
            return Self::typed(
                TypedExprKind::Constant(crate::typed::TypedConstant::None),
                Type::Error,
                span,
            );
        }
        let target = match &class.ty {
            Type::CDataClass(target)
                if holds_address(target) && !matches!(target, CData::Array(..)) =>
            {
                target.clone()
            }
            other => {
                let message = format!(
                    "`ctypes.cast` casts to a pointer class, `c_void_p`, `c_char_p` or \
                     `c_wchar_p`, and {} is given",
                    other.with_article()
                );
                return self.error(mismatch(class.span, message), span);
            }
        };
        if !castable(&object.ty) {
            let message = format!(
                "`ctypes.cast` takes a pointer, an array, a `c_void_p`, `c_char_p` or \
                 `c_wchar_p`, `byref` of an object, `bytes`, an `int` or `None`, and {} is given",
                object.ty.with_article()
            );
            return self.error(mismatch(object.span, message), span);
        }
        Self::typed(
            TypedExprKind::CData(CDataExpr::Cast {
                object: Box::new(object),
                class: Box::new(class),
            }),
            Type::CData(target),
            span,
        )
    }

    /// Checks `ctypes.addressof(obj)`: the address of a `ctypes` object's buffer, an `int`.
    pub(super) fn ctypes_address(
        &mut self,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let ([object], []) = (arguments, keywords) else {
            for argument in arguments
                .iter()
                .chain(keywords.iter().map(|keyword| &keyword.value))
            {
                self.expression(argument);
            }
            let message = "`ctypes.addressof` takes one object, by position".to_owned();
            return self.error(mismatch(span, message), span);
        };
        let object = self.expression(object);
        match &object.ty {
            Type::CData(_) => Self::typed(
                TypedExprKind::CData(CDataExpr::Address(Box::new(object))),
                Type::Int,
                span,
            ),
            Type::Error => object,
            other => {
                let message = format!(
                    "`ctypes.addressof` takes a `ctypes` object, and {} is given",
                    other.with_article()
                );
                self.error(mismatch(object.span, message), span)
            }
        }
    }

    /// Checks `ctypes.create_string_buffer(init, size=None)`: an array of `c_char` of `init`
    /// zero bytes for an `int`, or holding `init`, `bytes`, in `size` bytes or one more than
    /// it has.
    pub(super) fn string_buffer(
        &mut self,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        let parameters = ("create_string_buffer", &["init", "size"][..], 1);
        let bound = match self.bound_arguments(parameters, arguments, keywords, span) {
            Ok(bound) => bound,
            Err(error) => return error,
        };
        let Some(init) = bound[0] else {
            unreachable!("`init` is required")
        };
        let init = self.expression(init);
        let size = bound[1].map(|size| self.expression(size));
        let ty = Type::CData(CData::Array(Box::new(CData::Scalar(CType::Char)), None));
        match &init.ty {
            Type::Bytes => {}
            // An `int` gives the size, and CPython reads no `size` then.
            Type::Int | Type::Bool => {
                return Self::typed(
                    TypedExprKind::CData(CDataExpr::StringBuffer {
                        init: Box::new(init),
                        size: size.map(Box::new),
                    }),
                    ty,
                    span,
                );
            }
            Type::Error => return init,
            other => {
                let message = format!(
                    "`ctypes.create_string_buffer` takes `bytes` or an `int`, and {} is given",
                    other.with_article()
                );
                return self.error(mismatch(init.span, message), span);
            }
        }
        let size = size.map(|size| {
            let fits = size.ty.has_error()
                || matches!(size.ty, Type::Int | Type::Bool | Type::NoneType)
                || size.ty == Type::Optional(Box::new(Type::Int));
            if !fits {
                let message = format!(
                    "the `size` of `ctypes.create_string_buffer` is an `int` or `None`, and {} \
                     is given",
                    size.ty.with_article()
                );
                self.diagnostics.push(mismatch(size.span, message));
            }
            Box::new(size)
        });
        Self::typed(
            TypedExprKind::CData(CDataExpr::StringBuffer {
                init: Box::new(init),
                size,
            }),
            ty,
            span,
        )
    }
}
