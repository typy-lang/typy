//! The copies of generic functions and of the methods of generic classes that calls need,
//! each checked as an ordinary function in the names of the module that defines its generic
//! (GEN-03, GEN-07, ADR-0023).

use typy_diagnostics::Diagnostics;

use super::{Definition, ModuleDefinitions, check_body, combinations};
use crate::body::{GenericCopy, Program};
use crate::generic::TypeParameter;
use crate::typed::{ClassId, FunctionSignature, SignatureParameter};
use crate::types::Type;

/// Checks each copy made and not yet checked, whose type parameters stand for its arguments;
/// a copy may need further copies. `own` holds the definitions of the module being checked,
/// with the ID of the first, and `others` those of the modules checked before it.
pub(super) fn check(
    program: &mut Program,
    own: (&[Definition<'_>], usize),
    others: &ModuleDefinitions<'_>,
    diagnostics: &mut Diagnostics,
) {
    // The overrides of a generic method get copies for each copy of it, whose bodies may need
    // more copies in turn (GEN-09).
    while let Some(copy) = next_copy(program) {
        // A nested generic function's body checks its copies (FUN-18).
        let Some(home) = program
            .generic(copy.generic)
            .filter(|generic| !generic.nested)
            .map(|generic| generic.module.clone())
        else {
            continue;
        };
        let (definitions, first_function) = if home == program.module_name() {
            own
        } else if let Some((definitions, first_function)) = others.get(&home) {
            (definitions.as_slice(), *first_function)
        } else {
            continue;
        };
        let generic = &definitions[copy.generic.0 as usize - first_function];
        let given: Vec<String> = copy.arguments.iter().map(ToString::to_string).collect();
        // A copy of a method belongs to its copy of the class, whose name it takes, followed by
        // the arguments of the method's own type parameters, if it has some (GEN-09).
        let qualified_name = match copy.class {
            Some(class) => {
                let count = program.type_argument_count(class).min(given.len());
                let (of_class, own) = given.split_at(count);
                let own = if own.is_empty() {
                    String::new()
                } else {
                    format!("[{}]", own.join(", "))
                };
                format!(
                    "{}[{}].{}{own}",
                    program.class_name(class),
                    of_class.join(", "),
                    generic.name
                )
            }
            None => format!("{}[{}]", generic.qualified_name, given.join(", ")),
        };
        let template = Definition {
            qualified_name,
            class: copy.class.or(generic.class),
            copy_of: Some(copy.generic),
            type_parameters: Vec::new(),
            type_arguments: Vec::new(),
            ..generic.clone()
        };
        // The body of a generic of another module reads that module's names.
        let elsewhere = (home != program.module_name())
            .then(|| program.context_of(&home))
            .flatten()
            .map(|context| program.swap_module_context(context));
        for arguments in constraint_choices(program, &copy) {
            let signature = arguments
                .narrowed
                .unwrap_or_else(|| program.instantiated(copy.generic, &arguments.arguments));
            // A method's `self` is its class's copy for a constraint, made before its body is
            // read.
            if arguments.arguments != copy.arguments {
                program.make_class_copies();
            }
            let made = Definition {
                signature,
                class: arguments.class.or(template.class),
                ..template.clone()
            };
            program.type_arguments = generic
                .type_parameters
                .iter()
                .zip(&arguments.arguments)
                .map(|(parameter, argument)| (parameter.name.clone(), argument.clone()))
                .collect();
            check_body(program, copy.copy, &made, diagnostics);
        }
        if let Some(current) = elsewhere {
            program.swap_module_context(current);
        }
        program.type_arguments.clear();
    }
    for refusal in std::mem::take(&mut program.override_refusals) {
        diagnostics.push(refusal);
    }
    program.end_copies();
}

/// Returns the next copy to check, after making the copies of the overrides of the copies
/// made so far once none is left.
fn next_copy(program: &mut Program) -> Option<crate::body::GenericCopy> {
    if let Some(copy) = program.next_pending_copy() {
        return Some(copy);
    }
    // Both run, so each makes what the other's copies ask for.
    let overrides = program.make_override_copies();
    if program.make_class_method_bridges() || overrides {
        return program.next_pending_copy();
    }
    None
}

/// The type arguments a copy's body is checked with, its signature when it is narrowed to an
/// overload's, and, for a copy of a method, the class copy whose instance `self` is.
struct Choice {
    arguments: Vec<Type>,
    narrowed: Option<FunctionSignature>,
    class: Option<ClassId>,
}

/// Returns what the body of `copy` is checked with: its own arguments, or, when they hold a
/// constrained parameter of an enclosing generic, as `Box[S]` in a class over
/// `S: (str, bytes)` does, each combination of the constraints, as the enclosing generic's
/// body is checked with them; an opaque constrained parameter offers no member of its
/// constraints (GEN-02).
fn constraint_choices(program: &Program, copy: &GenericCopy) -> Vec<Choice> {
    let mut parameters: Vec<TypeParameter> = Vec::new();
    for argument in &copy.arguments {
        argument.visit(&mut |ty| {
            if let Type::Parameter(parameter) = ty
                && !parameters.contains(parameter.as_ref())
            {
                parameters.push(parameter.as_ref().clone());
            }
        });
    }
    if parameters
        .iter()
        .all(|parameter| parameter.constraints.is_empty())
    {
        return vec![Choice {
            arguments: copy.arguments.clone(),
            narrowed: copy.narrowed.clone(),
            class: copy.class,
        }];
    }
    combinations(&parameters)
        .into_iter()
        .map(|chosen| {
            let replaced = |ty: &Type| program.substitute_each(ty, &parameters, &chosen);
            Choice {
                arguments: copy.arguments.iter().map(replaced).collect(),
                narrowed: copy.narrowed.as_ref().map(|signature| FunctionSignature {
                    parameters: signature
                        .parameters
                        .iter()
                        .map(|parameter| SignatureParameter {
                            ty: replaced(&parameter.ty),
                            ..parameter.clone()
                        })
                        .collect(),
                    returns: replaced(&signature.returns),
                }),
                class: copy
                    .class
                    .and_then(|class| replaced(&program.instance_type(class)).class_id()),
            }
        })
        .collect()
}
