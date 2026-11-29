//! Tests of the verifier: one valid function, and one broken rule per test.

use super::verify;
use crate::block::BlockId;
use crate::builder::FunctionBuilder;
use crate::constant::Constant;
use crate::function::{FunctionId, TyirFunction};
use crate::module::TyirModule;
use crate::operation::{Comparison, IntOperator, Operation, ScalarKind};
use crate::print::print;
use crate::runtime::RuntimeFunction;
use crate::terminator::{Callee, Terminator};
use crate::types::TyirType;
use crate::value::ValueId;
use typy_diagnostics::{FileId, Span, TextOffset};

fn span() -> Span {
    Span::empty(FileId(0), TextOffset(0))
}

fn module(function: TyirFunction) -> TyirModule {
    TyirModule {
        globals: Vec::new(),
        modules: Vec::new(),
        type_aliases: Vec::new(),
        typing_values: Vec::new(),
        functions: vec![function],
        tuple_types: crate::TupleTypes::default(),
        strings: vec!["hi\n".to_owned()],
        str_points: Vec::new(),
        classes: Vec::new(),
        entry: FunctionId(0),
        finish: FunctionId(0),
        allocator: crate::module::TyirAllocator::default(),
        foreign_libraries: Vec::new(),
        foreign_functions: Vec::new(),
        callbacks: Vec::new(),
        cdata_classes: Vec::new(),
        library: None,
    }
}

/// `def div(a: int, b: int) -> int: return a // b if b != 0 else 0`, with the division raising through an invoke.
fn division() -> TyirFunction {
    let mut builder = FunctionBuilder::new(FunctionId(0), "_TY8__main__3div", "div", TyirType::Int);
    builder.set_may_raise(true);
    let a = builder.add_parameter(TyirType::Int);
    let b = builder.add_parameter(TyirType::Int);
    let slot = builder.add_slot("q", TyirType::Int);
    let zero = builder.push_value(
        Operation::Constant(Constant::Int("0".to_owned())),
        TyirType::Int,
        span(),
    );
    let nonzero = builder.push_value(
        Operation::Compare {
            kind: ScalarKind::Int,
            comparison: Comparison::NotEqual,
            left: b,
            right: zero,
        },
        TyirType::Bool,
        span(),
    );
    let divide = builder.create_block();
    let done = builder.create_block();
    builder.terminate(Terminator::Branch {
        condition: nonzero,
        then: divide,
        otherwise: done,
    });
    builder.switch_to(divide);
    let normal = builder.create_block();
    let quotient = builder.add_block_parameter(normal, TyirType::Int);
    let failed = builder.create_block();
    let exception = builder.add_block_parameter(failed, TyirType::EXCEPTION);
    builder.terminate(Terminator::Invoke {
        callee: Callee::Runtime(RuntimeFunction::IntFloorDivide),
        arguments: vec![a, b],
        normal,
        error: failed,
        span: span(),
    });
    builder.switch_to(failed);
    builder.terminate(Terminator::ReturnError(exception));
    builder.switch_to(normal);
    builder.push(
        Operation::Store {
            slot,
            value: quotient,
        },
        span(),
    );
    builder.terminate(Terminator::Return(quotient));
    builder.switch_to(done);
    let sum = builder.push_value(
        Operation::IntBinary {
            operator: IntOperator::Add,
            left: a,
            right: zero,
        },
        TyirType::Int,
        span(),
    );
    builder.terminate(Terminator::Return(sum));
    builder.finish()
}

fn message(module: &TyirModule) -> String {
    verify(module).expect_err("the module is invalid").message
}

#[test]
fn a_valid_function_passes() {
    assert_eq!(verify(&module(division())), Ok(()));
}

#[test]
fn the_text_form_lists_strings_slots_blocks_and_terminators() {
    let text = print(&module(division()));
    for line in [
        "string s0 = \"hi\\n\"",
        "entry fn0",
        "fn _TY8__main__3div(v0: int, v1: int) -> int raises {  # div",
        "  slot s0 q: int",
        "  v2 = const int 0",
        "  v3 = cmp.int.ne v1, v2",
        "  branch v3, b1, b2",
        "  invoke rt.int_floor_divide(v0, v1) to b3 unwind b4",
        "b4(v5: exception):",
        "  return_error v5",
        "  store s0, v4",
        "  v6 = int.add v0, v2",
    ] {
        assert!(text.contains(line), "{line:?} missing from\n{text}");
    }
}

#[test]
fn a_value_used_before_its_definition_fails() {
    let mut function = division();
    function.blocks[0].instructions.swap(0, 1);
    assert!(message(&module(function)).contains("may not have run"));
}

#[test]
fn a_value_used_by_the_instruction_that_defines_it_fails() {
    for position in [0, 1] {
        let mut function = division();
        let instruction = &mut function.blocks[0].instructions[position];
        let own = instruction.result.expect("the instruction defines a value");
        instruction.operation = Operation::Compare {
            kind: ScalarKind::Int,
            comparison: Comparison::NotEqual,
            left: own,
            right: own,
        };
        assert!(
            message(&module(function)).contains("may not have run"),
            "instruction {position}"
        );
    }
}

#[test]
fn the_text_without_counting_leaves_out_inc_and_dec_only() {
    let mut function = division();
    function.blocks[0]
        .instructions
        .push(crate::instruction::Instruction {
            result: None,
            operation: Operation::Increment(ValueId(0)),
            span: span(),
        });
    let module = module(function);
    let counted = print(&module);
    let plain = crate::print::print_without_counting(&module);
    assert!(counted.contains("  inc v0"), "{counted}");
    assert!(!plain.contains("inc v0"), "{plain}");
    assert_eq!(
        plain.lines().count() + 1,
        counted.lines().count(),
        "{plain}\n{counted}"
    );
    assert!(
        plain.contains("invoke rt.int_floor_divide(v0, v1)"),
        "{plain}"
    );
}

