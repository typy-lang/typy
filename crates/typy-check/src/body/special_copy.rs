//! The copies of special methods with type parameters (GEN-16): an operator, a subscript or
//! `in` calls the copy for the types of the values it passes, as a call of any other generic
//! method does.

use super::generic_copy::Requested;
use super::{BodyChecker, Program};
use crate::typed::{ClassId, FunctionId, FunctionSignature};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Returns the function a call of the special method `function` of `class` with values of
    /// types `operands` runs, with its signature: the method itself, or for one with type
    /// parameters the copy for those the values give, with the type arguments of a copy of a
    /// generic class first and each other one taking its default; `None` when a type parameter
    /// is left without a type or its bound or constraints refuse it.
    pub(super) fn special_target(
        &mut self,
        class: ClassId,
        function: FunctionId,
        operands: &[Type],
        span: typy_diagnostics::Span,
    ) -> Option<(FunctionId, FunctionSignature)> {
        let Some(generic) = self.program.generic(function) else {
            return Some((
                function,
                self.program.signatures[function.0 as usize].clone(),
            ));
        };
        let parameters = generic.parameters.clone();
        let known = self.copy_arguments_of(class, function);
        let pairs: Vec<(Type, Type)> = self.program.signatures[function.0 as usize]
            .parameters
            .iter()
            .skip(1)
            .zip(operands)
            .map(|(parameter, operand)| (parameter.ty.clone(), operand.clone()))
            .collect();
        let mut solved = super::generic_call::solve_each(&parameters, &pairs);
        for (slot, ty) in solved.iter_mut().zip(&known) {
            *slot = Some(ty.clone());
        }
        let solved = crate::generic::with_defaults(&parameters, solved);
        // An operator that finds no copy tries the other operand's method, so what this
        // look reports is dropped.
        let reported = self.diagnostics.len();
        let bounded = self.solved_bounds(&parameters, &solved);
        let mut types = Vec::with_capacity(parameters.len());
        for (parameter, solution) in bounded.iter().zip(solved) {
            match self.type_argument(parameter, solution, "", span) {
                Some(ty) => types.push(ty),
                None => break,
            }
        }
        self.diagnostics.truncate(reported);
        if types.len() < parameters.len() {
            return None;
        }
        let owner = self.make_owner_copy(function, &types);
        let signature = self.program.instantiated(function, &types);
        let target = match self.program.request_copy(function, types, owner) {
            Requested::Copy(copy) => copy,
            Requested::TooDeep => return None,
        };
        self.program.make_class_copies();
        Some((target, signature))
    }
}

impl Program {
    /// Returns the function a slot of `class`'s type object calls for the special method
    /// `function` with values of types `operands`: the method itself, or for one with type
    /// parameters the copy for those the values give, each other one taking its default
    /// (GEN-16).
    pub(crate) fn slot_copy(
        &mut self,
        class: ClassId,
        function: FunctionId,
        operands: &[Type],
    ) -> FunctionId {
        let Some(generic) = self.generic(function) else {
            return function;
        };
        let parameters = generic.parameters.clone();
        let known = {
            let copies = self.class_copies.borrow();
            copies
                .copy(class)
                .filter(|copy| {
                    copies
                        .roots
                        .get(&copy.root)
                        .is_some_and(|root| parameters.starts_with(&root.parameters))
                })
                .map(|copy| copy.arguments.clone())
                .unwrap_or_default()
        };
        let pairs: Vec<(Type, Type)> = self.signatures[function.0 as usize]
            .parameters
            .iter()
            .skip(1)
            .zip(operands)
            .map(|(parameter, operand)| (parameter.ty.clone(), operand.clone()))
            .collect();
        let mut solved = super::generic_call::solve_each(&parameters, &pairs);
        for (slot, ty) in solved.iter_mut().zip(&known) {
            *slot = Some(ty.clone());
        }
        // The class's check found the class's instances fit each operand (CLS-07), and
        // reported a type parameter no operand names that has no default.
        let types = crate::generic::with_defaults(&parameters, solved)
            .into_iter()
            .map(|solution| solution.unwrap_or(Type::Error))
            .collect();
        self.made_copy(function, types, None)
    }
}
