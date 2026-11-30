//! Solving type parameters through a generic protocol (GEN-13): a class given where a copy of
//! the protocol is wanted solves the protocol's type arguments by its members, each member's
//! type in the protocol paired with the same member's type in the class.

use super::BodyChecker;
use crate::class_type::InstanceClass;
use crate::generic::TypeParameter;
use crate::typed::ClassId;
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns, for each parameter bounded by a generic protocol whose type arguments hold
    /// type parameters and solved to a class, the pairs of the protocol's members with the
    /// class's (GEN-13).
    pub(super) fn protocol_member_pairs(
        &self,
        parameters: &[TypeParameter],
        solved: &[Option<Type>],
    ) -> Vec<(Type, Type)> {
        let mut pairs = Vec::new();
        for (parameter, solution) in parameters.iter().zip(solved) {
            // A value of a parameter bounded by a protocol, such as one declared
            // `PathLike[str]`, has the members of its bound.
            let solution = match solution {
                Some(Type::Parameter(given)) => given.bound.as_ref(),
                other => other.as_ref(),
            };
            if let (Some(Type::Instance(protocol)), Some(Type::Instance(class))) =
                (&parameter.bound, solution)
            {
                pairs.extend(self.member_pairs(protocol, class.id));
            }
        }
        pairs
    }

    /// Returns the pairs of the protocol's members with the class's for each argument given
    /// where a parameter takes values of a generic protocol, as one of a special method's
    /// does (ADR-0041): the one protocol of a union, such as `Getter[T] | str`, that no
    /// other member's type takes the class in place of.
    pub(super) fn protocol_value_pairs(&self, pairs: &[(Type, Type)]) -> Vec<(Type, Type)> {
        let mut found = Vec::new();
        for (expected, given) in pairs {
            let Type::Instance(class) = given else {
                continue;
            };
            let members = match expected {
                Type::Union(members) => members.as_slice(),
                Type::Optional(item) => std::slice::from_ref(item.as_ref()),
                other => std::slice::from_ref(other),
            };
            let taken = members
                .iter()
                .any(|member| !member.has_parameter() && given.is_assignable_to(member));
            let protocols: Vec<&InstanceClass> = members
                .iter()
                .filter_map(|member| match member {
                    Type::Instance(protocol) if protocol.protocol => Some(protocol.as_ref()),
                    _ => None,
                })
                .collect();
            if let ([protocol], false) = (protocols.as_slice(), taken || class.protocol) {
                found.extend(self.member_pairs(protocol, class.id));
            }
        }
        found
    }

    /// Returns each pair of a member's type in `protocol`, a copy of a generic protocol whose
    /// type arguments hold type parameters, with its arguments in place of its own
    /// parameters, and the same member's type in `class`.
    fn member_pairs(&self, protocol: &InstanceClass, class: ClassId) -> Vec<(Type, Type)> {
        let mut pairs = Vec::new();
        let Some((root, arguments)) = &protocol.generic else {
            return pairs;
        };
        if !protocol.protocol || !arguments.iter().any(Type::has_parameter) {
            return pairs;
        }
        let Some(owner) = self.program.class_copies.borrow().roots[root]
            .parameters
            .first()
            .map(|first| first.owner)
        else {
            return pairs;
        };
        let substitute = |ty: &Type| ty.substituted(owner, arguments);
        let info = &self.program.classes[root.0 as usize];
        for (name, method) in &info.methods {
            let Some(own) = self.program.method(class, name) else {
                continue;
            };
            let wanted = &self.program.signatures[method.0 as usize];
            let given = &self.program.signatures[own.0 as usize];
            pairs.push((substitute(&wanted.returns), given.returns.clone()));
            for (wanted, given) in wanted.parameters.iter().zip(&given.parameters).skip(1) {
                pairs.push((substitute(&wanted.ty), given.ty.clone()));
            }
        }
        let own = &self.program.classes[class.0 as usize];
        for attribute in &info.attributes {
            let given = own
                .attribute(&attribute.name)
                .and_then(|index| own.attributes[index].ty.clone());
            if let (Some(wanted), Some(given)) = (&attribute.ty, given) {
                pairs.push((substitute(wanted), given));
            }
        }
        pairs
    }
}
