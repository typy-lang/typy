//! Tests of parsing and conversion to TyPy's syntax tree.

use super::{parse, sentence};
use crate::settings::PythonFloor;
use crate::source_file::SourceFile;
use crate::syntax::{
    BinaryOperator, BoolOperator, CompareOperator, Constant, Expr, FStringPart, NodeKind,
    ParameterKind, Stmt, dump,
};
use typy_diagnostics::FileId;

fn file(source: &str) -> SourceFile {
    SourceFile::from_text(FileId(0), "app.py".into(), source)
}

fn body(source: &str) -> Vec<Stmt> {
    parse(&file(source), PythonFloor::V3_12)
        .expect("the source is valid")
        .body
}

fn only_expression(source: &str) -> Expr {
    match body(source).remove(0) {
        Stmt::Expr { value, .. } => value,
        other => panic!("not an expression statement: {other:?}"),
    }
}

#[test]
fn function_definition_keeps_parameters_annotations_and_defaults() {
    let source =
        "def f(a: int, /, b: int = 1, *rest: int, c: str, **options: int) -> None:\n    pass\n";
    let statements = body(source);
    let [
        Stmt::FunctionDef {
            name,
            parameters,
            returns,
            body,
            decorators,
            type_parameters,
            ..
        },
    ] = statements.as_slice()
    else {
        panic!("not one function definition");
    };
    assert_eq!(name.name, "f");
    let kinds: Vec<ParameterKind> = parameters.iter().map(|parameter| parameter.kind).collect();
    assert_eq!(
        kinds,
        [
            ParameterKind::PositionalOnly,
            ParameterKind::Normal,
            ParameterKind::VarPositional,
            ParameterKind::KeywordOnly,
            ParameterKind::VarKeyword,
        ]
    );
    assert!(
        parameters
            .iter()
            .all(|parameter| parameter.annotation.is_some())
    );
    assert!(parameters[1].default.is_some());
    assert!(matches!(
        returns,
        Some(Expr::Constant {
            value: Constant::None,
            ..
        })
    ));
    assert!(matches!(body.as_slice(), [Stmt::Pass { .. }]));
    assert_eq!(decorators.len(), 0);
    assert_eq!(type_parameters.len(), 0);
}

#[test]
fn decorators_and_type_parameters_are_recorded() {
    let source = "@cache\ndef first[T, U](xs: T) -> T:\n    return xs\n";
    let statements = body(source);
    let [
        Stmt::FunctionDef {
            decorators,
            type_parameters,
            ..
        },
    ] = statements.as_slice()
    else {
        panic!("not one function definition");
    };
    assert_eq!(decorators.len(), 1);
    let names: Vec<&str> = type_parameters
        .iter()
        .map(|parameter| parameter.name.name.as_str())
        .collect();
    assert_eq!(names, ["T", "U"]);
}

#[test]
fn elif_chain_becomes_nested_if_statements() {
    let source = "if a:\n    pass\nelif b:\n    pass\nelse:\n    x = 1\n";
    let statements = body(source);
    let [Stmt::If { orelse, .. }] = statements.as_slice() else {
        panic!("not one if statement");
    };
    let [Stmt::If { orelse: inner, .. }] = orelse.as_slice() else {
        panic!("elif is not a nested if");
    };
    assert!(matches!(inner.as_slice(), [Stmt::Assign { .. }]));
}

#[test]
fn loops_keep_their_else_clauses() {
    let source =
        "for i in range(3):\n    continue\nelse:\n    pass\nwhile x:\n    break\nelse:\n    pass\n";
    let statements = body(source);
    assert!(matches!(&statements[0], Stmt::For { orelse, .. } if orelse.len() == 1));
    assert!(matches!(&statements[1], Stmt::While { orelse, .. } if orelse.len() == 1));
}

#[test]
fn assignments_of_every_form_are_converted() {
    let statements = body("x = y = 1\nx += 2\nz: int = 3\nw: int\n");
    assert!(matches!(&statements[0], Stmt::Assign { targets, .. } if targets.len() == 2));
    assert!(matches!(
        &statements[1],
        Stmt::AugAssign {
            operator: BinaryOperator::Add,
            ..
        }
    ));
    assert!(matches!(
        &statements[2],
        Stmt::AnnAssign {
            value: Some(_),
            simple: true,
            ..
        }
    ));
    assert!(matches!(
        &statements[3],
        Stmt::AnnAssign { value: None, .. }
    ));
}

#[test]
fn chained_comparison_keeps_every_operand() {
    let Expr::Compare {
        operators,
        comparators,
        ..
    } = only_expression("a < b <= c\n")
    else {
        panic!("not a comparison");
    };
    assert_eq!(operators, [CompareOperator::Lt, CompareOperator::LtE]);
    assert_eq!(comparators.len(), 2);
}

#[test]
fn calls_keep_positional_and_keyword_arguments() {
    let Expr::Call {
        arguments,
        keywords,
        ..
    } = only_expression("print(1, 2, sep='-', **more)\n")
    else {
        panic!("not a call");
    };
    assert_eq!(arguments.len(), 2);
    assert_eq!(
        keywords[0].name.as_ref().map(|name| name.name.as_str()),
        Some("sep")
    );
    assert!(keywords[1].name.is_none());
}

#[test]
fn constants_of_every_kind_are_converted() {
    let cases = [
        ("None\n", Constant::None),
        ("True\n", Constant::Bool(true)),
        ("0x_ff\n", Constant::Int("255".to_owned())),
        (
            "123456789012345678901234567890\n",
            Constant::Int("123456789012345678901234567890".to_owned()),
        ),
        ("1.5e3\n", Constant::Float(1500.0)),
        ("2j\n", Constant::Complex { imaginary: 2.0 }),
        ("'a' \"b\"\n", Constant::Str("ab".to_owned())),
        ("b'\\x00z'\n", Constant::Bytes(vec![0, b'z'])),
        ("...\n", Constant::Ellipsis),
    ];
    for (source, expected) in cases {
        let Expr::Constant { value, .. } = only_expression(source) else {
            panic!("not a constant: {source}");
        };
        assert_eq!(value, expected, "{source}");
    }
}

