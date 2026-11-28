//! Type parameters of generic functions, as PEP 695 writes them (GEN-01, GEN-02, ADR-0023):
//! the opaque type a generic body is checked with, the substitution of type arguments, and
//! their inference from a call's arguments.

use std::sync::Arc;

use typy_diagnostics::Span;

use crate::callable_signature::CallableParameter;
use crate::types::Type;

/// A type parameter of a generic function: `T`, `T: Bound` or `T: (A, B)`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TypeParameter {
    /// The definition the parameter belongs to, which tells it from another `T`.
    pub owner: Span,
    /// Its position in the definition's list.
    pub index: usize,
    /// Its name.
    pub name: String,
    /// The type every argument must be, when it has a bound (GEN-02).
    pub bound: Option<Type>,
    /// The types an argument is solved to, when it has constraints (GEN-02).
    pub constraints: Vec<Type>,
    /// The type it stands for when no argument solves it, which may name a parameter before
    /// it, as in `[A, B = A]` (GEN-06).
    pub default: Option<Type>,
    /// What it stands for: one type, `*Ts` any number of types, `**P` the parameters of a
    /// callable (GEN-06).
    pub kind: TypeParameterKind,
}

pub(crate) use typy_source::syntax::TypeParameterKind;

impl Type {
    /// Returns the opaque type of a type parameter, which offers what its bound offers.
    #[must_use]
    pub fn parameter(parameter: TypeParameter) -> Self {
        Self::Parameter(Arc::new(parameter))
    }

    /// Returns true when the type is, or holds, a type parameter.
    #[must_use]
    pub fn has_parameter(&self) -> bool {
        let mut found = false;
        self.visit(&mut |ty| found |= matches!(ty, Self::Parameter(_)));
        found
    }

    /// Calls `each` on the type and on every type inside it.
    pub(crate) fn visit(&self, each: &mut impl FnMut(&Self)) {
        each(self);
        match self {
            Self::List(item)
            | Self::TupleOf(item)
            | Self::Set(item)
            | Self::Optional(item)
            | Self::Iterator(item)
            | Self::Iterable(item)
            | Self::SelfType(item) => item.visit(each),
            Self::Dict(key, value) | Self::DictView(_, key, value) => {
                key.visit(each);
                value.visit(each);
            }
            Self::Tuple(items) | Self::Union(items) => {
                for item in items {
                    item.visit(each);
                }
            }
            Self::Abstract(collection) => {
                for item in &collection.arguments {
                    item.visit(each);
                }
                collection.members.visit(each);
            }
            Self::Callable {
                parameters,
                returns,
            } => {
                for parameter in parameters {
                    parameter.visit(each);
                }
                returns.visit(each);
            }
            Self::SignedCallable {
                parameters,
                returns,
            } => {
                for parameter in parameters {
                    parameter.ty.visit(each);
                }
                returns.visit(each);
            }
            Self::Parameters(parameters) => {
                for parameter in parameters {
                    parameter.ty.visit(each);
                }
            }
            Self::Generator {
                yields,
                sends,
                returns,
            } => {
                yields.visit(each);
                sends.visit(each);
                returns.visit(each);
            }
            // A copy of a generic class holds its type arguments (ADR-0028).
            Self::Instance(class) => {
                for item in class.generic.iter().flat_map(|(_, items)| items) {
                    item.visit(each);
                }
            }
            _ => {}
        }
    }

    /// Returns the type with each parameter of `owner` replaced by its argument.
    #[must_use]
    pub fn substituted(&self, owner: Span, arguments: &[Type]) -> Self {
        self.substituted_with(owner, arguments, &mut |_| None)
    }

