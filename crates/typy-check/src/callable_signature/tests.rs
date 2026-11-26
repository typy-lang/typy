//! Tests of `callable_signature`.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use typy_source::syntax::ParameterKind;

use super::{CallableParameter, DefaultValue, Spread, expanded, written};
use crate::typed::{FunctionSignature, SignatureParameter, TypedConstant};
use crate::types::Type;

fn hashed(value: &DefaultValue) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn parameter(name: &str, kind: ParameterKind, ty: Type) -> SignatureParameter {
    SignatureParameter {
        name: name.to_owned(),
        ty,
        default: None,
        default_call: None,
        kind,
    }
}

#[test]
fn gen_06_a_default_compares_and_hashes_by_its_value() {
    let constants = [
        TypedConstant::None,
        TypedConstant::Bool(true),
        TypedConstant::Int("7".to_owned()),
        TypedConstant::Float(f64::NAN),
        TypedConstant::Str("a".to_owned()),
        TypedConstant::StrPoints(vec![0xD800]),
        TypedConstant::Bytes(vec![1, 2]),
    ];
    for constant in &constants {
        let one = DefaultValue(constant.clone());
        let two = DefaultValue(constant.clone());
        // A NaN is its own default, bit for bit, though it is unequal to itself as a float.
        assert_eq!(one, two, "{constant:?}");
        assert_eq!(hashed(&one), hashed(&two), "{constant:?}");
    }
    assert_ne!(
        DefaultValue(TypedConstant::Float(0.0)),
        DefaultValue(TypedConstant::Float(-0.0))
    );
    assert_ne!(
        DefaultValue(TypedConstant::Int("1".to_owned())),
        DefaultValue(TypedConstant::Str("1".to_owned()))
    );
}

#[test]
fn gen_06_parameters_are_written_as_a_def_writes_them() {
    let mut keyword =
        CallableParameter::of(&parameter("end", ParameterKind::KeywordOnly, Type::Str));
    keyword.default = Some(DefaultValue(TypedConstant::Str("!".to_owned())));
    let parameters = [
        CallableParameter::positional(0, Type::Int),
        CallableParameter::of(&parameter("name", ParameterKind::Normal, Type::Str)),
        keyword.clone(),
    ];
    assert_eq!(written(&parameters), "int, name: str, *, end: str = ...");
    let variadic = [
        CallableParameter::of(&parameter(
            "values",
            ParameterKind::VarPositional,
            Type::TupleOf(Box::new(Type::Int)),
        )),
        keyword,
        CallableParameter::of(&parameter(
            "options",
            ParameterKind::VarKeyword,
            Type::Dict(Box::new(Type::Str), Box::new(Type::Bool)),
        )),
    ];
    assert_eq!(
        written(&variadic),
        "*values: int, end: str = ..., **options: bool"
    );
    assert_eq!(
        Type::Parameters(variadic.to_vec()).to_string(),
        "(*values: int, end: str = ..., **options: bool)"
    );
    let named_positional = [CallableParameter::of(&parameter(
        "value",
        ParameterKind::PositionalOnly,
        Type::Int,
    ))];
    assert_eq!(written(&named_positional), "value: int");
    let back = variadic[1].signature_parameter();
    assert_eq!(back.default, Some(TypedConstant::Str("!".to_owned())));
}

#[test]
fn gen_06_a_copy_spells_out_its_variadic_parameters() {
    let tuple = FunctionSignature {
        parameters: vec![
            parameter("first", ParameterKind::Normal, Type::Int),
            parameter(
                "args",
                ParameterKind::VarPositional,
                Type::Tuple(vec![Type::Str, Type::Bool]),
            ),
            parameter("flag", ParameterKind::KeywordOnly, Type::Bool),
        ],
        returns: Type::NoneType,
    };
    let (made, spread) = expanded(tuple);
    let names: Vec<&str> = made
        .parameters
        .iter()
        .map(|each| each.name.as_str())
        .collect();
    assert_eq!(names, ["first", "<args 0>", "<args 1>", "flag"]);
    assert_eq!(
        spread,
        Some(Spread::Tuple {
            name: "args".to_owned(),
            parameters: vec!["<args 0>".to_owned(), "<args 1>".to_owned()],
        })
    );
    let spelled = vec![
        CallableParameter::of(&parameter("text", ParameterKind::Normal, Type::Str)),
        CallableParameter::of(&parameter("times", ParameterKind::KeywordOnly, Type::Int)),
    ];
    let specification = FunctionSignature {
        parameters: vec![
            parameter(
                "args",
                ParameterKind::VarPositional,
                Type::Parameters(spelled.clone()),
            ),
            parameter("timeout", ParameterKind::KeywordOnly, Type::Float),
            parameter(
                "kwargs",
                ParameterKind::VarKeyword,
                Type::Parameters(spelled.clone()),
            ),
        ],
        returns: Type::Str,
    };
    let (made, spread) = expanded(specification);
    let names: Vec<&str> = made
        .parameters
        .iter()
        .map(|each| each.name.as_str())
        .collect();
    assert_eq!(names, ["text", "times", "timeout"]);
    assert_eq!(
        spread,
        Some(Spread::Signature {
            args: "args".to_owned(),
            kwargs: "kwargs".to_owned(),
            parameters: spelled,
        })
    );
    // A signature with no variadic type parameter is as it was.
    let plain = FunctionSignature {
        parameters: vec![parameter("x", ParameterKind::Normal, Type::Int)],
        returns: Type::Int,
    };
    assert_eq!(expanded(plain.clone()), (plain, None));
}

#[test]
fn gen_06_a_type_that_keeps_a_signature_is_no_larger_than_a_callable() {
    // A larger `Type` makes every typed expression larger, and the checker recurses over
    // deeply nested expressions on a stack of a fixed size.
    assert_eq!(std::mem::size_of::<Type>(), 32);
}

#[test]
fn gen_06_a_value_that_keeps_its_signature_fits_one_alike() {
    let base = CallableParameter::of(&parameter("name", ParameterKind::Normal, Type::Str));
    let signed = |parameters: Vec<CallableParameter>| Type::SignedCallable {
        parameters: parameters.into(),
        returns: Box::new(Type::Str),
    };
    let one = signed(vec![base.clone()]);
    assert!(one.fits_callable(&one));
    assert!(!one.fits_callable(&Type::Int));
    let mut defaulted = base.clone();
    defaulted.default = Some(DefaultValue(TypedConstant::Str("x".to_owned())));
    assert!(!signed(vec![defaulted]).fits_callable(&one));
    let mut retyped = base.clone();
    retyped.ty = Type::Int;
    assert!(!signed(vec![retyped]).fits_callable(&one));
    assert!(!signed(vec![base.clone(), base]).fits_callable(&one));
    // A positional `Callable` fits where its parameters are passed by position.
    let positional = Type::Callable {
        parameters: vec![Type::Str],
        returns: Box::new(Type::Str),
    };
    assert!(one.fits_callable(&positional));
}
