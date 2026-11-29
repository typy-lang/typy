//! Operands, results and terminators have the types their operations take.

use super::VerifyError;
use crate::block::BlockId;
use crate::function::TyirFunction;
use crate::module::TyirModule;
use crate::operation::{Operation, ScalarKind};
use crate::terminator::{Callee, Terminator};
use crate::types::{OptionalBase, TupleTypeId, TyirType, TypeId};
use crate::value::ValueId;

struct Checker<'module> {
    module: &'module TyirModule,
    function: &'module TyirFunction,
    block: BlockId,
}

pub(super) fn check(module: &TyirModule, function: &TyirFunction) -> Result<(), VerifyError> {
    for block in &function.blocks {
        let checker = Checker {
            module,
            function,
            block: block.id,
        };
        for instruction in &block.instructions {
            let result = checker.operation(&instruction.operation)?;
            match (result, instruction.result) {
                (Some(expected), Some(value)) => checker.expect(value, expected, "the result")?,
                (None, None) => {}
                (Some(_), None) => {
                    return Err(checker.error("an instruction's result is dropped".to_owned()));
                }
                (None, Some(_)) => {
                    return Err(
                        checker.error("an instruction without a result defines a value".to_owned())
                    );
                }
            }
        }
        checker.terminator(&block.terminator)?;
    }
    Ok(())
}

fn scalar(kind: ScalarKind) -> TyirType {
    match kind {
        ScalarKind::Int => TyirType::Int,
        ScalarKind::Float => TyirType::Float,
        ScalarKind::Bool => TyirType::Bool,
        ScalarKind::Str => TyirType::STR,
    }
}

