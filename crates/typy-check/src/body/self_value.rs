//! Values of `typing.Self` outside a method's signature (TYP-36, ADR-0158): which values of
//! a body are of `Self`, and an attribute declared `Self` or `Self | None` read through an
//! instance of a derived class, as that class after a test of its class.

use typy_source::syntax::Expr;

use super::BodyChecker;
use crate::typed::{TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns `read`, an attribute declared `declared` read through a value of type
    /// `receiver`, as the receiver's class when the attribute is declared `Self` or
    /// `Self | None`, after a test of its class.
    pub(super) fn read_through(read: TypedExpr, declared: &Type, receiver: &Type) -> TypedExpr {
        if !declared.is_plain_self() || read.ty.has_error() {
            return read;
        }
        let receiver = receiver.without_none();
        let wanted = match &read.ty {
            Type::Optional(_) => Type::optional(receiver),
            _ => receiver,
        };
        if read.ty == wanted {
            return read;
        }
        let span = read.span;
        let kept = read.clone();
        Self::tested_as(read, &wanted, span).unwrap_or(kept)
    }

    /// Returns the type declared with `Self` that `value` has in a method's body: `Self` for
    /// the method's instance, the declared type of a variable or a parameter, of an attribute
    /// read through the instance, of what a method gives through it, and the item type of an
    /// item read from one of these; `None` for a value whose type names no `Self`.
    pub(super) fn self_bearing(&self, value: &TypedExpr) -> Option<Type> {
        let declared = match &value.kind {
            TypedExprKind::Local(symbol) => {
                if self.method.is_some_and(|method| method.instance == *symbol) {
                    return Some(Type::self_of(value.ty.clone()));
                }
                self.declared.get(symbol).cloned()?
            }
            TypedExprKind::Unwrap(inner) | TypedExprKind::NoneChecked { value: inner, .. } => {
                self.self_bearing(inner)?.without_none()
            }
            TypedExprKind::Upcast(inner) | TypedExprKind::Wrap(inner) => {
                self.self_bearing(inner)?
            }
            TypedExprKind::Cast(check) => self.self_bearing(&check.test.value)?,
            TypedExprKind::Attribute { object, index } => {
                if !self.self_bearing(object)?.is_plain_self() {
                    return None;
                }
                let class = object.ty.class_id()?;
                self.program.attribute_ty(class, *index)?
            }
            TypedExprKind::Call {
                function,
                arguments,
                ..
            } => {
                let receiver = &arguments.first()?.value;
                if !self.self_bearing(receiver)?.is_plain_self() {
                    return None;
                }
                self.program.signatures[function.0 as usize].returns.clone()
            }
            TypedExprKind::Capture(position) | TypedExprKind::CapturedCell(position) => {
                self.closure.as_ref()?.captured_self_bearing(*position)?
            }
            // A function nested in a method names the method's `Self` (TYP-36).
            TypedExprKind::CallNested { function, .. } => {
                self.program.signatures[function.0 as usize].returns.clone()
            }
            TypedExprKind::ListItem { list, .. } => match self.self_bearing(list)? {
                Type::List(item) => *item,
                _ => return None,
            },
            TypedExprKind::DictItem { dict, .. } => match self.self_bearing(dict)? {
                Type::Dict(_, value) => *value,
                _ => return None,
            },
            // Each branch is of `Self`, or `None` where `Self | None` is declared.
            TypedExprKind::IfExp { body, orelse, .. } => {
                let branch = |branch: &TypedExpr| {
                    if is_none(branch) {
                        return Some(None);
                    }
                    self.self_bearing(branch)
                        .filter(Type::is_plain_self)
                        .map(Some)
                };
                match (branch(body)?, branch(orelse)?) {
                    (Some(chosen), Some(_)) => chosen,
                    (Some(chosen), None) | (None, Some(chosen)) => {
                        Type::optional(chosen.without_none())
                    }
                    (None, None) => return None,
                }
            }
            _ => return None,
        };
        declared.has_self().then_some(declared)
    }

    /// Declares the variable `target` binds of `Self` when each step of a loop over `iter`
    /// gives an item of a value declared with `Self` as its items, as mypy reads it.
    pub(super) fn declare_self_item(&mut self, target: &Expr, iter: &Expr) {
        let Expr::Name { id, .. } = target else {
            return;
        };
        let Some(symbol) = self.locals.get(id).copied() else {
            return;
        };
        if self.declared.contains_key(&symbol) || self.types.contains_key(&symbol) {
            return;
        }
        let item = match self.peek_self_bearing(iter) {
            Some(
                Type::List(item) | Type::Set(item) | Type::TupleOf(item) | Type::Iterator(item),
            ) => *item,
            _ => return,
        };
        if item.is_plain_self() {
            self.declared.insert(symbol, item);
        }
    }

    /// Returns the type declared with `Self` of a variable, a parameter or an attribute of
    /// the instance that `expression` names, without checking it.
    fn peek_self_bearing(&self, expression: &Expr) -> Option<Type> {
        let declared = match expression {
            Expr::Name { id, .. } => self.declared.get(self.locals.get(id)?).cloned()?,
            Expr::Attribute {
                value, attribute, ..
            } if self.names_self(value) => {
                let class = self.peek_type(value)?.without_none().class_id()?;
                let index = self.program.classes[class.0 as usize].attribute(&attribute.name)?;
                self.program.attribute_ty(class, index)?
            }
            _ => return None,
        };
        declared.has_self().then_some(declared)
    }

    /// Returns the type declared with `Self` of the variable `name`, also one a nested
    /// function captures, if it has one.
    pub(super) fn named_self_bearing(&self, name: &str) -> Option<Type> {
        let Some(symbol) = self.locals.get(name) else {
            return self.closure.as_ref()?.named_self_bearing(name);
        };
        if self.method.is_some_and(|method| method.instance == *symbol) {
            return Some(Type::self_of(self.types.get(symbol)?.clone()));
        }
        self.declared
            .get(symbol)
            .filter(|declared| declared.has_self())
            .cloned()
    }

    /// Returns the type an attribute declared `declared` takes when it is written through
    /// `object`, of type `receiver`: an attribute declared with `Self` takes, written through
    /// other than `self`, values of the class it is written through (ADR-0158).
    pub(super) fn written_type(&self, declared: Type, object: &Expr, receiver: &Type) -> Type {
        if declared.has_self() && !self.names_self(object) {
            declared.with_self(Some(&receiver.without_none()))
        } else {
            declared
        }
    }

    /// Returns the type a value of type `ty` gives an attribute it is assigned to: the type
    /// declared with `Self` it has, as mypy reads it, which `__init__` makes the attribute's.
    pub(super) fn assigned_type(&self, value: &TypedExpr, ty: Type) -> Type {
        match self.self_bearing(value) {
            Some(declared) if declared.with_self(None) == ty => declared,
            _ => ty,
        }
    }

    /// Returns true when the function's result or a variable or a parameter it declares names
    /// `Self`, as mypy reads `self` as of `Self` only then.
    pub(super) fn names_self_type(&self) -> bool {
        self.returns.as_ref().is_some_and(Type::has_self)
            || self.declared.values().any(Type::has_self)
    }

    /// Returns true when `value` names the method's instance, or a variable declared `Self`.
    pub(super) fn names_self(&self, value: &Expr) -> bool {
        let Expr::Name { id, .. } = value else {
            return false;
        };
        let Some(symbol) = self.locals.get(id) else {
            return false;
        };
        self.method.is_some_and(|method| method.instance == *symbol)
            || self.declared.get(symbol).is_some_and(Type::is_plain_self)
    }
}

/// Returns true when `value` is `None`, also as an optional holds it.
fn is_none(value: &TypedExpr) -> bool {
    match &value.kind {
        TypedExprKind::Constant(TypedConstant::None) => true,
        TypedExprKind::Wrap(inner) => is_none(inner),
        _ => value.ty == Type::NoneType,
    }
}
