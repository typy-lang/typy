//! Operations on `Any` values, bound to the type of the value when the program runs: each is
//! checked once for each type that may define it, with the value read as that type, and the
//! value's type picks the arm that runs; any other type raises CPython's error (TYP-25,
//! ADR-0125).

use typy_diagnostics::{Diagnostic, DiagnosticCode, Severity, Span};
use typy_source::syntax::{
    BinaryOperator, CompareOperator, Expr, Identifier, Keyword, UnaryOperator,
};

use super::BodyChecker;
use super::each_member::Split;
use super::flow::Fact;
use crate::exception::{BuiltinException, ExceptionClass};
use crate::typed::{
    AnyOperation, AssignTarget, ClassId, EachMember, MemberTest, SymbolId, TypedConstant,
    TypedExpr, TypedExprKind,
};
use crate::types::{Type, TypeObjectOf};

/// The scalar types an `Any` value may hold, tested in this order: `bool` before `int`.
const SCALARS: [Type; 5] = [Type::Bool, Type::Int, Type::Float, Type::Str, Type::Bytes];

/// The codes of the errors that say a type does not define an operation, rather than that it
/// was given values it does not take.
const UNDEFINED: [u16; 4] = [401, 407, 411, 412];

/// An operand of an operation on `Any` values, evaluated once into a hidden variable that
/// each arm reads.
struct Held {
    /// The assignment of the operand to its variable.
    store: TypedExpr,
    /// The variable.
    symbol: SymbolId,
    /// The expression that names the variable, which each arm checks.
    name: Expr,
}

/// The operands of an operation on `Any` values once they are evaluated.
struct Operands {
    /// The assignments of the operands to their variables, run first, in order.
    stores: Vec<TypedExpr>,
    /// The variable of the `Any` operand whose type picks the arm.
    split: SymbolId,
    /// Each operand as CPython's error names its type.
    reads: Vec<TypedExpr>,
}

/// The operation an arm checks for its candidate type.
enum Checked {
    /// An expression, written as the source would write it.
    Written(Expr),
    /// The assignment of the value the hidden variable `holder` holds, of type `value`, to
    /// the attribute `attribute` of `receiver`.
    Stored {
        receiver: Expr,
        attribute: Identifier,
        holder: SymbolId,
        value: Type,
    },
}

impl Held {
    /// Returns the read of the variable.
    fn read(&self) -> TypedExpr {
        BodyChecker::typed(
            TypedExprKind::Local(self.symbol),
            self.store.ty.clone(),
            self.store.span,
        )
    }

    /// Returns the operands of an operation whose one operand this is.
    fn alone(self) -> Operands {
        Operands {
            reads: vec![self.read()],
            split: self.symbol,
            stores: vec![self.store],
        }
    }
}

/// What an operation on `Any` values checks for each candidate type.
struct Operation<'source> {
    /// The operation, with each operand replaced by the name of its variable.
    checked: Checked,
    /// The places whose undefined-operation errors say a candidate does not define it.
    places: &'source [Span],
    /// The operation, for CPython's error when no candidate defines it.
    failure: AnyOperation,
}

