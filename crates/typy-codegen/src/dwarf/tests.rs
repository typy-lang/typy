//! Tests of where a function's debug information places it.

use typy_diagnostics::{FileId, Span, TextOffset};
use typy_tyir::{Constant, FunctionBuilder, FunctionId, Operation, Terminator, TyirType};

use super::place;

fn span(at: u32) -> Span {
    Span::empty(FileId(0), TextOffset(at))
}

/// Returns a function that returns `None`, from `returned`, defined at `defined`.
fn function(returned: Option<Span>, defined: Option<Span>) -> typy_tyir::TyirFunction {
    let mut builder = FunctionBuilder::new(FunctionId(0), "f", "f", TyirType::Unit);
    if let Some(defined) = defined {
        builder.set_span(defined);
    }
    if let Some(returned) = returned {
        let unit = builder.push_value(
            Operation::Constant(Constant::Unit),
            TyirType::Unit,
            returned,
        );
        builder.terminate(Terminator::Return(unit));
    }
    builder.finish()
}

#[test]
fn a_function_is_placed_at_its_definition_or_else_at_its_first_instruction() {
    assert_eq!(
        place(&function(Some(span(9)), Some(span(2)))),
        Some(span(2))
    );
    assert_eq!(place(&function(Some(span(9)), None)), Some(span(9)));
    assert_eq!(place(&function(None, None)), None);
}
