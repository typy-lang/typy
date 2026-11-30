//! Tests of the lexer: line markers, the headers' own macros, and each kind of token.

use super::lex;
use crate::token::{Place, TokenKind};

/// Returns the position of `path` among the headers `typy bind` was given.
fn header(path: &str) -> Option<usize> {
    ["/work/a.h", "/work/b.h"]
        .iter()
        .position(|each| *each == path)
}

#[test]
fn a_line_marker_gives_each_token_the_place_of_its_header_or_none() {
    let text = "# 1 \"<stdin>\"\nint before;\n# 1 \"/work/a.h\" 1\nint first;\n\nint third;\n\
                # 1 \"/usr/include/stdio.h\" 1 3 4\nint other;\n# 7 \"/work/a.h\" 2\nint back;\n\
                # 2 \"/work/b.h\" 1\nint second;\n";
    let lexed = lex(text, &header);
    let placed: Vec<(&str, Option<Place>)> = lexed
        .tokens
        .iter()
        .filter(|token| token.kind == TokenKind::Identifier && token.text != "int")
        .map(|token| (token.text.as_str(), token.place))
        .collect();
    assert_eq!(
        placed,
        [
            ("before", None),
            ("first", Some(Place { header: 0, line: 1 })),
            ("third", Some(Place { header: 0, line: 3 })),
            ("other", None),
            ("back", Some(Place { header: 0, line: 7 })),
            ("second", Some(Place { header: 1, line: 2 })),
        ]
    );
}

#[test]
fn only_the_headers_own_macros_are_kept_and_an_undef_drops_one() {
    let text = "# 1 \"/usr/include/x.h\" 1 3\n#define SYSTEM 1\n# 1 \"/work/a.h\" 1\n\
                #define LIMIT (1 << 4)\n#define MAX(a, b) ((a) > (b) ? (a) : (b))\n#define GONE 2\n\
                #undef GONE\n#define GUARD\n#define LIMIT 5\n";
    let lexed = lex(text, &header);
    let names: Vec<(&str, bool, u32)> = lexed
        .macros
        .iter()
        .map(|each| (each.name.as_str(), each.function_like, each.place.line))
        .collect();
    assert_eq!(
        names,
        [("MAX", true, 2), ("GUARD", false, 5), ("LIMIT", false, 6)]
    );
    let body: Vec<&str> = lexed.macros[0]
        .body
        .iter()
        .map(|token| token.text.as_str())
        .collect();
    assert_eq!(body.first(), Some(&"("));
    assert_eq!(lexed.macros[1].body.len(), 0);
}

#[test]
fn each_kind_of_token_is_told_apart() {
    let text =
        "# 1 \"/work/a.h\"\nx_1 0x1Fu 1.5e-3f .5 'a' \"s\\\"t\" L\"w\" u'c' -> ... <<= + ;\n";
    let tokens: Vec<(TokenKind, String)> = lex(text, &header)
        .tokens
        .into_iter()
        .map(|token| (token.kind, token.text))
        .collect();
    let expected = [
        (TokenKind::Identifier, "x_1"),
        (TokenKind::Number, "0x1Fu"),
        (TokenKind::Number, "1.5e-3f"),
        (TokenKind::Number, ".5"),
        (TokenKind::Character, "'a'"),
        (TokenKind::String, "\"s\\\"t\""),
        (TokenKind::Wide, "L\"w\""),
        (TokenKind::Wide, "u'c'"),
        (TokenKind::Punctuator, "->"),
        (TokenKind::Punctuator, "..."),
        (TokenKind::Punctuator, "<<="),
        (TokenKind::Punctuator, "+"),
        (TokenKind::Punctuator, ";"),
    ];
    let expected: Vec<(TokenKind, String)> = expected
        .iter()
        .map(|(kind, text)| (*kind, (*text).to_owned()))
        .collect();
    assert_eq!(tokens, expected);
}

#[test]
fn a_hexadecimal_exponent_takes_its_sign_and_an_unclosed_string_ends_the_line() {
    let text = "# 1 \"/work/a.h\"\n0x1p-3 1e+2 3-1 \"open\n";
    let texts: Vec<String> = lex(text, &header)
        .tokens
        .into_iter()
        .map(|token| token.text)
        .collect();
    assert_eq!(texts, ["0x1p-3", "1e+2", "3", "-", "1", "\"open"]);
}

#[test]
fn a_directive_that_is_no_marker_or_define_is_passed_over() {
    let text = "# 1 \"/work/a.h\"\n#pragma once\nint a;\n# junk\nint b;\n#define\n";
    let lexed = lex(text, &header);
    let lines: Vec<u32> = lexed
        .tokens
        .iter()
        .filter_map(|token| token.place.map(|place| place.line))
        .collect();
    assert_eq!(lines, [2, 2, 2, 4, 4, 4]);
    assert_eq!(lexed.macros.len(), 0);
}

#[test]
fn a_define_without_a_name_defines_nothing() {
    let lexed = lex(
        "# 1 \"/work/a.h\"\n#define (x) 1\n#define\tTAB 1\n",
        &header,
    );
    assert_eq!(lexed.macros.len(), 0);
}
