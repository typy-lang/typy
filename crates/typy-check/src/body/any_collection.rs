//! Items, `len` and `in` of `Any` values: an instance of a class that defines the operator
//! method takes it as typed code does, and a built-in collection by the item kind it records,
//! which raises CPython's error for any other object (TYP-25, ADR-0125, ADR-0126).

use typy_diagnostics::Span;
use typy_source::syntax::{Expr, Identifier};

use super::BodyChecker;
use super::any_operation::{Checked, Fallback, Operands, Operation};
use super::flow::Fact;
use crate::typed::{AssignTarget, CollectionOperation, TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns `container[index]` of an `Any` container: the container, then the index, are
    /// evaluated, then the item is read as the container's type has it.
    pub(super) fn any_item(&mut self, container: TypedExpr, index: &Expr, span: Span) -> TypedExpr {
        if let Expr::Slice {
            lower, upper, step, ..
        } = index
        {
            return self.any_slice(container, [lower, upper, step], span);
        }
        let key = self.expression(index);
        let places = [container.span, key.span, span];
        let (container, key) = (self.held(container), self.held(key));
        // The item is read as typed code reads it, so a class derived from `dict` that defines
        // `__missing__` gives a missing key's value through `Any` too (CLS-48).
        let written = Expr::Subscript {
            value: Box::new(container.name.clone()),
            index: Box::new(key.name.clone()),
            span,
        };
        let candidates = self.class_candidates(|this, class| {
            this.program.method(class, "__getitem__").is_some()
                || this.program.method(class, "__missing__").is_some()
        });
        let operands = Operands {
            reads: vec![container.read(), key.read()],
            split: container.symbol,
            stores: vec![container.store, key.store],
        };
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            fallback: Fallback::Collection(CollectionOperation::GetItem),
            result: Type::Any,
        };
        self.dispatched(operands, candidates, &operation, span)
    }

    /// Returns the target `container[index] = value` of an `Any` container, for a value of
    /// type `value`: the value, then the container and the index, are evaluated, as CPython
    /// evaluates them, then the item is assigned as the container's type takes it.
    pub(super) fn any_item_target(
        &mut self,
        container: &Expr,
        index: &Expr,
        value: &Type,
        span: Span,
    ) -> AssignTarget {
        let holder = self.hidden_variable("any", value.clone(), span);
        if let Some(facts) = &mut self.assigned {
            facts.insert(Fact::Assigned(holder));
        }
        let held_value = Expr::Name {
            id: self.program.symbols[holder.0 as usize].name.clone(),
            span,
        };
        let read_value = Self::typed(TypedExprKind::Local(holder), value.clone(), span);
        let container = self.expression(container);
        let key = self.any_key(index, span);
        let places = [container.span, key.span, span];
        let (container, key) = (self.held(container), self.held(key));
        let written = method_call(
            &container.name,
            "__setitem__",
            vec![key.name.clone(), held_value],
            span,
        );
        let candidates = self
            .class_candidates(|this, class| this.program.method(class, "__setitem__").is_some());
        let operands = Operands {
            reads: vec![container.read(), key.read(), read_value],
            split: container.symbol,
            stores: vec![container.store, key.store],
        };
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            fallback: Fallback::Collection(CollectionOperation::SetItem),
            result: Type::NoneType,
        };
        let dispatch = self.dispatched(operands, candidates, &operation, span);
        AssignTarget::Dispatched {
            holder,
            dispatch: Box::new(dispatch),
        }
    }

    /// Returns `del container[index]` of an `Any` container: the container, then the index,
    /// are evaluated, and the item is removed as the container's type removes it; a slice is
    /// passed as a slice object.
    pub(super) fn any_delete(
        &mut self,
        container: TypedExpr,
        index: &Expr,
        span: Span,
    ) -> TypedExpr {
        let key = self.any_key(index, span);
        let places = [container.span, key.span, span];
        let (container, key) = (self.held(container), self.held(key));
        let written = method_call(&container.name, "__delitem__", vec![key.name.clone()], span);
        let candidates = self
            .class_candidates(|this, class| this.program.method(class, "__delitem__").is_some());
        let operands = Operands {
            reads: vec![container.read(), key.read()],
            split: container.symbol,
            stores: vec![container.store, key.store],
        };
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            fallback: Fallback::Collection(CollectionOperation::DeleteItem),
            result: Type::NoneType,
        };
        self.dispatched(operands, candidates, &operation, span)
    }

    /// Returns the key of `container[index]` for an `Any` container: the index, or for a
    /// slice the slice object of its bounds, as CPython passes it.
    fn any_key(&mut self, index: &Expr, span: Span) -> TypedExpr {
        let Expr::Slice {
            lower, upper, step, ..
        } = index
        else {
            return self.expression(index);
        };
        let bound = |bound: &Option<Box<Expr>>| {
            bound.as_deref().cloned().unwrap_or(Expr::Constant {
                value: typy_source::syntax::Constant::None,
                span,
            })
        };
        let bounds = [bound(lower), bound(upper), bound(step)];
        self.call_builtin(crate::builtin::Builtin::Slice, &bounds, &[], span)
    }

    /// Returns `len(value)` of an `Any` value, an `int`.
    pub(super) fn any_length(&mut self, value: TypedExpr, span: Span) -> TypedExpr {
        let places = [value.span, span];
        let held = self.held(value);
        let written = method_call(&held.name, "__len__", Vec::new(), span);
        let candidates =
            self.class_candidates(|this, class| this.program.method(class, "__len__").is_some());
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            fallback: Fallback::Collection(CollectionOperation::Length),
            result: Type::Int,
        };
        self.dispatched(held.alone(), candidates, &operation, span)
    }

    /// Returns `value in container`, or `value not in container` when `negated`, of an `Any`
    /// container: the value, then the container, are evaluated, then the container's type
    /// looks for the value.
    pub(super) fn any_contains(
        &mut self,
        (value, container): (TypedExpr, TypedExpr),
        negated: bool,
        span: Span,
    ) -> TypedExpr {
        let places = [value.span, container.span, span];
        let (value, container) = (self.held(value), self.held(container));
        let written = method_call(
            &container.name,
            "__contains__",
            vec![value.name.clone()],
            span,
        );
        let candidates = self
            .class_candidates(|this, class| this.program.method(class, "__contains__").is_some());
        let operands = Operands {
            reads: vec![container.read(), value.read()],
            split: container.symbol,
            stores: vec![value.store, container.store],
        };
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            fallback: Fallback::Collection(CollectionOperation::Contains),
            result: Type::Bool,
        };
        let found = self.dispatched(operands, candidates, &operation, span);
        negation(found, negated, span)
    }

    /// Returns `value in container`, or `not in` when `negated`, of an `Any` value and a
    /// built-in collection of typed items, which the runtime looks through by their kind,
    /// comparing each item with the value as `==` does.
    pub(super) fn any_value_in(
        (value, container): (TypedExpr, TypedExpr),
        negated: bool,
        span: Span,
    ) -> TypedExpr {
        let found = Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::Contains,
                operands: vec![
                    Self::converted(container, Some(&Type::Any)),
                    Self::converted(value, Some(&Type::Any)),
                ],
            },
            Type::Bool,
            span,
        );
        negation(found, negated, span)
    }
}

