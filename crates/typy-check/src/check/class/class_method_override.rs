//! Checks each class method a class defines again against its base's (CLS-04): an instance
//! reaches a class method through its class's bridge (CLS-25), so the override's bridge takes
//! the place of the base's in the method table, through an adapter when a parameter or the
//! result is held otherwise or the override takes more parameters (CLS-52).

use typy_diagnostics::Diagnostics;
use typy_source::syntax::Stmt;

use super::{ClassInfo, Classes, Signatures};
use crate::check::definition::FunctionParts;
use crate::check::overriding::{Fit, Override};
use crate::typed::FunctionId;

/// Checks the class methods `own` the class defines against the copies of the same names its
/// base has, reports each that does not fit, and notes each a call through the base's
/// bridge reaches through an adapter.
pub(super) fn note_class_method_overrides(
    info: &mut ClassInfo,
    classes: Classes<'_>,
    signatures: Signatures<'_, '_>,
    own: &[&Stmt],
    diagnostics: &mut Diagnostics,
) {
    let Some(base) = info.base else {
        return;
    };
    // A generic class and a copy of one reach their class methods through the generic
    // class's definitions, which have no bridges (GEN-15).
    if classes.is_generic(info.id) || classes.arguments(base).is_some() {
        return;
    }
    let Some(base_info) = classes.get(base) else {
        return;
    };
    for statement in own {
        let Some(parts) = FunctionParts::of(statement) else {
            continue;
        };
        let name = &parts.name.name;
        let (Some(own_id), Some(base_id)) = (
            copy_named(&info.class_methods, name),
            copy_named(&base_info.class_methods, name),
        ) else {
            continue;
        };
        // A class method with type parameters is called through its copies, never a bridge
        // (GEN-16).
        if !signatures.type_parameters(own_id).is_empty()
            || !signatures.type_parameters(base_id).is_empty()
        {
            continue;
        }
        let (Some(signature), Some(base_signature)) =
            (signatures.get(own_id), signatures.get(base_id))
        else {
            continue;
        };
        let checked = Override {
            name: &format!("{}.{name}", info.name),
            signature,
            base_name: &format!("{}.{name}", base_info.name),
            base: base_signature,
            span: parts.name.span,
        }
        .check();
        match checked {
            Err(diagnostic) => diagnostics.push(*diagnostic),
            Ok(Fit::Adapted) => info.adapted_class_methods.push(name.clone()),
            Ok(Fit::Exact) => {}
        }
    }
}

/// Returns the copy of the class method `name` among a class's copies.
fn copy_named(copies: &[(String, FunctionId)], name: &str) -> Option<FunctionId> {
    copies
        .iter()
        .find(|(each, _)| each == name)
        .map(|(_, id)| *id)
}