#[test]
fn a_value_used_on_a_path_its_definition_is_not_on_fails() {
    let mut function = division();
    function.blocks[2].terminator = Terminator::Return(ValueId(4));
    assert!(message(&module(function)).contains("may not have run"));
}

#[test]
fn a_value_defined_only_where_no_path_reaches_fails() {
    let mut function = division();
    function.blocks[0].terminator = Terminator::Jump {
        target: crate::block::BlockId(2),
        arguments: Vec::new(),
    };
    function.blocks[2].terminator = Terminator::Return(ValueId(4));
    assert!(message(&module(function)).contains("may not have run"));
}

#[test]
fn a_function_without_an_entry_block_fails() {
    let mut function = division();
    function.blocks.clear();
    assert!(message(&module(function)).contains("has no entry block"));
}

#[test]
fn a_definition_of_a_value_without_a_type_fails() {
    let mut function = division();
    function.blocks[0].instructions[1].result = Some(ValueId(99));
    assert!(message(&module(function)).contains("v99 has no type"));
}

#[test]
fn a_value_defined_twice_fails() {
    let mut function = division();
    function.blocks[0].instructions[1].result = Some(ValueId(2));
    assert!(message(&module(function)).contains("defined more than once"));
}

#[test]
fn a_value_that_is_never_defined_fails() {
    let mut function = division();
    function
        .values
        .push(crate::value::ValueInfo::of(TyirType::Int));
    function.blocks[2].terminator = Terminator::Return(ValueId(7));
    assert!(message(&module(function)).contains("never defined"));
}

#[test]
fn operands_of_the_wrong_type_fail() {
    let mut function = division();
    function.blocks[0].instructions[1].operation = Operation::Compare {
        kind: ScalarKind::Float,
        comparison: Comparison::Equal,
        left: ValueId(1),
        right: ValueId(2),
    };
    assert!(message(&module(function)).contains("is int, not float"));
}

#[test]
fn a_raising_call_without_invoke_fails() {
    let mut function = division();
    function.blocks[2].instructions[0].operation = Operation::CallRuntime {
        function: RuntimeFunction::IntFloorDivide,
        arguments: vec![ValueId(0), ValueId(1)],
    };
    assert!(message(&module(function)).contains("is called with invoke"));
}

#[test]
fn an_invoke_of_a_function_that_cannot_raise_fails() {
    let mut function = division();
    function.blocks[1].terminator = Terminator::Invoke {
        callee: Callee::Runtime(RuntimeFunction::StrLength),
        arguments: vec![ValueId(0)],
        normal: BlockId(3),
        error: BlockId(4),
        span: span(),
    };
    assert!(message(&module(function)).contains("cannot raise"));
}

#[test]
fn an_exception_returned_by_a_function_that_cannot_raise_fails() {
    let mut function = division();
    function.may_raise = false;
    assert!(message(&module(function)).contains("cannot raise returns an exception"));
}

#[test]
fn branch_targets_with_parameters_and_wrong_arities_fail() {
    let mut function = division();
    function.blocks[0].terminator = Terminator::Branch {
        condition: ValueId(3),
        then: BlockId(3),
        otherwise: BlockId(2),
    };
    assert!(message(&module(function)).contains("branch target with parameters"));
    let mut function = division();
    function.blocks[2].terminator = Terminator::Jump {
        target: BlockId(3),
        arguments: vec![],
    };
    assert!(message(&module(function)).contains("takes 1 arguments, not 0"));
}

#[test]
fn counting_a_float_fails() {
    let mut function = division();
    let float = ValueId(u32::try_from(function.values.len()).unwrap());
    function
        .values
        .push(crate::value::ValueInfo::of(TyirType::Float));
    function.blocks[2].instructions.insert(
        0,
        crate::instruction::Instruction {
            result: Some(float),
            operation: Operation::Constant(Constant::Float(1.0)),
            span: span(),
        },
    );
    function.blocks[2].instructions.insert(
        1,
        crate::instruction::Instruction {
            result: None,
            operation: Operation::Increment(float),
            span: span(),
        },
    );
    assert!(message(&module(function)).contains("is not counted"));
}

#[test]
fn a_missing_entry_function_fails() {
    let mut broken = module(division());
    broken.entry = FunctionId(5);
    assert!(message(&broken).contains("entry function does not exist"));
}

#[test]
fn errors_name_the_function_and_block() {
    let mut function = division();
    function.blocks[0].instructions.swap(0, 1);
    let error = verify(&module(function)).unwrap_err();
    assert_eq!(
        error.to_string(),
        format!("_TY8__main__3div b0: {}", error.message)
    );
}

