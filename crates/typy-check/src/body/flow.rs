//! What is known on every path to a point of a body: which variables are assigned (TYP-12),
//! and which optional variables and attribute paths are not `None` there (TYP-13, TYP-38).

use std::collections::BTreeSet;

use super::attribute_path::{Paths, attribute_path};
use crate::typed::{LiteralTest, SymbolId, TypedConstant, TypedExpr, TypedExprKind, TypedPattern};
use crate::types::Type;
use typy_source::syntax::{BoolOperator, CompareOperator, UnaryOperator};

/// One thing known of a variable at a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Fact {
    /// The variable is assigned on every path.
    Assigned(SymbolId),
    /// The variable, of type `T | None`, is not `None` on every path.
    NotNone(SymbolId),
    /// The attribute at this position of the instance `__init__` builds is assigned on every
    /// path (CLS-01).
    Attribute(usize),
    /// The variable holds a value of the type at this position of the function's table of
    /// narrowed types on every path, as an `isinstance` test showed (TYP-07).
    Narrowed(SymbolId, u32),
    /// The attribute path at this position of the function's table of paths, of type
    /// `T | None`, is not `None` on every path, as mypy narrows it (TYP-38, ADR-0124).
    PathNotNone(u32),
}

/// What holds on every path to a point; `None` when the point cannot be reached.
pub(super) type Assigned = Option<BTreeSet<Fact>>;

/// Returns what holds where two paths join: what holds on both.
pub(super) fn meet(left: Assigned, right: Assigned) -> Assigned {
    match (left, right) {
        (None, other) | (other, None) => other,
        (Some(left), Some(right)) => Some(left.intersection(&right).copied().collect()),
    }
}

/// Returns the variable an expression reads, also through what an earlier test showed of it:
/// the value it holds when it is not `None`, or an instance of a derived class (TYP-07). An
/// assignment expression is its variable, which holds its value (EXP-13).
pub(super) fn narrowable_variable(expression: &TypedExpr) -> Option<SymbolId> {
    match &expression.kind {
        TypedExprKind::Local(symbol)
        | TypedExprKind::ModuleVariable(symbol)
        | TypedExprKind::Named { target: symbol, .. } => Some(*symbol),
        TypedExprKind::Unwrap(inner) | TypedExprKind::Downcast(inner) => narrowable_variable(inner),
        _ => None,
    }
}

fn optional_variable(expression: &TypedExpr) -> Option<SymbolId> {
    match &expression.kind {
        TypedExprKind::Local(symbol)
        | TypedExprKind::ModuleVariable(symbol)
        | TypedExprKind::Named { target: symbol, .. }
            if matches!(expression.ty, Type::Optional(_)) =>
        {
            Some(*symbol)
        }
        TypedExprKind::Unwrap(inner) => optional_variable(inner),
        // A read an `isinstance` test narrowed to a `T | None` (TYP-14).
        TypedExprKind::Downcast(inner) if matches!(expression.ty, Type::Optional(_)) => {
            narrowable_variable(inner)
        }
        _ => None,
    }
}

fn is_none(expression: &TypedExpr) -> bool {
    matches!(
        expression.kind,
        TypedExprKind::Constant(TypedConstant::None)
    )
}