    /// Returns the type with each parameter of `owner` replaced by its argument, and each
    /// instance of a class replaced by what `classes` gives for it, if anything: a copy of a
    /// generic class becomes the copy for the replaced arguments (ADR-0028).
    pub(crate) fn substituted_with(
        &self,
        owner: Span,
        arguments: &[Type],
        classes: &mut dyn FnMut(&crate::class_type::InstanceClass) -> Option<Type>,
    ) -> Self {
        let mut inner = |item: &Self| Box::new(item.substituted_with(owner, arguments, classes));
        match self {
            // A parameter of another definition stays as it is.
            Self::Parameter(parameter) => arguments
                .get(parameter.index)
                .filter(|_| parameter.owner == owner)
                .cloned()
                .unwrap_or_else(|| self.clone()),
            Self::Instance(class) => classes(class).unwrap_or_else(|| self.clone()),
            // A generic exception class and its copies become copies as instances do
            // (GEN-12).
            Self::Exception(crate::exception::ExceptionClass::Class(class)) => {
                classes(&as_instance(class)).unwrap_or_else(|| self.clone())
            }
            Self::List(item) => Self::List(inner(item)),
            Self::TupleOf(item) => Self::TupleOf(inner(item)),
            Self::Set(item) => Self::Set(inner(item)),
            Self::Iterator(item) => Self::Iterator(inner(item)),
            Self::Iterable(item) => Self::Iterable(inner(item)),
            Self::Optional(item) => Self::optional(*inner(item)),
            // `Self` of a generic class is the copy's class in each copy (TYP-36).
            Self::SelfType(item) => Self::SelfType(inner(item)),
            Self::Dict(key, value) => {
                let key = inner(key);
                Self::Dict(key, inner(value))
            }
            Self::DictView(view, key, value) => {
                let key = inner(key);
                Self::DictView(*view, key, inner(value))
            }
            // A `*Ts` among the items stands for the items of its argument (GEN-06).
            Self::Tuple(items) => Self::Tuple(spliced(items, &mut |item| *inner(item))),
            Self::Union(items) => Self::union(items.iter().map(|item| *inner(item)).collect()),
            // The members follow from the arguments: `Sequence[T]` of `str` holds a `str` too
            // (LIB-20).
            Self::Abstract(collection) => {
                let arguments: Vec<Self> = collection
                    .arguments
                    .iter()
                    .map(|item| *inner(item))
                    .collect();
                collection.collection.of(&arguments).unwrap_or_else(|| {
                    Self::Abstract(Box::new(crate::abstract_type::AbstractType {
                        collection: collection.collection,
                        members: *inner(&collection.members),
                        arguments,
                    }))
                })
            }
            Self::Callable {
                parameters,
                returns,
            } => {
                let returns = inner(returns);
                let mut positional = Vec::new();
                for item in parameters {
                    match *inner(item) {
                        // `Callable[P, R]` keeps the parameters `P` stands for (GEN-06).
                        Self::Parameters(named) => {
                            let mut named_all: Vec<CallableParameter> = positional
                                .iter()
                                .enumerate()
                                .map(|(position, ty): (usize, &Self)| {
                                    CallableParameter::positional(position, ty.clone())
                                })
                                .collect();
                            named_all.extend(named);
                            return Self::SignedCallable {
                                parameters: named_all.into(),
                                returns,
                            };
                        }
                        Self::Tuple(items) if is_unpacked(item) => positional.extend(items),
                        other => positional.push(other),
                    }
                }
                Self::Callable {
                    parameters: positional,
                    returns,
                }
            }
            Self::SignedCallable {
                parameters,
                returns,
            } => Self::SignedCallable {
                parameters: parameters
                    .iter()
                    .map(|parameter| parameter.mapped(&mut |ty| *inner(ty)))
                    .collect(),
                returns: inner(returns),
            },
            Self::Parameters(parameters) => Self::Parameters(
                parameters
                    .iter()
                    .map(|parameter| parameter.mapped(&mut |ty| *inner(ty)))
                    .collect(),
            ),
            Self::Generator {
                yields,
                sends,
                returns,
            } => Self::Generator {
                yields: inner(yields),
                sends: inner(sends),
                returns: inner(returns),
            },
            other => other.clone(),
        }
    }
}

/// Returns a class of the program derived from an exception class as an instance class, as
/// a substitution reads it (GEN-12).
fn as_instance(class: &crate::exception::ProgramException) -> crate::class_type::InstanceClass {
    crate::class_type::InstanceClass {
        generic: class.generic.clone(),
        ..crate::class_type::InstanceClass::root(class.id, &class.name)
    }
}

/// Returns true when a type among items is a `*Ts`, which stands for several (GEN-06).
pub(crate) fn is_unpacked(ty: &Type) -> bool {
    matches!(ty, Type::Parameter(parameter) if parameter.kind == TypeParameterKind::TypeTuple)
}