/// A function that uses every operation kind once, with the types each one takes.
#[allow(clippy::too_many_lines, reason = "one instruction per operation kind")]
fn every_operation() -> TyirModule {
    use crate::operation::{BoolOperator, FloatOperator, IntUnaryOperator};
    let mut callee =
        FunctionBuilder::new(FunctionId(1), "_TY8__main__4unit", "unit", TyirType::Unit);
    let unit = callee.push_value(Operation::Constant(Constant::Unit), TyirType::Unit, span());
    callee.terminate(Terminator::Return(unit));
    let mut builder =
        FunctionBuilder::new(FunctionId(0), "_TY8__main__3all", "all", TyirType::Unit);
    let slot = builder.add_slot("s", TyirType::STR);
    let integer = builder.push_value(
        Operation::Constant(Constant::Int("7".to_owned())),
        TyirType::Int,
        span(),
    );
    let float = builder.push_value(
        Operation::Constant(Constant::Float(2.5)),
        TyirType::Float,
        span(),
    );
    let truth = builder.push_value(
        Operation::Constant(Constant::Bool(false)),
        TyirType::Bool,
        span(),
    );
    let text = builder.push_value(
        Operation::Constant(Constant::Str(crate::constant::StringId(0))),
        TyirType::STR,
        span(),
    );
    builder.push(Operation::Store { slot, value: text }, span());
    let loaded = builder.push_value(Operation::Load(slot), TyirType::STR, span());
    for operator in [
        IntOperator::Subtract,
        IntOperator::Multiply,
        IntOperator::BitAnd,
        IntOperator::BitOr,
        IntOperator::BitXor,
    ] {
        builder.push_value(
            Operation::IntBinary {
                operator,
                left: integer,
                right: integer,
            },
            TyirType::Int,
            span(),
        );
    }
    builder.push_value(
        Operation::IntUnary {
            operator: IntUnaryOperator::Negate,
            operand: integer,
        },
        TyirType::Int,
        span(),
    );
    builder.push_value(
        Operation::IntUnary {
            operator: IntUnaryOperator::Invert,
            operand: integer,
        },
        TyirType::Int,
        span(),
    );
    for operator in [
        FloatOperator::Add,
        FloatOperator::Subtract,
        FloatOperator::Multiply,
    ] {
        builder.push_value(
            Operation::FloatBinary {
                operator,
                left: float,
                right: float,
            },
            TyirType::Float,
            span(),
        );
    }
    builder.push_value(Operation::FloatNegate(float), TyirType::Float, span());
    for operator in [BoolOperator::And, BoolOperator::Or, BoolOperator::Xor] {
        builder.push_value(
            Operation::BoolBinary {
                operator,
                left: truth,
                right: truth,
            },
            TyirType::Bool,
            span(),
        );
    }
    builder.push_value(Operation::BoolNot(truth), TyirType::Bool, span());
    for comparison in [
        Comparison::Equal,
        Comparison::Less,
        Comparison::LessEqual,
        Comparison::Greater,
        Comparison::GreaterEqual,
    ] {
        builder.push_value(
            Operation::Compare {
                kind: ScalarKind::Str,
                comparison,
                left: loaded,
                right: text,
            },
            TyirType::Bool,
            span(),
        );
    }
    for (kind, value) in [
        (ScalarKind::Int, integer),
        (ScalarKind::Float, float),
        (ScalarKind::Bool, truth),
        (ScalarKind::Str, text),
    ] {
        builder.push_value(Operation::IsTrue { kind, value }, TyirType::Bool, span());
    }
    builder.push_value(
        Operation::CallRuntime {
            function: RuntimeFunction::StrLength,
            arguments: vec![text],
        },
        TyirType::Int,
        span(),
    );
    builder.push(
        Operation::CallRuntime {
            function: RuntimeFunction::WriteStdout,
            arguments: vec![text],
        },
        span(),
    );
    builder.push(
        Operation::Call {
            function: FunctionId(1),
            arguments: vec![],
        },
        span(),
    );
    builder.push(Operation::Increment(text), span());
    builder.push(Operation::Decrement(integer), span());
    let next = builder.create_block();
    builder.terminate(Terminator::Jump {
        target: next,
        arguments: vec![],
    });
    builder.switch_to(next);
    let unit = builder.push_value(Operation::Constant(Constant::Unit), TyirType::Unit, span());
    builder.terminate(Terminator::Return(unit));
    builder.push_value(Operation::Constant(Constant::Unit), TyirType::Unit, span());
    TyirModule {
        globals: Vec::new(),
        modules: Vec::new(),
        type_aliases: Vec::new(),
        typing_values: Vec::new(),
        functions: vec![builder.finish(), callee.finish()],
        tuple_types: crate::TupleTypes::default(),
        strings: vec!["a".to_owned()],
        str_points: Vec::new(),
        classes: Vec::new(),
        entry: FunctionId(0),
        finish: FunctionId(0),
        allocator: crate::module::TyirAllocator::default(),
        foreign_libraries: Vec::new(),
        foreign_functions: Vec::new(),
        callbacks: Vec::new(),
        cdata_classes: Vec::new(),
        library: None,
    }
}

#[test]
fn every_operation_kind_verifies_and_prints() {
    let module = every_operation();
    assert_eq!(verify(&module), Ok(()));
    assert_eq!(module.function(FunctionId(1)).name, "unit");
    assert_eq!(module.string(crate::constant::StringId(0)), "a");
    let text = print(&module);
    for line in [
        "const float 2.5",
        "const bool false",
        "const str s0",
        "load s0",
        "int.sub",
        "int.mul",
        "int.and",
        "int.or",
        "int.xor",
        "int.neg",
        "int.invert",
        "float.add",
        "float.sub",
        "float.mul",
        "float.neg",
        "bool.and",
        "bool.or",
        "bool.xor",
        "bool.not",
        "cmp.str.eq",
        "cmp.str.lt",
        "cmp.str.le",
        "cmp.str.gt",
        "cmp.str.ge",
        "is_true.int",
        "is_true.float",
        "is_true.bool",
        "is_true.str",
        "call rt.str_length(v3)",
        "call rt.write_stdout(v3)",
        "call _TY8__main__4unit()",
        "inc v3",
        "dec v0",
        "jump b1()",
        "  return v",
        "  unreachable",
    ] {
        assert!(text.contains(line), "{line:?} missing from\n{text}");
    }
}

