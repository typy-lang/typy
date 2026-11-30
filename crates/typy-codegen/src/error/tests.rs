//! Tests of `error`.

use super::CodegenError;

#[test]
fn errors_show_their_message() {
    assert_eq!(CodegenError("x".to_owned()).to_string(), "x");
}

#[test]
fn an_error_of_debug_information_says_so() {
    let error = CodegenError::from(inkwell::error::Error::EmptyNameError);
    assert!(error.0.starts_with("LLVM debug information: "), "{error}");
}