/// Returns `items` each rewritten by `each`, a `*Ts` whose argument is a tuple spliced in as
/// the types it holds (GEN-06).
fn spliced(items: &[Type], each: &mut dyn FnMut(&Type) -> Type) -> Vec<Type> {
    let mut made = Vec::new();
    for item in items {
        match each(item) {
            Type::Tuple(inner) if is_unpacked(item) => made.extend(inner),
            other => made.push(other),
        }
    }
    made
}

/// Returns true when a type holds a parameter specification, `P` (GEN-06).
pub(crate) fn holds_specification(ty: &Type) -> bool {
    let mut found = false;
    ty.visit(&mut |each| {
        found |= matches!(each, Type::Parameter(parameter)
            if parameter.kind == TypeParameterKind::Parameters);
    });
    found
}

/// Solves a tuple with a `*Ts` among its items, or a `Callable` whose parameters hold a
/// `*Ts` or end with a `P`, and returns true; false for any other type (GEN-06).
fn infer_variadic(
    parameter: &Type,
    argument: &Type,
    owner: Span,
    solved: &mut [Option<Type>],
) -> bool {
    match (parameter, argument) {
        // A `*Ts` is solved by a tuple of types, and a `P` by parameters, only.
        (Type::Parameter(each), _) => {
            (each.kind == TypeParameterKind::TypeTuple && !matches!(argument, Type::Tuple(_)))
                || (each.kind == TypeParameterKind::Parameters
                    && !matches!(argument, Type::Parameters(_)))
        }
        // A `*Ts` among the items takes those the items around it leave.
        (Type::Tuple(items), Type::Tuple(given))
            if let Some(at) = items.iter().position(is_unpacked) =>
        {
            infer_spread((items, at), given, owner, solved);
            true
        }
        (
            Type::Callable {
                parameters,
                returns,
            },
            given,
        ) if parameters.iter().any(is_spread) => {
            infer_callable(parameters, given, owner, solved);
            if let Some((_, given_returns)) = given.callable_signature() {
                infer(returns, given_returns, owner, solved);
            }
            true
        }
        _ => false,
    }
}

/// Returns true when a type among a `Callable`'s parameters is a `*Ts` or a `P`, which
/// stand for several (GEN-06).
fn is_spread(ty: &Type) -> bool {
    matches!(ty, Type::Parameter(parameter) if parameter.kind != TypeParameterKind::Type)
}

/// Solves `items`, with one `*Ts` among them, from the items `given`: those before and after
/// it one for one, and the `*Ts` from the tuple of those between (GEN-06).
fn infer_spread(
    (items, at): (&[Type], usize),
    given: &[Type],
    owner: Span,
    solved: &mut [Option<Type>],
) {
    let after = items.len() - at - 1;
    if given.len() + 1 < items.len() {
        return;
    }
    for (item, given) in items[..at].iter().zip(given) {
        infer(item, given, owner, solved);
    }
    let end = given.len() - after;
    for (item, given) in items[at + 1..].iter().zip(&given[end..]) {
        infer(item, given, owner, solved);
    }
    infer(
        &items[at],
        &Type::Tuple(given[at..end].to_vec()),
        owner,
        solved,
    );
}

/// Solves the parameters of a `Callable` that hold a `*Ts` or end with a `P` from the
/// function value given: a `*Ts` from the types of its positional parameters, and a `P` from
/// the parameters after those before it, with their names, kinds and defaults (GEN-06).
fn infer_callable(parameters: &[Type], given: &Type, owner: Span, solved: &mut [Option<Type>]) {
    let Some((named, _)) = given.callable_signature() else {
        return;
    };
    match parameters.split_last() {
        Some((Type::Parameter(spec), before)) if spec.kind == TypeParameterKind::Parameters => {
            if named.len() < before.len() {
                return;
            }
            for (item, given) in before.iter().zip(&named) {
                infer(item, &given.ty, owner, solved);
            }
            infer(
                &parameters[before.len()],
                &Type::Parameters(named[before.len()..].to_vec()),
                owner,
                solved,
            );
        }
        _ => {
            let positional: Vec<Type> = named
                .iter()
                .filter(|parameter| {
                    matches!(
                        parameter.kind,
                        typy_source::syntax::ParameterKind::PositionalOnly
                            | typy_source::syntax::ParameterKind::Normal
                    )
                })
                .map(|parameter| parameter.ty.clone())
                .collect();
            if let Some(at) = parameters.iter().position(is_unpacked) {
                infer_spread((parameters, at), &positional, owner, solved);
            }
        }
    }
}