fn first_block_instruction(
    module: &mut TyirModule,
    index: usize,
) -> &mut crate::instruction::Instruction {
    &mut module.functions[0].blocks[0].instructions[index]
}

/// A change that breaks one rule of a valid module.
type Breaker = Box<dyn Fn(&mut TyirModule)>;

#[test]
fn type_errors_in_operations_are_reported() {
    let cases: Vec<(Breaker, &str)> = vec![
        (
            Box::new(|module| {
                first_block_instruction(module, 5).operation =
                    Operation::Load(crate::slot::SlotId(9));
            }),
            "slot s9 does not exist",
        ),
        (
            Box::new(|module| {
                first_block_instruction(module, 4).operation = Operation::Store {
                    slot: crate::slot::SlotId(0),
                    value: ValueId(0),
                };
            }),
            "the stored value",
        ),
        (
            Box::new(|module| {
                first_block_instruction(module, 4).operation = Operation::Store {
                    slot: crate::slot::SlotId(7),
                    value: ValueId(3),
                };
            }),
            "slot s7 does not exist",
        ),
        (
            Box::new(|module| {
                first_block_instruction(module, 6).result = None;
            }),
            "result is dropped",
        ),
        (
            Box::new(|module| {
                first_block_instruction(module, 4).result = Some(ValueId(0));
            }),
            "defined more than once",
        ),
        (
            Box::new(|module| {
                first_block_instruction(module, 1).operation = Operation::FloatNegate(ValueId(0));
            }),
            "is int, not float",
        ),
        (
            Box::new(|module| {
                first_block_instruction(module, 2).operation = Operation::BoolNot(ValueId(1));
            }),
            "is float, not bool",
        ),
        (
            Box::new(|module| {
                first_block_instruction(module, 2).operation = Operation::IntUnary {
                    operator: crate::operation::IntUnaryOperator::Negate,
                    operand: ValueId(1),
                };
            }),
            "is float, not int",
        ),
        (
            Box::new(|module| {
                first_block_instruction(module, 1).operation = Operation::CallRuntime {
                    function: RuntimeFunction::StrLength,
                    arguments: vec![],
                };
            }),
            "takes 1 arguments, not 0",
        ),
        (
            Box::new(|module| {
                first_block_instruction(module, 1).operation = Operation::Call {
                    function: FunctionId(9),
                    arguments: vec![],
                };
            }),
            "fn9 does not exist",
        ),
    ];
    for (break_rule, expected) in cases {
        let mut module = every_operation();
        break_rule(&mut module);
        let found = message(&module);
        assert!(
            found.contains(expected),
            "expected {expected:?}, found {found:?}"
        );
    }
}

#[test]
fn a_call_of_a_c_function_the_module_lacks_or_with_wrong_arguments_fails() {
    let cases: Vec<(Breaker, &str)> = vec![
        (
            Box::new(|module| {
                first_block_instruction(module, 1).operation = Operation::CallForeign {
                    function: 9,
                    arguments: vec![],
                };
            }),
            "foreign#9 is not a C function of the module",
        ),
        (
            Box::new(|module| {
                first_block_instruction(module, 1).operation = Operation::CallForeign {
                    function: 0,
                    arguments: vec![],
                };
            }),
            "labs takes 1 arguments, not 0",
        ),
        (
            Box::new(|module| {
                first_block_instruction(module, 2).operation = Operation::CallForeign {
                    function: 0,
                    arguments: vec![ValueId(1)],
                };
            }),
            "an argument of labs v1 is float, which does not pass as",
        ),
    ];
    for (break_rule, expected) in cases {
        let mut module = every_operation();
        module
            .foreign_functions
            .push(crate::library::TyirForeignFunction {
                name: "labs".to_owned(),
                library: 0,
                parameters: vec![crate::library::CType::Int64],
                result: Some(crate::library::CType::Int64),
                indirect: false,
            });
        break_rule(&mut module);
        let found = message(&module);
        assert!(
            found.contains(expected),
            "expected {expected:?}, found {found:?}"
        );
    }
}

#[test]
fn terminator_type_errors_are_reported() {
    let mut broken = module(division());
    broken.functions[0].blocks[2].terminator = Terminator::Return(ValueId(3));
    assert!(message(&broken).contains("the returned value"));
    let mut broken = module(division());
    broken.functions[0].blocks[4].terminator = Terminator::ReturnError(ValueId(0));
    assert!(message(&broken).contains("the returned exception"));
    let mut broken = module(division());
    let wrong_normal = Terminator::Invoke {
        callee: Callee::Runtime(RuntimeFunction::IntFloorDivide),
        arguments: vec![ValueId(0), ValueId(1)],
        normal: BlockId(4),
        error: BlockId(4),
        span: span(),
    };
    broken.functions[0].blocks[1].terminator = wrong_normal;
    assert!(message(&broken).contains("must take the int result"));
    let mut broken = module(division());
    broken.functions[0].blocks[1].terminator = Terminator::Invoke {
        callee: Callee::Runtime(RuntimeFunction::IntFloorDivide),
        arguments: vec![ValueId(0), ValueId(1)],
        normal: BlockId(3),
        error: BlockId(3),
        span: span(),
    };
    assert!(message(&broken).contains("must take the exception"));
    let mut broken = module(division());
    broken.functions[0].blocks[1].terminator = Terminator::Jump {
        target: BlockId(9),
        arguments: vec![],
    };
    assert!(message(&broken).contains("b9 does not exist"));
}

