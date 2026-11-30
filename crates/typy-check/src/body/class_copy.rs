//! The copies of generic classes: one for each set of type arguments the program reaches,
//! each a class of its own whose attributes and methods are the generic class's with the type
//! parameters replaced (GEN-03, ADR-0028).

use std::collections::BTreeMap;

use typy_diagnostics::Span;

use super::Program;
use super::generic_copy::GenericCopy;
use crate::class_type::InstanceClass;
use crate::generic::TypeParameter;
use crate::typed::{ClassId, FunctionId};
use crate::types::Type;

/// A generic class of the program.
#[derive(Clone, Debug)]
pub(crate) struct GenericClass {
    pub(crate) parameters: Vec<TypeParameter>,
    /// The type of its own instances, inside its body, where its parameters are opaque.
    pub(crate) instance: InstanceClass,
    /// For a generic exception class, the class as an exception class (GEN-12).
    pub(crate) exception: Option<crate::exception::ExceptionClass>,
}

/// A copy of a generic class for its type arguments.
#[derive(Clone, Debug)]
pub(crate) struct ClassCopy {
    pub(crate) root: ClassId,
    pub(crate) arguments: Vec<Type>,
    pub(crate) id: ClassId,
    /// The type of its instances.
    pub(crate) instance: Type,
    /// Whether its information has been added to the program.
    pub(crate) made: bool,
}

/// The generic classes and their copies.
#[derive(Clone, Debug, Default)]
pub(crate) struct ClassCopies {
    pub(crate) roots: BTreeMap<ClassId, GenericClass>,
    pub(crate) copies: Vec<ClassCopy>,
    /// The ID the next copy takes: one past every class known so far.
    pub(crate) next: usize,
}

impl ClassCopies {
    /// Returns the type of `root` applied to `arguments`: the generic class's own instances
    /// when the arguments are its own parameters, and otherwise the copy's, made when new.
    pub(crate) fn applied(&mut self, root: ClassId, arguments: Vec<Type>) -> Type {
        let Some(generic) = self.roots.get(&root) else {
            return Type::Error;
        };
        let own = arguments.len() == generic.parameters.len()
            && arguments.iter().zip(&generic.parameters).all(|(argument, parameter)| {
                matches!(argument, Type::Parameter(given) if **given == *parameter)
            });
        if own {
            return Type::instance(generic.instance.clone());
        }
        if let Some(known) = self
            .copies
            .iter()
            .find(|copy| copy.root == root && copy.arguments == arguments)
        {
            return known.instance.clone();
        }
        let id = ClassId(u32::try_from(self.next).unwrap_or(u32::MAX));
        self.next += 1;
        let given: Vec<String> = arguments.iter().map(ToString::to_string).collect();
        let name = format!("{}[{}]", generic.instance.name, given.join(", "));
        let operators = generic.instance.operators;
        // A copy of a generic protocol is a protocol (GEN-13), and a copy of a generic
        // exception class an exception class (GEN-12).
        let protocol = generic.instance.protocol;
        // A copy of a class derived from `dict` or `list` holds its own type arguments in the
        // built-in it is (CLS-48).
        let builtin = generic.instance.builtin.as_ref().map(|base| {
            let owner = generic.parameters.first().map(|parameter| parameter.owner);
            Box::new(owner.map_or_else(
                || base.as_ref().clone(),
                |owner| base.substituted(owner, &arguments),
            ))
        });
        let exception = generic.exception.clone();
        let instance = if let Some(crate::exception::ExceptionClass::Class(class)) = exception {
            Type::Exception(crate::exception::ExceptionClass::copy_of(
                &class,
                (id, name),
                (root, arguments.clone()),
            ))
        } else {
            let ancestors = self.copy_ancestors(root, &arguments);
            Type::instance(InstanceClass {
                id,
                name,
                ancestors,
                operators,
                generic: Some((root, arguments.clone())),
                protocol,
                builtin,
            })
        };
        self.copies.push(ClassCopy {
            root,
            arguments,
            id,
            instance: instance.clone(),
            made: false,
        });
        instance
    }

    /// Returns the copy with ID `id`, if it is one.
    pub(crate) fn copy(&self, id: ClassId) -> Option<&ClassCopy> {
        self.copies.iter().find(|copy| copy.id == id)
    }

    /// Returns the classes a copy of `root` for `arguments` derives from: the generic class's,
    /// each copy among them made for the arguments in place of the generic class's own
    /// parameters (GEN-08).
    fn copy_ancestors(&mut self, root: ClassId, arguments: &[Type]) -> Vec<(ClassId, String)> {
        let Some(generic) = self.roots.get(&root) else {
            return Vec::new();
        };
        let ancestors = generic.instance.ancestors.clone();
        let Some(owner) = generic.parameters.first().map(|parameter| parameter.owner) else {
            return ancestors;
        };
        ancestors
            .into_iter()
            .map(|(id, name)| {
                let Some(copy) = self.copy(id).cloned() else {
                    return (id, name);
                };
                let replaced = copy
                    .arguments
                    .iter()
                    .map(|each| self.substitute(each, owner, arguments))
                    .collect();
                match self.applied(copy.root, replaced) {
                    Type::Instance(made) => (made.id, made.name.clone()),
                    _ => (id, name),
                }
            })
            .collect()
    }

