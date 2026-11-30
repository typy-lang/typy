//! `typing.Self` in the annotations of a method's body: the class the method is called
//! through, as in its signature (TYP-36, ADR-0158).

use crate::body::Program;
use crate::check::Definition;
use crate::self_type::SELF_PARAMETER;
use crate::types::Type;

/// What entering a function's body did to the names its annotations may use.
pub(super) enum Replaced {
    /// Nothing: the function is no method, or a protocol's.
    Nothing,
    /// It added `Self`.
    Added,
    /// It put `Self` in place of this.
    Was(Type),
}

/// Puts `Self` among the names the annotations in the body of `definition` may use, when it
/// is a method of a class other than a protocol; returns what it replaced.
pub(super) fn enter(program: &mut Program, definition: &Definition<'_>) -> Replaced {
    let Some(class) = definition.class else {
        return Replaced::Nothing;
    };
    if program.is_protocol(class) {
        return Replaced::Nothing;
    }
    let own = Type::self_of(program.instance_type(class));
    match program
        .type_arguments
        .insert(SELF_PARAMETER.to_owned(), own)
    {
        Some(previous) => Replaced::Was(previous),
        None => Replaced::Added,
    }
}

/// Gives back what `enter` replaced.
pub(super) fn leave(program: &mut Program, replaced: Replaced) {
    match replaced {
        Replaced::Was(previous) => {
            program
                .type_arguments
                .insert(SELF_PARAMETER.to_owned(), previous);
        }
        Replaced::Added => {
            program.type_arguments.remove(SELF_PARAMETER);
        }
        Replaced::Nothing => {}
    }
}