#[test]
fn every_runtime_function_has_a_complete_signature() {
    for function in RuntimeFunction::ALL {
        let signature = function.signature();
        // Every argument travels in one of the six integer argument registers of the System V
        // ABI, so no runtime call passes arguments on the stack.
        assert!(signature.parameters.len() <= 6, "{function:?}");
        assert_ne!(function.name(), "");
    }
}

#[test]
fn a_tuple_of_a_type_the_module_does_not_have_fails() {
    let mut function = division();
    let tuple = function.values.len();
    function.values.push(crate::value::ValueInfo {
        ty: TyirType::Tuple(crate::TupleTypeId(7)),
        representation: crate::value::ValueRepresentation::Inline,
    });
    function.blocks[0]
        .instructions
        .push(crate::instruction::Instruction {
            result: Some(ValueId(u32::try_from(tuple).unwrap())),
            operation: Operation::MakeTuple {
                ty: crate::TupleTypeId(7),
                items: Vec::new(),
            },
            span: span(),
        });
    assert!(message(&module(function)).contains("tuple#7 is not a type of the module"));
}

#[test]
fn a_tuple_with_the_wrong_number_of_items_fails() {
    let mut function = division();
    let mut module = module_with_pair(&mut function);
    if let Operation::MakeTuple { items, .. } = &mut module.functions[0].blocks[0]
        .instructions
        .last_mut()
        .unwrap()
        .operation
    {
        items.pop();
    }
    assert!(message(&module).contains("has 2 items, and 1 are given"));
}

#[test]
fn an_item_of_a_value_that_is_not_a_tuple_fails() {
    let mut function = division();
    let mut module = module_with_pair(&mut function);
    let last = module.functions[0].blocks[0].instructions.len() - 1;
    module.functions[0].blocks[0].instructions[last].operation = Operation::TupleItem {
        tuple: ValueId(0),
        index: 0,
    };
    assert!(message(&module).contains("v0 is not a tuple"));
}

/// The division function with `tuple#0 (v0, v1)` added to its entry block, as `v7`.
fn module_with_pair(function: &mut TyirFunction) -> TyirModule {
    let mut tuple_types = crate::TupleTypes::default();
    let pair = tuple_types.intern(vec![TyirType::Int, TyirType::Int]);
    let value = ValueId(u32::try_from(function.values.len()).unwrap());
    function.values.push(crate::value::ValueInfo {
        ty: pair,
        representation: crate::value::ValueRepresentation::Inline,
    });
    function.blocks[0]
        .instructions
        .push(crate::instruction::Instruction {
            result: Some(value),
            operation: Operation::MakeTuple {
                ty: crate::TupleTypeId(0),
                items: vec![ValueId(0), ValueId(1)],
            },
            span: span(),
        });
    let mut module = module(function.clone());
    module.tuple_types = tuple_types;
    module
}

#[test]
fn bits_of_a_value_that_cannot_be_a_list_item_fail() {
    let mut function = division();
    let mut module = module_with_pair(&mut function);
    let entry = &mut module.functions[0];
    let mut add = |operation: Operation| {
        let value = ValueId(u32::try_from(entry.values.len()).unwrap());
        entry.values.push(crate::value::ValueInfo {
            ty: TyirType::Bits,
            representation: crate::value::ValueRepresentation::Inline,
        });
        entry.blocks[0]
            .instructions
            .push(crate::instruction::Instruction {
                result: Some(value),
                operation,
                span: span(),
            });
        value
    };
    let descriptor = add(Operation::Constant(Constant::TupleDescriptor(
        crate::TupleTypeId(0),
    )));
    add(Operation::ToBits(descriptor));
    assert!(message(&module).contains("is not a list item"));
}

/// A function of one `int` parameter whose body is `operation`, on that parameter.
fn on_int(operation: impl FnOnce(ValueId) -> (Operation, TyirType)) -> TyirModule {
    let mut builder = FunctionBuilder::new(FunctionId(0), "_TY8__main__1f", "f", TyirType::Unit);
    let parameter = builder.add_parameter(TyirType::Int);
    let (operation, ty) = operation(parameter);
    builder.push_value(operation, ty, span());
    let unit = builder.push_value(Operation::Constant(Constant::Unit), TyirType::Unit, span());
    builder.terminate(Terminator::Return(unit));
    module(builder.finish())
}

#[test]
fn optional_operations_check_their_types() {
    use crate::types::OptionalBase;
    let optional = TyirType::Optional(OptionalBase::Int);
    let wrapped = on_int(|value| {
        (
            Operation::Wrap {
                value,
                ty: optional,
            },
            optional,
        )
    });
    assert_eq!(verify(&wrapped), Ok(()));
    let not_optional = on_int(|value| {
        (
            Operation::Wrap {
                value,
                ty: TyirType::Int,
            },
            TyirType::Int,
        )
    });
    assert!(message(&not_optional).contains("is not optional"));
    let wrong_base = on_int(|value| {
        let ty = TyirType::Optional(OptionalBase::Float);
        (Operation::Wrap { value, ty }, ty)
    });
    assert!(message(&wrong_base).contains("the value of an optional"));
    let unwrapped = on_int(|value| (Operation::Unwrap(value), TyirType::Int));
    assert!(message(&unwrapped).contains("is not optional"));
    let tested = on_int(|value| (Operation::IsNone(value), TyirType::Bool));
    assert!(message(&tested).contains("is not optional"));
    assert!(print(&wrapped).contains("wrap v0, optional int"));
}

