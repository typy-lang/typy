//! Lowers comparisons and comparison chains, which evaluate each operand once (EXP-06, EXP-08).

use typy_check::TypedExpr;
use typy_diagnostics::Span;
use typy_source::syntax::CompareOperator;
use typy_tyir::{
    Comparison, Constant, Operation, OptionalBase, RuntimeFunction, ScalarKind, Terminator,
    TyirType, ValueId,
};

use crate::function::FunctionLowerer;
use crate::ownership::Lowered;

/// `bool | None`, a byte with 2 for `None` (ADR-0011).
const BOOL_OR_NONE: TyirType = TyirType::Optional(OptionalBase::Bool);

impl FunctionLowerer<'_> {
    /// `a < b <= c`: each operand is evaluated once, and evaluation stops at the first false link.
    pub(crate) fn comparison_chain(
        &mut self,
        first: &TypedExpr,
        operators: &[CompareOperator],
        comparators: &[TypedExpr],
        span: Span,
    ) -> Lowered {
        let join = self.builder.create_block();
        let result = self.builder.add_block_parameter(join, TyirType::Bool);
        let mut left =
            self.operand_before(first, &comparators[..1].iter().collect::<Vec<_>>(), span);
        let mut left_type = &first.ty;
        for (position, (operator, comparator)) in operators.iter().zip(comparators).enumerate() {
            // A comparator is the left operand of the next comparison too.
            let next: Vec<&TypedExpr> = comparators.get(position + 1).into_iter().collect();
            let right = self.operand_before(comparator, &next, span);
            let outcome = self
                .compare_views(*operator, (left, left_type), (right, &comparator.ty), span)
                .unwrap_or_else(|| self.compare(*operator, left, right, span));
            left_type = &comparator.ty;
            self.release(left, span);
            if position + 1 == operators.len() {
                self.release(right, span);
                self.builder.terminate(Terminator::Jump {
                    target: join,
                    arguments: vec![outcome],
                });
                break;
            }
            let next = self.builder.create_block();
            let failed = self.builder.create_block();
            self.builder.terminate(Terminator::Branch {
                condition: outcome,
                then: next,
                otherwise: failed,
            });
            self.builder.switch_to(failed);
            if right.owned {
                self.builder.push(Operation::Decrement(right.value), span);
            }
            let falsity = self.constant(Constant::Bool(false), span);
            self.builder.terminate(Terminator::Jump {
                target: join,
                arguments: vec![falsity],
            });
            self.builder.switch_to(next);
            left = right;
        }
        self.builder.switch_to(join);
        Self::borrowed(result, TyirType::Bool)
    }

    /// Returns `item in container` for a list, a set, a `str` or a tuple; the operands are not
    /// released (EXP-07).
    fn contains(&mut self, item: Lowered, container: Lowered, span: Span) -> ValueId {
        match container.ty {
            TyirType::Tuple(_) => self.tuple_contains(item, container, span),
            TyirType::LIST => self.list_contains(item, container, span),
            TyirType::DICT | TyirType::VIEW => self.dict_contains(item, container, span),
            TyirType::RANGE => {
                // A `float` is a value of a range as the whole number it holds, and a `bool`
                // as the `int` it is (DAT-17).
                let (function, value) = match item.ty {
                    TyirType::Float => (RuntimeFunction::RangeContainsFloat, item.value),
                    TyirType::Bool => {
                        let one = self.constant(Constant::Int("1".to_owned()), span);
                        let zero = self.constant(Constant::Int("0".to_owned()), span);
                        let number = self.select(item.value, one, zero, TyirType::Int);
                        (RuntimeFunction::RangeContains, number)
                    }
                    _ => (RuntimeFunction::RangeContains, item.value),
                };
                self.call_runtime(function, vec![container.value, value], span)
                    .value
            }
            TyirType::SET => {
                let bits = self.bits(item, span);
                self.call_runtime(
                    RuntimeFunction::SetContains,
                    vec![container.value, bits],
                    span,
                )
                .value
            }
            TyirType::BYTEARRAY if item.ty == TyirType::Int => {
                self.call_runtime(
                    RuntimeFunction::BytearrayContainsByte,
                    vec![container.value, item.value],
                    span,
                )
                .value
            }
            TyirType::BYTES | TyirType::BYTEARRAY => {
                let container = self.bytes_view(container, span);
                let function = if item.ty == TyirType::Int {
                    RuntimeFunction::BytesContainsByte
                } else {
                    RuntimeFunction::BytesContains
                };
                let item = self.bytes_view(item, span);
                self.call_runtime(function, vec![container.value, item.value], span)
                    .value
            }
            _ => {
                self.call_runtime(
                    RuntimeFunction::StrContains,
                    vec![container.value, item.value],
                    span,
                )
                .value
            }
        }
    }

    /// Returns whether a tuple has an item equal to `item`. Each item is compared in order, as
    /// CPython compares them, and the first equal one ends the search.
    fn tuple_contains(&mut self, item: Lowered, tuple: Lowered, span: Span) -> ValueId {
        let TyirType::Tuple(id) = tuple.ty else {
            unreachable!("the container is a tuple")
        };
        let items = self.tuple_types.items(id).unwrap_or_default().to_vec();
        let join = self.builder.create_block();
        let found = self.builder.add_block_parameter(join, TyirType::Bool);
        for (index, ty) in items.into_iter().enumerate() {
            let candidate = self.tuple_item(Self::borrowed(tuple.value, tuple.ty), index, ty, span);
            let equal = self.same_or_equal(item, candidate, span);
            let next = self.builder.create_block();
            let yes = self.constant(Constant::Bool(true), span);
            let hit = self.builder.create_block();
            self.builder.terminate(Terminator::Branch {
                condition: equal,
                then: hit,
                otherwise: next,
            });
            self.builder.switch_to(hit);
            self.builder.terminate(Terminator::Jump {
                target: join,
                arguments: vec![yes],
            });
            self.builder.switch_to(next);
        }
        let no = self.constant(Constant::Bool(false), span);
        self.builder.terminate(Terminator::Jump {
            target: join,
            arguments: vec![no],
        });
        self.builder.switch_to(join);
        found
    }

    /// Returns whether two items of a tuple are the same as CPython's containers find them: the
    /// same object, or two floats of the same bits, before `==`, as `PyObject_RichCompareBool`
    /// tests identity first, so a NaN, or an instance whose `__eq__` is false, is found
    /// (ADR-0171).
    pub(crate) fn same_or_equal(&mut self, left: Lowered, right: Lowered, span: Span) -> ValueId {
        if left.ty == TyirType::Float && right.ty == TyirType::Float {
            return self
                .call_runtime(
                    RuntimeFunction::FloatSame,
                    vec![left.value, right.value],
                    span,
                )
                .value;
        }
        let objects = matches!(
            left.ty,
            TyirType::Object(_) | TyirType::Optional(OptionalBase::Object(_))
        );
        if !objects || left.ty != right.ty {
            return self.compare(CompareOperator::Eq, left, right, span);
        }
        let same = self.identity(true, left, right, span);
        let (hit, test, join) = (
            self.builder.create_block(),
            self.builder.create_block(),
            self.builder.create_block(),
        );
        let result = self.builder.add_block_parameter(join, TyirType::Bool);
        self.builder.terminate(Terminator::Branch {
            condition: same,
            then: hit,
            otherwise: test,
        });
        self.builder.switch_to(hit);
        let yes = self.constant(Constant::Bool(true), span);
        self.builder.terminate(Terminator::Jump {
            target: join,
            arguments: vec![yes],
        });
        self.builder.switch_to(test);
        let equal = self.compare(CompareOperator::Eq, left, right, span);
        self.builder.terminate(Terminator::Jump {
            target: join,
            arguments: vec![equal],
        });
        self.builder.switch_to(join);
        result
    }

    /// Returns `left is right`, or `left is not right` when `is` is false.
    pub(crate) fn identity(
        &mut self,
        is: bool,
        left: Lowered,
        right: Lowered,
        span: Span,
    ) -> ValueId {
        // Two objects are compared by address, and `None` of an optional object is
        // the null address. Otherwise an optional value is `None` when its spare
        // value says so; any other value is `None` only when its type is (ADR-0011).
        let holds = match (left.ty, right.ty) {
            // `True`, `False` and `None` are each the only object of its value, so identity
            // is equality, and `None` is never a `bool`.
            (TyirType::Bool | BOOL_OR_NONE, TyirType::Bool | BOOL_OR_NONE) => {
                self.same_singleton(left, right, span)
            }
            // Two function values are one function when they stand for it, as `len` filling
            // two `Callable` types does (ADR-0076).
            (TyirType::FUNCTION, TyirType::FUNCTION) => {
                let left = self.bits(Self::borrowed(left.value, left.ty), span);
                let right = self.bits(Self::borrowed(right.value, right.ty), span);
                self.call_runtime(RuntimeFunction::SameFunction, vec![left, right], span)
                    .value
            }
            (
                TyirType::Object(_) | TyirType::Optional(OptionalBase::Object(_)),
                TyirType::Object(_) | TyirType::Optional(OptionalBase::Object(_)),
            ) => self.identical(left, right, span),
            // A tagged union holds `NotImplemented` when its tag says so (CLS-21).
            (union, TyirType::NOT_IMPLEMENTED) if self.is_tagged(union) => {
                self.holds_not_implemented(left, span)
            }
            (TyirType::NOT_IMPLEMENTED, union) if self.is_tagged(union) => {
                self.holds_not_implemented(right, span)
            }
            (TyirType::Optional(_), _) => self.is_none(left, span),
            (_, TyirType::Optional(_)) => self.is_none(right, span),
            (left, right) => self.constant(
                Constant::Bool(left == TyirType::Unit && right == TyirType::Unit),
                span,
            ),
        };
        if is {
            return holds;
        }
        self.builder
            .push_value(Operation::BoolNot(holds), TyirType::Bool, span)
    }

    /// Returns whether a tagged union holds `NotImplemented`, the one object of its type.
    fn holds_not_implemented(&mut self, union: Lowered, span: Span) -> ValueId {
        let (_, items) = self.item_types(union.ty);
        let Some(position) = items
            .iter()
            .skip(1)
            .position(|item| *item == TyirType::NOT_IMPLEMENTED)
        else {
            return self.constant(Constant::Bool(false), span);
        };
        let tag = self.borrowed_item(union, 0, TyirType::Int, span).value;
        let expected = self.constant(Constant::Int(position.to_string()), span);
        self.builder.push_value(
            Operation::Compare {
                kind: typy_tyir::ScalarKind::Int,
                comparison: Comparison::Equal,
                left: tag,
                right: expected,
            },
            TyirType::Bool,
            span,
        )
    }

    /// Returns whether two `bool` or `bool | None` values are the same object: both `None`,
    /// or both the same `bool` (EXP-08).
    fn same_singleton(&mut self, left: Lowered, right: Lowered, span: Span) -> ValueId {
        match (left.ty, right.ty) {
            (TyirType::Bool, TyirType::Bool) => {
                self.compare(CompareOperator::Eq, left, right, span)
            }
            (TyirType::Bool, _) => self.same_singleton(right, left, span),
            (_, TyirType::Bool) => {
                self.optional_branch(
                    left,
                    TyirType::Bool,
                    span,
                    |lowerer| {
                        Self::borrowed(
                            lowerer.constant(Constant::Bool(false), span),
                            TyirType::Bool,
                        )
                    },
                    |lowerer, value| {
                        let same = lowerer.same_singleton(value, right, span);
                        Self::borrowed(same, TyirType::Bool)
                    },
                )
                .value
            }
            _ => {
                self.optional_branch(
                    left,
                    TyirType::Bool,
                    span,
                    |lowerer| Self::borrowed(lowerer.is_none(right, span), TyirType::Bool),
                    |lowerer, value| {
                        let same = lowerer
                            .optional_branch(
                                right,
                                TyirType::Bool,
                                span,
                                |lowerer| {
                                    Self::borrowed(
                                        lowerer.constant(Constant::Bool(false), span),
                                        TyirType::Bool,
                                    )
                                },
                                |lowerer, other| {
                                    let same = lowerer.same_singleton(value, other, span);
                                    Self::borrowed(same, TyirType::Bool)
                                },
                            )
                            .value;
                        Self::borrowed(same, TyirType::Bool)
                    },
                )
                .value
            }
        }
    }

    /// Compares two values whose types the checker accepted; the operands are not released.
    /// Returns `left == right`, or `left != right` when not `equal`, for two objects of any
    /// classes.
    fn objects_equality(
        &mut self,
        equal: bool,
        left: Lowered,
        right: Lowered,
        span: Span,
    ) -> ValueId {
        let left = self.bits(Self::borrowed(left.value, left.ty), span);
        let right = self.bits(Self::borrowed(right.value, right.ty), span);
        let found = self
            .call_runtime(RuntimeFunction::ObjectsEqual, vec![left, right], span)
            .value;
        if equal {
            return found;
        }
        self.builder
            .push_value(Operation::BoolNot(found), TyirType::Bool, span)
    }

    pub(crate) fn compare(
        &mut self,
        operator: CompareOperator,
        left: Lowered,
        right: Lowered,
        span: Span,
    ) -> ValueId {
        let comparison = match operator {
            CompareOperator::Eq => Comparison::Equal,
            CompareOperator::NotEq => Comparison::NotEqual,
            CompareOperator::Lt => Comparison::Less,
            CompareOperator::LtE => Comparison::LessEqual,
            CompareOperator::Gt => Comparison::Greater,
            CompareOperator::GtE => Comparison::GreaterEqual,
            CompareOperator::Is | CompareOperator::IsNot => {
                return self.identity(operator == CompareOperator::Is, left, right, span);
            }
            CompareOperator::In | CompareOperator::NotIn => {
                let found = self.contains(left, right, span);
                if operator == CompareOperator::In {
                    return found;
                }
                return self
                    .builder
                    .push_value(Operation::BoolNot(found), TyirType::Bool, span);
            }
        };
        // An optional value equals `None` only when it holds none (EXP-06).
        if matches!(comparison, Comparison::Equal | Comparison::NotEqual)
            && (matches!(left.ty, TyirType::Optional(_))
                || matches!(right.ty, TyirType::Optional(_)))
        {
            return self.optional_equality(operator, left, right, span);
        }
        let kind = match (left.ty, right.ty) {
            (TyirType::Tuple(_), _) => return self.compare_tuples(operator, left, right, span),
            (left_type, right_type) if equal_by_type(left_type, right_type, comparison) => {
                return self.objects_equality(comparison == Comparison::Equal, left, right, span);
            }
            // An instance of a class without `__eq__` is equal only to itself (CLS-07), and so
            // is an exception, whose classes `__eq__` the checker does not call (EXC-20).
            (TyirType::Object(id), _)
                if id.class_index().is_some()
                    || id == typy_tyir::TypeId::TYPE
                    || id == typy_tyir::TypeId::EXCEPTION =>
            {
                return self.instance_equality(comparison == Comparison::Equal, left, right, span);
            }
            (TyirType::LIST, _) => {
                if matches!(comparison, Comparison::Equal | Comparison::NotEqual) {
                    return self.list_equality(comparison, left, right, span);
                }
                let code = self.constant(Constant::Int(comparison.code().to_string()), span);
                return self
                    .call_runtime(
                        RuntimeFunction::ListCompare,
                        vec![left.value, right.value, code],
                        span,
                    )
                    .value;
            }
            (TyirType::DICT | TyirType::SET, _) => {
                return self.compare_collections(comparison, left, right, span);
            }
            (TyirType::RANGE | TyirType::SLICE, _) => {
                return self.compare_ranges(comparison, left, right, span);
            }
            (TyirType::Bits, _) => {
                unreachable!("list items are converted before they are compared")
            }
            (TyirType::Optional(_), _) => {
                unreachable!("the checker refuses ordering an optional value")
            }
            (TyirType::Unit, TyirType::Unit) => {
                return self.constant(Constant::Bool(comparison == Comparison::Equal), span);
            }
            (TyirType::Int, TyirType::Float) => {
                return self.compare_int_float(left.value, right.value, comparison, span);
            }
            (TyirType::Float, TyirType::Int) => {
                return self.compare_int_float(right.value, left.value, mirrored(comparison), span);
            }
            (TyirType::Int, _) => ScalarKind::Int,
            (TyirType::Float, _) => ScalarKind::Float,
            (TyirType::Bool, _) => ScalarKind::Bool,
            (TyirType::BYTES | TyirType::BYTEARRAY, _) => {
                return self.compare_bytes(left, right, comparison, span);
            }
            (TyirType::Object(_), _) => ScalarKind::Str,
            (TyirType::Unit, _) => {
                unreachable!("the checker refuses comparing None with other types")
            }
        };
        self.builder.push_value(
            Operation::Compare {
                kind,
                comparison,
                left: left.value,
                right: right.value,
            },
            TyirType::Bool,
            span,
        )
    }

    /// Compares two ranges with `==` or `!=`, by the values they hold (DAT-17).
    fn compare_ranges(
        &mut self,
        comparison: Comparison,
        left: Lowered,
        right: Lowered,
        span: Span,
    ) -> ValueId {
        let function = if left.ty == TyirType::SLICE {
            RuntimeFunction::SliceEqual
        } else {
            RuntimeFunction::RangeEqual
        };
        let equal = self
            .call_runtime(function, vec![left.value, right.value], span)
            .value;
        if comparison == Comparison::Equal {
            equal
        } else {
            self.builder
                .push_value(Operation::BoolNot(equal), TyirType::Bool, span)
        }
    }

    /// Compares two dicts for equality, or two sets, which order as subsets and supersets;
    /// the runtime tests both.
    fn compare_collections(
        &mut self,
        comparison: Comparison,
        left: Lowered,
        right: Lowered,
        span: Span,
    ) -> ValueId {
        if left.ty == TyirType::SET {
            let code = self.constant(Constant::Int(comparison.code().to_string()), span);
            return self
                .call_runtime(
                    RuntimeFunction::SetCompare,
                    vec![left.value, right.value, code],
                    span,
                )
                .value;
        }
        let equal = self
            .call_runtime(
                RuntimeFunction::DictEqual,
                vec![left.value, right.value],
                span,
            )
            .value;
        if comparison == Comparison::Equal {
            return equal;
        }
        self.builder
            .push_value(Operation::BoolNot(equal), TyirType::Bool, span)
    }

    /// CPython compares an `int` with a `float` exactly, without converting the `int` first.
    fn compare_int_float(
        &mut self,
        int: ValueId,
        float: ValueId,
        comparison: Comparison,
        span: Span,
    ) -> ValueId {
        let code = self.constant(Constant::Int(comparison.code().to_string()), span);
        self.builder.push_value(
            Operation::CallRuntime {
                function: RuntimeFunction::CompareIntFloat,
                arguments: vec![int, float, code],
            },
            TyirType::Bool,
            span,
        )
    }
}