impl BodyChecker<'_> {
    /// Returns `object.attribute` of an `Any` object.
    pub(super) fn any_attribute(
        &mut self,
        object: TypedExpr,
        attribute: &Identifier,
        span: Span,
    ) -> TypedExpr {
        let places = [object.span, attribute.span, span];
        let receiver = self.held(object);
        let written = Expr::Attribute {
            value: Box::new(receiver.name.clone()),
            attribute: attribute.clone(),
            span,
        };
        let candidates = self.named_candidates(&attribute.name);
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            failure: AnyOperation::Attribute(attribute.name.clone()),
        };
        self.dispatched(receiver.alone(), candidates, &operation, span)
    }

    /// Returns `receiver.name(arguments)` of an `Any` receiver; the arguments are evaluated
    /// once the method is found, as CPython evaluates them.
    pub(super) fn any_method_call(
        &mut self,
        receiver: TypedExpr,
        name: &Identifier,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> TypedExpr {
        let places = [receiver.span, name.span, span];
        let receiver = self.held(receiver);
        let written = Expr::Call {
            function: Box::new(Expr::Attribute {
                value: Box::new(receiver.name.clone()),
                attribute: name.clone(),
                span,
            }),
            arguments: arguments.to_vec(),
            keywords: keywords.to_vec(),
            span,
        };
        let candidates = self.named_candidates(&name.name);
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            failure: AnyOperation::Attribute(name.name.clone()),
        };
        self.dispatched(receiver.alone(), candidates, &operation, span)
    }

    /// Returns `left operator right`, one of them an `Any` value, each written as `written`.
    pub(super) fn any_binary(
        &mut self,
        operator: BinaryOperator,
        (left, right): (TypedExpr, TypedExpr),
        written: (&Expr, &Expr),
        span: Span,
    ) -> TypedExpr {
        let places = [left.span, right.span, span];
        let (operands, (left, right)) = self.pair((left, right), written);
        let written = Expr::BinOp {
            left: Box::new(left),
            operator,
            right: Box::new(right),
            span,
        };
        let (forward, reflected) = super::operator_method::binary_names(operator);
        let candidates = self.operator_candidates(&[forward, reflected]);
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            failure: AnyOperation::Binary(super::operator_method::binary_symbol(operator, false)),
        };
        self.dispatched(operands, candidates, &operation, span)
    }

    /// Returns `left operator right` of an ordering, `<`, `<=`, `>` or `>=`, one of them an
    /// `Any` value, each written as `written`.
    pub(super) fn any_ordering(
        &mut self,
        operator: CompareOperator,
        (left, right): (TypedExpr, TypedExpr),
        written: (&Expr, &Expr),
        span: Span,
    ) -> TypedExpr {
        let (forward, reflected, symbol) = match operator {
            CompareOperator::Lt => ("__lt__", "__gt__", "<"),
            CompareOperator::LtE => ("__le__", "__ge__", "<="),
            CompareOperator::Gt => ("__gt__", "__lt__", ">"),
            _ => ("__ge__", "__le__", ">="),
        };
        let places = [left.span, right.span, span];
        let (operands, (left, right)) = self.pair((left, right), written);
        let written = Expr::Compare {
            left: Box::new(left),
            operators: vec![operator],
            comparators: vec![right],
            span,
        };
        let candidates = self.operator_candidates(&[forward, reflected]);
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            failure: AnyOperation::Ordering(symbol),
        };
        self.dispatched(operands, candidates, &operation, span)
    }

    /// Returns `operator operand` of an `Any` operand: `-`, `+` or `~`, since `not` tests
    /// truth, which every object has.
    pub(super) fn any_unary(
        &mut self,
        operator: UnaryOperator,
        operand: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        let (name, symbol) = match operator {
            UnaryOperator::USub => ("__neg__", "-"),
            UnaryOperator::UAdd => ("__pos__", "+"),
            _ => ("__invert__", "~"),
        };
        let places = [operand.span, span];
        let held = self.held(operand);
        let written = Expr::UnaryOp {
            operator,
            operand: Box::new(held.name.clone()),
            span,
        };
        let candidates = self.operator_candidates(&[name]);
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            failure: AnyOperation::Unary(symbol),
        };
        self.dispatched(held.alone(), candidates, &operation, span)
    }

    /// Returns the target `object.attribute = value` of an `Any` object: the value, of type
    /// `value`, is stored in a hidden variable, then assigned to the attribute of the type the
    /// object's type picks, or raises CPython's `AttributeError` for a type without it.
    pub(super) fn any_attribute_target(
        &mut self,
        object: &Expr,
        attribute: &Identifier,
        value: &Type,
        span: Span,
    ) -> AssignTarget {
        let holder = self.hidden_variable("any", value.clone(), span);
        if let Some(facts) = &mut self.assigned {
            facts.insert(Fact::Assigned(holder));
        }
        let object = self.expression(object);
        let places = [object.span, attribute.span, span];
        let receiver = self.held(object);
        let candidates = self.named_candidates(&attribute.name);
        let operation = Operation {
            checked: Checked::Stored {
                receiver: receiver.name.clone(),
                attribute: attribute.clone(),
                holder,
                value: value.clone(),
            },
            places: &places,
            failure: AnyOperation::Store(attribute.name.clone()),
        };
        let dispatch = self.dispatched(receiver.alone(), candidates, &operation, span);
        AssignTarget::Dispatched {
            holder,
            dispatch: Box::new(dispatch),
        }
    }

    /// Returns the assignment of the value `holder` holds to `receiver.attribute`, the
    /// receiver read as its candidate type, converted to the attribute's own type.
    fn stored_arm(
        &mut self,
        (receiver, attribute): (&Expr, &Identifier),
        (holder, value): (SymbolId, &Type),
        span: Span,
    ) -> TypedExpr {
        let read = Self::typed(TypedExprKind::Local(holder), value.clone(), span);
        let Some(target) = self.attribute_target(receiver, attribute, value, None, span) else {
            return Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::Error,
                span,
            );
        };
        let declared = match &target {
            AssignTarget::Attribute { object, index } => object
                .ty
                .class_id()
                .and_then(|class| self.program.attribute_ty(class, *index)),
            _ => None,
        };
        let value = Self::converted(read, declared.as_ref());
        Self::typed(
            TypedExprKind::Stored {
                target: Box::new(target),
                value: Box::new(value),
            },
            Type::NoneType,
            span,
        )
    }

    /// Returns the two operands of a binary operation evaluated in order, the `Any` one, or
    /// the left when both are, picking the arm, with each written as the arms check it: a
    /// literal as it is written, since some checks read its value, and any other operand as the
    /// name of its variable.
    fn pair(
        &mut self,
        (left, right): (TypedExpr, TypedExpr),
        (left_written, right_written): (&Expr, &Expr),
    ) -> (Operands, (Expr, Expr)) {
        let split_left = left.ty == Type::Any;
        let mut stores = Vec::new();
        let mut reads = Vec::new();
        let mut split = None;
        let mut names = Vec::new();
        for (value, written, picks) in [
            (left, left_written, split_left),
            (right, right_written, !split_left),
        ] {
            if is_literal(written) {
                names.push(written.clone());
                reads.push(value);
                continue;
            }
            let held = self.held(value);
            reads.push(held.read());
            names.push(held.name.clone());
            if picks {
                split = Some(held.symbol);
            }
            stores.push(held.store);
        }
        let right = names.pop().unwrap_or_else(|| unreachable!("two operands"));
        let left = names.pop().unwrap_or_else(|| unreachable!("two operands"));
        let split = split.unwrap_or_else(|| unreachable!("an `Any` operand is no literal"));
        (
            Operands {
                stores,
                split,
                reads,
            },
            (left, right),
        )
    }

    /// Returns `operand` stored in a new hidden variable, which counts as assigned from here.
    fn held(&mut self, operand: TypedExpr) -> Held {
        let (ty, span) = (operand.ty.clone(), operand.span);
        let symbol = self.hidden_variable("any", ty.clone(), span);
        if let Some(facts) = &mut self.assigned {
            facts.insert(Fact::Assigned(symbol));
        }
        let name = Expr::Name {
            id: self.program.symbols[symbol.0 as usize].name.clone(),
            span,
        };
        let store = Self::typed(
            TypedExprKind::Named {
                target: symbol,
                value: Box::new(operand),
            },
            ty,
            span,
        );
        Held {
            store,
            symbol,
            name,
        }
    }

    /// Returns the operation checked for each candidate type of the `Any` operand, the
    /// operands evaluated first, in order. A candidate whose check says it does not define the
    /// operation has no arm; one whose check fails otherwise raises `TypeError` with the
    /// reason. When no candidate passes, the operation cannot run in TyPy, and the first
    /// failure is the program's error.
    fn dispatched(
        &mut self,
        operands: Operands,
        candidates: Vec<(Type, MemberTest)>,
        operation: &Operation<'_>,
        span: Span,
    ) -> TypedExpr {
        let symbol = operands.split;
        let before = self.assigned.clone();
        let mark = self.diagnostics.len();
        let mut checked = Vec::new();
        for (candidate, test) in candidates {
            self.splitting
                .push((Split::variable(symbol), candidate.clone()));
            let body = match &operation.checked {
                Checked::Written(written) => self.expression(written),
                Checked::Stored {
                    receiver,
                    attribute,
                    holder,
                    value,
                } => self.stored_arm((receiver, attribute), (*holder, value), span),
            };
            self.splitting.pop();
            self.assigned.clone_from(&before);
            let found: Vec<Diagnostic> = self
                .diagnostics
                .iter()
                .skip(mark)
                .filter(|diagnostic| diagnostic.severity() == Severity::Error)
                .cloned()
                .collect();
            self.diagnostics.truncate(mark);
            if found
                .first()
                .is_some_and(|first| undefined(first, operation.places))
            {
                continue;
            }
            checked.push((test, body, found));
        }
        if !checked.is_empty() && checked.iter().all(|(_, _, found)| !found.is_empty()) {
            for diagnostic in checked.swap_remove(0).2 {
                self.diagnostics.push(diagnostic);
            }
            return Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::Error,
                span,
            );
        }
        let arms = checked
            .into_iter()
            .map(|(test, body, found)| match found.first() {
                None => (test, Self::converted(body, Some(&Type::Any))),
                Some(reason) => (test, type_error(reason.message(), span)),
            })
            .collect();
        let value = Self::typed(TypedExprKind::Local(symbol), Type::Any, span);
        let otherwise = Self::typed(
            TypedExprKind::AnyFailure {
                operation: Box::new(operation.failure.clone()),
                operands: operands.reads,
            },
            Type::Any,
            span,
        );
        let dispatch = Self::typed(
            TypedExprKind::EachMember(Box::new(EachMember {
                value,
                arms,
                otherwise: Some(Box::new(otherwise)),
            })),
            Type::Any,
            span,
        );
        operands
            .stores
            .into_iter()
            .rev()
            .fold(dispatch, |then, store| {
                Self::typed(
                    TypedExprKind::Sequence {
                        first: Box::new(store),
                        then: Box::new(then),
                    },
                    Type::Any,
                    span,
                )
            })
    }

    /// Returns the candidate types of an attribute or method `name`: the scalar types, and
    /// each class of the program that has it where its base does not.
    fn named_candidates(&self, name: &str) -> Vec<(Type, MemberTest)> {
        self.candidates(|this, class| {
            this.program.classes[class.0 as usize]
                .attribute(name)
                .is_some()
                || this.program.method(class, name).is_some()
        })
    }

    /// Returns the candidate types of an operator, which calls one of `methods`: the scalar
    /// types, and each class of the program that defines one where its base does not.
    fn operator_candidates(&self, methods: &[&str]) -> Vec<(Type, MemberTest)> {
        self.candidates(|this, class| {
            methods
                .iter()
                .any(|method| this.program.method(class, method).is_some())
        })
    }

    /// Returns the scalar types, then the instances of each class of the program that
    /// `defines` the operation where its base does not, which covers the classes derived
    /// from it, each with the test that finds its values.
    fn candidates(&self, defines: impl Fn(&Self, ClassId) -> bool) -> Vec<(Type, MemberTest)> {
        let classes = self.program.classes.iter().filter(|info| {
            !self.program.is_opaque_class(info.id)
                && defines(self, info.id)
                && !info.base.is_some_and(|base| defines(self, base))
        });
        SCALARS
            .into_iter()
            .chain(classes.filter_map(|info| self.program.instances.get(&info.id).cloned()))
            .filter_map(|candidate| candidate_test(&candidate).map(|test| (candidate, test)))
            .collect()
    }
}

