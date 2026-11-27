//! Lowers calls of the functions of `_typy`, each one call of the runtime with its arguments
//! in order (LIB-30).

use typy_check::{SystemFunction, TypedExpr};
use typy_diagnostics::Span;
use typy_tyir::RuntimeFunction;

use crate::function::FunctionLowerer;
use crate::ownership::Lowered;

impl FunctionLowerer<'_> {
    /// Returns the result of `_typy.function(arguments)`.
    pub(crate) fn system_call(
        &mut self,
        function: SystemFunction,
        arguments: &[TypedExpr],
        span: Span,
    ) -> Lowered {
        let operands: Vec<&TypedExpr> = arguments.iter().collect();
        let values: Vec<Lowered> = self.operands_in_order(&operands, span);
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
        };
        let result = self.call_runtime(
            runtime,
            values.iter().map(|value| value.value).collect(),
            span,
        );
        for value in values.into_iter().rev() {
            self.release(value, span);
        }
        result
    }
}