#[test]
fn a_function_of_many_blocks_verifies_in_linear_time() {
    // 100000 blocks in a chain, each passing on one value; dominance sets per block would
    // hold five billion entries.
    let mut builder =
        FunctionBuilder::new(FunctionId(0), "_TY8__main__4long", "long", TyirType::Int);
    let mut value = builder.push_value(
        Operation::Constant(Constant::Int("0".to_owned())),
        TyirType::Int,
        span(),
    );
    for _ in 0..100_000 {
        let next = builder.create_block();
        builder.terminate(Terminator::Jump {
            target: next,
            arguments: Vec::new(),
        });
        builder.switch_to(next);
        value = builder.push_value(
            Operation::IntBinary {
                operator: IntOperator::Add,
                left: value,
                right: value,
            },
            TyirType::Int,
            span(),
        );
    }
    builder.terminate(Terminator::Return(value));
    let started = std::time::Instant::now();
    assert_eq!(verify(&module(builder.finish())), Ok(()));
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}

/// `def apply(f: Callable[[int], int], x: int) -> int: return f(x)`, and its own function
/// object, which it reads as a constant.
fn apply() -> TyirFunction {
    let mut builder =
        FunctionBuilder::new(FunctionId(0), "_TY8__main__5apply", "apply", TyirType::Int);
    builder.set_may_raise(true);
    builder.set_qualified_name("apply");
    let function = builder.add_parameter(TyirType::FUNCTION);
    let argument = builder.add_parameter(TyirType::Int);
    let normal = builder.create_block();
    let result = builder.add_block_parameter(normal, TyirType::Int);
    let error = builder.create_block();
    let exception = builder.add_block_parameter(error, TyirType::EXCEPTION);
    builder.push_value(
        Operation::Constant(Constant::Function(FunctionId(0))),
        TyirType::FUNCTION,
        span(),
    );
    builder.terminate(Terminator::Invoke {
        callee: Callee::Value,
        arguments: vec![function, argument],
        normal,
        error,
        span: span(),
    });
    builder.switch_to(error);
    builder.terminate(Terminator::ReturnError(exception));
    builder.switch_to(normal);
    builder.terminate(Terminator::Return(result));
    builder.finish()
}

#[test]
fn fun_05_a_call_through_a_function_value_verifies_and_prints() {
    let module = module(apply());
    assert_eq!(verify(&module), Ok(()));
    let text = print(&module);
    assert!(text.contains("= const function fn0"), "{text}");
    assert!(
        text.contains("invoke value(v0, v1) to b1 unwind b2"),
        "{text}"
    );
    assert_eq!(module.functions[0].qualified_name, "apply");
}

#[test]
fn fun_05_a_call_through_a_value_needs_its_function_object_and_its_blocks() {
    let broken = |change: fn(&mut Terminator)| {
        let mut module = module(apply());
        change(&mut module.functions[0].blocks[0].terminator);
        message(&module)
    };
    let without_object = broken(|terminator| {
        if let Terminator::Invoke { arguments, .. } = terminator {
            arguments.clear();
        }
    });
    assert!(
        without_object.contains("has no function object"),
        "{without_object}"
    );
    let not_a_function = broken(|terminator| {
        if let Terminator::Invoke { arguments, .. } = terminator {
            arguments.reverse();
        }
    });
    assert!(
        not_a_function.contains("the function object of a call"),
        "{not_a_function}"
    );
    let no_result = broken(|terminator| {
        if let Terminator::Invoke { normal, .. } = terminator {
            *normal = BlockId(0);
        }
    });
    assert!(
        no_result.contains("must take the result of a call through a value"),
        "{no_result}"
    );
    let no_exception = broken(|terminator| {
        if let Terminator::Invoke { error, .. } = terminator {
            *error = BlockId(1);
        }
    });
    assert!(
        no_exception.contains("must take the exception of a call through a value"),
        "{no_exception}"
    );
}

/// `outer` makes a function object of `inner` that captures the `int` it is given, and
/// `inner` reads that capture back.
fn closure_module() -> TyirModule {
    let mut tuple_types = crate::TupleTypes::default();
    let captures = tuple_types.intern_id(vec![TyirType::Int]);
    let mut outer = FunctionBuilder::new(FunctionId(0), "outer", "outer", TyirType::FUNCTION);
    let value = outer.add_parameter(TyirType::Int);
    let closure = outer.push_value(
        Operation::NewClosure {
            function: FunctionId(1),
            captures,
        },
        TyirType::FUNCTION,
        span(),
    );
    outer.push(
        Operation::SetCapture {
            closure,
            captures,
            index: 0,
            value,
        },
        span(),
    );
    outer.terminate(Terminator::Return(closure));
    let mut inner = FunctionBuilder::new(FunctionId(1), "inner", "inner", TyirType::Int);
    let object = inner.add_parameter(TyirType::FUNCTION);
    let read = inner.push_value(
        Operation::Capture {
            closure: object,
            captures,
            index: 0,
        },
        TyirType::Int,
        span(),
    );
    inner.terminate(Terminator::Return(read));
    let mut module = module(outer.finish());
    module.functions.push(inner.finish());
    module.tuple_types = tuple_types;
    module
}

#[test]
fn fun_04_a_closure_made_and_read_verifies_and_prints() {
    let module = closure_module();
    assert_eq!(verify(&module), Ok(()));
    let text = print(&module);
    for line in [
        "= new_closure fn1, tuple#0",
        "set_capture v1, tuple#0, 0, v0",
        "= capture v0, tuple#0, 0",
    ] {
        assert!(text.contains(line), "{line} missing from {text}");
    }
}