/// Returns the comparison with its operands swapped: `a < b` is `b > a`.
fn mirrored(comparison: Comparison) -> Comparison {
    match comparison {
        Comparison::Less => Comparison::Greater,
        Comparison::LessEqual => Comparison::GreaterEqual,
        Comparison::Greater => Comparison::Less,
        Comparison::GreaterEqual => Comparison::LessEqual,
        same => same,
    }
}

/// Returns true for `==` and `!=` with an operand whose object's type decides: a protocol
/// value, an object of any class that satisfies the protocol, through the `equal` slot of the
/// class (ADR-0041); a `ctypes` object, equal only to itself (FFI-03); and a function object
/// (FUN-05).
fn equal_by_type(left: TyirType, right: TyirType, comparison: Comparison) -> bool {
    let by_type = |ty: TyirType| {
        matches!(
            ty,
            TyirType::UNION | TyirType::OPEN | TyirType::CDATA | TyirType::FUNCTION
        )
    };
    matches!(comparison, Comparison::Equal | Comparison::NotEqual)
        && (by_type(left) || by_type(right))
}

impl FunctionLowerer<'_> {
    /// Compares two bytes-like values, `bytes` or bytearrays, by their bytes (LIB-28).
    fn compare_bytes(
        &mut self,
        left: Lowered,
        right: Lowered,
        comparison: Comparison,
        span: Span,
    ) -> ValueId {
        let left = self.bytes_view(left, span);
        let right = self.bytes_view(right, span);
        let code = self.constant(Constant::Int(comparison.code().to_string()), span);
        self.call_runtime(
            RuntimeFunction::BytesCompare,
            vec![left.value, right.value, code],
            span,
        )
        .value
    }
}

#[cfg(test)]
mod tests;