    /// Returns `ty` with each type parameter of `owner` replaced by its argument, a generic
    /// class's own instances and each copy becoming the copy for the replaced arguments.
    pub(crate) fn substitute(&mut self, ty: &Type, owner: Span, arguments: &[Type]) -> Type {
        ty.substituted_with(owner, arguments, &mut |class: &InstanceClass| {
            let (root, given) = if let Some((root, given)) = &class.generic {
                (*root, given.clone())
            } else {
                let own = self
                    .roots
                    .get(&class.id)?
                    .parameters
                    .iter()
                    .cloned()
                    .map(Type::parameter);
                (class.id, own.collect())
            };
            let replaced = given
                .iter()
                .map(|each| self.substitute(each, owner, arguments))
                .collect();
            Some(self.applied(root, replaced))
        })
    }
}

impl Program {
    /// Returns `ty` with each type parameter of `owner` replaced by its argument, a generic
    /// class's own instances and each copy becoming the copy for the replaced arguments.
    pub(crate) fn substitute(&self, ty: &Type, owner: Span, arguments: &[Type]) -> Type {
        self.class_copies
            .borrow_mut()
            .substitute(ty, owner, arguments)
    }

    /// Adds to the program each copy of a generic class asked for and not yet added: the
    /// generic class's information with the type parameters replaced, and a copy of each of
    /// its methods, checked when the module's other copies are.
    pub(crate) fn make_class_copies(&mut self) {
        // A copy's base may be a copy made for it, after it, so the bridges, which read the
        // bases, are added once every copy is.
        let mut made = Vec::new();
        loop {
            let pending = {
                let copies = self.class_copies.borrow();
                let mut pending: Vec<ClassCopy> = copies
                    .copies
                    .iter()
                    .filter(|copy| !copy.made)
                    .cloned()
                    .collect();
                pending.sort_by_key(|copy| copy.id);
                pending
            };
            if pending.is_empty() {
                break;
            }
            for copy in pending {
                self.make_class_copy(&copy);
                made.push(copy.id);
            }
        }
        // A copy of a generic protocol is reached through dispatchers of its own, and every
        // class is looked at again for it (GEN-13).
        let protocols: Vec<ClassId> = made
            .iter()
            .copied()
            .filter(|class| self.is_protocol(*class))
            .collect();
        for protocol in &protocols {
            self.make_protocol_dispatchers(*protocol);
        }
        if !protocols.is_empty() {
            self.note_protocol_fits(None);
        }
        for class in made.iter().filter(|class| !protocols.contains(class)) {
            self.add_comparison_bridges(*class);
            self.add_truth_bridge(*class);
            self.add_override_adapters(*class);
            self.add_static_bridges(*class);
        }
        self.note_protocol_fits(Some(&made));
        self.note_iterator_classes(Some(&made));
    }

    fn make_class_copy(&mut self, copy: &ClassCopy) {
        for each in &mut self.class_copies.borrow_mut().copies {
            if each.id == copy.id {
                each.made = true;
            }
        }
        let root = self.classes[copy.root.0 as usize].clone();
        let owner = self.class_copies.borrow().roots[&copy.root]
            .parameters
            .first()
            .map(|parameter| parameter.owner);
        let mut info = root.clone();
        info.id = copy.id;
        // A generic class has a parameter, so its owner is known.
        let owner = owner.unwrap_or(root.span);
        // A generic class derived from a copy derives each copy from the copy of that base
        // for the copy's arguments (ADR-0040).
        let base_copy = root
            .base
            .and_then(|base| Some(self.class_copies.borrow().copy(base)?.instance.clone()));
        if let Some(base) = base_copy {
            info.base = self
                .substitute(&base, owner, &copy.arguments)
                .class_id()
                .or(info.base);
        }
        for attribute in &mut info.attributes {
            attribute.ty = attribute
                .ty
                .as_ref()
                .map(|ty| self.substitute(ty, owner, &copy.arguments));
        }
        let mut renamed: BTreeMap<FunctionId, FunctionId> = BTreeMap::new();
        // A static method that names no type parameter is not generic, and every copy calls
        // it as it is; a method with type parameters of its own is copied for each call, with
        // the copy's type arguments first (GEN-09).
        for (name, method) in root.methods.iter().chain(&root.class_methods) {
            if self.generic(*method).is_some() && !root.generic_methods.contains(name) {
                let made = self.made_copy(*method, copy.arguments.clone(), Some(copy.id));
                renamed.insert(*method, made);
            }
        }
        // A copy of a method with overloads takes them with the copy's type arguments (TYP-35).
        for (method, made) in &renamed {
            let Some(overloads) = self.overloads.get(method).cloned() else {
                continue;
            };
            let replaced = overloads
                .iter()
                .map(|overload| crate::typed::FunctionSignature {
                    parameters: overload
                        .parameters
                        .iter()
                        .map(|parameter| crate::typed::SignatureParameter {
                            ty: self.substitute(&parameter.ty, owner, &copy.arguments),
                            ..parameter.clone()
                        })
                        .collect(),
                    returns: self.substitute(&overload.returns, owner, &copy.arguments),
                })
                .collect();
            self.overloads.insert(*made, replaced);
        }
        let rename = |id: &FunctionId| renamed.get(id).copied().unwrap_or(*id);
        info.methods = root
            .methods
            .iter()
            .map(|(name, id)| (name.clone(), rename(id)))
            .collect();
        info.class_methods = root
            .class_methods
            .iter()
            .map(|(name, id)| (name.clone(), rename(id)))
            .collect();
        info.init = root.init.as_ref().map(rename);
        info.adapted = root
            .adapted
            .iter()
            .map(|(name, base, own)| (name.clone(), rename(base), rename(own)))
            .collect();
        info.adapters = Vec::new();
        info.static_bridges = Vec::new();
        info.solved_overrides = Vec::new();
        if let Type::Exception(exception) = &copy.instance {
            info.exception = Some(exception.clone());
        }
        let module = self.class_modules[copy.root.0 as usize].clone();
        self.classes.push(info);
        self.class_modules.push(module);
        super::program::note_bases(copy.id, &copy.instance);
        self.instances.insert(copy.id, copy.instance.clone());
        self.hold_copied_solved_overrides(&root, copy, owner);
    }

