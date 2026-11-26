//! The copies of generic methods that overrides take: for each copy of a generic method that
//! a class derived from its class defines again, the override's own copy for it, or the
//! override itself, held in their classes' method tables under one key, so a call through the
//! base runs the object's class's method (GEN-09, GEN-16).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};

use super::Program;
use super::generic_copy::GenericCopy;
use crate::check::overriding::{Fit, Override};
use crate::typed::{ClassId, FunctionId};
use crate::types::Type;

/// A copy of a generic method that a class derived from its class overrides.
struct Overridden<'copy> {
    copy: &'copy GenericCopy,
    holder: ClassId,
    name: &'copy str,
    key: &'copy str,
}

impl Program {
    /// Makes the copies of the overrides of every copy of a generic method made so far, and
    /// returns true when it made one, which a check of its body may follow with more. An
    /// override that does not fit a copy is reported once with the others.
    pub(crate) fn make_override_copies(&mut self) -> bool {
        let mut made_any = false;
        let copies = self.generics.copies.clone();
        for copy in &copies {
            // A copy for a type parameter is checked, never run, and one made for an
            // overload's calls is called directly.
            if copy.arguments.iter().any(Type::has_parameter) || copy.narrowed.is_some() {
                continue;
            }
            let Some((holder, name)) = self.method_holder(copy) else {
                continue;
            };
            let below = self.overriding_methods(holder, &name);
            if below.is_empty() {
                continue;
            }
            let given: Vec<String> = copy.arguments.iter().map(ToString::to_string).collect();
            let key = format!("{name}[{}]", given.join(", "));
            self.hold_copy(holder, &key, copy.copy);
            let overridden = Overridden {
                copy,
                holder,
                name: &name,
                key: &key,
            };
            for (class, method) in below {
                if self.classes[class.0 as usize]
                    .methods
                    .iter()
                    .any(|(each, _)| *each == key)
                {
                    continue;
                }
                match self.override_for_copy(class, method, &overridden) {
                    Ok(made) => made_any |= made,
                    Err(diagnostic) => self.override_refusals.push(*diagnostic),
                }
            }
        }
        made_any
    }

    /// Holds in `class` under the copy's key the method a call through the base runs for the
    /// copy: the override's own copy for the types the base's copy gives its type parameters,
    /// or the override itself, through an adapter when it is held otherwise; returns true when
    /// it made a copy.
    fn override_for_copy(
        &mut self,
        class: ClassId,
        method: FunctionId,
        overridden: &Overridden<'_>,
    ) -> Result<bool, Box<Diagnostic>> {
        let copy = overridden.copy;
        let info = &self.classes[class.0 as usize];
        let per_copy = info
            .per_copy_overrides
            .iter()
            .find(|(each, _)| each == overridden.name)
            .map(|(_, span)| *span);
        let span = per_copy.unwrap_or(info.span);
        let qualified = format!("{}.{}", info.name, overridden.name);
        let base_name = format!(
            "{}.{}",
            self.classes[overridden.holder.0 as usize].name, overridden.name
        );
        let base = self.signatures[copy.copy.0 as usize].clone();
        let (made, new) = match self.generic(method) {
            // An override with as many type parameters takes the copy's arguments, and the
            // check of its class found it fits (GEN-09).
            Some(_) if per_copy.is_none() => {
                let (made, new) = self.copy_for(method, copy.arguments.clone(), None);
                self.hold_copy(class, overridden.key, made);
                return Ok(new);
            }
            Some(generic) => {
                let parameters = generic.parameters.clone();
                let arguments = self
                    .arguments_from_base(class, method, &parameters, &base)
                    .map_err(|missing| {
                        Box::new(refused_copy(
                            span,
                            format!(
                                "`{qualified}` overrides `{base_name}`, whose signature for {} \
                                 gives its type parameter `{missing}` no type, and `{missing}` \
                                 has no default",
                                copy.arguments
                                    .iter()
                                    .map(ToString::to_string)
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ),
                        ))
                    })?;
                let owner = self.class_copies.borrow().copy(class).map(|_| class);
                self.copy_for(method, arguments, owner)
            }
            None => (method, false),
        };
        let own = self.signatures[made.0 as usize].clone();
        let fit = Override {
            name: &qualified,
            signature: &own,
            base_name: &base_name,
            base: &base,
            span,
        }
        .check()?;
        if fit == Fit::Exact && made != method {
            self.hold_copy(class, overridden.key, made);
            return Ok(new);
        }
        // The override is held under its own name too, so the key holds an adapter: one
        // function is never in two places of a table.
        let adapter = self.override_adapter(class, overridden.key, copy.copy, made);
        self.hold_copy(class, overridden.key, adapter);
        Ok(new)
    }

