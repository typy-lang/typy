//! Tests of `generic`.

use super::{TypeParameter, infer};
use crate::types::Type;
use typy_diagnostics::{FileId, Span, TextOffset};

fn parameter(index: usize, bound: Option<Type>) -> Type {
    Type::parameter(TypeParameter {
        owner: Span::empty(FileId(0), TextOffset(4)),
        index,
        name: format!("T{index}"),
        bound,
        constraints: Vec::new(),
        default: None,
        kind: super::TypeParameterKind::Type,
    })
}

fn owner() -> Span {
    Span::empty(FileId(0), TextOffset(4))
}

#[test]
fn arguments_solve_the_parameters_they_meet() {
    let (first, second) = (parameter(0, None), parameter(1, None));
    let mut solved = vec![None, None];
    let pairs = Type::Dict(
        Box::new(first.clone()),
        Box::new(Type::List(Box::new(second.clone()))),
    );
    let given = Type::Dict(
        Box::new(Type::Str),
        Box::new(Type::List(Box::new(Type::Int))),
    );
    infer(&pairs, &given, owner(), &mut solved);
    assert_eq!(solved, vec![Some(Type::Str), Some(Type::Int)]);
    let mut solved = vec![None, None];
    infer(&first, &Type::Int, owner(), &mut solved);
    infer(&first, &Type::Str, owner(), &mut solved);
    infer(&first, &Type::Int, owner(), &mut solved);
    assert_eq!(solved[0], Some(Type::union(vec![Type::Int, Type::Str])));
    let optional = Type::optional(second.clone());
    infer(&optional, &Type::NoneType, owner(), &mut solved);
    assert_eq!(solved[1], None);
    infer(&optional, &Type::Bytes, owner(), &mut solved);
    assert_eq!(solved[1], Some(Type::Bytes));
}

#[test]
fn a_parameter_is_held_as_itself_or_where_its_bound_is() {
    let free = parameter(0, None);
    let bounded = parameter(1, Some(Type::Str));
    assert!(free.is_assignable_to(&free));
    assert!(!free.is_assignable_to(&Type::Str));
    assert!(bounded.is_assignable_to(&Type::Str));
    assert!(bounded.is_upcast_to(&Type::Str));
    assert!(!bounded.is_upcast_to(&bounded));
    assert!(!Type::Str.is_assignable_to(&bounded));
    assert_eq!(bounded.with_article(), "a value of type T1");
    // A parameter of another definition is neither solved nor replaced here.
    let other = Type::parameter(TypeParameter {
        owner: Span::empty(FileId(0), TextOffset(9)),
        index: 0,
        name: "U".to_owned(),
        bound: None,
        constraints: Vec::new(),
        default: None,
        kind: super::TypeParameterKind::Type,
    });
    let mut solved = vec![None];
    infer(&other, &Type::Int, owner(), &mut solved);
    assert_eq!(solved, vec![None]);
    assert_eq!(other.substituted(owner(), &[Type::Int]), other);
    // A wider second value widens the solution.
    let mut solved = vec![Some(Type::Bool)];
    infer(
        &free,
        &Type::union(vec![Type::Bool, Type::Str]),
        owner(),
        &mut solved,
    );
    assert_eq!(solved, vec![Some(Type::union(vec![Type::Bool, Type::Str]))]);
}

