//! Tests of `guard_type`.

use super::GuardKind;
use crate::types::Type;

#[test]
fn a_guard_is_written_as_its_form_and_held_as_a_bool() {
    let guard = Type::guard(GuardKind::TypeIs, Type::Int);
    assert_eq!(guard.to_string(), "TypeIs[int]");
    assert_eq!(
        Type::guard(GuardKind::TypeGuard, Type::Str).to_string(),
        "TypeGuard[str]"
    );
    assert_eq!(guard.without_guard(), Type::Bool);
    assert_eq!(guard.value_type(), Type::Bool);
    assert_eq!(guard.without_declared_forms(), Type::Bool);
    assert!(Type::Bool.is_assignable_to(&guard));
    assert!(guard.is_assignable_to(&Type::Bool));
    assert_eq!(Type::Int.without_guard(), Type::Int);
}

#[test]
fn a_guard_s_parameter_must_hold_a_container_target_as_the_same_object() {
    use typy_diagnostics::{FileId, Span, TextOffset};
    let at = Span::empty(FileId(0), TextOffset(0));
    let ints = Type::List(Box::new(Type::Int));
    let objects = Type::List(Box::new(Type::Object));
    let refused = super::never_the_same(&ints, &objects, at).unwrap();
    assert_eq!(refused.code().to_string(), "E0202");
    for given in [
        Type::Object,
        Type::Any,
        Type::optional(ints.clone()),
        Type::union(vec![Type::Int, ints.clone()]),
    ] {
        assert!(
            super::never_the_same(&ints, &given, at).is_none(),
            "{given}"
        );
    }
    assert!(super::never_the_same(&Type::Int, &objects, at).is_none());
    assert!(super::never_the_same(&ints, &Type::Error, at).is_none());
}