/// Returns the error for `subject`, a use of an `Any` value as the type it holds, which comes
/// later in 0.13 (TYP-25).
pub(super) fn planned(span: Span, subject: &str) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::error(201),
        span,
        format!("{subject} is planned for TyPy 0.13 (TYP-25)"),
    )
    .with_rule(typy_diagnostics::RuleId::TYP_25)
    .with_help("narrow it first, such as `if isinstance(value, int):`")
}

/// Returns the test that finds a value of `candidate` among objects: `int` itself rather than
/// any instance of it, since a `bool` is no `int` in TyPy (TYP-03).
fn candidate_test(candidate: &Type) -> Option<MemberTest> {
    match candidate {
        Type::Int => Some(MemberTest::Exact(TypeObjectOf::Int)),
        other => super::each_member::member_test(other),
    }
}

/// Returns true when `diagnostic` says the candidate does not define the operation: an error
/// of an undefined operation at one of the operation's own places.
fn undefined(diagnostic: &Diagnostic, places: &[Span]) -> bool {
    UNDEFINED
        .iter()
        .any(|code| diagnostic.code() == DiagnosticCode::error(*code))
        && diagnostic.span().is_some_and(|span| places.contains(&span))
}

/// Returns true for a literal operand, a constant written in the source, also negated.
fn is_literal(written: &Expr) -> bool {
    match written {
        Expr::Constant { .. } => true,
        Expr::UnaryOp {
            operator: UnaryOperator::USub,
            operand,
            ..
        } => matches!(operand.as_ref(), Expr::Constant { .. }),
        _ => false,
    }
}

/// Returns the raise of a `TypeError` with `message`, where an `Any` value stands.
fn type_error(message: &str, span: Span) -> TypedExpr {
    let class = ExceptionClass::Builtin(BuiltinException::TypeError);
    let exception = BodyChecker::typed(
        TypedExprKind::NewException {
            class: class.clone(),
            arguments: vec![BodyChecker::typed(
                TypedExprKind::Constant(TypedConstant::Str(message.to_owned())),
                Type::Str,
                span,
            )],
            init: None,
        },
        Type::Exception(class),
        span,
    );
    BodyChecker::typed(TypedExprKind::Raise(Box::new(exception)), Type::Any, span)
}
