//! Tests of Python literals and names.

use super::{bytes, float, is_keyword, string};

#[test]
fn a_keyword_is_told_from_a_name() {
    assert!(is_keyword("from"));
    assert!(is_keyword("None"));
    assert!(!is_keyword("print"));
    assert!(!is_keyword("match"));
}

#[test]
fn literals_escape_what_python_needs() {
    assert_eq!(string("a\"b\\c"), "\"a\\\"b\\\\c\"");
    assert_eq!(string("\u{e9}"), "\"\\u00e9\"");
    assert_eq!(bytes(b"a\"\\\n\xff"), "b\"a\\\"\\\\\\x0a\\xff\"");
    assert_eq!(float(2.5), "2.5");
    assert_eq!(float(1e300), "1e300");
    assert_eq!(float(f64::INFINITY), "float(\"inf\")");
    assert_eq!(float(f64::NEG_INFINITY), "float(\"-inf\")");
    assert_eq!(float(f64::NAN), "float(\"nan\")");
}