#[test]
fn every_shape_of_parameter_solves_from_its_argument() {
    let first = parameter(0, None);
    let pair = Type::Tuple(vec![first.clone(), Type::Str]);
    let mut solved = vec![None];
    infer(&pair, &Type::Tuple(vec![Type::Int]), owner(), &mut solved);
    assert_eq!(solved, vec![None]);
    infer(
        &pair,
        &Type::Tuple(vec![Type::Int, Type::Str]),
        owner(),
        &mut solved,
    );
    assert_eq!(solved, vec![Some(Type::Int)]);
    let mut solved = vec![None];
    let items = Type::Iterable(Box::new(first.clone()));
    infer(&items, &Type::Int, owner(), &mut solved);
    assert_eq!(solved, vec![None]);
    infer(
        &items,
        &Type::List(Box::new(Type::Bytes)),
        owner(),
        &mut solved,
    );
    assert_eq!(solved, vec![Some(Type::Bytes)]);
    let mut solved = vec![None, None];
    let either = Type::union(vec![first.clone(), Type::Str]);
    infer(&either, &Type::Str, owner(), &mut solved);
    assert_eq!(solved, vec![None, None]);
    infer(&either, &Type::Int, owner(), &mut solved);
    assert_eq!(solved[0], Some(Type::Int));
    let two = Type::union(vec![first.clone(), parameter(1, None)]);
    let mut solved = vec![None, None];
    infer(&two, &Type::Int, owner(), &mut solved);
    assert_eq!(solved, vec![None, None]);
    let of_tuple = Type::TupleOf(Box::new(first.clone()));
    let mut solved = vec![None];
    infer(
        &of_tuple,
        &Type::Tuple(vec![Type::Int, Type::Int]),
        owner(),
        &mut solved,
    );
    assert_eq!(solved, vec![Some(Type::Int)]);
    let copy = |root: u32, argument: Type| {
        let mut class = crate::class_type::InstanceClass::root(crate::typed::ClassId(9), "Box");
        class.generic = Some((crate::typed::ClassId(root), vec![argument]));
        Type::instance(class)
    };
    let mut solved = vec![None];
    infer(
        &copy(1, first.clone()),
        &copy(2, Type::Int),
        owner(),
        &mut solved,
    );
    assert_eq!(solved, vec![None]);
    infer(
        &copy(1, first.clone()),
        &copy(1, Type::Int),
        owner(),
        &mut solved,
    );
    assert_eq!(solved, vec![Some(Type::Int)]);
    assert!(copy(1, first).has_parameter());
}

#[test]
fn a_substitution_replaces_each_parameter_in_place() {
    let first = parameter(0, None);
    let shape = Type::Tuple(vec![
        Type::List(Box::new(first.clone())),
        Type::optional(first.clone()),
        Type::Str,
    ]);
    let made = shape.substituted(owner(), &[Type::Int]);
    assert_eq!(
        made,
        Type::Tuple(vec![
            Type::List(Box::new(Type::Int)),
            Type::optional(Type::Int),
            Type::Str
        ])
    );
    assert!(shape.has_parameter());
    assert!(!made.has_parameter());
    assert_eq!(first.substituted(owner(), &[]), first);
}

fn variadic(index: usize, kind: super::TypeParameterKind, default: Option<Type>) -> Type {
    Type::parameter(TypeParameter {
        owner: owner(),
        index,
        name: format!("V{index}"),
        bound: None,
        constraints: Vec::new(),
        default,
        kind,
    })
}

fn signed(
    name: &str,
    kind: typy_source::syntax::ParameterKind,
    ty: Type,
) -> crate::CallableParameter {
    crate::CallableParameter {
        name: name.to_owned(),
        kind,
        ty,
        default: None,
    }
}

#[test]
fn gen_06_a_type_variable_tuple_takes_the_items_between_the_others() {
    let first = parameter(0, None);
    let tuple = variadic(1, super::TypeParameterKind::TypeTuple, None);
    let items = Type::Tuple(vec![first.clone(), tuple.clone()]);
    let mut solved = vec![None, None];
    infer(
        &items,
        &Type::Tuple(vec![Type::Int, Type::Str, Type::Float]),
        owner(),
        &mut solved,
    );
    assert_eq!(solved[0], Some(Type::Int));
    assert_eq!(solved[1], Some(Type::Tuple(vec![Type::Str, Type::Float])));
    // Too few items solve nothing, and a type that is no tuple never solves a `*Ts`.
    let mut solved = vec![None, None];
    infer(&items, &Type::Tuple(Vec::new()), owner(), &mut solved);
    infer(&tuple, &Type::Int, owner(), &mut solved);
    assert_eq!(solved, vec![None, None]);
    // Replaced, it stands for the types of its argument among the items.
    let made = Type::Tuple(vec![Type::Bool, tuple.clone()]).substituted(
        owner(),
        &[Type::Int, Type::Tuple(vec![Type::Str, Type::Bytes])],
    );
    assert_eq!(made, Type::Tuple(vec![Type::Bool, Type::Str, Type::Bytes]));
    let callable = Type::Callable {
        parameters: vec![Type::Int, tuple.clone()],
        returns: Box::new(first.clone()),
    };
    let mut solved = vec![None, None];
    infer(
        &callable,
        &Type::Callable {
            parameters: vec![Type::Int, Type::Str],
            returns: Box::new(Type::Bool),
        },
        owner(),
        &mut solved,
    );
    assert_eq!(
        solved,
        vec![Some(Type::Bool), Some(Type::Tuple(vec![Type::Str]))]
    );
    assert_eq!(
        callable.substituted(owner(), &[Type::Bool, Type::Tuple(vec![Type::Str])]),
        Type::Callable {
            parameters: vec![Type::Int, Type::Str],
            returns: Box::new(Type::Bool),
        }
    );
}