/// Returns whether a test may hold and whether it may fail when the program runs, as the
/// types decide it: `True` and `False` decide themselves, an `isinstance` test of a value no
/// tested class takes never holds, and one every value passes never fails (TYP-34,
/// ADR-0111). A value's static type holds for each of its values, so a branch the test rules
/// out never runs. With `literals`, a comparison of a variable of literal types with
/// constants decides too, as the check of an overloaded function's body reads it (TYP-29).
pub(super) fn test_reach(test: &TypedExpr, literals: bool) -> (bool, bool) {
    match &test.kind {
        TypedExprKind::Compare {
            narrowing: Some(narrowing),
            ..
        } if literals => (narrowing.holds.reached, narrowing.fails.reached),
        TypedExprKind::Compare {
            left,
            operators,
            comparators,
            narrowing: None,
        } if operators.len() == 1 => none_test_reach(left, operators[0], &comparators[0]),
        TypedExprKind::Constant(TypedConstant::Bool(value)) => (*value, !*value),
        TypedExprKind::IsInstance(isinstance) => {
            let optional = matches!(isinstance.value.ty, Type::Optional(_));
            let may_hold = isinstance.always
                || isinstance.none_matches
                || !isinstance.checks.is_empty()
                || !isinstance.held.is_empty();
            let may_fail = !(isinstance.always && (!optional || isinstance.none_matches));
            // A `TypeGuard` call may be false for a value of its type (TYP-31).
            let inexact = isinstance.guard.as_ref().is_some_and(|guard| !guard.exact);
            (may_hold, may_fail || inexact)
        }
        TypedExprKind::Unary {
            operator: UnaryOperator::Not,
            operand,
        } => {
            let (may_hold, may_fail) = test_reach(operand, literals);
            (may_fail, may_hold)
        }
        TypedExprKind::BoolOp { operator, values } => {
            let reach: Vec<(bool, bool)> = values
                .iter()
                .map(|value| test_reach(value, literals))
                .collect();
            match operator {
                BoolOperator::And => (
                    reach.iter().all(|(may_hold, _)| *may_hold),
                    reach.iter().any(|(_, may_fail)| *may_fail),
                ),
                BoolOperator::Or => (
                    reach.iter().any(|(may_hold, _)| *may_hold),
                    reach.iter().all(|(_, may_fail)| *may_fail),
                ),
            }
        }
        _ => (true, true),
    }
}

/// Returns whether `left operator right` may hold and may fail, as the types decide it: a
/// value of type `None` is always `None`, and one of a type that does not hold `None`
/// never is, as a copy made for an overload's calls shows of a parameter the overload fixes
/// (TYP-34, ADR-0138). A type that holds a type parameter is decided by each copy instead.
fn none_test_reach(left: &TypedExpr, operator: CompareOperator, right: &TypedExpr) -> (bool, bool) {
    let tested = match (is_none(left), is_none(right)) {
        (false, true) => left,
        (true, false) => right,
        _ => return (true, true),
    };
    let ty = &tested.ty;
    let (is, is_not) = if matches!(ty, Type::NoneType) {
        (true, false)
    } else if !ty.has_parameter()
        && !matches!(ty, Type::Error)
        && !Type::NoneType.is_assignable_to(ty)
    {
        (false, true)
    } else {
        return (true, true);
    };
    match operator {
        CompareOperator::Is => (is, is_not),
        CompareOperator::IsNot => (is_not, is),
        _ => (true, true),
    }
}

/// Returns whether a pattern may match, as the types decide its tests (TYP-34).
pub(super) fn pattern_reach(pattern: &TypedPattern, literals: bool) -> bool {
    match pattern {
        TypedPattern::Test(test) => test_reach(test, literals).0,
        TypedPattern::Bind(..) => true,
        TypedPattern::All(steps) => steps.iter().all(|step| pattern_reach(step, literals)),
        TypedPattern::Any(alternatives) => alternatives
            .iter()
            .any(|alternative| pattern_reach(alternative, literals)),
    }
}

/// Returns the facts a comparison of a variable with constants gives when it holds and when
/// it fails: the literal types it narrows the variable to, and that it is not `None`.
fn literal_facts(narrowing: &LiteralTest) -> (BTreeSet<Fact>, BTreeSet<Fact>) {
    let facts = |position: Option<u32>, not_none: bool| {
        let mut facts = BTreeSet::new();
        if let Some(position) = position {
            facts.insert(Fact::Narrowed(narrowing.variable, position));
        }
        if not_none {
            facts.insert(Fact::NotNone(narrowing.variable));
        }
        facts
    };
    (
        facts(narrowing.holds.narrowed, narrowing.holds.not_none),
        facts(narrowing.fails.narrowed, narrowing.fails.not_none),
    )
}

/// Returns the fact that an optional variable, or an optional attribute path, which `paths`
/// gives a position, is not `None`; `None` for any other expression.
fn not_none_fact(expression: &TypedExpr, paths: &mut Paths) -> Option<Fact> {
    if let Some(variable) = optional_variable(expression) {
        return Some(Fact::NotNone(variable));
    }
    if !matches!(expression.ty, Type::Optional(_)) {
        return None;
    }
    attribute_path(expression).map(|path| Fact::PathNotNone(paths.intern(path)))
}