/// Gives each parameter no argument solved its default, a parameter of the same definition
/// before it that the default names replaced by its solution (GEN-06).
pub(crate) fn with_defaults(
    parameters: &[TypeParameter],
    mut solved: Vec<Option<Type>>,
) -> Vec<Option<Type>> {
    for position in 0..parameters.len().min(solved.len()) {
        let parameter = &parameters[position];
        let Some(default) = parameter
            .default
            .as_ref()
            .filter(|_| solved[position].is_none())
        else {
            continue;
        };
        let earlier: Vec<Type> = parameters[..position]
            .iter()
            .zip(&solved)
            .filter(|(each, _)| each.owner == parameter.owner)
            .map(|(_, solution)| solution.clone().unwrap_or(Type::Error))
            .collect();
        solved[position] = Some(default.substituted(parameter.owner, &earlier));
    }
    solved
}

/// Solves the parameters of `owner` that `parameter`, a parameter's type, holds, from
/// `argument`, the type of the value given for it. Two values that solve one parameter to
/// different types solve it to their union, as type checkers do.
pub(crate) fn infer(parameter: &Type, argument: &Type, owner: Span, solved: &mut [Option<Type>]) {
    if infer_variadic(parameter, argument, owner, solved) {
        return;
    }
    match (parameter, argument) {
        (Type::Parameter(each), _) => {
            // A parameter of another definition is not solved here.
            if let Some(slot) = solved.get_mut(each.index).filter(|_| each.owner == owner) {
                *slot = Some(match slot.take() {
                    None => argument.clone(),
                    Some(known) if argument.is_assignable_to(&known) => known,
                    Some(known) if known.is_assignable_to(argument) => argument.clone(),
                    Some(known) => Type::union(vec![known, argument.clone()]),
                });
            }
        }
        (Type::List(item), Type::List(given))
        | (Type::TupleOf(item), Type::TupleOf(given))
        | (Type::Set(item), Type::Set(given))
        | (Type::Iterator(item), Type::Iterator(given))
        | (Type::Optional(item), Type::Optional(given)) => infer(item, given, owner, solved),
        // Two copies of one generic class solve by their type arguments (ADR-0028).
        (Type::Instance(wanted), Type::Instance(given))
            if let (Some((root, items)), Some((given_root, given_items))) =
                (&wanted.generic, &given.generic)
                && root == given_root =>
        {
            for (item, given) in items.iter().zip(given_items) {
                infer(item, given, owner, solved);
            }
        }
        (Type::Dict(key, value), Type::Dict(given_key, given_value)) => {
            infer(key, given_key, owner, solved);
            infer(value, given_value, owner, solved);
        }
        (Type::Tuple(items), Type::Tuple(given)) if items.len() == given.len() => {
            for (item, given) in items.iter().zip(given) {
                infer(item, given, owner, solved);
            }
        }
        (Type::TupleOf(item), Type::Tuple(given)) => {
            for given in given {
                infer(item, given, owner, solved);
            }
        }
        // A function solves by its parameters and its result (ADR-0081).
        (
            Type::Callable {
                parameters,
                returns,
            },
            Type::Callable {
                parameters: given,
                returns: given_returns,
            },
        ) if parameters.len() == given.len() => {
            for (item, given) in parameters.iter().zip(given) {
                infer(item, given, owner, solved);
            }
            infer(returns, given_returns, owner, solved);
        }
        (
            Type::Generator {
                yields,
                sends,
                returns,
            },
            Type::Generator {
                yields: given_yields,
                sends: given_sends,
                returns: given_returns,
            },
        ) => {
            infer(yields, given_yields, owner, solved);
            infer(sends, given_sends, owner, solved);
            infer(returns, given_returns, owner, solved);
        }
        // A generator is an iterator of what it yields.
        (Type::Iterator(item), Type::Generator { yields, .. }) => {
            infer(item, yields, owner, solved);
        }
        (Type::Iterable(item), given) => {
            if let Some(given) = given.iterable_item() {
                infer(item, &given, owner, solved);
            }
        }
        // `None` solves nothing, and a value of the base solves the base.
        (Type::Optional(_), Type::NoneType) => {}
        (Type::Optional(item), given) => infer(item, given, owner, solved),
        // An abstract collection is solved by the items of the collection given, or by the
        // keys and values of a mapping (LIB-20).
        (Type::Abstract(collection), given) => infer_abstract(collection, given, owner, solved),
        (Type::Union(members), given) => infer_union(parameter, members, given, owner, solved),
        _ => {}
    }
}

