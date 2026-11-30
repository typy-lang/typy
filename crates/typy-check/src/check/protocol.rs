//! Protocols in signatures: a parameter whose annotation names a protocol takes a type
//! parameter of its own, bounded by the protocol, so the function compiles to one copy for
//! each class it is called with (GEN-04, ADR-0023). Anywhere else, and in a parameter of a
//! method that cannot be copied, a protocol is the type of a value that holds an instance of a
//! class that satisfies it (GEN-10, ADR-0041).

use super::Definition;
use crate::class_type::InstanceClass;
use crate::generic::TypeParameter;
use crate::types::Type;

/// Gives each parameter of `definition` that names a protocol a type parameter bounded by
/// it, unless `as_values`, for a method with one body, whose parameters then take protocol
/// values; a protocol's own method says what its satisfying classes take, so its parameters
/// take protocol values too (GEN-17).
pub(super) fn protocol_parameters(definition: &mut Definition<'_>, as_values: bool) {
    let in_protocol = definition.takes_instance
        && definition
            .signature
            .parameters
            .first()
            .is_some_and(|instance| !protocols(&instance.ty).is_empty());
    if as_values || in_protocol {
        return;
    }
    let first = usize::from(definition.takes_instance);
    for position in first..definition.signature.parameters.len() {
        let ty = definition.signature.parameters[position].ty.clone();
        for protocol in protocols(&ty) {
            let parameter = TypeParameter {
                owner: definition.span,
                index: definition.type_parameters.len(),
                // A name no source can write, so no annotation in the body names it.
                name: format!(
                    "{} of {}",
                    protocol.name, definition.signature.parameters[position].name
                ),
                bound: Some(Type::instance(protocol.clone())),
                constraints: Vec::new(),
                // A call whose argument is another member of a union, such as the `str` of
                // `str | PathLike[str]`, gives the parameter no type; it stands for the
                // protocol then (GEN-17).
                default: Some(Type::instance(protocol.clone())),
                kind: crate::generic::TypeParameterKind::Type,
            };
            let opaque = Type::parameter(parameter.clone());
            let held = &mut definition.signature.parameters[position].ty;
            *held = held.substituted_with(definition.span, &[], &mut |class| {
                (class.id == protocol.id).then(|| opaque.clone())
            });
            definition.type_parameters.push(parameter);
        }
    }
}

/// Returns the protocols a type names, each once.
pub(crate) fn protocols(ty: &Type) -> Vec<InstanceClass> {
    let mut found: Vec<InstanceClass> = Vec::new();
    ty.visit(&mut |each| {
        if let Type::Instance(class) = each
            && class.protocol
            && found.iter().all(|known| known.id != class.id)
        {
            found.push(class.as_ref().clone());
        }
    });
    found
}

/// Returns true when a class's instance type is that of a protocol.
pub(super) fn is_protocol(instance: &Type) -> bool {
    matches!(instance, Type::Instance(class) if class.protocol)
}