#[test]
fn fun_04_a_capture_of_another_position_type_or_object_fails() {
    let mut wrong_index = closure_module();
    if let Operation::Capture { index, .. } =
        &mut wrong_index.functions[1].blocks[0].instructions[0].operation
    {
        *index = 1;
    }
    assert!(message(&wrong_index).contains("has no capture 1"));
    let mut wrong_function = closure_module();
    if let Operation::NewClosure { function, .. } =
        &mut wrong_function.functions[0].blocks[0].instructions[0].operation
    {
        *function = FunctionId(9);
    }
    assert!(message(&wrong_function).contains("fn9 does not exist"));
    let mut wrong_tuple = closure_module();
    if let Operation::NewClosure { captures, .. } =
        &mut wrong_tuple.functions[0].blocks[0].instructions[0].operation
    {
        *captures = crate::types::TupleTypeId(7);
    }
    assert!(message(&wrong_tuple).contains("tuple#7 does not exist"));
    let mut wrong_value = closure_module();
    if let Operation::SetCapture { value, .. } =
        &mut wrong_value.functions[0].blocks[0].instructions[1].operation
    {
        *value = ValueId(1);
    }
    assert!(message(&wrong_value).contains("the captured value"));
    let mut not_a_function = closure_module();
    if let Operation::SetCapture { closure, .. } =
        &mut not_a_function.functions[0].blocks[0].instructions[1].operation
    {
        *closure = ValueId(0);
    }
    assert!(message(&not_a_function).contains("the function object"));
}

/// A function that makes a cell of an `int`, stores its parameter in it, reads it back,
/// tests it and clears it.
fn cell_module() -> TyirModule {
    let mut tuple_types = crate::TupleTypes::default();
    let layout = tuple_types.intern_id(vec![TyirType::Int, TyirType::Bool]);
    let mut function = FunctionBuilder::new(FunctionId(0), "cells", "cells", TyirType::Int);
    let value = function.add_parameter(TyirType::Int);
    let cell = function.push_value(Operation::NewCell { layout }, TyirType::CELL, span());
    function.push(
        Operation::CellSet {
            cell,
            layout,
            value,
        },
        span(),
    );
    function.push_value(
        Operation::CellBound { cell, layout },
        TyirType::Bool,
        span(),
    );
    let read = function.push_value(Operation::CellGet { cell, layout }, TyirType::Int, span());
    function.push(Operation::CellClear { cell, layout }, span());
    function.terminate(Terminator::Return(read));
    let mut module = module(function.finish());
    module.tuple_types = tuple_types;
    module
}

#[test]
fn fun_04_cell_operations_verify_and_print() {
    let module = cell_module();
    assert_eq!(verify(&module), Ok(()));
    let text = print(&module);
    for line in [
        "= new_cell tuple#0",
        "cell_set v1, tuple#0, v0",
        "= cell_bound v1, tuple#0",
        "= cell_get v1, tuple#0",
        "cell_clear v1, tuple#0",
    ] {
        assert!(text.contains(line), "{line} missing from {text}");
    }
}

#[test]
fn fun_04_a_cell_of_another_layout_or_value_fails() {
    let mut wrong_layout = cell_module();
    wrong_layout.tuple_types.intern_id(vec![TyirType::Int]);
    if let Operation::NewCell { layout } =
        &mut wrong_layout.functions[0].blocks[0].instructions[0].operation
    {
        *layout = crate::types::TupleTypeId(1);
    }
    assert!(message(&wrong_layout).contains("is not the layout of a cell"));
    let mut wrong_value = cell_module();
    if let Operation::CellSet { value, .. } =
        &mut wrong_value.functions[0].blocks[0].instructions[1].operation
    {
        *value = ValueId(1);
    }
    assert!(message(&wrong_value).contains("the cell's value"));
    let mut not_a_cell = cell_module();
    if let Operation::CellGet { cell, .. } =
        &mut not_a_cell.functions[0].blocks[0].instructions[3].operation
    {
        *cell = ValueId(0);
    }
    assert!(message(&not_a_cell).contains("the cell"));
}

/// A resume function that yields 1 and then 2, through a slot, or, with `crossing`, through a
/// value of the first step that the second reads.
fn resume_function(crossing: bool) -> TyirFunction {
    resume_function_where(crossing, Wrong::Nothing)
}

/// What a resume function gets wrong.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wrong {
    Nothing,
    /// The step after the yield takes a parameter, which a resume gives no value for.
    ResumedWithParameter,
    /// The first step reads the closure of a generator whose frame keeps none.
    ReadsMissingClosure,
}

