//! Tests of `self_type`.

use crate::types::Type;

#[test]
fn self_takes_the_type_of_what_a_call_is_made_through() {
    let own = Type::self_of(Type::Int);
    assert!(own.has_self());
    assert_eq!(own.with_self(Some(&Type::Str)), Type::Str);
    assert_eq!(own.with_self(None), Type::Int);
    assert_eq!(
        Type::optional(own.clone()).with_self(Some(&Type::Str)),
        Type::optional(Type::Str)
    );
    let listed = Type::List(Box::new(own.clone()));
    assert_eq!(listed.with_self(None), Type::List(Box::new(Type::Int)));
    assert!(listed.has_nested_self());
    assert!(!Type::optional(own.clone()).has_nested_self());
    assert!(!own.has_nested_self());
    assert_eq!(Type::Float.with_self(Some(&Type::Str)), Type::Float);
    assert_eq!(own.value_type(), Type::Int);
}

#[test]
fn a_plain_self_reads_as_the_receiver_and_a_nested_one_as_the_declaring_class() {
    let own = Type::self_of(Type::Int);
    let listed = Type::List(Box::new(own.clone()));
    assert!(own.is_plain_self());
    assert!(Type::optional(own.clone()).is_plain_self());
    assert!(!listed.is_plain_self());
    assert!(!Type::Int.is_plain_self());
    assert_eq!(own.read_through(&Type::Str), Type::Str);
    assert_eq!(
        Type::optional(own.clone()).read_through(&Type::Str),
        Type::optional(Type::Str)
    );
    assert_eq!(
        listed.read_through(&Type::Str),
        Type::List(Box::new(Type::Int))
    );
    assert_eq!(Type::Float.read_through(&Type::Str), Type::Float);
}
