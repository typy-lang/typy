//! The check of a generic function's body: once with each type parameter opaque, and once
//! for each combination of the constraints of its constrained parameters. The body itself is
//! never run; its copies are (GEN-01, GEN-02, ADR-0023).

use typy_diagnostics::Diagnostics;

use super::Definition;
use crate::body::{BodyChecker, Program};
use crate::typed::FunctionId;
use crate::types::Type;

/// Checks the body of the generic function `id`, then keeps it as a generic, without a body.
pub(super) fn check(
    program: &mut Program,
    id: FunctionId,
    definition: &Definition<'_>,
    diagnostics: &mut Diagnostics,
) {
    program.generic_pass = Some(id);
    for arguments in combinations(&definition.type_parameters) {
        let arguments = bounded_by_choices(program, &arguments);
        program.type_arguments = definition
            .type_parameters
            .iter()
            .zip(&arguments)
            .map(|(parameter, argument)| (parameter.name.clone(), argument.clone()))
            .collect();
        let signature = program.instantiated(id, &arguments);
        // The copies the bounds and the signature name are made before the body reads them:
        // a method's `self` is its class's copy for a constraint, whose attributes hold the
        // constraint's type (GEN-02).
        program.make_class_copies();
        let checked = Definition {
            signature,
            type_parameters: Vec::new(),
            type_arguments: Vec::new(),
            ..definition.clone()
        };
        BodyChecker::check_function(program, id, &checked, diagnostics);
    }
    program.type_arguments.clear();
    program.generic_pass = None;
}

/// Returns the arguments with each opaque parameter's bound naming the arguments, so a
/// parameter of type `S | PathLike[S]` is bounded by the copy `PathLike[str]` where `S` is
/// `str`, and reads that copy's members (GEN-17).
fn bounded_by_choices(program: &mut Program, arguments: &[Type]) -> Vec<Type> {
    let made: Vec<Type> = arguments
        .iter()
        .map(|argument| match argument {
            Type::Parameter(parameter)
                if parameter.bound.as_ref().is_some_and(Type::has_parameter) =>
            {
                let bound = parameter
                    .bound
                    .as_ref()
                    .map(|bound| program.substitute(bound, parameter.owner, arguments));
                Type::parameter(crate::generic::TypeParameter {
                    bound,
                    ..parameter.as_ref().clone()
                })
            }
            other => other.clone(),
        })
        .collect();
    made
}

/// Returns each list of type arguments the body is checked with: each unconstrained
/// parameter as its opaque type, and each constrained one as each of its constraints.
pub(crate) fn combinations(parameters: &[crate::generic::TypeParameter]) -> Vec<Vec<Type>> {
    let mut lists = vec![Vec::new()];
    for parameter in parameters {
        let choices = if parameter.constraints.is_empty() {
            vec![Type::parameter(parameter.clone())]
        } else {
            parameter.constraints.clone()
        };
        lists = lists
            .into_iter()
            .flat_map(|list: Vec<Type>| {
                choices.iter().map(move |choice| {
                    let mut longer = list.clone();
                    longer.push(choice.clone());
                    longer
                })
            })
            .collect();
    }
    lists
}