#[test]
fn gen_06_a_parameter_specification_takes_a_signature_with_its_names() {
    use typy_source::syntax::ParameterKind;
    let result = parameter(0, None);
    let spec = variadic(1, super::TypeParameterKind::Parameters, None);
    let callable = Type::Callable {
        parameters: vec![Type::Str, spec.clone()],
        returns: Box::new(result.clone()),
    };
    let given = Type::SignedCallable {
        parameters: vec![
            signed("prefix", ParameterKind::Normal, Type::Str),
            signed("count", ParameterKind::KeywordOnly, Type::Int),
        ]
        .into(),
        returns: Box::new(Type::Float),
    };
    let mut solved = vec![None, None];
    infer(&callable, &given, owner(), &mut solved);
    let rest = Type::Parameters(vec![signed("count", ParameterKind::KeywordOnly, Type::Int)]);
    assert_eq!(solved, vec![Some(Type::Float), Some(rest.clone())]);
    let made = callable.substituted(owner(), &[Type::Float, rest]);
    let Type::SignedCallable {
        parameters,
        returns,
    } = &made
    else {
        panic!("{made:?}");
    };
    assert_eq!(parameters[0].kind, ParameterKind::PositionalOnly);
    assert_eq!(parameters[1].name, "count");
    assert_eq!(**returns, Type::Float);
    assert_eq!(made.to_string(), "def (str, *, count: int) -> float");
    // The value of the function given fits the type, and one by position does where the
    // first parameter is passed by position.
    assert!(given.is_assignable_to(&made));
    assert!(!made.is_assignable_to(&given));
    let mut solved = vec![None, None];
    infer(&spec, &Type::Int, owner(), &mut solved);
    infer(&callable, &Type::Int, owner(), &mut solved);
    assert_eq!(solved, vec![None, None]);
}

#[test]
fn gen_06_a_parameter_no_argument_solves_takes_its_default() {
    let first = parameter(0, None);
    let defaulted = variadic(1, super::TypeParameterKind::Type, Some(first.clone()));
    let Type::Parameter(second) = &defaulted else {
        panic!("a parameter");
    };
    let Type::Parameter(first_parameter) = &first else {
        panic!("a parameter");
    };
    let parameters = [first_parameter.as_ref().clone(), second.as_ref().clone()];
    let solved = super::with_defaults(&parameters, vec![Some(Type::Str), None]);
    assert_eq!(solved, vec![Some(Type::Str), Some(Type::Str)]);
    let solved = super::with_defaults(&parameters, vec![None, Some(Type::Int)]);
    assert_eq!(solved, vec![None, Some(Type::Int)]);
}

#[test]
fn gen_06_a_tuple_a_type_parameter_stands_for_is_not_spliced() {
    let held = parameter(0, None);
    let items = Type::Tuple(vec![held.clone(), Type::Int]);
    let pair = Type::Tuple(vec![Type::Str, Type::Str]);
    assert_eq!(
        items.substituted(owner(), std::slice::from_ref(&pair)),
        Type::Tuple(vec![pair.clone(), Type::Int])
    );
    let callable = Type::Callable {
        parameters: vec![held],
        returns: Box::new(Type::Int),
    };
    assert_eq!(
        callable.substituted(owner(), std::slice::from_ref(&pair)),
        Type::Callable {
            parameters: vec![pair],
            returns: Box::new(Type::Int),
        }
    );
}

#[test]
fn an_abstract_collection_solves_from_another_by_its_items() {
    use crate::abstract_type::AbstractCollection;
    let other = Type::parameter(TypeParameter {
        owner: Span::empty(FileId(0), TextOffset(9)),
        index: 0,
        name: "U".to_owned(),
        bound: None,
        constraints: Vec::new(),
        default: None,
        kind: super::TypeParameterKind::Type,
    });
    let wanted = AbstractCollection::Sequence
        .of(&[parameter(0, None)])
        .expect("a sequence of a parameter");
    for collection in [
        AbstractCollection::Sequence,
        AbstractCollection::MutableSequence,
    ] {
        let given = collection
            .of(std::slice::from_ref(&other))
            .expect("a collection");
        let mut solved = vec![None];
        infer(&wanted, &given, owner(), &mut solved);
        assert_eq!(solved, vec![Some(other.clone())], "{collection:?}");
    }
}
