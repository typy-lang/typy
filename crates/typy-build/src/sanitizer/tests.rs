//! Tests of `sanitizer`.

use super::Sanitizer;

#[test]
fn address_is_the_one_sanitizer_and_has_its_own_runtime() {
    assert_eq!(Sanitizer::parse("address"), Some(Sanitizer::Address));
    assert_eq!(Sanitizer::parse("thread"), None);
    assert_eq!(Sanitizer::Address.name(), "address");
    assert_eq!(Sanitizer::Address.runtime_directory(), "typy-asan");
}
