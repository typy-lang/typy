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
    AnyOperation, AssignTarget, ClassId, CollectionOperation, EachMember, MemberTest, SymbolId,
    TypedConstant, TypedExpr, TypedExprKind,
};
use crate::types::{Type, TypeObjectOf};

/// The types an `Any` value may hold that have one layout, tested in this order: `bool`
/// before `int`.
const SCALARS: [Type; 7] = [
    Type::Bool,
    Type::Int,
    Type::Float,
    Type::Str,
    Type::Bytes,
    Type::Bytearray,
    Type::Range,
];

/// The codes of the errors that say a type does not define an operation, rather than that it
/// was given values it does not take.
const UNDEFINED: [u16; 4] = [401, 407, 411, 412];

/// The codes that say a builtin does not take the type of its `Any` argument: those of an
/// undefined operation, and E0404, an argument of a type the builtin does not take.
const BUILTIN_UNDEFINED: [u16; 5] = [401, 404, 407, 411, 412];

/// An operand of an operation on `Any` values, evaluated once into a hidden variable that
/// each arm reads.
pub(super) struct Held {
    /// The assignment of the operand to its variable.
    pub(super) store: TypedExpr,
    /// The variable.
    pub(super) symbol: SymbolId,
    /// The expression that names the variable, which each arm checks.
    pub(super) name: Expr,
}

/// The operands of an operation on `Any` values once they are evaluated.
pub(super) struct Operands {
    /// The assignments of the operands to their variables, run first, in order.
    pub(super) stores: Vec<TypedExpr>,
    /// The variable of the `Any` operand whose type picks the arm.
    pub(super) split: SymbolId,
    /// Each operand as CPython's error, or the runtime's collection operation, takes it.
    pub(super) reads: Vec<TypedExpr>,
}

/// The operation an arm checks for its candidate type.
pub(super) enum Checked {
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
    pub(super) fn read(&self) -> TypedExpr {
        BodyChecker::typed(
            TypedExprKind::Local(self.symbol),
            self.store.ty.clone(),
            self.store.span,
        )
    }

    /// Returns the operands of an operation whose one operand this is.
    pub(super) fn alone(self) -> Operands {
        Operands {
            reads: vec![self.read()],
            split: self.symbol,
            stores: vec![self.store],
        }
    }
}

/// What an operation on `Any` values checks for each candidate type.
pub(super) struct Operation<'source> {
    /// The operation, with each operand replaced by the name of its variable.
    pub(super) checked: Checked,
    /// The places whose undefined-operation errors say a candidate does not define it.
    pub(super) places: &'source [Span],
    /// What runs when no candidate's test holds.
    pub(super) fallback: Fallback,
    /// The type the operation gives: `Any`, or for `len` an `int` and for `in` a `bool`.
    pub(super) result: Type,
}