impl BodyChecker<'_> {
    /// Returns `container[lower:upper:step]` of an `Any` container: the container, then each
    /// bound, are evaluated, then the runtime slices the container as its type does, a missing
    /// bound being `None`.
    fn any_slice(
        &mut self,
        container: TypedExpr,
        bounds: [&Option<Box<Expr>>; 3],
        span: Span,
    ) -> TypedExpr {
        let none = || {
            Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::NoneType,
                span,
            )
        };
        let mut operands = vec![Self::converted(container, Some(&Type::Any))];
        for bound in bounds {
            let value = match bound {
                Some(bound) => self.expression(bound),
                None => none(),
            };
            operands.push(Self::converted(value, Some(&Type::Any)));
        }
        Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::Slice,
                operands,
            },
            Type::Any,
            span,
        )
    }
}

/// Returns `receiver.name(arguments)` as the source would write it.
fn method_call(receiver: &Expr, name: &str, arguments: Vec<Expr>, span: Span) -> Expr {
    Expr::Call {
        function: Box::new(Expr::Attribute {
            value: Box::new(receiver.clone()),
            attribute: Identifier {
                name: name.to_owned(),
                span,
            },
            span,
        }),
        arguments,
        keywords: Vec::new(),
        span,
    }
}

/// Returns `found`, or `not found` when `negated`.
fn negation(found: TypedExpr, negated: bool, span: Span) -> TypedExpr {
    if !negated {
        return found;
    }
    BodyChecker::typed(
        TypedExprKind::Unary {
            operator: typy_source::syntax::UnaryOperator::Not,
            operand: Box::new(found),
        },
        Type::Bool,
        span,
    )
}