/// Solves the parameters a union holds from `given`: a union given for one of several open
/// members, such as `str | P` for `S | PathLike[S]`, member by member, and otherwise the one
/// open member, or the one that may take the value, from what the other members do not take.
fn infer_union(
    parameter: &Type,
    members: &[Type],
    given: &Type,
    owner: Span,
    solved: &mut [Option<Type>],
) {
    if let Type::Union(given_members) = given
        && members
            .iter()
            .filter(|member| member.has_parameter())
            .count()
            > 1
    {
        for each in given_members {
            infer(parameter, each, owner, solved);
        }
        return;
    }
    let open: Vec<&Type> = members
        .iter()
        .filter(|member| member.has_parameter() && may_take(member, given))
        .collect();
    if let [open] = open.as_slice()
        && !members
            .iter()
            .filter(|member| !member.has_parameter())
            .any(|member| given.is_assignable_to(member))
    {
        infer(open, given, owner, solved);
    }
}

/// Returns false for a member of a union that cannot take a value of `given`: a constrained
/// parameter none of whose constraints takes it, a parameter bounded by a protocol, as
/// `S | PathLike[S]` makes one, given a built-in value, which has no `__fspath__` (GEN-17),
/// and a copy of a generic class given a value that is no instance, as `S | Pattern[S]`
/// is given a `str` (GEN-01).
fn may_take(member: &Type, given: &Type) -> bool {
    if let Type::Instance(class) = member
        && !class.protocol
    {
        return matches!(
            given,
            Type::Instance(_) | Type::Exception(_) | Type::Parameter(_)
        );
    }
    let Type::Parameter(parameter) = member else {
        return true;
    };
    if !parameter.constraints.is_empty() {
        return parameter
            .constraints
            .iter()
            .any(|constraint| given.is_assignable_to(constraint));
    }
    match &parameter.bound {
        Some(Type::Instance(bound)) if bound.protocol => {
            matches!(given, Type::Instance(_) | Type::Parameter(_))
        }
        _ => true,
    }
}

/// Solves the parameters an abstract collection's arguments hold from the collection given:
/// its items, or a mapping's keys and values (LIB-20).
fn infer_abstract(
    collection: &crate::abstract_type::AbstractType,
    given: &Type,
    owner: Span,
    solved: &mut [Option<Type>],
) {
    match (collection.arguments.as_slice(), given) {
        // The same collection, as an overload's parameter gives its implementation's, solves
        // by its arguments (TYP-35).
        (arguments, Type::Abstract(other)) if other.collection == collection.collection => {
            for (item, given) in arguments.iter().zip(&other.arguments) {
                infer(item, given, owner, solved);
            }
        }
        // Another collection solves by the built-in collections it holds.
        (_, Type::Abstract(other)) => infer_abstract(collection, &other.members, owner, solved),
        ([key, value], Type::Dict(given_key, given_value)) => {
            infer(key, given_key, owner, solved);
            infer(value, given_value, owner, solved);
        }
        // A parameter of an abstract collection holds the built-in collections it takes, so
        // a generic function that passes its `Sequence[T]` on gives their union, of one item
        // type (LIB-20).
        ([item], Type::Union(members)) => {
            for given in members.iter().filter_map(Type::iterable_item) {
                infer(item, &given, owner, solved);
            }
        }
        ([item], given) => {
            if let Some(given) = given.iterable_item() {
                infer(item, &given, owner, solved);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests;