/// As `resume_function`, with `wrong` made wrong.
fn resume_function_where(crossing: bool, wrong: Wrong) -> TyirFunction {
    let mut builder = FunctionBuilder::new(
        FunctionId(0),
        "_TY8__main__5count.<generator>",
        "count",
        TyirType::Unit,
    );
    builder.set_may_raise(true);
    let generator = builder.add_parameter(TyirType::GENERATOR);
    let slot = builder.add_slot("n", TyirType::Int);
    let start = builder.create_block();
    let resume = builder.create_block();
    if wrong == Wrong::ResumedWithParameter {
        builder.add_block_parameter(resume, TyirType::Int);
    }
    builder.switch_to(start);
    if wrong == Wrong::ReadsMissingClosure {
        builder.push_value(
            Operation::GeneratorClosure {
                generator,
                function: FunctionId(0),
            },
            TyirType::FUNCTION,
            span(),
        );
    }
    let one = builder.push_value(
        Operation::Constant(Constant::Int("1".to_owned())),
        TyirType::Int,
        span(),
    );
    builder.push(Operation::Store { slot, value: one }, span());
    let item = builder.push_value(Operation::ToBits(one), TyirType::Bits, span());
    builder.push(Operation::SetGeneratorItem { generator, item }, span());
    builder.terminate(Terminator::Yield { generator, resume });
    builder.switch_to(resume);
    let kept = if crossing {
        one
    } else {
        builder.push_value(Operation::Load(slot), TyirType::Int, span())
    };
    let item = builder.push_value(Operation::ToBits(kept), TyirType::Bits, span());
    builder.push(Operation::SetGeneratorItem { generator, item }, span());
    let unit = builder.push_value(Operation::Constant(Constant::Unit), TyirType::Unit, span());
    builder.terminate(Terminator::Return(unit));
    builder.switch_to(BlockId(0));
    builder.terminate(Terminator::Resume {
        generator,
        start,
        points: vec![resume],
    });
    builder.set_generator(crate::function::GeneratorFrame {
        arguments: Vec::new(),
        closure: false,
        yields: TyirType::Int,
        frame: crate::types::TupleTypeId(0),
        result: None,
    });
    builder.finish()
}

#[test]
fn smt_11_a_resume_function_keeps_what_outlives_a_yield_in_its_slots() {
    let mut valid = module(resume_function(false));
    valid.tuple_types.intern_id(vec![TyirType::Int]);
    assert_eq!(verify(&valid), Ok(()));
    // A value of one step is gone in the next, which starts at the function's entry.
    let mut crossing = module(resume_function(true));
    crossing.tuple_types.intern_id(vec![TyirType::Int]);
    let error = verify(&crossing).unwrap_err();
    assert!(
        error
            .message
            .contains("is used where its definition may not have run"),
        "{error:?}"
    );
}

#[test]
fn smt_11_a_yield_resumes_only_where_the_entry_says_and_only_a_resume_function_resumes() {
    let mut function = resume_function(false);
    if let Terminator::Resume { points, .. } = &mut function.blocks[0].terminator {
        points.clear();
    }
    let error = verify(&module(function)).unwrap_err();
    assert!(
        error.message.contains("the entry does not list"),
        "{error:?}"
    );
    let mut function = resume_function(false);
    function.generator = None;
    let error = verify(&module(function)).unwrap_err();
    assert!(
        error.message.contains("only a resume function resumes"),
        "{error:?}"
    );
}

#[test]
fn smt_11_a_step_a_resume_starts_takes_no_parameters_and_a_closure_is_read_only_if_kept() {
    for (wrong, expected) in [
        (Wrong::ResumedWithParameter, "is resumed with parameters"),
        (Wrong::ReadsMissingClosure, "fn0 keeps no closure"),
    ] {
        let mut function = module(resume_function_where(false, wrong));
        function.tuple_types.intern_id(vec![TyirType::Int]);
        let error = verify(&function).unwrap_err();
        assert!(error.message.contains(expected), "{error:?}");
    }
}

/// A resume function whose second step reads what the step was given: the exception
/// `throw` raises, whether `send` gave a value and its bits, and the exception the caller
/// was handling; with `wrong`, each reads them from an `int` instead of the generator.
fn resume_reads(wrong: bool) -> TyirModule {
    let mut builder = FunctionBuilder::new(
        FunctionId(0),
        "_TY8__main__4echo.<generator>",
        "echo",
        TyirType::Unit,
    );
    builder.set_may_raise(true);
    let generator = builder.add_parameter(TyirType::GENERATOR);
    let start = builder.create_block();
    let resume = builder.create_block();
    builder.switch_to(start);
    let one = builder.push_value(
        Operation::Constant(Constant::Int("1".to_owned())),
        TyirType::Int,
        span(),
    );
    let item = builder.push_value(Operation::ToBits(one), TyirType::Bits, span());
    builder.push(Operation::SetGeneratorItem { generator, item }, span());
    builder.terminate(Terminator::Yield { generator, resume });
    builder.switch_to(resume);
    let reader = if wrong {
        builder.push_value(
            Operation::Constant(Constant::Int("2".to_owned())),
            TyirType::Int,
            span(),
        )
    } else {
        generator
    };
    let exception = TyirType::Optional(crate::types::OptionalBase::Object(
        crate::types::TypeId::EXCEPTION,
    ));
    builder.push_value(
        Operation::GeneratorThrown { generator: reader },
        exception,
        span(),
    );
    builder.push_value(
        Operation::GeneratorReceived { generator: reader },
        TyirType::Bool,
        span(),
    );
    builder.push_value(
        Operation::GeneratorSent { generator: reader },
        TyirType::Bits,
        span(),
    );
    builder.push_value(
        Operation::GeneratorCaller { generator: reader },
        TyirType::Bits,
        span(),
    );
    let unit = builder.push_value(Operation::Constant(Constant::Unit), TyirType::Unit, span());
    builder.terminate(Terminator::Return(unit));
    builder.switch_to(BlockId(0));
    builder.terminate(Terminator::Resume {
        generator,
        start,
        points: vec![resume],
    });
    builder.set_generator(crate::function::GeneratorFrame {
        arguments: Vec::new(),
        closure: false,
        yields: TyirType::Int,
        frame: crate::types::TupleTypeId(0),
        result: None,
    });
    let mut module = module(builder.finish());
    module.tuple_types.intern_id(Vec::new());
    module
}

#[test]
fn fun_07_a_step_reads_what_it_was_given_from_its_generator() {
    assert_eq!(verify(&resume_reads(false)), Ok(()));
    assert!(message(&resume_reads(true)).contains("the generator"));
}
