//! Writes Python literals and tests Python names, for the module `typy bind` writes.

use std::fmt::Write as _;

/// Python's keywords, which no name of the module can be.
const KEYWORDS: [&str; 35] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

/// Returns true for a Python keyword.
pub(crate) fn is_keyword(name: &str) -> bool {
    KEYWORDS.contains(&name)
}

/// Returns `text` as a Python string literal in double quotes.
pub(crate) fn string(text: &str) -> String {
    let mut written = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => written.push_str("\\\""),
            '\\' => written.push_str("\\\\"),
            ' '..='~' => written.push(character),
            other => {
                let _ = write!(written, "\\u{:04x}", u32::from(other));
            }
        }
    }
    written.push('"');
    written
}

/// Returns `bytes` as a Python `bytes` literal, each byte outside printable ASCII escaped.
pub(crate) fn bytes(bytes: &[u8]) -> String {
    let mut written = String::from("b\"");
    for byte in bytes {
        match byte {
            b'"' => written.push_str("\\\""),
            b'\\' => written.push_str("\\\\"),
            b' '..=b'~' => written.push(char::from(*byte)),
            other => {
                let _ = write!(written, "\\x{other:02x}");
            }
        }
    }
    written.push('"');
    written
}

/// Returns `value` as a Python float literal, which reads back as the same value.
pub(crate) fn float(value: f64) -> String {
    if value.is_finite() {
        format!("{value:?}")
    } else if value.is_nan() {
        "float(\"nan\")".to_owned()
    } else if value > 0.0 {
        "float(\"inf\")".to_owned()
    } else {
        "float(\"-inf\")".to_owned()
    }
}

#[cfg(test)]
mod tests;