#[test]
fn operators_are_converted() {
    assert!(matches!(
        only_expression("a and b\n"),
        Expr::BoolOp {
            operator: BoolOperator::And,
            ..
        }
    ));
    assert!(matches!(only_expression("-a\n"), Expr::UnaryOp { .. }));
    assert!(matches!(
        only_expression("a if c else b\n"),
        Expr::IfExp { .. }
    ));
    assert!(matches!(only_expression("s[0]\n"), Expr::Subscript { .. }));
    for (source, expected) in [
        ("a // b\n", BinaryOperator::FloorDiv),
        ("a ** b\n", BinaryOperator::Pow),
    ] {
        assert!(
            matches!(only_expression(source), Expr::BinOp { operator, .. } if operator == expected)
        );
    }
}

#[test]
fn constructs_beyond_the_release_keep_their_kind_and_span() {
    let source = "\
async def a():
    pass
try:
    pass
except* E:
    pass
";
    let kinds: Vec<NodeKind> = body(source)
        .iter()
        .map(|statement| match statement {
            Stmt::Other { kind, .. } => *kind,
            other => panic!("converted in detail: {other:?}"),
        })
        .collect();
    assert_eq!(kinds, [NodeKind::AsyncFunctionDef, NodeKind::TryStar]);
}

#[test]
fn a_match_statement_keeps_its_cases_patterns_and_guards() {
    let source = "\
match v:
    case 1 | None as found if found:
        pass
    case [first, *rest]:
        pass
    case {\"k\": value, **others}:
        pass
    case Point(0, y=height):
        pass
    case _:
        pass
";
    let statements = body(source);
    let [Stmt::Match { cases, .. }] = statements.as_slice() else {
        panic!("one match statement");
    };
    assert_eq!(cases.len(), 5);
    assert!(cases[0].guard.is_some());
    let names: Vec<Vec<&str>> = cases
        .iter()
        .map(|case| {
            case.pattern
                .bound_names()
                .into_iter()
                .map(|name| name.name.as_str())
                .collect()
        })
        .collect();
    assert_eq!(
        names,
        [
            vec!["found"],
            vec!["first", "rest"],
            vec!["value", "others"],
            vec!["height"],
            vec![]
        ]
    );
    assert_eq!(cases[3].pattern.expressions().len(), 2);
}

#[test]
fn expressions_beyond_the_release_keep_their_kind() {
    let cases = [("await x\n", NodeKind::Await)];
    for (source, expected) in cases {
        assert!(
            matches!(only_expression(source), Expr::Other { kind, .. } if kind == expected),
            "{source}"
        );
    }
}

#[test]
fn an_assignment_expression_keeps_its_name_and_value() {
    let Expr::Named { target, value, .. } = only_expression("(y := x + 1)\n") else {
        panic!("an assignment expression");
    };
    assert_eq!(target.name, "y");
    assert!(matches!(value.as_ref(), Expr::BinOp { .. }));
}

#[test]
fn fstrings_keep_their_text_fields_conversions_specs_and_debug_text() {
    let source = "f'a{{{x!r:>{w}.2f}' 'b' f'{y = }{z:}'\n";
    let Expr::FString { parts, .. } = only_expression(source) else {
        panic!("an f-string");
    };
    assert_eq!(parts.len(), 5);
    assert_eq!(parts[0], FStringPart::Literal("a{".to_owned()));
    let FStringPart::Field(field) = &parts[1] else {
        panic!("a field");
    };
    assert_eq!(field.conversion, Some('r'));
    assert!(matches!(&field.value, Expr::Name { id, .. } if id == "x"));
    let spec = field.spec.as_ref().expect("a spec");
    assert_eq!(spec[0], FStringPart::Literal(">".to_owned()));
    assert!(matches!(&spec[1], FStringPart::Field(_)));
    assert_eq!(spec[2], FStringPart::Literal(".2f".to_owned()));
    assert_eq!(parts[2], FStringPart::Literal("b".to_owned()));
    let FStringPart::Field(debug) = &parts[3] else {
        panic!("a field");
    };
    assert_eq!(debug.debug.as_deref(), Some("y = "));
    assert_eq!(debug.spec, None);
    let FStringPart::Field(empty) = &parts[4] else {
        panic!("a field");
    };
    assert_eq!(empty.spec, Some(Vec::new()));
    let dumped = dump(
        &parse(&file(source), PythonFloor::V3_12).unwrap(),
        &file(source),
    );
    for line in [
        "FString @1:1",
        "Literal \"a{\"",
        "Field !r @1:6",
        "spec",
        "Field debug \"y = \"",
    ] {
        assert!(dumped.contains(line), "{line} in\n{dumped}");
    }
}

#[test]
fn imports_keep_names_levels_and_the_lazy_marker() {
    let statements = parse(
        &file("lazy import json\nfrom .. import a as b\n"),
        PythonFloor::V3_15,
    )
    .expect("lazy imports parse with floor 3.15")
    .body;
    assert!(
        matches!(&statements[0], Stmt::Import { is_lazy: true, names, .. } if names[0].name.name == "json")
    );
    assert!(matches!(
        &statements[1],
        Stmt::ImportFrom { level: 2, module: None, is_lazy: false, names, .. }
            if names[0].as_name.as_ref().is_some_and(|name| name.name == "b")
    ));
}

#[test]
fn lazy_import_below_floor_3_15_is_a_syntax_error() {
    let errors = parse(&file("lazy import json\n"), PythonFloor::V3_12).unwrap_err();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code().to_string(), "E0103");
    assert_eq!(
        errors[0].rule().map(typy_diagnostics::RuleId::as_str),
        Some("STD-01")
    );
    assert!(
        errors[0].message().contains("3.15"),
        "{}",
        errors[0].message()
    );
}

#[test]
fn every_syntax_error_is_reported() {
    let errors = parse(&file("x = (\ny = ]\n"), PythonFloor::V3_12).unwrap_err();
    assert_ne!(errors.len(), 0);
    for error in &errors {
        assert_eq!(error.code().to_string(), "E0103");
        assert!(!error.message().ends_with('.'));
        assert!(
            !error.message().starts_with(char::is_uppercase),
            "{}",
            error.message()
        );
    }
}

#[test]
fn messages_become_one_lower_case_sentence() {
    assert_eq!(
        sentence("Expected an expression."),
        "expected an expression"
    );
    assert_eq!(sentence("  "), "invalid syntax");
}