/// Returns the facts a test gives when it holds and when it fails: `x is not None` and a
/// truth test of `x` show `x` is not `None` when they hold, and `x is None` when it fails;
/// `x` is a variable or an attribute path, which `paths` gives a position (TYP-38).
pub(super) fn test_facts(test: &TypedExpr, paths: &mut Paths) -> (BTreeSet<Fact>, BTreeSet<Fact>) {
    let none = BTreeSet::new;
    match &test.kind {
        // A comparison with constants narrows the variable to literal types (TYP-28).
        TypedExprKind::Compare {
            narrowing: Some(narrowing),
            ..
        } => literal_facts(narrowing),
        TypedExprKind::Compare {
            left,
            operators,
            comparators,
            ..
        } if operators.len() == 1 => {
            let right = &comparators[0];
            let fact = match (is_none(left), is_none(right)) {
                (false, true) => not_none_fact(left, paths),
                (true, false) => not_none_fact(right, paths),
                _ => None,
            };
            let Some(fact) = fact else {
                return (none(), none());
            };
            let fact = BTreeSet::from([fact]);
            match operators[0] {
                CompareOperator::IsNot => (fact, none()),
                CompareOperator::Is => (none(), fact),
                _ => (none(), none()),
            }
        }
        TypedExprKind::IsInstance(isinstance) => {
            let Some(symbol) = narrowable_variable(&isinstance.value) else {
                return (none(), none());
            };
            let mut holds = none();
            if let Some(narrowed) = isinstance.narrowed {
                holds.insert(Fact::Narrowed(symbol, narrowed));
                if matches!(isinstance.value.ty, Type::Optional(_)) {
                    holds.insert(Fact::NotNone(symbol));
                }
            }
            let mut fails: BTreeSet<Fact> = isinstance
                .otherwise
                .map(|otherwise| BTreeSet::from([Fact::Narrowed(symbol, otherwise)]))
                .unwrap_or_default();
            // A test that `None` passes shows an optional is not `None` where it fails; a
            // `TypeGuard` call that fails shows nothing (TYP-31).
            let exact = isinstance.guard.as_ref().is_none_or(|guard| guard.exact);
            if exact && isinstance.none_matches && matches!(isinstance.value.ty, Type::Optional(_))
            {
                fails.insert(Fact::NotNone(symbol));
            }
            (holds, fails)
        }
        TypedExprKind::Unary {
            operator: UnaryOperator::Not,
            operand,
        } => {
            let (holds, fails) = test_facts(operand, paths);
            (fails, holds)
        }
        // `bool(x)` holds where `x` does, as an operand of `and` or `or` tested for its truth
        // reads it (EXP-09).
        TypedExprKind::Builtin {
            builtin: crate::builtin::Builtin::Bool,
            arguments,
        } if arguments.len() == 1 => test_facts(&arguments[0], paths),
        TypedExprKind::BoolOp { operator, values } => {
            let facts: Vec<_> = values
                .iter()
                .map(|value| test_facts(value, paths))
                .collect();
            // `a and b` holds when every operand holds; it fails when one fails after the ones
            // before it held. `or` is the same with holding and failing exchanged.
            let (decides, passes): (Vec<_>, Vec<_>) = match operator {
                BoolOperator::And => facts
                    .into_iter()
                    .map(|(holds, fails)| (fails, holds))
                    .unzip(),
                BoolOperator::Or => facts.into_iter().unzip(),
            };
            let all: BTreeSet<Fact> = passes.iter().flatten().copied().collect();
            let mut before = BTreeSet::new();
            let mut any: Option<BTreeSet<Fact>> = None;
            for (decide, pass) in decides.into_iter().zip(passes) {
                let here: BTreeSet<Fact> = before.union(&decide).copied().collect();
                any = Some(match any {
                    None => here,
                    Some(any) => any.intersection(&here).copied().collect(),
                });
                before.extend(pass);
            }
            let any = any.unwrap_or_default();
            match operator {
                BoolOperator::And => (all, any),
                BoolOperator::Or => (any, all),
            }
        }
        _ => match not_none_fact(test, paths) {
            Some(fact) => (BTreeSet::from([fact]), none()),
            None => (none(), none()),
        },
    }
}