    /// Holds in the copy `copy` of the generic class `root` the copy of each generic method
    /// of `root` that overrides one without type parameters, for the copy's type arguments
    /// and the types the base method gives its own, where a call through the base reaches it
    /// (GEN-16).
    fn hold_copied_solved_overrides(
        &mut self,
        root: &crate::check::ClassInfo,
        copy: &ClassCopy,
        owner: Span,
    ) {
        let solved_overrides = root
            .solved_overrides
            .iter()
            .filter_map(|(name, solved)| Some((name, solved, root.method(name)?)));
        for (name, solved, generic) in solved_overrides {
            let mut arguments = copy.arguments.clone();
            arguments.extend(
                solved
                    .iter()
                    .map(|ty| self.substitute(ty, owner, &copy.arguments)),
            );
            let made = self.made_copy(generic, arguments, Some(copy.id));
            let info = &mut self.classes[copy.id.0 as usize];
            info.methods.push((name.clone(), made));
            for adapted in &mut info.adapted {
                if adapted.0 == *name && adapted.2 == generic {
                    adapted.2 = made;
                }
            }
        }
    }

    /// Returns true when the function is a copy whose type arguments hold a type parameter,
    /// as one made for a type an opaque body names is: it is checked, never run (ADR-0023).
    pub(crate) fn is_opaque_copy(&self, function: FunctionId) -> bool {
        self.generics.copies.iter().any(|copy: &GenericCopy| {
            copy.copy == function && copy.arguments.iter().any(Type::has_parameter)
        })
    }

    /// Returns true when the class is a protocol, a generic class, or a copy whose type
    /// arguments hold a type parameter: it has no instances and is never laid out (GEN-04,
    /// ADR-0028).
    pub(crate) fn is_opaque_class(&self, class: ClassId) -> bool {
        let copies = self.class_copies.borrow();
        self.is_protocol(class)
            || copies.roots.contains_key(&class)
            || copies
                .copy(class)
                .is_some_and(|copy| copy.arguments.iter().any(Type::has_parameter))
    }

    /// Returns the type of attribute `index` of a copy of a generic class, from the generic
    /// class's, with the copy's type arguments; `None` for any other class, or while the
    /// generic class's own type is not known.
    pub(super) fn copied_attribute_ty(&self, class: ClassId, index: usize) -> Option<Type> {
        let (root, arguments) = {
            let copies = self.class_copies.borrow();
            let copy = copies.copy(class)?;
            (copy.root, copy.arguments.clone())
        };
        let owner = self
            .class_copies
            .borrow()
            .roots
            .get(&root)?
            .parameters
            .first()?
            .owner;
        let ty = self.classes[root.0 as usize]
            .attributes
            .get(index)?
            .ty
            .clone()?;
        Some(self.substitute(&ty, owner, &arguments))
    }

    /// Returns how many type arguments a copy of a generic class has; none for another class.
    pub(crate) fn type_argument_count(&self, class: ClassId) -> usize {
        self.class_copies
            .borrow()
            .copy(class)
            .map_or(0, |copy| copy.arguments.len())
    }

    /// Returns the name of a class, as its `class` statement writes it.
    pub(crate) fn class_name(&self, class: ClassId) -> &str {
        &self.classes[class.0 as usize].name
    }
}
