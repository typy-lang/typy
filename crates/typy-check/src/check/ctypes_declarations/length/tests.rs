//! Tests of `length`.

use super::Lengths;

fn parsed(source: &str) -> Vec<typy_source::syntax::Stmt> {
    let file = typy_source::SourceFile::from_text(
        typy_diagnostics::FileId(0),
        camino::Utf8PathBuf::from("main.py"),
        source,
    );
    typy_source::parse(&file, typy_source::PythonFloor::default())
        .map(|tree| tree.body)
        .unwrap_or_default()
}

fn length(source: &str, expression: &str) -> Option<i128> {
    let mut lengths = Lengths::default();
    for statement in &parsed(source) {
        lengths.note(statement);
    }
    let statements = parsed(expression);
    let Some(typy_source::syntax::Stmt::Expr { value, .. }) = statements.first() else {
        return None;
    };
    lengths.value(value)
}

#[test]
fn a_final_name_and_arithmetic_of_lengths_are_known() {
    let source = "from typing import Final\nSIZE: Final = 4\nWIDE: Final[int] = SIZE * 2\n";
    assert_eq!(length(source, "SIZE"), Some(4));
    assert_eq!(length(source, "WIDE + 1"), Some(9));
    assert_eq!(length(source, "(WIDE - 1) // 2"), Some(3));
    assert_eq!(length(source, "-7 // 2"), Some(-4));
}

#[test]
fn a_name_without_final_or_another_operator_is_not_known() {
    let source = "SIZE = 4\nimport typing\nHALF: typing.Final = 2\n";
    assert_eq!(length(source, "SIZE"), None);
    assert_eq!(length(source, "HALF"), Some(2));
    assert_eq!(length(source, "HALF ** 2"), None);
    assert_eq!(length(source, "HALF // 0"), None);
    assert_eq!(length(source, "len('ab')"), None);
}