/// What an operation on `Any` values does when the value is of no candidate type.
pub(super) enum Fallback {
    /// Raises CPython's error for the operation, named by the operands' types.
    Failure(AnyOperation),
    /// Runs the arm the caller checked, which asks the runtime to perform the operation.
    Arm(Box<TypedExpr>),
    /// Performs the operation on a built-in collection by the item kind it records, which
    /// raises CPython's error for any other object (ADR-0126).
    Collection(CollectionOperation),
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
        let mut candidates = self.named_candidates(&attribute.name);
        candidates.extend(self.class_object_candidates(&attribute.name, true));
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            fallback: Fallback::Failure(AnyOperation::Attribute(attribute.name.clone())),
            result: Type::Any,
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
        let mut candidates = self.named_candidates(&name.name);
        candidates.extend(self.class_object_candidates(&name.name, false));
        // A method of a built-in type takes `*` and `**` only in `print` (EXP-24), so a call
        // that unpacks reaches the methods of classes and the runtime's collections only.
        let unpacked = arguments
            .iter()
            .any(|argument| matches!(argument, Expr::Starred { .. }))
            || keywords.iter().any(|keyword| keyword.name.is_none());
        if unpacked {
            candidates.retain(|(candidate, _)| !SCALARS.contains(candidate));
        }
        let fallback = if super::any_method::COLLECTION_METHODS.contains(&name.name.as_str()) {
            match self.collection_method(&receiver, name, (arguments, keywords), span) {
                Some(called) => Fallback::Arm(Box::new(called)),
                None => {
                    return Self::typed(
                        TypedExprKind::Constant(TypedConstant::None),
                        Type::Error,
                        span,
                    );
                }
            }
        } else {
            Fallback::Failure(AnyOperation::Attribute(name.name.clone()))
        };
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            fallback,
            result: Type::Any,
        };
        self.dispatched(receiver.alone(), candidates, &operation, span)
    }

    /// Returns `left operator right`, one of them an `Any` value, each written as `written`;
    /// with `in_place`, the augmented operator, which changes a list, a set or a dict in place.
    pub(super) fn any_binary(
        &mut self,
        (operator, in_place): (BinaryOperator, bool),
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
        // Any other pair the runtime performs on the built-in containers, or raises CPython's
        // `TypeError` for.
        let symbol = super::operator_method::binary_symbol(operator, in_place);
        let objects = operands
            .reads
            .iter()
            .map(|read| Self::converted(read.clone(), Some(&Type::Any)));
        let symbol = Self::typed(
            TypedExprKind::Constant(TypedConstant::Str(symbol.to_owned())),
            Type::Str,
            span,
        );
        let performed = Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::Binary,
                operands: objects.chain([symbol]).collect(),
            },
            Type::Any,
            span,
        );
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            fallback: Fallback::Arm(Box::new(performed)),
            result: Type::Any,
        };
        let before = self.any_operator.replace(operator);
        let dispatched = self.dispatched(operands, candidates, &operation, span);
        self.any_operator = before;
        dispatched
    }

    /// Returns `left ** right` of two `int`s in an arm of `**` on an `Any` value, as an object
    /// the runtime makes: an `int`, or a `float` for a negative exponent, as CPython gives;
    /// `None` for any other operation.
    pub(super) fn any_power(
        &self,
        operator: BinaryOperator,
        (left, right): (&TypedExpr, &TypedExpr),
        span: Span,
    ) -> Option<TypedExpr> {
        let integral = |ty: &Type| matches!(ty, Type::Int | Type::Bool);
        if (self.any_operator, operator) != (Some(BinaryOperator::Pow), BinaryOperator::Pow)
            || !integral(&left.ty)
            || !integral(&right.ty)
            || matches!(right.kind, TypedExprKind::Constant(TypedConstant::Int(_)))
        {
            return None;
        }
        let symbol = Self::typed(
            TypedExprKind::Constant(TypedConstant::Str("**".to_owned())),
            Type::Str,
            span,
        );
        let operands = [left, right]
            .into_iter()
            .map(|operand| Self::converted(operand.clone(), Some(&Type::Any)))
            .chain([symbol])
            .collect();
        Some(Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::Binary,
                operands,
            },
            Type::Any,
            span,
        ))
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
        let (forward, reflected, code) = match operator {
            CompareOperator::Lt => ("__lt__", "__gt__", 2),
            CompareOperator::LtE => ("__le__", "__ge__", 3),
            CompareOperator::Gt => ("__gt__", "__lt__", 4),
            _ => ("__ge__", "__le__", 5),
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
        // Any other pair the runtime orders as CPython does, raising its `TypeError` for
        // types that do not order.
        let objects = operands
            .reads
            .iter()
            .map(|read| Self::converted(read.clone(), Some(&Type::Any)));
        let code = Self::typed(
            TypedExprKind::Constant(TypedConstant::Int(code.to_string())),
            Type::Int,
            span,
        );
        let ordered = Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::Order,
                operands: objects.chain([code]).collect(),
            },
            Type::Bool,
            span,
        );
        let operation = Operation {
            checked: Checked::Written(written),
            places: &places,
            fallback: Fallback::Arm(Box::new(Self::converted(ordered, Some(&Type::Any)))),
            result: Type::Any,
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
            fallback: Fallback::Failure(AnyOperation::Unary(symbol)),
            result: Type::Any,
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
            fallback: Fallback::Failure(AnyOperation::Store(attribute.name.clone())),
            result: Type::Any,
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
    pub(super) fn held(&mut self, operand: TypedExpr) -> Held {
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

    /// Returns the operation checked with the `Any` variable `symbol` held as `candidate`,
    /// which `test` finds.
    fn arm_of(
        &mut self,
        (symbol, candidate, test): (SymbolId, &Type, &MemberTest),
        operation: &Operation<'_>,
        span: Span,
    ) -> TypedExpr {
        self.splitting
            .push((Split::variable(symbol), candidate.clone()));
        // A class found by its type object is that class itself (CLS-39).
        self.exact_class = matches!(test, MemberTest::Identical(_)).then_some(symbol);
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
        self.exact_class = None;
        body
    }

    /// Returns the operation checked for each candidate type of the `Any` operand, the
    /// operands evaluated first, in order. A candidate whose check says it does not define the
    /// operation has no arm; one whose check fails otherwise raises `TypeError` with the
    /// reason. When no candidate passes, the operation cannot run in TyPy, and the first
    /// failure is the program's error.
    pub(super) fn dispatched(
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
            let body = self.arm_of((symbol, &candidate, &test), operation, span);
            self.assigned.clone_from(&before);
            let found: Vec<Diagnostic> = self
                .diagnostics
                .iter()
                .skip(mark)
                .filter(|diagnostic| diagnostic.severity() == Severity::Error)
                .cloned()
                .collect();
            self.diagnostics.truncate(mark);
            let codes: &[u16] = match operation.fallback {
                Fallback::Failure(AnyOperation::Builtin(_)) => &BUILTIN_UNDEFINED,
                _ => &UNDEFINED,
            };
            if found
                .first()
                .is_some_and(|first| undefined(first, operation.places, codes))
            {
                continue;
            }
            checked.push((test, body, found));
        }
        // With a collection to fall back on, the runtime may still take the operands.
        let no_fallback = matches!(operation.fallback, Fallback::Failure(_));
        if no_fallback
            && !checked.is_empty()
            && checked.iter().all(|(_, _, found)| !found.is_empty())
        {
            for diagnostic in checked.swap_remove(0).2 {
                self.diagnostics.push(diagnostic);
            }
            return Self::typed(
                TypedExprKind::Constant(TypedConstant::None),
                Type::Error,
                span,
            );
        }
        let result = &operation.result;
        let arms = checked
            .into_iter()
            .map(|(test, body, found)| match found.first() {
                None => (test, Self::converted(body, Some(result))),
                Some(reason) => (test, type_error(reason.message(), result, span)),
            })
            .collect();
        let value = Self::typed(TypedExprKind::Local(symbol), Type::Any, span);
        let kind = match &operation.fallback {
            Fallback::Failure(failure) => TypedExprKind::AnyFailure {
                operation: Box::new(failure.clone()),
                operands: operands.reads,
            },
            Fallback::Collection(collection) => TypedExprKind::AnyCollection {
                operation: *collection,
                operands: operands
                    .reads
                    .into_iter()
                    .map(|read| Self::converted(read, Some(&Type::Any)))
                    .collect(),
            },
            Fallback::Arm(arm) => arm.kind.clone(),
        };
        let otherwise = Self::typed(kind, result.clone(), span);
        let dispatch = Self::typed(
            TypedExprKind::EachMember(Box::new(EachMember {
                value,
                arms,
                otherwise: Some(Box::new(otherwise)),
            })),
            result.clone(),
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
                    result.clone(),
                    span,
                )
            })
    }

    /// Returns the candidate types of an attribute or method `name`: the scalar types, and
    /// each class of the program that has it where its base does not.
    fn named_candidates(&self, name: &str) -> Vec<(Type, MemberTest)> {
        self.candidates(|this, class| {
            let info = &this.program.classes[class.0 as usize];
            // A class variable, a property, a class method and a static method are read
            // through an instance too.
            let named = |names: &[String]| names.iter().any(|each| each == name);
            info.attribute(name).is_some()
                || this.program.method(class, name).is_some()
                || named(&info.class_variables)
                || named(&info.properties)
                || named(&info.static_methods)
                || info.class_methods.iter().any(|(each, _)| each == name)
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
    pub(super) fn candidates(
        &self,
        defines: impl Fn(&Self, ClassId) -> bool,
    ) -> Vec<(Type, MemberTest)> {
        SCALARS
            .into_iter()
            .filter_map(|scalar| candidate_test(&scalar).map(|test| (scalar, test)))
            .chain(self.class_candidates(defines))
            .collect()
    }

    /// Returns the instances of each class of the program that `defines` the operation where
    /// its base does not, each with the test that finds its values; the built-in collections
    /// are left to the runtime.
    pub(super) fn class_candidates(
        &self,
        defines: impl Fn(&Self, ClassId) -> bool,
    ) -> Vec<(Type, MemberTest)> {
        self.program
            .classes
            .iter()
            .filter(|info| {
                !self.program.is_opaque_class(info.id)
                    && defines(self, info.id)
                    && !info.base.is_some_and(|base| defines(self, base))
            })
            .filter_map(|info| self.program.instances.get(&info.id).cloned())
            .filter_map(|candidate| candidate_test(&candidate).map(|test| (candidate, test)))
            .collect()
    }
}

impl BodyChecker<'_> {
    /// Returns the classes themselves, held as `object` or `Any`, on which CPython finds
    /// `name`: a class method or a static method, or with `variables` a class variable, that
    /// the class or a base defines; each is found by its type object (CLS-39).
    fn class_object_candidates(&self, name: &str, variables: bool) -> Vec<(Type, MemberTest)> {
        let defines = |class: ClassId| {
            let info = &self.program.classes[class.0 as usize];
            (variables && info.class_variables.iter().any(|each| each == name))
                || info.static_methods.iter().any(|each| each == name)
                || info.class_methods.iter().any(|(each, _)| each == name)
        };
        let inherits = |class: ClassId| {
            let mut found = Some(class);
            while let Some(each) = found {
                if defines(each) {
                    return true;
                }
                found = self.program.classes[each.0 as usize].base;
            }
            false
        };
        self.program
            .classes
            .iter()
            .filter(|info| !self.program.is_opaque_class(info.id) && inherits(info.id))
            .filter_map(|info| self.program.instances.get(&info.id))
            .filter_map(super::each_member::member_class)
            .map(|class| {
                (
                    Type::TypeObject(Some(Box::new(class.clone()))),
                    MemberTest::Identical(class),
                )
            })
            .collect()
    }
}

/// Returns the test that finds a value of `candidate` among objects: `int` itself rather than
/// any instance of it, since a `bool` is no `int` in TyPy (TYP-03).
pub(super) fn candidate_test(candidate: &Type) -> Option<MemberTest> {
    match candidate {
        Type::Int => Some(MemberTest::Exact(TypeObjectOf::Int)),
        other => super::each_member::member_test(other),
    }
}

/// Returns true when `diagnostic` says the candidate does not define the operation: an error
/// of an undefined operation at one of the operation's own places.
fn undefined(diagnostic: &Diagnostic, places: &[Span], codes: &[u16]) -> bool {
    codes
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

/// Returns the raise of a `TypeError` with `message`, where a value of `result` stands.
fn type_error(message: &str, result: &Type, span: Span) -> TypedExpr {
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
    BodyChecker::typed(
        TypedExprKind::Raise(Box::new(exception)),
        result.clone(),
        span,
    )
}
