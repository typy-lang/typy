//! Tests of `derived`.

#[test]
fn a_dict_object_is_the_ninety_six_bytes_generated_code_places_attributes_after() {
    // The compiler's `DICT_PREFIX` places a derived class's attributes after this many bytes.
    assert_eq!(core::mem::size_of::<crate::dict::DictObject>(), 96);
}

#[test]
fn a_list_object_is_the_fifty_six_bytes_generated_code_places_attributes_after() {
    // The compiler's `LIST_PREFIX` places a derived class's attributes after this many bytes.
    assert_eq!(core::mem::size_of::<crate::list::ListObject>(), 56);
}
