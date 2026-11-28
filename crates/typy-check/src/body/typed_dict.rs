//! Values of a class derived from `typing.TypedDict` (TYP-32, ADR-0157): made from keywords or
//! from a dict display where the class is declared, read and written by keys the class names,
//! each of its own type, and read as the `dict[str, Any]` they are held as by any other
//! operation.

use std::sync::Arc;

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Constant, Expr, Identifier, Keyword};

use super::BodyChecker;
use crate::method::Method;
use crate::typed::{
    Argument, AssignTarget, ClassId, Passed, TypedConstant, TypedExpr, TypedExprKind,
};
use crate::types::Type;
use crate::{TypedDictClass, TypedKey};

/// Returns an error about a `TypedDict` value.
fn typed_dict_error(span: Span, message: String) -> Diagnostic {
    Diagnostic::new(DiagnosticCode::error(404), span, message).with_rule(RuleId::TYP_32)
}

impl BodyChecker<'_> {
    /// Returns the keys of the `TypedDict` class `class`.
    pub(super) fn keys_of(&self, class: ClassId) -> Vec<TypedKey> {
        self.program.classes[class.0 as usize]
            .typed_keys
            .clone()
            .unwrap_or_default()
    }

    /// Returns the key of `class` a `str` literal `index` names, or the error for any other
    /// index, as a key of a `TypedDict` value is named where it is read.
    fn key_named(&self, class: &TypedDictClass, index: &Expr) -> Result<TypedKey, Box<Diagnostic>> {
        let Expr::Constant {
            value: Constant::Str(name),
            span,
        } = index
        else {
            return Err(Box::new(typed_dict_error(
                index.span(),
                format!("a key of `{}` is named by a `str` literal", class.name),
            )));
        };
        self.keys_of(class.id)
            .into_iter()
            .find(|key| key.name == *name)
            .ok_or_else(|| {
                Box::new(typed_dict_error(
                    *span,
                    format!("`{}` has no key '{name}'", class.name),
                ))
            })
    }

    /// Returns the type of `value[index]` of a value of a `TypedDict` class, when `index` names
    /// one of its keys.
    pub(super) fn typed_item_type(&self, class: &TypedDictClass, index: &Expr) -> Option<Type> {
        self.key_named(class, index).ok().map(|key| key.ty)
    }

    /// Returns `value[index]` of a value of a `TypedDict` class: the value of the key `index`
    /// names, of the key's type, which raises `KeyError` for a key the value does not have.
    pub(super) fn typed_dict_item(
        &mut self,
        (value, class): (TypedExpr, &TypedDictClass),
        index: &Expr,
        span: Span,
    ) -> TypedExpr {
        let key = match self.key_named(class, index) {
            Ok(key) => key,
            Err(diagnostic) => {
                self.expression(index);
                return self.error(*diagnostic, span);
            }
        };
        let name = self.expression(index);
        self.program.record_key(&Type::Str);
        let item = Self::typed(
            TypedExprKind::DictItem {
                dict: Box::new(Self::built_in_view(value)),
                key: Box::new(name),
            },
            Type::Any,
            span,
        );
        self.converted_from_any(item, &key.ty)
    }

    /// Checks the target `dict[index] = value` of a value of a `TypedDict` class, whose value
    /// has type `ty`: a key the class names, not `ReadOnly`, given a value of its type.
    pub(super) fn typed_entry_target(
        &mut self,
        (dict, class): (TypedExpr, &TypedDictClass),
        index: &Expr,
        ty: &Type,
        span: Span,
    ) -> Option<AssignTarget> {
        let key = match self.key_named(class, index) {
            Ok(key) => key,
            Err(diagnostic) => {
                self.diagnostics.push(*diagnostic);
                return None;
            }
        };
        if key.read_only {
            self.diagnostics.push(typed_dict_error(
                index.span(),
                format!(
                    "the key '{}' of `{}` is `ReadOnly`, so it is not assigned",
                    key.name, class.name
                ),
            ));
            return None;
        }
        if !ty.is_assignable_to(&key.ty) && !ty.has_error() {
            self.diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(402),
                    span,
                    format!(
                        "the key '{}' of `{}` takes {}, and it is assigned {}",
                        key.name,
                        class.name,
                        key.ty.with_article(),
                        ty.with_article()
                    ),
                )
                .with_rule(RuleId::TYP_32),
            );
            return None;
        }
        let name = self.expression(index);
        self.entry_target(Self::built_in_view(dict), name, ty, span)
    }

    /// Returns `del value[index]` of a value of a `TypedDict` class: a key the class names
    /// that it does not require and that is not `ReadOnly`; reports any other.
    pub(super) fn typed_dict_deletion(
        &mut self,
        value: &Expr,
        index: &Expr,
        span: Span,
    ) -> Option<TypedExpr> {
        let dict = self.expression(value);
        let Type::TypedDict(class) = dict.ty.clone() else {
            return None;
        };
        let key = match self.key_named(&class, index) {
            Ok(key) => key,
            Err(diagnostic) => {
                self.diagnostics.push(*diagnostic);
                return None;
            }
        };
        if key.required || key.read_only {
            let why = if key.read_only {
                "is `ReadOnly`"
            } else {
                "is required"
            };
            let message = format!(
                "the key '{}' of `{}` {why}, so it is not deleted",
                key.name, class.name
            );
            self.diagnostics
                .push(typed_dict_error(index.span(), message));
            return None;
        }
        let name = self.expression(index);
        self.program.record_key(&Type::Str);
        Some(Self::typed(
            TypedExprKind::DictItem {
                dict: Box::new(Self::built_in_view(dict)),
                key: Box::new(name),
            },
            Type::Any,
            span,
        ))
    }

    /// Returns `get`, `pop`, `setdefault` and `copy` of a value of a `TypedDict` class, typed by
    /// the key they name; `clear` and `popitem`, which would take keys the class requires,
    /// are refused. Gives back the receiver for any other method, which it has as a dict.
    pub(super) fn typed_dict_method(
        &mut self,
        receiver: TypedExpr,
        name: &Identifier,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> Result<TypedExpr, TypedExpr> {
        let Type::TypedDict(class) = receiver.ty.clone() else {
            return Err(receiver);
        };
        let method = match name.name.as_str() {
            "get" => Method::DictGet,
            "pop" => Method::DictPop,
            "setdefault" => Method::DictSetdefault,
            "copy" if arguments.is_empty() && keywords.is_empty() => {
                return Ok(Self::typed(
                    TypedExprKind::Method {
                        receiver: Box::new(Self::built_in_view(receiver)),
                        method: Method::DictCopy,
                        arguments: Vec::new(),
                    },
                    Type::TypedDict(class),
                    span,
                ));
            }
            "clear" | "popitem" => {
                let message = format!(
                    "`{}` has no method `{}`: a value of it keeps the keys its class requires",
                    class.name, name.name
                );
                return Ok(self.error(
                    Diagnostic::new(DiagnosticCode::error(412), name.span, message)
                        .with_rule(RuleId::TYP_32),
                    span,
                ));
            }
            _ => return Err(receiver),
        };
        let ([key_argument] | [key_argument, _]) = arguments else {
            return Err(receiver);
        };
        if !keywords.is_empty() {
            return Err(receiver);
        }
        Ok(self.key_method(
            (receiver, &class),
            (method, &name.name),
            (key_argument, arguments.get(1)),
            span,
        ))
    }

    /// Returns `get`, `pop` or `setdefault` of the key `key_argument` names, with its default.
    fn key_method(
        &mut self,
        (receiver, class): (TypedExpr, &TypedDictClass),
        (method, name): (Method, &str),
        (key_argument, default): (&Expr, Option<&Expr>),
        span: Span,
    ) -> TypedExpr {
        let key = match self.key_named(class, key_argument) {
            Ok(key) => key,
            Err(diagnostic) => {
                for argument in std::iter::once(key_argument).chain(default) {
                    self.expression(argument);
                }
                return self.error(*diagnostic, span);
            }
        };
        let changes = method != Method::DictGet;
        let refused = if changes && key.read_only {
            Some("is `ReadOnly`")
        } else if method == Method::DictPop && key.required {
            Some("is required")
        } else {
            None
        };
        if let Some(reason) = refused {
            let message = format!(
                "the key '{}' of `{}` {reason}, so `{name}` does not take it",
                key.name, class.name
            );
            return self.error(typed_dict_error(key_argument.span(), message), span);
        }
        let mut arguments = vec![Argument {
            parameter: 0,
            passed: Passed::Position,
            value: self.expression(key_argument),
        }];
        let mut result = if method == Method::DictGet {
            Type::optional(key.ty.clone())
        } else {
            key.ty.clone()
        };
        if let Some(default) = default {
            let value = self.expression_expecting(default, Some(&key.ty));
            if method == Method::DictSetdefault {
                if !value.ty.is_assignable_to(&key.ty) && !value.ty.has_error() {
                    let message = format!(
                        "the key '{}' of `{}` takes {}, and the default is {}",
                        key.name,
                        class.name,
                        key.ty.with_article(),
                        value.ty.with_article()
                    );
                    return self.error(typed_dict_error(default.span(), message), span);
                }
            } else if !value.ty.is_assignable_to(&key.ty) {
                result = Type::union(vec![key.ty.clone(), value.ty.clone()]);
            } else {
                result = key.ty.clone();
            }
            let value = Self::converted(Self::converted(value, Some(&result)), Some(&Type::Any));
            arguments.push(Argument {
                parameter: 1,
                passed: Passed::Position,
                value,
            });
        } else if method == Method::DictSetdefault {
            let message = format!("`setdefault` of `{}` takes a default", class.name);
            return self.error(typed_dict_error(span, message), span);
        } else if method == Method::DictGet {
            // `get` without a default gives `None` for a missing key, as with `None` given.
            let none = Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::NoneType,
                span,
            );
            arguments.push(Argument {
                parameter: 1,
                passed: Passed::Position,
                value: Self::converted(none, Some(&Type::Any)),
            });
        }
        self.program.record_key(&Type::Str);
        let call = Self::typed(
            TypedExprKind::Method {
                receiver: Box::new(Self::built_in_view(receiver)),
                method,
                arguments,
            },
            Type::Any,
            span,
        );
        self.converted_from_any(call, &result)
    }

    /// Returns `Class(...)` of a `TypedDict` class: a dict of the keys its keyword arguments,
    /// or the one dict display it is given, name; `None` for any other class.
    pub(super) fn typed_dict_made(
        &mut self,
        class: ClassId,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> Option<TypedExpr> {
        self.program.classes[class.0 as usize].typed_keys.as_ref()?;
        let Type::TypedDict(made) = self.program.instance_type(class) else {
            return None;
        };
        let made = made.as_ref().clone();
        let mut entries: Vec<(String, Span, &Expr)> = Vec::new();
        match arguments {
            [] => {}
            [Expr::Dict { keys, values, .. }] => {
                if let Some(entries_of) = self.display_entries(&made, keys, values) {
                    entries.extend(entries_of);
                } else {
                    return Some(Self::invalid_call(span));
                }
            }
            [first, ..] => {
                let message = format!(
                    "`{}` takes its keys by keyword or as one dict display",
                    made.name
                );
                return Some(self.error(typed_dict_error(first.span(), message), span));
            }
        }
        for keyword in keywords {
            let Some(name) = &keyword.name else {
                let message = format!(
                    "`**` in a call of `{}`, whose keys are known only when the program runs, \
                     is planned for TyPy 1.0 (TYP-41)",
                    made.name
                );
                return Some(
                    self.error(
                        Diagnostic::new(DiagnosticCode::error(201), keyword.span, message)
                            .with_rule(RuleId::TYP_41),
                        span,
                    ),
                );
            };
            entries.push((name.name.clone(), name.span, &keyword.value));
        }
        Some(self.typed_dict_value(&made, entries, span))
    }

    /// Returns a dict display where the `TypedDict` class `class` is declared, as a value of
    /// the class.
    pub(super) fn typed_dict_display(
        &mut self,
        class: &TypedDictClass,
        (keys, values): (&[Option<Expr>], &[Expr]),
        span: Span,
    ) -> TypedExpr {
        match self.display_entries(class, keys, values) {
            Some(entries) => self.typed_dict_value(class, entries, span),
            None => Self::invalid_call(span),
        }
    }

    /// Returns the entries of a dict display of a `TypedDict` value, each a key the display
    /// names by a `str` literal with the expression of its value; `None` after reporting a key
    /// of any other form or a `**` entry.
    fn display_entries<'display>(
        &mut self,
        class: &TypedDictClass,
        keys: &'display [Option<Expr>],
        values: &'display [Expr],
    ) -> Option<Vec<(String, Span, &'display Expr)>> {
        let mut entries = Vec::new();
        for (key, value) in keys.iter().zip(values) {
            let Some(Expr::Constant {
                value: Constant::Str(name),
                span,
            }) = key
            else {
                let at = key.as_ref().map_or_else(|| value.span(), Expr::span);
                let message = format!("a key of `{}` is named by a `str` literal", class.name);
                self.diagnostics.push(typed_dict_error(at, message));
                return None;
            };
            entries.push((name.clone(), *span, value));
        }
        Some(entries)
    }

    /// Returns a value of the `TypedDict` class `class` made of `entries`: each a key the
    /// class names, given once, with a value of its type, and every key the class requires
    /// given.
    fn typed_dict_value(
        &mut self,
        class: &TypedDictClass,
        entries: Vec<(String, Span, &Expr)>,
        span: Span,
    ) -> TypedExpr {
        let keys = self.keys_of(class.id);
        let mut given: Vec<String> = Vec::new();
        let (mut names, mut values) = (Vec::new(), Vec::new());
        for (name, at, value) in entries {
            let Some(key) = keys.iter().find(|key| key.name == name) else {
                self.expression(value);
                let message = format!("`{}` has no key '{name}'", class.name);
                self.diagnostics.push(typed_dict_error(at, message));
                continue;
            };
            if given.contains(&name) {
                self.expression(value);
                let message = format!("the key '{name}' is given twice");
                self.diagnostics.push(typed_dict_error(at, message));
                continue;
            }
            given.push(name.clone());
            let checked = self.expression_expecting(value, Some(&key.ty));
            if !checked.ty.is_assignable_to(&key.ty) && !checked.ty.has_error() {
                let message = format!(
                    "the key '{name}' of `{}` takes {}, and this is {}",
                    class.name,
                    key.ty.with_article(),
                    checked.ty.with_article()
                );
                self.diagnostics
                    .push(typed_dict_error(value.span(), message));
                continue;
            }
            names.push(Self::typed(
                TypedExprKind::Constant(TypedConstant::Str(name)),
                Type::Str,
                at,
            ));
            let held = Self::converted(checked, Some(&key.ty));
            values.push(Self::converted(held, Some(&Type::Any)));
        }
        for key in keys.iter().filter(|key| key.required) {
            if !given.contains(&key.name) {
                let message = format!("`{}` needs the key '{}'", class.name, key.name);
                self.diagnostics.push(typed_dict_error(span, message));
            }
        }
        Self::typed(
            TypedExprKind::Dict {
                keys: names,
                values,
            },
            Type::TypedDict(Arc::new(class.clone())),
            span,
        )
    }
}
