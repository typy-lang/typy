//! The class methods with type parameters called through an instance (GEN-16): each copy a
//! call asks for gets a bridge in the class the call is typed at and in each class derived
//! from it, held in their method tables under the key `name[arguments]`, so the call runs the
//! copy of the object's own class.

use typy_source::syntax::{Expr, Identifier, Keyword};

use super::{BodyChecker, Program};
use crate::typed::{Argument, ClassId, FunctionId, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Checks `instance.name(arguments)` for a class method, which the instance's class has
    /// no method for: a call of a copy's bridge, or a report of one TyPy does not reach
    /// through an instance; `None` when `name` is no class method of the class.
    pub(super) fn class_method_through_instance(
        &mut self,
        receiver: TypedExpr,
        (class, name): (ClassId, &Identifier),
        given: (&[Expr], &[Keyword]),
        span: typy_diagnostics::Span,
    ) -> Option<TypedExpr> {
        if let Some(call) =
            self.generic_class_method_through_instance(receiver, class, name, given, span)
        {
            return Some(call);
        }
        if !self.refuse_class_method_through_instance(class, name) {
            return None;
        }
        for argument in given.0 {
            self.expression(argument);
        }
        Some(Self::invalid_call(span))
    }

    /// Checks `instance.name(arguments)` for a class method with type parameters of a class
    /// that is not generic: a call through the method table of the bridge of the copy the
    /// arguments give; `None` for any other method.
    fn generic_class_method_through_instance(
        &mut self,
        receiver: TypedExpr,
        class: ClassId,
        name: &Identifier,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: typy_diagnostics::Span,
    ) -> Option<TypedExpr> {
        if self.program.is_opaque_class(class)
            || self.program.class_copies.borrow().copy(class).is_some()
        {
            return None;
        }
        let info = &self.program.classes[class.0 as usize];
        let function = info
            .class_methods
            .iter()
            .find(|(each, _)| *each == name.name)
            .map(|(_, id)| *id)?;
        self.program.generic(function)?;
        let qualified = format!("{}.{}", info.name, name.name);
        let given = (arguments, keywords);
        let (target, signature) =
            match self.call_target_with(function, (1, &[]), &qualified, given, span) {
                Ok(found) => found,
                Err(error) => return Some(error),
            };
        let bound = match self.bind_to(&signature, 1, &qualified, arguments, keywords, span) {
            Ok(bound) => bound,
            Err(error) => return Some(error),
        };
        let returns = signature.returns;
        let types = self
            .program
            .generics
            .copies
            .iter()
            .find(|copy| copy.copy == target)
            .map(|copy| copy.arguments.clone());
        // Inside a generic body the call solves to the generic itself; that body is checked,
        // never run.
        let Some(types) = types else {
            return Some(Self::typed(
                TypedExprKind::Sequence {
                    first: Box::new(receiver),
                    then: Box::new(Self::invalid_call(span)),
                },
                returns,
                span,
            ));
        };
        let key = copy_key(&name.name, &types);
        self.program
            .instance_class_methods
            .push((class, name.name.clone(), types));
        self.program.make_class_method_bridges();
        let bridge = self.program.classes[class.0 as usize]
            .methods
            .iter()
            .find(|(each, _)| *each == key)
            .map(|(_, bridge)| *bridge)?;
        let owner = self.program.instance_type(class);
        let mut all = vec![Argument {
            passed: crate::typed::Passed::Position,
            parameter: 0,
            value: Self::converted(receiver, Some(&owner)),
        }];
        all.extend(bound);
        Some(Self::typed(
            TypedExprKind::Call {
                function: bridge,
                arguments: all,
                dispatch: true,
            },
            returns,
            span,
        ))
    }
}

impl Program {
    /// Makes the bridge of each copy of a class method asked for through an instance in each
    /// class derived from the class it was asked for, and returns true when it made a copy,
    /// which a check of its body may follow with more.
    pub(crate) fn make_class_method_bridges(&mut self) -> bool {
        let mut made_any = false;
        for (class, name, arguments) in self.instance_class_methods.clone() {
            let key = copy_key(&name, &arguments);
            let wanted: Vec<(ClassId, FunctionId)> = self
                .classes
                .iter()
                .filter(|info| self.derives(info.id, class))
                .filter(|info| info.methods.iter().all(|(each, _)| *each != key))
                .filter_map(|info| {
                    let (_, method) = info.class_methods.iter().find(|(each, _)| *each == name)?;
                    Some((info.id, *method))
                })
                .filter(|(_, method)| self.generic(*method).is_some())
                .collect();
            for (each, generic) in wanted {
                let known = self
                    .generics
                    .copies
                    .iter()
                    .any(|copy| copy.generic == generic && copy.arguments == arguments);
                let made = self.made_copy(generic, arguments.clone(), None);
                made_any |= !known;
                let bridge = self.class_method_bridge(each, &key, made);
                self.classes[each.0 as usize]
                    .methods
                    .push((key.clone(), bridge));
            }
        }
        made_any
    }
}

/// Returns the key a copy of the method `name` for `arguments` is held under.
fn copy_key(name: &str, arguments: &[Type]) -> String {
    let given: Vec<String> = arguments.iter().map(ToString::to_string).collect();
    format!("{name}[{}]", given.join(", "))
}