#[test]
fn dump_writes_one_node_per_line_with_positions() {
    let source = "def f(n: int) -> int:\n    return n + 1\nprint(f(2))\n";
    let tree = parse(&file(source), PythonFloor::V3_12).unwrap();
    let expected = "\
Module
  FunctionDef f @1:1
    Parameter n Normal @1:7
      Name int @1:10
    returns
      Name int @1:18
    body
      Return @2:5
        BinOp Add @2:12
          Name n @2:12
          Constant Int(\"1\") @2:16
  Expr @3:1
    Call @3:1
      Name print @3:1
      Call @3:7
        Name f @3:7
        Constant Int(\"2\") @3:9
";
    assert_eq!(dump(&tree, &file(source)), expected);
}

#[test]
fn dump_indents_type_parameters_annotations_keywords_and_quoted_annotations() {
    let source =
        "def f[T](x: T) -> T:\n    return x\n\n\ny: int = 1\nprint(1, sep=\"\")\nz: \"int\" = 2\n";
    let tree = parse(&file(source), PythonFloor::V3_12).unwrap();
    let expected = "\
Module
  FunctionDef f @1:1
    TypeParam T @1:7
    Parameter x Normal @1:10
      Name T @1:13
    returns
      Name T @1:19
    body
      Return @2:5
        Name x @2:12
  AnnAssign @5:1
    Name y @5:1
    Name int @5:4
    Constant Int(\"1\") @5:10
  Expr @6:1
    Call @6:1
      Name print @6:1
      Constant Int(\"1\") @6:7
      keyword sep @6:10
        Constant Str(\"\") @6:14
  AnnAssign @7:1
    Name z @7:1
    Quoted @7:4
      Name int @7:5
    Constant Int(\"2\") @7:12
";
    assert_eq!(dump(&tree, &file(source)), expected);
}

#[test]
fn a_string_annotation_that_does_not_parse_stays_a_string() {
    match body("x: \"list[\" = 1\n").remove(0) {
        Stmt::AnnAssign { annotation, .. } => assert!(
            matches!(&annotation, Expr::Constant { value: Constant::Str(text), .. } if text == "list["),
            "{annotation:?}"
        ),
        other => panic!("not an annotated assignment: {other:?}"),
    }
}

#[test]
fn remaining_statement_and_expression_kinds_are_kept() {
    let source = "\
async def a():
    async for x in y:
        pass
    async with z:
        pass
    await w
def g():
    yield 1
    yield from h
    yield
try:
    pass
except* E:
    pass
x[1:2]
{x for x in y}
{x: x for x in y}
f(*args)
";
    let statements = body(source);
    let Stmt::Other {
        kind: NodeKind::AsyncFunctionDef,
        ..
    } = &statements[0]
    else {
        panic!("not an async function");
    };
    let dumped = dump(
        &parse(&file(source), PythonFloor::V3_12).unwrap(),
        &file(source),
    );
    for kind in [
        "AsyncFunctionDef",
        "TryStar",
        "Slice",
        "SetComp",
        "Starred",
        "YieldFrom",
    ] {
        assert!(dumped.contains(kind), "{kind} missing from\n{dumped}");
    }
    let Stmt::FunctionDef { body: inner, .. } = &statements[1] else {
        panic!("not a function");
    };
    // `yield` and `yield from` are converted in detail (SMT-11).
    assert!(matches!(
        inner.as_slice(),
        [
            Stmt::Expr {
                value: Expr::Yield { value: Some(_), .. },
                ..
            },
            Stmt::Expr {
                value: Expr::YieldFrom { .. },
                ..
            },
            Stmt::Expr {
                value: Expr::Yield { value: None, .. },
                ..
            },
        ]
    ));
    // A bare `yield` is a line of its own, with no value below it.
    let yields: Vec<&str> = dumped
        .lines()
        .filter(|line| line.trim_start().starts_with("Yield "))
        .collect();
    assert_eq!(yields.len(), 2, "{dumped}");
}

#[test]
fn a_template_string_needs_floor_3_14_and_makes_its_template() {
    assert!(parse(&file("t'{x}'\n"), PythonFloor::V3_13).is_err());
    let tree = parse(&file("'''Doc.'''\nt'a{ x =:>3}'\n"), PythonFloor::V3_14).unwrap();
    // The hidden import of `string.templatelib` comes after the docstring.
    let Stmt::ImportFrom { module, names, .. } = &tree.body[1] else {
        panic!("{:?}", tree.body[1]);
    };
    assert_eq!(
        module.as_ref().map(|module| module.name.as_str()),
        Some("string.templatelib")
    );
    assert_eq!(names.len(), 2);
    let Stmt::Expr {
        value: Expr::Call {
            function,
            arguments,
            ..
        },
        ..
    } = &tree.body[2]
    else {
        panic!("{:?}", tree.body[2]);
    };
    assert!(matches!(function.as_ref(), Expr::Name { id, .. } if id == "<template>"));
    // The text, the field's `x =` text, then its interpolation.
    assert!(
        matches!(&arguments[0], Expr::Constant { value: Constant::Str(text), .. } if text == "a")
    );
    assert!(
        matches!(&arguments[1], Expr::Constant { value: Constant::Str(text), .. } if text == " x =")
    );
    let Expr::Call {
        arguments: parts, ..
    } = &arguments[2]
    else {
        panic!("{:?}", arguments[2]);
    };
    // The expression's text keeps its spaces, and a format specification leaves no `!r`.
    assert!(
        matches!(&parts[1], Expr::Constant { value: Constant::Str(text), .. } if text == " x ")
    );
    assert!(matches!(
        &parts[2],
        Expr::Constant {
            value: Constant::None,
            ..
        }
    ));
    assert!(matches!(&parts[3], Expr::FString { .. }));
}

#[test]
fn classes_keep_their_bases_keywords_decorators_and_body() {
    let source =
        "@d\nclass C[T](B, metaclass=M):\n    x: int\n    def f(self) -> None:\n        pass\n";
    let parsed = parse(&file(source), PythonFloor::V3_12).unwrap();
    let Stmt::ClassDef {
        name,
        bases,
        keywords,
        body,
        decorators,
        type_parameters,
        ..
    } = &parsed.body[0]
    else {
        panic!("a class: {:?}", parsed.body[0]);
    };
    assert_eq!(name.name, "C");
    assert_eq!((bases.len(), keywords.len(), body.len()), (1, 1, 2));
    assert_eq!((decorators.len(), type_parameters.len()), (1, 1));
    let dumped = dump(&parsed, &file(source));
    for line in [
        "ClassDef C @1:1",
        "  decorator",
        "  TypeParam T @2:9",
        "  base",
        "    Name B",
        "  keywords 1",
        "  body",
        "    AnnAssign @3:5",
    ] {
        assert!(dumped.contains(line), "{line} in\n{dumped}");
    }
    let plain = parse(&file("class D:\n    pass\n"), PythonFloor::V3_12).unwrap();
    assert_eq!(
        dump(&plain, &file("class D:\n    pass\n")),
        "Module\n  ClassDef D @1:1\n    body\n      Pass @2:5\n"
    );
    assert!(
        matches!(&plain.body[0], Stmt::ClassDef { bases, keywords, .. } if bases.is_empty() && keywords.is_empty())
    );
}

#[test]
fn string_annotations_hold_the_expression_they_quote() {
    let source = "def f(a: \"Node | None\") -> 'int':\n    b: \"x(\" = 1\n";
    let parsed = parse(&file(source), PythonFloor::V3_12).unwrap();
    let dumped = dump(&parsed, &file(source));
    for line in [
        "Quoted @1:10",
        "BinOp BitOr @1:11",
        "Name Node @1:11",
        "Quoted @1:28",
    ] {
        assert!(dumped.contains(line), "{line} in\n{dumped}");
    }
    assert!(dumped.contains("Constant Str(\"x(\")"), "{dumped}");
}

#[test]
fn dump_shows_every_converted_node_kind() {
    let source = "\
@trace
def f[T](a: int, b: int = 2, *rest: int, **more: int) -> int:
    return
x = y = -a
x += 1
z: int = 1 if a else 2
w: int
for i in range(3):
    continue
else:
    pass
while a and b:
    break
else:
    pass
if a < b:
    pass
else:
    pass
import os
from ..pkg import name
print(s[0], sep='-', **options)
x
";
    let parsed = parse(&file(source), PythonFloor::V3_12).unwrap();
    let dumped = dump(&parsed, &file(source));
    for line in [
        "FunctionDef f @1:1",
        "  decorator",
        "    TypeParam T @2:7",
        "Parameter a Normal",
        "Parameter rest VarPositional",
        "Parameter more VarKeyword",
        "      default",
        "    returns",
        "    body",
        "Return @3:5",
        "  Assign @4:1",
        "UnaryOp USub @4:9",
        "  AugAssign Add @5:1",
        "  AnnAssign @6:1",
        "IfExp @6:10",
        "  AnnAssign @7:1",
        "  For @8:1",
        "Continue @9:5",
        "    orelse",
        "  While @12:1",
        "BoolOp And @12:7",
        "Break @13:5",
        "  If @16:1",
        "Compare [Lt] @16:4",
        "Pass @19:5",
        "  Import os @20:1",
        "  ImportFrom ..pkg name @21:1",
        "Subscript @22:7",
        "keyword sep @22:13",
        "keyword ** @22:22",
        "  Expr @23:1",
    ] {
        assert!(dumped.contains(line), "{line:?} missing from\n{dumped}");
    }
}

#[test]
fn lazy_imports_are_marked_in_the_dump() {
    let source = "lazy import json\nlazy from os import path\n";
    let parsed = parse(&file(source), PythonFloor::V3_15).unwrap();
    let dumped = dump(&parsed, &file(source));
    assert!(dumped.contains("  Import lazy json @1:1\n"), "{dumped}");
    assert!(
        dumped.contains("  ImportFrom lazy os path @2:1\n"),
        "{dumped}"
    );
}

#[test]
fn every_node_reports_the_span_it_was_built_with() {
    let source = "def f() -> None:\n    return\nx = 1\nx += 1\ny: int\nfor i in r:\n    break\nwhile a:\n    continue\nif a:\n    pass\nimport m\nfrom m import n\nprint(a or b, -a, a if b else c, a < b, s[0], f(x))\nclass C:\n    pass\n";
    let source_file = file(source);
    let tree = parse(&source_file, PythonFloor::V3_12).unwrap();
    for statement in &tree.body {
        let span = statement.span();
        assert!(span.start() <= span.end());
        if let Stmt::Expr {
            value: Expr::Call { arguments, .. },
            ..
        } = statement
        {
            for argument in arguments {
                let span = argument.span();
                let text = &source[span.start().0 as usize..span.end().0 as usize];
                assert_ne!(text, "");
            }
        }
    }
    let lines: Vec<u32> = tree
        .body
        .iter()
        .map(|statement| source_file.position(statement.span().start()).line)
        .collect();
    assert_eq!(lines, [1, 3, 4, 5, 6, 8, 10, 12, 13, 14, 15]);
}

#[test]
fn async_loops_and_with_statements_keep_their_kind() {
    let source = "async for x in y:\n    pass\nasync with z:\n    pass\n";
    let kinds: Vec<NodeKind> = body(source)
        .iter()
        .map(|statement| match statement {
            Stmt::Other { kind, .. } => *kind,
            other => panic!("converted in detail: {other:?}"),
        })
        .collect();
    assert_eq!(kinds, [NodeKind::AsyncFor, NodeKind::AsyncWith]);
}

#[test]
fn a_parameter_without_annotation_is_dumped_without_one() {
    let source = "def f(n):\n    pass\n";
    let dumped = dump(
        &parse(&file(source), PythonFloor::V3_12).unwrap(),
        &file(source),
    );
    let expected =
        "Module\n  FunctionDef f @1:1\n    Parameter n Normal @1:7\n    body\n      Pass @2:5\n";
    assert_eq!(dumped, expected);
}

#[test]
fn tuples_are_converted_with_their_elements() {
    for source in ["(1, x)\n", "1, x\n"] {
        let Expr::Tuple { elements, .. } = only_expression(source) else {
            panic!("not a tuple: {source:?}");
        };
        assert_eq!(elements.len(), 2, "{source:?}");
        assert!(matches!(elements[1], Expr::Name { ref id, .. } if id == "x"));
    }
    assert!(
        matches!(only_expression("()\n"), Expr::Tuple { ref elements, .. } if elements.is_empty())
    );
}

#[test]
fn lists_and_attributes_are_converted() {
    let Expr::List { elements, .. } = only_expression("[1, x]\n") else {
        panic!("not a list");
    };
    assert_eq!(elements.len(), 2);
    let Expr::Call { function, .. } = only_expression("items.append(1)\n") else {
        panic!("not a call");
    };
    let Expr::Attribute {
        value, attribute, ..
    } = *function
    else {
        panic!("not an attribute");
    };
    assert!(matches!(*value, Expr::Name { ref id, .. } if id == "items"));
    assert_eq!(attribute.name, "append");
}

#[test]
fn every_node_kind_is_dumped_at_its_depth_with_its_position() {
    let source = "@trace\nclass Box(Base, metaclass=M):\n    size: int\n\n    def put[T](self, item: int, /, *rest: int, flag: bool = True, **more: int) -> None:\n        self.items = [x * 2 for x in rest if x if not x]\n        pairs = {k: v for k, v in more.items()}\n        unique = {y async for y in rest}\n        text = f\"{item!r:>{size}.2f} {flag=}\"\n        part = rest[1:2:3]\n        same = {1, 2}\n        table = {\"a\": 1, **more}\n        print(a < b <= c, -item, item if flag else 0, x or y, lambda: 1)\n";
    let expected = "Module\n  ClassDef Box @1:1\n    decorator\n      Name trace @1:2\n    base\n      Name Base @2:11\n    keywords 1\n    body\n      AnnAssign @3:5\n        Name size @3:5\n        Name int @3:11\n      FunctionDef put @5:5\n        TypeParam T @5:13\n        Parameter self PositionalOnly @5:16\n        Parameter item PositionalOnly @5:22\n          Name int @5:28\n        Parameter rest VarPositional @5:36\n          Name int @5:43\n        Parameter flag KeywordOnly @5:48\n          Name bool @5:54\n          default\n            Constant Bool(true) @5:61\n        Parameter more VarKeyword @5:67\n          Name int @5:75\n        returns\n          Constant None @5:83\n        body\n          Assign @6:9\n            Attribute items @6:9\n              Name self @6:9\n            ListComp @6:22\n              BinOp Mult @6:23\n                Name x @6:23\n                Constant Int(\"2\") @6:27\n              Comprehension @6:29\n                Name x @6:33\n                Name rest @6:38\n                Name x @6:46\n                UnaryOp Not @6:51\n                  Name x @6:55\n          Assign @7:9\n            Name pairs @7:9\n            DictComp @7:17\n              Name k @7:18\n              Name v @7:21\n              Comprehension @7:23\n                Tuple @7:27\n                  Name k @7:27\n                  Name v @7:30\n                Call @7:35\n                  Attribute items @7:35\n                    Name more @7:35\n          Assign @8:9\n            Name unique @8:9\n            SetComp @8:18\n              Name y @8:19\n              AsyncComprehension @8:21\n                Name y @8:31\n                Name rest @8:36\n          Assign @9:9\n            Name text @9:9\n            FString @9:16\n              Field !r @9:18\n                Name item @9:19\n                spec\n                  Literal \">\"\n                  Field @9:27\n                    Name size @9:28\n                  Literal \".2f\"\n              Literal \" \"\n              Field debug \"flag=\" @9:38\n                Name flag @9:39\n          Assign @10:9\n            Name part @10:9\n            Subscript @10:16\n              Name rest @10:16\n              Slice @10:21\n                Constant Int(\"1\") @10:21\n                Constant Int(\"2\") @10:23\n                Constant Int(\"3\") @10:25\n          Assign @11:9\n            Name same @11:9\n            Set @11:16\n              Constant Int(\"1\") @11:17\n              Constant Int(\"2\") @11:20\n          Assign @12:9\n            Name table @12:9\n            Dict @12:17\n              Constant Str(\"a\") @12:18\n              Constant Int(\"1\") @12:23\n              Unpack @12:28\n              Name more @12:28\n          Expr @13:9\n            Call @13:9\n              Name print @13:9\n              Compare [Lt, LtE] @13:15\n                Name a @13:15\n                Name b @13:19\n                Name c @13:24\n              UnaryOp USub @13:27\n                Name item @13:28\n              IfExp @13:34\n                Name flag @13:42\n                Name item @13:34\n                Constant Int(\"0\") @13:52\n              BoolOp Or @13:55\n                Name x @13:55\n                Name y @13:60\n              Lambda @13:63\n                Constant Int(\"1\") @13:71\n";
    let parsed = parse(&file(source), PythonFloor::V3_12).unwrap();
    assert_eq!(dump(&parsed, &file(source)), expected);
}

#[test]
fn each_form_of_raise_is_dumped_with_its_operands() {
    let source = "raise\nraise E\nraise E(1) from c\n";
    let expected = "Module\n  Raise @1:1\n  Raise @2:1\n    Name E @2:7\n  Raise from @3:1\n    Call @3:7\n      Name E @3:7\n      Constant Int(\"1\") @3:9\n    Name c @3:17\n";
    let parsed = parse(&file(source), PythonFloor::V3_12).unwrap();
    assert_eq!(dump(&parsed, &file(source)), expected);
}

#[test]
fn a_try_statement_keeps_its_clauses_in_order() {
    let source = "try:\n    pass\nexcept (A, B) as e:\n    raise\nexcept:\n    pass\nelse:\n    pass\nfinally:\n    pass\n";
    let expected = "Module\n  Try @1:1\n    body\n      Pass @2:5\n    except as e @3:1\n      Tuple @3:8\n        Name A @3:9\n        Name B @3:12\n      body\n        Raise @4:5\n    except @5:1\n      body\n        Pass @6:5\n    orelse\n      Pass @8:5\n    finally\n      Pass @10:5\n";
    let parsed = parse(&file(source), PythonFloor::V3_12).unwrap();
    assert_eq!(dump(&parsed, &file(source)), expected);
}

#[test]
fn assert_keeps_its_test_and_message() {
    let source = "assert x\nassert x, 'm'\n";
    let expected = "Module\n  Assert @1:1\n    Name x @1:8\n  Assert @2:1\n    Name x @2:8\n    Constant Str(\"m\") @2:11\n";
    let parsed = parse(&file(source), PythonFloor::V3_12).unwrap();
    assert_eq!(dump(&parsed, &file(source)), expected);
}

#[test]
fn a_with_statement_keeps_each_item_and_its_target() {
    let source = "with a() as (x, y), b:\n    pass\n";
    let expected = "Module\n  With @1:1\n    Call @1:6\n      Name a @1:6\n    as\n      Tuple @1:13\n        Name x @1:14\n        Name y @1:17\n    Name b @1:21\n    body\n      Pass @2:5\n";
    let parsed = parse(&file(source), PythonFloor::V3_12).unwrap();
    assert_eq!(dump(&parsed, &file(source)), expected);
}

#[test]
fn del_keeps_each_target() {
    let source = "del xs[0], d['k']\n";
    let expected = "Module\n  Delete @1:1\n    Subscript @1:5\n      Name xs @1:5\n      Constant Int(\"0\") @1:8\n    Subscript @1:12\n      Name d @1:12\n      Constant Str(\"k\") @1:14\n";
    let parsed = parse(&file(source), PythonFloor::V3_12).unwrap();
    assert_eq!(dump(&parsed, &file(source)), expected);
}

#[test]
fn every_statement_kind_is_dumped_at_its_depth_with_its_position() {
    let source = "@cache\ndef f(n: int) -> int:\n    total = 0\n    total += n\n    for i in range(n):\n        continue\n    else:\n        pass\n    while n:\n        break\n    else:\n        pass\n    if n:\n        return n\n    else:\n        return 0\nimport os\nfrom ..pkg import name\nprint(s[0], sep=\"-\", **options)\n";
    let expected = "Module\n  FunctionDef f @1:1\n    decorator\n      Name cache @1:2\n    Parameter n Normal @2:7\n      Name int @2:10\n    returns\n      Name int @2:18\n    body\n      Assign @3:5\n        Name total @3:5\n        Constant Int(\"0\") @3:13\n      AugAssign Add @4:5\n        Name total @4:5\n        Name n @4:14\n      For @5:5\n        Name i @5:9\n        Call @5:14\n          Name range @5:14\n          Name n @5:20\n        body\n          Continue @6:9\n        orelse\n          Pass @8:9\n      While @9:5\n        Name n @9:11\n        body\n          Break @10:9\n        orelse\n          Pass @12:9\n      If @13:5\n        Name n @13:8\n        body\n          Return @14:9\n            Name n @14:16\n        orelse\n          Return @16:9\n            Constant Int(\"0\") @16:16\n  Import os @17:1\n  ImportFrom ..pkg name @18:1\n  Expr @19:1\n    Call @19:1\n      Name print @19:1\n      Subscript @19:7\n        Name s @19:7\n        Constant Int(\"0\") @19:9\n      keyword sep @19:13\n        Constant Str(\"-\") @19:17\n      keyword ** @19:22\n        Name options @19:24\n";
    let parsed = parse(&file(source), PythonFloor::V3_12).unwrap();
    assert_eq!(dump(&parsed, &file(source)), expected);
}

/// Returns each warning of `source` as its code, its message and its byte range.
fn warnings(source: &str) -> Vec<(String, String, u32, u32)> {
    super::parse_with_warnings(&file(source), PythonFloor::V3_12)
        .expect("the source is valid")
        .warnings
        .iter()
        .map(|warning| {
            let span = warning.span().expect("a warning has a place");
            (
                warning.code().to_string(),
                warning.message().to_owned(),
                span.start().0,
                span.end().0,
            )
        })
        .collect()
}

#[test]
fn escapes_cpython_accepts_give_no_warning() {
    for source in [
        "x = '\\\\ \\' \\\" \\a \\b \\f \\n \\r \\t \\v \\x41 \\0 \\377 \\N{BULLET} \\u0041 \\U00000041'\n",
        "x = b'\\\\ \\' \\a \\x41 \\0 \\377'\n",
        "x = 'joined \\\nline'\n",
        "x = r'\\d' + rb'\\q' + R'\\w' + f'{1}' + fr'\\d{2}'\n",
        "x = '''\\n\\t'''\n",
    ] {
        assert_eq!(warnings(source), [], "{source}");
    }
}

#[test]
fn an_invalid_escape_is_w0101_at_the_escape_with_its_fix() {
    let found = warnings("x = '\\d' + b'\\q' + f'{1}\\w' + '\\777' + b'\\N'\n");
    let expected = [
        ("W0101", "`\\d` is an invalid escape sequence", 5, 7),
        ("W0101", "`\\q` is an invalid escape sequence", 13, 15),
        ("W0101", "`\\w` is an invalid escape sequence", 24, 26),
        (
            "W0101",
            "`\\777` is an invalid octal escape sequence",
            31,
            35,
        ),
        ("W0101", "`\\N` is an invalid escape sequence", 41, 43),
    ];
    let expected: Vec<(String, String, u32, u32)> = expected
        .iter()
        .map(|(code, message, start, end)| {
            ((*code).to_owned(), (*message).to_owned(), *start, *end)
        })
        .collect();
    assert_eq!(found, expected);
    let field = warnings("x = 1\ny = f'\\{x}' + f'a\\{x}b'\n");
    let braces: Vec<(u32, u32)> = field.iter().map(|found| (found.2, found.3)).collect();
    assert_eq!(braces, [(12, 14), (23, 25)]);
    let parsed = super::parse_with_warnings(&file("x = '\\d'\n"), PythonFloor::V3_12).unwrap();
    let fix = parsed.warnings[0]
        .fix()
        .expect("doubling the backslash keeps the value");
    assert_eq!(fix.replacement, "\\\\d");
}

#[test]
fn a_surrogate_escape_keeps_its_code_point_and_no_other_text_changes() {
    let kept: &[(&str, &[u32])] = &[
        (r#""\ud800""#, &[0xd800]),
        (r#""a\uDFFF""#, &[0x61, 0xdfff]),
        (r#""\U0000dc80" "b""#, &[0xdc80, 0x62]),
        // A U+FFFD of the source, or of another escape, stays U+FFFD.
        (
            "\"\\ufffd\\ud800\\N{REPLACEMENT CHARACTER}\u{fffd}\"",
            &[0xfffd, 0xd800, 0xfffd, 0xfffd],
        ),
        // A raw part keeps its backslash; the escape after it is still read.
        (r#"r"\u" "\udbff""#, &[0x5c, 0x75, 0xdbff]),
    ];
    for (source, points) in kept {
        let Expr::Constant {
            value: Constant::StrPoints(found),
            ..
        } = only_expression(&format!("{source}\n"))
        else {
            panic!("{source} holds a surrogate");
        };
        assert_eq!(found, *points, "{source}");
    }
    for source in [
        r#"r"\ud800""#,
        r#""\\ud800""#,
        r#""\ud7ff\ue000\U0010ffff""#,
    ] {
        assert!(
            matches!(
                only_expression(&format!("{source}\n")),
                Expr::Constant {
                    value: Constant::Str(_),
                    ..
                }
            ),
            "{source}"
        );
    }
}

#[test]
fn a_surrogate_in_an_f_string_becomes_a_field_of_its_string() {
    let Expr::FString { parts, .. } = only_expression("f\"{1}\\udc80\" \"\\ud800\"\n") else {
        panic!("an f-string");
    };
    assert_eq!(parts.len(), 3);
    for (part, point) in parts[1..].iter().zip([0xdc80, 0xd800]) {
        let FStringPart::Field(field) = part else {
            panic!("a field");
        };
        assert!(matches!(
            &field.value,
            Expr::Constant { value: Constant::StrPoints(points), .. } if *points == [point]
        ));
    }
    let Expr::FString { parts, .. } = only_expression("rf\"\\ud800\"\n") else {
        panic!("an f-string");
    };
    assert_eq!(parts, [FStringPart::Literal("\\ud800".to_owned())]);
}

/// Runs `work` on a stack as large as the one `typy` gives the compiler, which converting a
/// tree nested `MAX_DEPTH` levels needs.
fn on_large_stack<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(512 * 1024 * 1024)
        .spawn(work)
        .unwrap()
        .join()
        .unwrap()
}

/// Returns the message, the line and the column of the one error parsing `source` gives.
fn nesting_error(source: String) -> Option<(String, u32, u32)> {
    on_large_stack(move || {
        let file = file(&source);
        let errors = parse(&file, PythonFloor::V3_12).err()?;
        assert_eq!(errors.len(), 1);
        let error = &errors[0];
        assert_eq!(error.code().to_string(), "E0103");
        assert_eq!(
            error.rule().map(typy_diagnostics::RuleId::as_str),
            Some("LEX-11")
        );
        let span = error.span().unwrap();
        let position = file.position(span.start());
        Some((error.message().to_owned(), position.line, position.column))
    })
}

#[test]
fn brackets_past_200_and_blocks_past_99_are_refused_with_cpythons_message() {
    let brackets = |depth: usize| format!("x = {}1{}\n", "(".repeat(depth), ")".repeat(depth));
    assert_eq!(nesting_error(brackets(200)), None);
    assert_eq!(
        nesting_error(brackets(201)),
        Some(("too many nested parentheses".to_owned(), 1, 205))
    );
    let mixed = format!("y = [{}]\n", "{(".repeat(100));
    assert_eq!(
        nesting_error(mixed).map(|(message, ..)| message),
        Some("too many nested parentheses".to_owned())
    );
    let blocks = |depth: usize| {
        let mut text = String::new();
        for level in 0..depth {
            text.push_str(&"    ".repeat(level));
            text.push_str("if True:\n");
        }
        text.push_str(&"    ".repeat(depth));
        text.push_str("pass\n");
        text
    };
    assert_eq!(nesting_error(blocks(99)), None);
    assert_eq!(
        nesting_error(blocks(100)),
        Some(("too many levels of indentation".to_owned(), 101, 1))
    );
}

#[test]
fn expressions_and_elif_chains_past_the_deepest_nesting_are_refused() {
    let past = format!(
        "the program nests more than {} levels deep, past what CPython compiles",
        super::MAX_DEPTH
    );
    let binary = |count: usize| format!("x = 1{}\n", " + 1".repeat(count));
    assert_eq!(nesting_error(binary(super::MAX_DEPTH - 2)), None);
    assert_eq!(
        nesting_error(binary(super::MAX_DEPTH)).map(|(message, ..)| message),
        Some(past.clone())
    );
    let unary = format!("x = {}1\n", "-".repeat(super::MAX_DEPTH));
    assert_eq!(
        nesting_error(unary).map(|(message, ..)| message),
        Some(past.clone())
    );
    let elif = format!(
        "if x:\n    pass\n{}",
        "elif x:\n    pass\n".repeat(super::MAX_DEPTH)
    );
    assert_eq!(nesting_error(elif).map(|(message, ..)| message), Some(past));
}

#[test]
fn a_type_statement_keeps_its_name_parameters_and_value() {
    let source = "type Pair[T: int, *Ts, **P = [int]] = tuple[T, T]\ntype Name = 'str'\n";
    let dumped = dump(
        &parse(&file(source), PythonFloor::V3_12).unwrap(),
        &file(source),
    );
    for line in [
        "TypeAlias Pair @1:1",
        "TypeParam T @1:11",
        "bound",
        "TypeParam *Ts",
        "TypeParam **P",
        "default",
        "TypeAlias Name @2:1",
        "Quoted",
    ] {
        assert!(dumped.contains(line), "{line} in\n{dumped}");
    }
}

#[test]
fn dump_writes_a_match_with_its_guards_and_capture_patterns() {
    let source = "match x:\n    case [1, *rest] as whole if rest:\n        pass\n    case _:\n        pass\n";
    let tree = parse(&file(source), PythonFloor::V3_12).unwrap();
    let dumped = dump(&tree, &file(source));
    for line in [
        "Match @1:1",
        "MatchAs whole @2:10",
        "MatchSequence @2:10",
        "MatchStar rest",
        "guard\n",
        "MatchAs _ @4:10",
    ] {
        assert!(dumped.contains(line), "{line} in\n{dumped}");
    }
}

#[test]
fn nonlocal_keeps_its_names_and_their_spans() {
    let source = "def f():\n    def g():\n        nonlocal a, b\n";
    let Stmt::FunctionDef { body: outer, .. } = &body(source)[0] else {
        panic!("not a function");
    };
    let Stmt::FunctionDef { body: inner, .. } = &outer[0] else {
        panic!("not a nested function");
    };
    let Stmt::Nonlocal { names, .. } = &inner[0] else {
        panic!("not a nonlocal statement: {:?}", inner[0]);
    };
    let found: Vec<(&str, u32)> = names
        .iter()
        .map(|name| (name.name.as_str(), name.span.start().0))
        .collect();
    assert_eq!(found, [("a", 39), ("b", 42)]);
}

#[test]
fn lambda_keeps_its_parameters_and_its_body() {
    let Expr::Lambda {
        parameters, body, ..
    } = only_expression("lambda a, b=2: a + b\n")
    else {
        panic!("not a lambda");
    };
    let names: Vec<(&str, bool)> = parameters
        .iter()
        .map(|parameter| (parameter.name.name.as_str(), parameter.default.is_some()))
        .collect();
    assert_eq!(names, [("a", false), ("b", true)]);
    assert!(matches!(*body, Expr::BinOp { .. }));
}

#[test]
fn a_generator_expression_keeps_its_element_and_clauses() {
    let Expr::GeneratorExp {
        element,
        generators,
        ..
    } = only_expression("(x * 2 for x in y if x for z in x)\n")
    else {
        panic!("not a generator expression");
    };
    assert!(matches!(*element, Expr::BinOp { .. }));
    assert_eq!(generators.len(), 2);
    assert_eq!(generators[0].ifs.len(), 1);
    assert_eq!(generators[1].ifs.len(), 0);
}

#[test]
fn a_starred_item_keeps_its_value_in_a_display_and_a_target() {
    let Expr::List { elements, .. } = only_expression("[*a, b]\n") else {
        panic!("not a list display");
    };
    assert!(
        matches!(&elements[0], Expr::Starred { value, .. } if matches!(**value, Expr::Name { .. }))
    );
    let Stmt::Assign { targets, .. } = body("first, *rest = items\n").remove(0) else {
        panic!("not an assignment");
    };
    let [Expr::Tuple { elements, .. }] = targets.as_slice() else {
        panic!("not a tuple target");
    };
    assert!(matches!(elements[1], Expr::Starred { .. }));
}

/// Returns each error of parsing `source` under the 3.15 floor, as its code and its message.
fn errors(source: &str) -> Vec<(String, String)> {
    parse(&file(source), PythonFloor::V3_15)
        .unwrap_err()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.code().to_string(),
                diagnostic.message().to_owned(),
            )
        })
        .collect()
}

#[test]
fn future_imports_at_the_start_leave_the_tree_and_may_defer_annotations() {
    let cases = [
        ("from __future__ import annotations\nx = 1\n", 1, true),
        (
            "\"\"\"Doc.\"\"\"\nfrom __future__ import annotations as later\nx = 1\n",
            2,
            true,
        ),
        (
            "from __future__ import generator_stop, division\nfrom __future__ import nested_scopes\n",
            0,
            false,
        ),
        ("x = 1\n", 1, false),
    ];
    for (source, statements, defers) in cases {
        let tree = parse(&file(source), PythonFloor::V3_12).unwrap();
        assert_eq!(
            (tree.body.len(), tree.defers_annotations),
            (statements, defers),
            "{source}"
        );
    }
}

#[test]
fn future_imports_are_refused_where_cpython_refuses_them() {
    let late = "from __future__ imports must occur at the beginning of the file";
    let cases: [(&str, &str, &str); 7] = [
        (
            "import sys\nfrom __future__ import annotations\n",
            "E0103",
            late,
        ),
        (
            "def f() -> None:\n    from __future__ import annotations\n",
            "E0103",
            late,
        ),
        (
            "x = \"a\" \"b\" + 1\nfrom __future__ import division\n",
            "E0103",
            late,
        ),
        ("from __future__ import braces\n", "E0103", "not a chance"),
        (
            "from __future__ import nothing\n",
            "E0103",
            "future feature nothing is not defined",
        ),
        (
            "from __future__ import *\n",
            "E0103",
            "future feature * is not defined",
        ),
        (
            "lazy from __future__ import annotations\n",
            "E0103",
            "lazy from __future__ import is not allowed",
        ),
    ];
    for (source, code, message) in cases {
        assert_eq!(
            errors(source),
            [(code.to_owned(), message.to_owned())],
            "{source}"
        );
    }
    let flufl = errors("from __future__ import barry_as_FLUFL\n");
    assert_eq!(flufl[0].0, "E0202");
}

/// Returns the one expression `source` holds, parsed at the Python floor 3.15.
fn expression_at_3_15(source: &str) -> Expr {
    let tree = parse(&file(source), PythonFloor::V3_15).expect("parses");
    match tree.body.as_slice() {
        [Stmt::Expr { value, .. }] => value.clone(),
        other => panic!("not one expression: {other:?}"),
    }
}

#[test]
fn exp_23_an_unpacking_element_reads_as_one_more_clause() {
    for source in [
        "[*xs for xs in rows]\n",
        "{*xs for xs in rows}\n",
        "(*xs for xs in rows)\n",
    ] {
        let (element, generators) = match expression_at_3_15(source) {
            Expr::ListComp {
                element,
                generators,
                ..
            }
            | Expr::SetComp {
                element,
                generators,
                ..
            }
            | Expr::GeneratorExp {
                element,
                generators,
                ..
            } => (element, generators),
            other => panic!("not a comprehension: {other:?}"),
        };
        assert!(
            matches!(*element, Expr::Name { ref id, .. } if id == " (unpacked)"),
            "{source}"
        );
        assert_eq!(generators.len(), 2, "{source}");
        assert!(
            matches!(&generators[1].iter, Expr::Name { id, .. } if id == "xs"),
            "{source}"
        );
    }
    let Expr::DictComp {
        key,
        value,
        generators,
        ..
    } = expression_at_3_15("{**d for d in maps}\n")
    else {
        panic!("not a dict comprehension");
    };
    assert!(matches!(*key, Expr::Name { ref id, .. } if id == " (unpacked key)"));
    assert!(matches!(*value, Expr::Name { ref id, .. } if id == " (unpacked value)"));
    assert!(matches!(&generators[1].iter, Expr::Call { function, .. }
            if matches!(function.as_ref(), Expr::Attribute { attribute, .. } if attribute.name == "items")));
}

#[test]
fn exp_23_an_unpacking_element_is_a_syntax_error_below_the_floor_3_15() {
    for source in ["[*xs for xs in rows]\n", "{**d for d in maps}\n"] {
        assert!(
            parse(&file(source), PythonFloor::V3_14).is_err(),
            "{source}"
        );
    }
}