    /// Returns the copy of `generic` for `arguments`, with true when it is new.
    fn copy_for(
        &mut self,
        generic: FunctionId,
        arguments: Vec<Type>,
        class: Option<ClassId>,
    ) -> (FunctionId, bool) {
        let known = self
            .generics
            .copies
            .iter()
            .any(|each| each.is_plain(generic, &arguments));
        (self.made_copy(generic, arguments, class), !known)
    }

    /// Returns the type arguments of the override `method` of `class` that the signature
    /// `base` of the copy it overrides gives: those of the copy of a generic class `class` is
    /// first, then each own one its parameters or its result take from the base's, or its
    /// default; the name of one left without a type otherwise.
    fn arguments_from_base(
        &self,
        class: ClassId,
        method: FunctionId,
        parameters: &[crate::generic::TypeParameter],
        base: &crate::typed::FunctionSignature,
    ) -> Result<Vec<Type>, String> {
        let own = &self.signatures[method.0 as usize];
        let mut pairs: Vec<(Type, Type)> = own
            .parameters
            .iter()
            .zip(&base.parameters)
            .skip(1)
            .map(|(own, given)| (own.ty.clone(), given.ty.clone()))
            .collect();
        pairs.push((own.returns.clone(), base.returns.clone()));
        let mut solved = super::generic_call::solve_each(parameters, &pairs);
        let copies = self.class_copies.borrow();
        let of_class = copies.copy(class).filter(|copy| {
            copies
                .roots
                .get(&copy.root)
                .is_some_and(|root| parameters.starts_with(&root.parameters))
        });
        if let Some(copy) = of_class {
            for (slot, ty) in solved.iter_mut().zip(&copy.arguments) {
                *slot = Some(ty.clone());
            }
        }
        crate::generic::with_defaults(parameters, solved)
            .into_iter()
            .zip(parameters)
            .map(|(solution, parameter)| solution.ok_or_else(|| parameter.name.clone()))
            .collect()
    }

    /// Returns the class whose method table holds the copy, with the method's name: the copy
    /// of a generic class it belongs to, for a method with type parameters of its own, or
    /// the class that defines the generic method.
    fn method_holder(&self, copy: &GenericCopy) -> Option<(ClassId, String)> {
        let (defining, name) = self.classes.iter().find_map(|info| {
            info.methods
                .iter()
                .find(|(_, each)| *each == copy.generic)
                .map(|(name, _)| (info.id, name.clone()))
        })?;
        match copy.class {
            // A copy of a method of a copy of a generic class with no type parameters of its
            // own is that copy's method, which its table holds under its name.
            Some(class)
                if self.classes[class.0 as usize]
                    .generic_methods
                    .contains(&name) =>
            {
                Some((class, name))
            }
            Some(_) => None,
            None => Some((defining, name)),
        }
    }

    /// Returns each class derived from `class` that defines the method `name` again, with
    /// that method: one with type parameters, or one fitted to each copy (GEN-16).
    fn overriding_methods(&self, class: ClassId, name: &str) -> Vec<(ClassId, FunctionId)> {
        self.classes
            .iter()
            .filter(|info| info.id != class && self.derives(info.id, class))
            .filter(|info| !self.is_opaque_class(info.id))
            .filter_map(|info| Some((info, info.method(name)?)))
            .filter(|(info, method)| {
                self.generic(*method).is_some()
                    || info.per_copy_overrides.iter().any(|(each, _)| each == name)
            })
            .map(|(info, method)| (info.id, method))
            .collect()
    }

    /// Returns true when `class` is `base` or derives from it.
    pub(super) fn derives(&self, class: ClassId, base: ClassId) -> bool {
        std::iter::successors(Some(class), |each| self.classes[each.0 as usize].base)
            .any(|each| each == base)
    }

    /// Holds `method` in the method table of `class` under `key`, once.
    fn hold_copy(&mut self, class: ClassId, key: &str, method: FunctionId) {
        let methods = &mut self.classes[class.0 as usize].methods;
        if !methods.iter().any(|(each, _)| each == key) {
            methods.push((key.to_owned(), method));
        }
    }
}

/// Returns the report of an override that does not fit a copy of the method it overrides.
fn refused_copy(span: Span, message: String) -> Diagnostic {
    Diagnostic::new(DiagnosticCode::error(404), span, message).with_rule(RuleId::GEN_16)
}