impl Checker<'_> {
    fn error(&self, message: String) -> VerifyError {
        VerifyError {
            function: self.function.symbol.clone(),
            block: Some(self.block),
            message,
        }
    }

    /// Checks a call of a C function: each argument has a type its C type takes, and the
    /// result is the TyPy type of the C result, or none for `void` (FFI-03).
    fn foreign_call(
        &self,
        function: u32,
        arguments: &[ValueId],
    ) -> Result<Option<TyirType>, VerifyError> {
        let Some(foreign) = self.module.foreign_functions.get(function as usize) else {
            return Err(self.error(format!(
                "foreign#{function} is not a C function of the module"
            )));
        };
        // A call through a function pointer takes the address first (FFI-06).
        let arguments = match (foreign.indirect, arguments.split_first()) {
            (true, Some((address, rest))) if self.ty(*address)? == TyirType::Bits => rest,
            (true, _) => {
                return Err(self.error(format!(
                    "a call through a {} takes its address first",
                    foreign.name
                )));
            }
            (false, _) => arguments,
        };
        if arguments.len() != foreign.parameters.len() {
            return Err(self.error(format!(
                "{} takes {} arguments, not {}",
                foreign.name,
                foreign.parameters.len(),
                arguments.len()
            )));
        }
        for (argument, parameter) in arguments.iter().zip(&foreign.parameters) {
            let ty = self.ty(*argument)?;
            if !parameter.takes(ty) {
                return Err(self.error(format!(
                    "an argument of {} v{} is {ty}, which does not pass as {}",
                    foreign.name,
                    argument.0,
                    parameter.c_name()
                )));
            }
        }
        Ok(foreign.result.map(crate::library::CType::result_type))
    }

    fn ty(&self, value: ValueId) -> Result<TyirType, VerifyError> {
        self.function
            .values
            .get(value.0 as usize)
            .map(|info| info.ty)
            .ok_or_else(|| self.error(format!("v{} has no type", value.0)))
    }

    /// Returns the type of a global, or an error when the module has no such global.
    fn global(&self, global: crate::module::GlobalId) -> Result<TyirType, VerifyError> {
        self.module
            .globals
            .get(global.0 as usize)
            .map(|global| global.ty)
            .ok_or_else(|| self.error(format!("global g{} does not exist", global.0)))
    }

    fn expect(&self, value: ValueId, expected: TyirType, what: &str) -> Result<(), VerifyError> {
        let actual = self.ty(value)?;
        if actual == expected || held_alike(actual, expected) {
            Ok(())
        } else {
            Err(self.error(format!("{what} v{} is {actual}, not {expected}", value.0)))
        }
    }

    fn arguments(
        &self,
        arguments: &[ValueId],
        parameters: &[TyirType],
        callee: &str,
    ) -> Result<(), VerifyError> {
        if arguments.len() != parameters.len() {
            return Err(self.error(format!(
                "{callee} takes {} arguments, not {}",
                parameters.len(),
                arguments.len()
            )));
        }
        for (argument, parameter) in arguments.iter().zip(parameters) {
            self.expect(*argument, *parameter, &format!("an argument of {callee}"))?;
        }
        Ok(())
    }

    /// Checks a call through a function value: its first argument is the function object,
    /// the normal block takes the one result, and the error block the exception (FUN-05).
    fn value_call(
        &self,
        arguments: &[ValueId],
        normal: BlockId,
        error: BlockId,
    ) -> Result<(), VerifyError> {
        let Some(function) = arguments.first() else {
            return Err(self.error("a call through a value has no function object".to_owned()));
        };
        self.expect(
            *function,
            TyirType::FUNCTION,
            "the function object of a call",
        )?;
        if self.block_parameters(normal)?.len() != 1 {
            return Err(self.error(format!(
                "b{} must take the result of a call through a value",
                normal.0
            )));
        }
        if self.block_parameters(error)? != [TyirType::EXCEPTION] {
            return Err(self.error(format!(
                "b{} must take the exception of a call through a value",
                error.0
            )));
        }
        Ok(())
    }

    fn callee_signature(
        &self,
        callee: Callee,
    ) -> Result<(Vec<TyirType>, TyirType, bool, String), VerifyError> {
        match callee {
            Callee::Value => {
                Err(self.error("a call through a value has no fixed signature".to_owned()))
            }
            Callee::Runtime(function) => {
                let signature = function.signature();
                Ok((
                    signature.parameters.to_vec(),
                    signature.result,
                    signature.may_raise,
                    format!("rt.{}", function.name()),
                ))
            }
            Callee::Function(id) => {
                let function = self
                    .module
                    .functions
                    .get(id.0 as usize)
                    .ok_or_else(|| self.error(format!("fn{} does not exist", id.0)))?;
                let parameters = function
                    .parameters
                    .iter()
                    .map(|value| function.value(*value).ty)
                    .collect();
                Ok((
                    parameters,
                    function.return_type,
                    function.may_raise,
                    function.symbol.clone(),
                ))
            }
            Callee::Method { class, slot } => {
                let entry = self
                    .module
                    .classes
                    .get(class as usize)
                    .and_then(|owner| owner.methods.get(slot as usize))
                    .ok_or_else(|| {
                        self.error(format!("class#{class} has no method#{slot} in its table"))
                    })?;
                let (parameters, result, may_raise, _) =
                    self.callee_signature(Callee::Function(*entry))?;
                Ok((
                    parameters,
                    result,
                    may_raise,
                    format!("class#{class}.method#{slot}"),
                ))
            }
        }
    }

    /// Returns the result type of an operation after checking its operands.
    #[allow(clippy::too_many_lines, reason = "one arm per operation")]
    fn operation(&self, operation: &Operation) -> Result<Option<TyirType>, VerifyError> {
        Ok(match operation {
            Operation::Constant(constant) => Some(constant.ty()),
            Operation::Load(slot) => Some(
                self.function
                    .slots
                    .get(slot.0 as usize)
                    .ok_or_else(|| self.error(format!("slot s{} does not exist", slot.0)))?
                    .ty,
            ),
            Operation::Store { slot, value } => {
                let slot = self
                    .function
                    .slots
                    .get(slot.0 as usize)
                    .ok_or_else(|| self.error(format!("slot s{} does not exist", slot.0)))?;
                self.expect(*value, slot.ty, "the stored value")?;
                None
            }
            Operation::LoadGlobal(global) => Some(self.global(*global)?),
            Operation::StoreGlobal { global, value } => {
                let ty = self.global(*global)?;
                self.expect(*value, ty, "the stored value")?;
                None
            }
            Operation::IntBinary { left, right, .. } => {
                self.expect(*left, TyirType::Int, "an int operand")?;
                self.expect(*right, TyirType::Int, "an int operand")?;
                Some(TyirType::Int)
            }
            Operation::IntUnary { operand, .. } => {
                self.expect(*operand, TyirType::Int, "an int operand")?;
                Some(TyirType::Int)
            }
            Operation::FloatBinary { left, right, .. } => {
                self.expect(*left, TyirType::Float, "a float operand")?;
                self.expect(*right, TyirType::Float, "a float operand")?;
                Some(TyirType::Float)
            }
            Operation::FloatNegate(operand) => {
                self.expect(*operand, TyirType::Float, "a float operand")?;
                Some(TyirType::Float)
            }
            Operation::BoolBinary { left, right, .. } => {
                self.expect(*left, TyirType::Bool, "a bool operand")?;
                self.expect(*right, TyirType::Bool, "a bool operand")?;
                Some(TyirType::Bool)
            }
            Operation::BoolNot(operand) => {
                self.expect(*operand, TyirType::Bool, "a bool operand")?;
                Some(TyirType::Bool)
            }
            Operation::Compare {
                kind, left, right, ..
            } => {
                self.expect(*left, scalar(*kind), "a compared value")?;
                self.expect(*right, scalar(*kind), "a compared value")?;
                Some(TyirType::Bool)
            }
            Operation::IsTrue { kind, value } => {
                self.expect(*value, scalar(*kind), "a tested value")?;
                Some(TyirType::Bool)
            }
            Operation::CallRuntime {
                function,
                arguments,
            } => self.call(Callee::Runtime(*function), arguments)?,
            Operation::Call {
                function,
                arguments,
            } => self.call(Callee::Function(*function), arguments)?,
            Operation::CallForeign {
                function,
                arguments,
            } => self.foreign_call(*function, arguments)?,
            Operation::SameMethod {
                class,
                slot,
                left,
                right,
            } => {
                if self
                    .module
                    .classes
                    .get(*class as usize)
                    .is_none_or(|owner| owner.methods.len() <= *slot as usize)
                {
                    return Err(
                        self.error(format!("class#{class} has no method#{slot} in its table"))
                    );
                }
                let of_class = TyirType::Object(TypeId::class(*class));
                for value in [left, right] {
                    let ty = self.ty(*value)?;
                    if !self.derives_from(ty, of_class) {
                        return Err(self.error(format!(
                            "v{} of type {ty} is not an instance of class#{class}",
                            value.0
                        )));
                    }
                }
                Some(TyirType::Bool)
            }
            Operation::CallMethod {
                class,
                slot,
                arguments,
            } => self.call(
                Callee::Method {
                    class: *class,
                    slot: *slot,
                },
                arguments,
            )?,
            Operation::ToBits(value) => {
                let ty = self.ty(*value)?;
                if !matches!(
                    ty,
                    TyirType::Int
                        | TyirType::Float
                        | TyirType::Bool
                        | TyirType::Object(_)
                        | TyirType::Unit
                        | TyirType::Tuple(_)
                        | TyirType::Optional(_)
                ) {
                    return Err(self.error(format!("v{} of type {ty} is not a list item", value.0)));
                }
                Some(TyirType::Bits)
            }
            Operation::FromBits { bits, ty } => {
                self.expect(*bits, TyirType::Bits, "a list item")?;
                Some(*ty)
            }
            Operation::MakeTuple { ty, items } => Some(self.make_tuple(*ty, items)?),
            Operation::Wrap { value, ty } => {
                let TyirType::Optional(base) = ty else {
                    return Err(self.error(format!("wrap gives {ty}, which is not optional")));
                };
                let expected = self.module.tuple_types.optional_value(*base);
                self.expect(*value, expected, "the value of an optional")?;
                Some(*ty)
            }
            Operation::Unwrap(value) => Some(self.optional_value(*value)?),
            Operation::Downcast { value, ty } => {
                let from = self.ty(*value)?;
                if !self.derives_from(*ty, from) {
                    return Err(self.error(format!(
                        "{ty} is not the type of a class derived from v{}'s {from}",
                        value.0
                    )));
                }
                Some(*ty)
            }
            Operation::Upcast { value, ty } => {
                let from = self.ty(*value)?;
                if !self.derives_from(from, *ty) {
                    return Err(self.error(format!(
                        "v{} of type {from} is not an instance of a class derived from {ty}",
                        value.0
                    )));
                }
                Some(*ty)
            }
            Operation::IsNone(value) => {
                self.optional_value(*value)?;
                Some(TyirType::Bool)
            }
            Operation::TupleItem { tuple, index } => Some(self.tuple_item(*tuple, *index)?),
            Operation::NewInstance { class } => {
                if self.module.classes.get(*class as usize).is_none() {
                    return Err(self.error(format!("class#{class} is not a class of the module")));
                }
                Some(TyirType::Object(TypeId::class(*class)))
            }
            Operation::Field {
                object,
                class,
                index,
            } => Some(self.field(*object, *class, *index)?),
            Operation::NewCell { layout } => {
                self.cell_value(*layout)?;
                Some(TyirType::CELL)
            }
            Operation::CellGet { cell, layout } => {
                self.expect(*cell, TyirType::CELL, "the cell")?;
                Some(self.cell_value(*layout)?)
            }
            Operation::CellBound { cell, layout } => {
                self.expect(*cell, TyirType::CELL, "the cell")?;
                self.cell_value(*layout)?;
                Some(TyirType::Bool)
            }
            Operation::CellSet {
                cell,
                layout,
                value,
            } => {
                self.expect(*cell, TyirType::CELL, "the cell")?;
                let ty = self.cell_value(*layout)?;
                self.expect(*value, ty, "the cell's value")?;
                None
            }
            Operation::CellClear { cell, layout } => {
                self.expect(*cell, TyirType::CELL, "the cell")?;
                self.cell_value(*layout)?;
                None
            }
            Operation::NewGenerator { function } => {
                self.generator_frame(*function)?;
                Some(TyirType::GENERATOR)
            }
            Operation::SetGeneratorArgument {
                generator,
                function,
                index,
                value,
            } => {
                self.expect(*generator, TyirType::GENERATOR, "the generator")?;
                let ty = self.generator_argument(*function, *index)?;
                self.expect(*value, ty, "the argument")?;
                None
            }
            Operation::GeneratorArgument {
                generator,
                function,
                index,
            } => {
                self.expect(*generator, TyirType::GENERATOR, "the generator")?;
                Some(self.generator_argument(*function, *index)?)
            }
            Operation::GeneratorClosure {
                generator,
                function,
            } => {
                self.expect(*generator, TyirType::GENERATOR, "the generator")?;
                if !self.generator_frame(*function)?.closure {
                    return Err(self.error(format!("fn{} keeps no closure", function.0)));
                }
                Some(TyirType::FUNCTION)
            }
            Operation::GeneratorThrown { generator } => {
                self.expect(*generator, TyirType::GENERATOR, "the generator")?;
                Some(TyirType::Optional(crate::types::OptionalBase::Object(
                    TypeId::EXCEPTION,
                )))
            }
            Operation::GeneratorReceived { generator } => {
                self.expect(*generator, TyirType::GENERATOR, "the generator")?;
                Some(TyirType::Bool)
            }
            Operation::GeneratorSent { generator } | Operation::GeneratorCaller { generator } => {
                self.expect(*generator, TyirType::GENERATOR, "the generator")?;
                Some(TyirType::Bits)
            }
            Operation::SetGeneratorItem { generator, item } => {
                self.expect(*generator, TyirType::GENERATOR, "the generator")?;
                self.expect(*item, TyirType::Bits, "the item")?;
                None
            }
            Operation::NewClosure { function, captures } => {
                if self.module.functions.get(function.0 as usize).is_none() {
                    return Err(self.error(format!("fn{} does not exist", function.0)));
                }
                self.capture_type(*captures, 0, true)?;
                Some(TyirType::FUNCTION)
            }
            Operation::Capture {
                closure,
                captures,
                index,
            } => {
                self.expect(*closure, TyirType::FUNCTION, "the function object")?;
                Some(self.capture_type(*captures, *index, false)?)
            }
            Operation::SetCapture {
                closure,
                captures,
                index,
                value,
            } => {
                self.expect(*closure, TyirType::FUNCTION, "the function object")?;
                let ty = self.capture_type(*captures, *index, false)?;
                self.expect(*value, ty, "the captured value")?;
                None
            }
            Operation::SetField {
                object,
                class,
                index,
                value,
            } => {
                let ty = self.field(*object, *class, *index)?;
                self.expect(*value, ty, "the attribute's value")?;
                None
            }
            Operation::Identical { left, right } => {
                for value in [left, right] {
                    if !matches!(
                        self.ty(*value)?,
                        TyirType::Object(_) | TyirType::Optional(OptionalBase::Object(_))
                    ) {
                        return Err(self.error(format!("v{} is not an object", value.0)));
                    }
                }
                Some(TyirType::Bool)
            }
            Operation::Increment(value) | Operation::Decrement(value) => {
                if !self.module.tuple_types.is_counted(self.ty(*value)?) {
                    return Err(self.error(format!("v{} is not counted", value.0)));
                }
                None
            }
        })
    }

    /// Returns true when `from` holds instances of a class of the module that is `to`'s class
    /// or derives from it, both optional or neither.
    fn derives_from(&self, from: TyirType, to: TyirType) -> bool {
        // Every object is held as a union of objects as it is (TYP-14), and as a value of an
        // open type (TYP-25).
        if let (TyirType::Object(_), TyirType::UNION | TyirType::OPEN)
        | (
            TyirType::Optional(crate::types::OptionalBase::Object(_)),
            TyirType::Optional(crate::types::OptionalBase::Object(TypeId::UNION | TypeId::OPEN)),
        ) = (from, to)
        {
            return true;
        }
        // A generator is an iterator, held as the same object (ADR-0063).
        if (from, to) == (TyirType::GENERATOR, TyirType::ITERATOR) {
            return true;
        }
        // An instance of a class derived from `dict` or `list` is that built-in (CLS-48).
        if let TyirType::Object(class) = from
            && self
                .container_base(class)
                .is_some_and(|base| base.ty() == to)
        {
            return true;
        }
        let classes = match (from, to) {
            (TyirType::Object(from), TyirType::Object(to))
            | (
                TyirType::Optional(crate::types::OptionalBase::Object(from)),
                TyirType::Optional(crate::types::OptionalBase::Object(to)),
            ) => from.class_index().zip(to.class_index()),
            _ => None,
        };
        let Some((mut current, base)) = classes else {
            return false;
        };
        // A chain of bases visits each class once at most, so a walk of as many steps as
        // there are classes ends; a class may derive from one with a higher index, such as a
        // copy of a generic class (ADR-0040).
        for _ in 0..=self.module.classes.len() {
            if current == base {
                return true;
            }
            match self
                .module
                .classes
                .get(current as usize)
                .and_then(|class| class.base)
            {
                Some(next) => current = next,
                None => return false,
            }
        }
        false
    }

    /// Returns the built-in container the class whose instances have type `class` derives
    /// from, through its chain of bases.
    fn container_base(&self, class: TypeId) -> Option<crate::module::ContainerBase> {
        let mut current = class.class_index()?;
        for _ in 0..=self.module.classes.len() {
            let found = self.module.classes.get(current as usize)?;
            if let Some(base) = found.container_base {
                return Some(base);
            }
            current = found.base?;
        }
        None
    }

    /// Returns the type an optional value holds, after checking it is optional.
    fn optional_value(&self, value: ValueId) -> Result<TyirType, VerifyError> {
        match self.ty(value)? {
            TyirType::Optional(base) => Ok(self.module.tuple_types.optional_value(base)),
            other => Err(self.error(format!("v{} of type {other} is not optional", value.0))),
        }
    }

    /// Returns the type of an attribute of an instance of a class of the module.
    fn field(
        &self,
        object: ValueId,
        class: Option<u32>,
        index: u32,
    ) -> Result<TyirType, VerifyError> {
        let ty = self.ty(object)?;
        let not_instance = || self.error(format!("v{} of type {ty} is not an instance", object.0));
        let class = match (ty, class) {
            (TyirType::EXCEPTION, Some(class)) => self
                .module
                .classes
                .get(class as usize)
                .ok_or_else(not_instance)?,
            (TyirType::Object(id), None) => self.module.class(id).ok_or_else(not_instance)?,
            _ => return Err(not_instance()),
        };
        self.module
            .tuple_types
            .items(class.fields)
            .and_then(|items| items.get(index as usize))
            .copied()
            .ok_or_else(|| self.error(format!("{} has no attribute {index}", class.name)))
    }

    /// A tuple's items have the types of its tuple type, one for each.
    fn make_tuple(&self, ty: TupleTypeId, items: &[ValueId]) -> Result<TyirType, VerifyError> {
        let Some(expected) = self.module.tuple_types.items(ty) else {
            return Err(self.error(format!("tuple#{} is not a type of the module", ty.0)));
        };
        if expected.len() != items.len() {
            return Err(self.error(format!(
                "tuple#{} has {} items, and {} are given",
                ty.0,
                expected.len(),
                items.len()
            )));
        }
        for (item, item_type) in items.iter().zip(expected) {
            self.expect(*item, *item_type, "a tuple item")?;
        }
        Ok(TyirType::Tuple(ty))
    }

    /// An item is read from a tuple that has it.
    /// Returns the type of the value of a cell laid out as `layout`, a tuple of the value and
    /// a `bool`.
    fn cell_value(&self, layout: TupleTypeId) -> Result<TyirType, VerifyError> {
        match self.module.tuple_types.items(layout) {
            Some([value, TyirType::Bool]) => Ok(*value),
            _ => Err(self.error(format!(
                "tuple#{} is not the layout of a cell, a value and a bool",
                layout.0
            ))),
        }
    }

    /// Returns the type of capture `index` of the tuple type `captures`, or with `any`, of
    /// the first, when the tuple type exists.
    fn capture_type(
        &self,
        captures: TupleTypeId,
        index: u32,
        any: bool,
    ) -> Result<TyirType, VerifyError> {
        let items = self
            .module
            .tuple_types
            .items(captures)
            .ok_or_else(|| self.error(format!("tuple#{} does not exist", captures.0)))?;
        if any {
            return Ok(items.first().copied().unwrap_or(TyirType::Unit));
        }
        items
            .get(index as usize)
            .copied()
            .ok_or_else(|| self.error(format!("tuple#{} has no capture {index}", captures.0)))
    }

    fn tuple_item(&self, tuple: ValueId, index: u32) -> Result<TyirType, VerifyError> {
        let TyirType::Tuple(id) = self.ty(tuple)? else {
            return Err(self.error(format!("v{} is not a tuple", tuple.0)));
        };
        self.module
            .tuple_types
            .items(id)
            .and_then(|items| items.get(index as usize))
            .copied()
            .ok_or_else(|| self.error(format!("tuple#{} has no item {index}", id.0)))
    }

    fn call(&self, callee: Callee, arguments: &[ValueId]) -> Result<Option<TyirType>, VerifyError> {
        let (parameters, result, may_raise, name) = self.callee_signature(callee)?;
        if may_raise {
            return Err(self.error(format!("{name} may raise, so it is called with invoke")));
        }
        self.arguments(arguments, &parameters, &name)?;
        Ok((result != TyirType::Unit).then_some(result))
    }

    /// Returns the frame of the resume function `function`.
    fn generator_frame(
        &self,
        function: crate::function::FunctionId,
    ) -> Result<&crate::function::GeneratorFrame, VerifyError> {
        self.module
            .functions
            .get(function.0 as usize)
            .and_then(|found| found.generator.as_ref())
            .ok_or_else(|| self.error(format!("fn{} is no resume function", function.0)))
    }

    /// Returns the type of the argument at `index` of the resume function `function`.
    fn generator_argument(
        &self,
        function: crate::function::FunctionId,
        index: u32,
    ) -> Result<TyirType, VerifyError> {
        self.generator_frame(function)?
            .arguments
            .get(index as usize)
            .copied()
            .ok_or_else(|| self.error(format!("fn{} has no argument {index}", function.0)))
    }

    fn block_parameters(&self, block: BlockId) -> Result<Vec<TyirType>, VerifyError> {
        let target = self
            .function
            .blocks
            .get(block.0 as usize)
            .ok_or_else(|| self.error(format!("b{} does not exist", block.0)))?;
        target
            .parameters
            .iter()
            .map(|value| self.ty(*value))
            .collect()
    }

    fn terminator(&self, terminator: &Terminator) -> Result<(), VerifyError> {
        match terminator {
            Terminator::Jump { target, arguments } => {
                let parameters = self.block_parameters(*target)?;
                self.arguments(arguments, &parameters, &format!("b{}", target.0))
            }
            Terminator::Branch {
                condition,
                then,
                otherwise,
            } => {
                self.expect(*condition, TyirType::Bool, "the condition")?;
                for block in [then, otherwise] {
                    if !self.block_parameters(*block)?.is_empty() {
                        return Err(
                            self.error(format!("b{} is a branch target with parameters", block.0))
                        );
                    }
                }
                Ok(())
            }
            Terminator::Invoke {
                callee,
                arguments,
                normal,
                error,
                ..
            } => {
                if *callee == Callee::Value {
                    return self.value_call(arguments, *normal, *error);
                }
                let (parameters, result, may_raise, name) = self.callee_signature(*callee)?;
                if !may_raise {
                    return Err(self.error(format!(
                        "{name} cannot raise, so it is called without invoke"
                    )));
                }
                self.arguments(arguments, &parameters, &name)?;
                if self.block_parameters(*normal)? != [result] {
                    return Err(self.error(format!(
                        "b{} must take the {result} result of {name}",
                        normal.0
                    )));
                }
                if self.block_parameters(*error)? != [TyirType::EXCEPTION] {
                    return Err(
                        self.error(format!("b{} must take the exception of {name}", error.0))
                    );
                }
                Ok(())
            }
            Terminator::Return(value) => {
                self.expect(*value, self.function.return_type, "the returned value")
            }
            Terminator::ReturnError(value) => {
                if !self.function.may_raise {
                    return Err(
                        self.error("a function that cannot raise returns an exception".to_owned())
                    );
                }
                self.expect(*value, TyirType::EXCEPTION, "the returned exception")
            }
            Terminator::Unreachable => Ok(()),
            Terminator::Resume {
                generator,
                start,
                points,
            } => {
                if self.function.generator.is_none() {
                    return Err(self.error("only a resume function resumes".to_owned()));
                }
                self.expect(*generator, TyirType::GENERATOR, "the generator")?;
                for block in std::iter::once(start).chain(points) {
                    if !self.block_parameters(*block)?.is_empty() {
                        return Err(self.error(format!("b{} is resumed with parameters", block.0)));
                    }
                }
                Ok(())
            }
            Terminator::Yield { generator, resume } => {
                self.expect(*generator, TyirType::GENERATOR, "the generator")?;
                let listed = matches!(
                    &self.function.blocks.first().map(|block| &block.terminator),
                    Some(Terminator::Resume { points, .. }) if points.contains(resume)
                );
                if !listed {
                    return Err(self.error(format!(
                        "b{} is resumed after a yield the entry does not list",
                        resume.0
                    )));
                }
                Ok(())
            }
        }
    }
}

/// Returns true when one type is a union of objects and the other a value of an open type, or
/// optional ones: both are any object, held alike (TYP-25).
fn held_alike(left: TyirType, right: TyirType) -> bool {
    use crate::types::OptionalBase;
    let open = |ty: TyirType| match ty {
        TyirType::UNION | TyirType::OPEN => Some(false),
        TyirType::Optional(OptionalBase::Object(TypeId::UNION | TypeId::OPEN)) => Some(true),
        _ => None,
    };
    open(left).is_some() && open(left) == open(right)
}
