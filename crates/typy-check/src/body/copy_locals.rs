//! The variables of a copy of a generic function expect the types its generic body gave
//! them, with the copy's type arguments in place of the type parameters (ADR-0155). A
//! variable the body assigns a method that a protocol or a bound gives, such as
//! `measure = shape.area`, then holds a value of that method's signature in every copy,
//! through an adapter where the class's own method takes other parameters, as in the body
//! that was checked. A function nested in a generic one is the same source in every copy, so
//! each function's variables are kept by the place of its definition.

use std::collections::BTreeMap;

use typy_diagnostics::Span;

use super::BodyChecker;
use crate::typed::SymbolKind;
use crate::types::Type;

impl BodyChecker<'_> {
    /// Notes the type of each variable without an annotation of the function defined at
    /// `definition`, while a generic body is checked with its type parameters opaque. A body
    /// checked once for each constraint of a type parameter notes none, since its variables'
    /// types differ by constraint.
    pub(super) fn note_generic_locals(&mut self, definition: Span) {
        if self.program.generic_pass.is_none()
            || self.program.type_arguments.iter().any(|(name, argument)| {
                name != crate::self_type::SELF_PARAMETER && !argument.has_parameter()
            })
        {
            return;
        }
        let noted: BTreeMap<String, Type> = self
            .locals
            .iter()
            .filter(|(name, symbol)| {
                !name.starts_with('<')
                    && self.program.symbols[symbol.0 as usize].kind == SymbolKind::Local
                    && !self.declared.contains_key(symbol)
            })
            .filter_map(|(name, symbol)| {
                let ty = self.types.get(symbol).filter(|ty| !ty.has_error())?;
                Some((name.clone(), ty.clone()))
            })
            .collect();
        self.program.generic_locals.insert(definition, noted);
    }

    /// Notes, for each variable of the function defined at `definition` in a copy of a generic
    /// function, the type the generic body gave it, with the copy's type arguments in place,
    /// which the variable's first assignment expects; one whose type still names a type
    /// parameter expects none.
    pub(super) fn declare_copy_locals(&mut self, definition: Span) {
        if self.program.generic_pass.is_some() || self.program.type_arguments.is_empty() {
            return;
        }
        let Some(noted) = self.program.generic_locals.get(&definition) else {
            return;
        };
        let made: Vec<(String, Type)> = noted
            .iter()
            .map(|(name, ty)| (name.clone(), self.in_copy(ty)))
            .collect();
        for (name, ty) in made {
            if ty.has_parameter() || ty.has_error() {
                continue;
            }
            if let Some(symbol) = self.locals.get(&name).copied() {
                self.copy_types.insert(symbol, ty);
            }
        }
    }

    /// Returns `ty` with each type parameter it names replaced by the copy's argument for it.
    fn in_copy(&self, ty: &Type) -> Type {
        // The arguments of each owner of type parameters, by the parameters' positions.
        let mut owners: BTreeMap<Span, Vec<Type>> = BTreeMap::new();
        let mut given = |parameter: &crate::generic::TypeParameter| {
            if let Some(argument) = self.program.type_arguments.get(&parameter.name) {
                let arguments = owners.entry(parameter.owner).or_default();
                if arguments.len() <= parameter.index {
                    arguments.resize(parameter.index + 1, Type::Error);
                }
                arguments[parameter.index] = argument.clone();
            }
        };
        let copies = self.program.class_copies.borrow();
        ty.visit(&mut |each| match each {
            Type::Parameter(parameter) => given(parameter),
            // A generic class's own instance, as its methods' bodies name it, stands for the
            // copy of its parameters' arguments.
            Type::Instance(class) if class.generic.is_none() => {
                if let Some(root) = copies.roots.get(&class.id) {
                    root.parameters.iter().for_each(&mut given);
                }
            }
            _ => {}
        });
        drop(copies);
        owners.iter().fold(ty.clone(), |ty, (owner, arguments)| {
            self.program.substitute(&ty, *owner, arguments)
        })
    }
}
