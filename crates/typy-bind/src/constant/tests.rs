//! Tests of constant expressions and macro values.

use super::{MacroValue, integer, integer_literal, macro_value, string_bytes};
use crate::lexer::lex;
use crate::token::Token;

/// Returns the tokens of `source`, as a header's line holds them.
fn tokens(source: &str) -> Vec<Token> {
    lex(&format!("# 1 \"h\"\n{source}\n"), &|path| {
        (path == "h").then_some(0)
    })
    .tokens
}

/// Reads the names `A` as 3 and `B` as 10.
fn named(name: &str) -> Option<i128> {
    match name {
        "A" => Some(3),
        "B" => Some(10),
        _ => None,
    }
}

#[test]
fn integer_expressions_have_cs_values() {
    for (source, value) in [
        ("1 << 10", Some(1024)),
        ("(A + 1) * B", Some(40)),
        ("-A", Some(-3)),
        ("~0", Some(-1)),
        ("!0 + !5", Some(1)),
        ("B / A % 2", Some(1)),
        ("A > 2 ? B : 0", Some(10)),
        ("A < 2 ? B : 0", Some(0)),
        ("1 && 0 || 1", Some(1)),
        ("A == 3", Some(1)),
        ("A != 3", Some(0)),
        ("A <= 3 & B >= 10", Some(1)),
        ("6 ^ 3 | 8", Some(13)),
        ("+7 - 2", Some(5)),
        ("(unsigned long) 5", Some(5)),
        ("(uint32_t) 0x10", Some(16)),
        ("'a'", Some(97)),
        ("'\\n'", Some(10)),
        ("010 + 0b11 + 0x1f + 7ULL", Some(8 + 3 + 31 + 7)),
        ("1 / 0", None),
        ("1 <<", None),
        ("UNKNOWN", None),
        ("(1", None),
        ("A ? B", None),
        ("1 2", None),
        ("\"text\"", None),
        ("1 << 200", None),
        ("(int) x", None),
        ("(int x", None),
    ] {
        assert_eq!(integer(&tokens(source), &named), value, "{source}");
    }
}

#[test]
fn a_macro_stands_for_an_integer_a_float_or_bytes() {
    for (source, value) in [
        ("42", Some(MacroValue::Integer(42))),
        ("(1 << A)", Some(MacroValue::Integer(8))),
        ("2.5", Some(MacroValue::Float(2.5))),
        ("-1.5e2f", Some(MacroValue::Float(-150.0))),
        ("(0.25)", Some(MacroValue::Float(0.25))),
        (
            "\"ab\" \"c\\x41\"",
            Some(MacroValue::Bytes(b"abcA".to_vec())),
        ),
        ("((\"x\"))", Some(MacroValue::Bytes(b"x".to_vec()))),
        ("- 3", Some(MacroValue::Integer(-3))),
        ("foo(1)", None),
        ("L\"wide\"", None),
        ("(1) + (2)", Some(MacroValue::Integer(3))),
    ] {
        assert_eq!(macro_value(&tokens(source), &named), value, "{source}");
    }
}

#[test]
fn literals_and_escapes_read_as_c_reads_them() {
    assert_eq!(integer_literal("0"), Some(0));
    assert_eq!(integer_literal("0777"), Some(511));
    assert_eq!(integer_literal("0xFFu"), Some(255));
    assert_eq!(integer_literal("0b101L"), Some(5));
    assert_eq!(integer_literal("12abc"), None);
    assert_eq!(
        string_bytes("\"\\t\\r\\a\\b\\f\\v\\0\\101\\\\\""),
        Some(b"\t\r\x07\x08\x0c\x0b\0A\\".to_vec())
    );
    assert_eq!(string_bytes("\"\\x1ff\""), None);
    assert_eq!(
        string_bytes("\"\u{e9}\""),
        Some("\u{e9}".as_bytes().to_vec())
    );
    assert_eq!(string_bytes("\"\\q\""), Some(b"q".to_vec()));
    assert_eq!(string_bytes("\""), None);
}

#[test]
fn short_circuits_casts_and_parentheses_keep_cs_values() {
    for (source, value) in [
        ("1 || 0", Some(1)),
        ("0 && 1", Some(0)),
        ("(int32_t) 5", Some(5)),
        ("(uint8_t) 7", Some(7)),
        ("(size_t) 9", Some(9)),
        ("(foo_t) 1", None),
    ] {
        assert_eq!(integer(&tokens(source), &named), value, "{source}");
    }
    for (source, value) in [
        ("()", None),
        ("(1) + 2", Some(MacroValue::Integer(3))),
        ("0x1p3", None),
    ] {
        assert_eq!(macro_value(&tokens(source), &named), value, "{source}");
    }
}
