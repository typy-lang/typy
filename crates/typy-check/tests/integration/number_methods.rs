//! The methods of `tuple`, `int` and `float` that LIB-37 gives.

use crate::common::messages;

#[test]
fn the_methods_of_numbers_and_fixed_tuples_are_accepted() {
    let source = "\
point = (1.5, 2.5)
print(point.count(1.5), point.index(2.5), (7).bit_length(), (7).bit_count())
print((7).to_bytes(2, byteorder='little', signed=True), (7).as_integer_ratio())
print(int.from_bytes(b'\\x01', 'big'), int.from_bytes(bytearray(b'\\x01')), int.from_bytes([1, 2]))
print((2.5).as_integer_ratio(), (2.5).is_integer())
";
    assert_eq!(messages(source), Vec::new());
}

#[test]
fn from_bytes_needs_bytes_and_a_tuple_of_two_types_has_no_count() {
    let cases = [
        ("print(int.from_bytes('ab'))\n", "E0404"),
        ("print(int.from_bytes())\n", "E0404"),
        ("print(int.from_bytes(2.5, 'big', signed=True))\n", "E0404"),
        ("print((1, 'a').count(1))\n", "E0412"),
        ("print((2.5).bit_length())\n", "E0412"),
    ];
    for (source, code) in cases {
        let found = messages(source);
        assert_eq!(found.len(), 1, "{source}: {found:?}");
        assert_eq!(found[0].0, code, "{source}: {found:?}");
    }
}

#[test]
fn tuples_without_one_item_type_and_other_names_keep_their_refusals() {
    for (source, code) in [
        ("print(int.from_bytes(['a']))\n", "E0404"),
        ("print(().count(1))\n", "E0412"),
        ("print((1, 2).total())\n", "E0412"),
    ] {
        let found = messages(source);
        assert_eq!(found.len(), 1, "{source}: {found:?}");
        assert_eq!(found[0].0, code, "{source}: {found:?}");
    }
}
