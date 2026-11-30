//! Lowers calls of the functions of `_typy`, each one call of the runtime with its arguments
//! in order (LIB-30).

use typy_check::{SystemFunction, Type, TypedExpr};
use typy_diagnostics::Span;
use typy_tyir::RuntimeFunction;

use crate::function::FunctionLowerer;
use crate::ownership::Lowered;

impl FunctionLowerer<'_> {
    /// Returns the result of `_typy.function(arguments)`, of the checked type `ty`. A copy is
    /// of its argument's type, which the runtime's object is unboxed to, as it is of the
    /// argument's class (LIB-33).
    pub(crate) fn system_call(
        &mut self,
        function: SystemFunction,
        arguments: &[TypedExpr],
        ty: &Type,
        span: Span,
    ) -> Lowered {
        let operands: Vec<&TypedExpr> = arguments.iter().collect();
        let values: Vec<Lowered> = self.operands_in_order(&operands, span);
        if function == SystemFunction::Warning {
            return self.system_warning(values, span);
        }
        let runtime = match function {
            SystemFunction::Clock => RuntimeFunction::SystemClock,
            SystemFunction::ClockNs => RuntimeFunction::SystemClockNs,
            SystemFunction::Sleep => RuntimeFunction::SystemSleep,
            SystemFunction::BrokenDown => RuntimeFunction::SystemBrokenDown,
            SystemFunction::ZoneOf => RuntimeFunction::SystemZoneOf,
            SystemFunction::Mktime => RuntimeFunction::SystemMktime,
            SystemFunction::Strftime => RuntimeFunction::SystemStrftime,
            SystemFunction::ZoneInfo => RuntimeFunction::SystemZoneInfo,
            SystemFunction::ZoneNames => RuntimeFunction::SystemZoneNames,
            SystemFunction::Urandom => RuntimeFunction::SystemUrandom,
            SystemFunction::Sha512 => RuntimeFunction::SystemSha512,
            SystemFunction::Stat => RuntimeFunction::SystemStat,
            SystemFunction::Fstat => RuntimeFunction::SystemFstat,
            SystemFunction::Getcwd => RuntimeFunction::SystemGetcwd,
            SystemFunction::Readlink => RuntimeFunction::SystemReadlink,
            SystemFunction::Strerror => RuntimeFunction::SystemStrerror,
            SystemFunction::Getenv => RuntimeFunction::SystemGetenv,
            SystemFunction::Home => RuntimeFunction::SystemHome,
            SystemFunction::Listdir => RuntimeFunction::SystemListdir,
            SystemFunction::Mkdir => RuntimeFunction::SystemMkdir,
            SystemFunction::Rmdir => RuntimeFunction::SystemRmdir,
            SystemFunction::Unlink => RuntimeFunction::SystemUnlink,
            SystemFunction::Rename => RuntimeFunction::SystemRename,
            SystemFunction::Touch => RuntimeFunction::SystemTouch,
            SystemFunction::Copy => RuntimeFunction::SystemCopy,
            SystemFunction::Deepcopy => RuntimeFunction::SystemDeepcopy,
            SystemFunction::Warning => unreachable!("lowered as a new exception"),
        };
        let result = self.call_runtime(
            runtime,
            values.iter().map(|value| value.value).collect(),
            span,
        );
        for value in values.into_iter().rev() {
            self.release(value, span);
        }
        if matches!(function, SystemFunction::Copy | SystemFunction::Deepcopy) && !ty.is_open() {
            let target = self.lowered_type(ty);
            return self.unboxed(result, ty, target, span);
        }
        result
    }

    /// Returns `_typy.warning(category, text)`: a new exception of the class `category` holds,
    /// whose one argument is `text`, as calling a class without an `__init__` of its own makes
    /// it (LIB-38).
    fn system_warning(&mut self, values: Vec<Lowered>, span: Span) -> Lowered {
        let tuple = self.exception_tuple_of(&values[1..], span);
        let exception = self.exception_of_class_value(values[0].value, tuple, span);
        for value in values.into_iter().rev() {
            self.release(value, span);
        }
        exception
    }
}
