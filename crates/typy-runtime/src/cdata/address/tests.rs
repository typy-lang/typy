//! Tests of `byref` values, `cast`, `addressof`, `contents` assignment, checked writes and
//! string buffers.

use super::super::made::{PROGRAM_MODULE, array_class};
use super::super::tests::{
    ADDRESS, CHAR, DOUBLE, INT, TEXT, bytes_of, class, classes, drop_object, int_of, message, repr,
    truth,
};
use super::super::{
    CDataClass, POINTER, STRUCTURE, class_of, held_address, typy_rt_cdata_argument,
    typy_rt_cdata_contents, typy_rt_cdata_get_address, typy_rt_cdata_get_bytes,
    typy_rt_cdata_get_int, typy_rt_cdata_new, typy_rt_cdata_pointer, typy_rt_cdata_set_int,
};
use super::{
    typy_rt_cdata_copy_checked, typy_rt_cdata_pointer_to, typy_rt_cdata_set_contents,
    typy_rt_cdata_set_pointer_checked, typy_rt_ctypes_address_of, typy_rt_ctypes_byref,
    typy_rt_ctypes_cast, typy_rt_ctypes_cast_address, typy_rt_ctypes_cast_bytes,
    typy_rt_ctypes_string_buffer, typy_rt_ctypes_string_buffer_sized,
};
use crate::word::inline;

#[test]
fn byref_holds_the_address_moved_on_by_its_offset_and_keeps_the_object() {
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let number = typy_rt_cdata_new(&raw const INT);
        let reference = typy_rt_ctypes_byref(number, inline(2).unwrap());
        assert_eq!(typy_rt_cdata_argument(reference), (*number).address.add(2));
        assert_eq!((*number).header.reference_count, 2);
        assert!(truth(reference));
        let shown = repr(reference);
        assert!(
            shown.starts_with("<cparam 'P' (0x") && shown.ends_with(")>"),
            "{shown}"
        );
        assert_eq!(class_of(reference).type_object.name(), "CArgObject");
        assert_eq!(class_of(reference).type_object.module(), "_ctypes");
        let large = crate::int::value::Integer::from_i128(1 << 70).into_word();
        let unmoved = typy_rt_ctypes_byref(number, large);
        crate::refcount::typy_rt_int_decrement(large);
        assert_eq!(typy_rt_cdata_argument(unmoved), (*number).address);
        drop_object(unmoved);
        drop_object(reference);
        assert_eq!((*number).header.reference_count, 1);
        drop_object(number);
    }
}

#[test]
fn cast_reads_the_address_an_object_or_bytes_stands_for() {
    let classes = classes();
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let array = typy_rt_cdata_new(&raw const classes.array);
        let pointer = typy_rt_ctypes_cast(&raw const classes.pointer, array.cast());
        assert_eq!(held_address(pointer), (*array).address);
        drop_object(array);
        let first = typy_rt_cdata_contents(pointer).value;
        typy_rt_cdata_set_int(first, inline(4).unwrap());
        let again = typy_rt_ctypes_cast(&raw const ADDRESS, pointer.cast());
        assert_eq!(held_address(again), held_address(pointer));
        let address = int_of(typy_rt_cdata_get_address(again));
        assert_eq!(address, int_of(typy_rt_ctypes_address_of(first)));
        drop_object(first);
        drop_object(again);
        drop_object(pointer);
        let data = crate::bytes::from_slice(b"hey");
        let text = typy_rt_ctypes_cast_bytes(&raw const TEXT, data);
        crate::refcount::typy_rt_decrement(data.cast());
        assert_eq!(bytes_of(typy_rt_cdata_get_bytes(text)), b"hey");
        drop_object(text);
        let none = typy_rt_ctypes_cast(&raw const TEXT, core::ptr::null_mut());
        assert!(typy_rt_cdata_get_bytes(none).is_null());
        drop_object(none);
        let number = typy_rt_ctypes_cast_address(&raw const ADDRESS, inline(1234).unwrap());
        assert_eq!(int_of(typy_rt_cdata_get_address(number)), 1234);
        drop_object(number);
        let null = typy_rt_ctypes_cast_address(&raw const ADDRESS, 0);
        assert_eq!(typy_rt_cdata_get_address(null), 0);
        drop_object(null);
    }
}

#[test]
fn cast_of_a_structure_reads_its_buffer() {
    let point = class("Point", STRUCTURE, 0, 8);
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let structure = typy_rt_cdata_new(&raw const point);
        let address = typy_rt_ctypes_cast(&raw const ADDRESS, structure.cast());
        assert_eq!(held_address(address), (*structure).address);
        drop_object(address);
        drop_object(structure);
    }
}

#[test]
fn contents_assignment_points_the_pointer_at_the_object_and_keeps_it() {
    let classes = classes();
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let first = typy_rt_cdata_new(&raw const INT);
        let pointer = typy_rt_cdata_pointer(&raw const classes.pointer, first);
        drop_object(first);
        let second = typy_rt_cdata_new(&raw const INT);
        typy_rt_cdata_set_int(second, inline(9).unwrap());
        typy_rt_cdata_set_contents(pointer, second);
        drop_object(second);
        let read = typy_rt_cdata_contents(pointer).value;
        assert_eq!(int_of(typy_rt_cdata_get_int(read)), 9);
        drop_object(read);
        drop_object(pointer);
    }
}

#[test]
fn a_pointer_to_an_object_of_a_class_made_while_running_is_of_a_class_made_then() {
    let made = array_class(&INT, inline(9).unwrap(), PROGRAM_MODULE).unwrap();
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let array = typy_rt_cdata_new(made);
        let pointer = typy_rt_cdata_pointer_to(array);
        let class = class_of(pointer);
        assert_eq!(class.kind, POINTER);
        assert!(core::ptr::eq(class.item, made));
        assert_eq!(held_address(pointer), (*array).address);
        drop_object(pointer);
        drop_object(array);
    }
}

#[test]
fn a_write_checks_the_shape_of_the_class_it_writes() {
    let classes = classes();
    let same_shape = CDataClass {
        item: &raw const INT,
        length: 3,
        ..class("c_int_Array_3", super::super::ARRAY, 0, 12)
    };
    let longer = array_class(&INT, inline(4).unwrap(), PROGRAM_MODULE).unwrap();
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let destination = typy_rt_cdata_new(&raw const classes.array);
        let source = typy_rt_cdata_new(&raw const same_shape);
        assert!(typy_rt_cdata_copy_checked(destination, source).is_null());
        let other = typy_rt_cdata_new(longer);
        assert_eq!(
            message(typy_rt_cdata_copy_checked(destination, other)),
            "incompatible types, c_int_Array_4 instance instead of c_int_Array_3 instance"
        );
        let holder = typy_rt_cdata_new(&raw const classes.pointer);
        assert!(typy_rt_cdata_set_pointer_checked(holder, core::ptr::null_mut()).is_null());
        let to_double = CDataClass {
            item: &raw const DOUBLE,
            ..class("LP_c_double", POINTER, 0, 8)
        };
        let wrong = typy_rt_cdata_new(&raw const to_double);
        assert_eq!(
            message(typy_rt_cdata_set_pointer_checked(holder, wrong)),
            "incompatible types, LP_c_double instance instead of LP_c_int instance"
        );
        let scalar = CDataClass {
            length: 0,
            ..class("LP_c_int", POINTER, 0, 8)
        };
        let bare = typy_rt_cdata_new(&raw const scalar);
        assert!(
            message(typy_rt_cdata_set_pointer_checked(holder, bare)).starts_with("incompatible")
        );
        for object in [destination, source, other, holder, wrong, bare] {
            drop_object(object);
        }
    }
}

#[test]
fn structures_are_of_one_shape_when_they_are_one_declaration() {
    let point = class("Point", STRUCTURE, 0, 8);
    let again = class("Point", STRUCTURE, 0, 8);
    let other = class("Other", STRUCTURE, 0, 8);
    let module = CDataClass {
        type_object: super::super::class_type("Point", "shapes"),
        ..class("Point", STRUCTURE, 0, 8)
    };
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let first = typy_rt_cdata_new(&raw const point);
        let second = typy_rt_cdata_new(&raw const again);
        let third = typy_rt_cdata_new(&raw const other);
        let fourth = typy_rt_cdata_new(&raw const module);
        assert!(typy_rt_cdata_copy_checked(first, second).is_null());
        assert!(message(typy_rt_cdata_copy_checked(first, third)).starts_with("incompatible"));
        assert!(message(typy_rt_cdata_copy_checked(first, fourth)).starts_with("incompatible"));
        for object in [first, second, third, fourth] {
            drop_object(object);
        }
    }
}

#[test]
fn create_string_buffer_sizes_the_array_from_its_arguments() {
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let sized = typy_rt_ctypes_string_buffer_sized(&raw const CHAR, inline(3).unwrap()).value;
        assert_eq!(class_of(sized).length, 3);
        assert_eq!(class_of(sized).type_object.module(), "ctypes");
        drop_object(sized);
        let refused = typy_rt_ctypes_string_buffer_sized(&raw const CHAR, inline(-1).unwrap());
        assert!(refused.value.is_null());
        assert_eq!(
            message(refused.exception),
            "Array length must be >= 0, not -1"
        );
        let init = crate::bytes::from_slice(b"hi");
        let fitted = typy_rt_ctypes_string_buffer(&raw const CHAR, init, 0).value;
        assert_eq!(class_of(fitted).length, 3);
        assert_eq!(
            bytes_of(super::super::text::typy_rt_cdata_chars_raw(fitted)),
            b"hi\0"
        );
        drop_object(fitted);
        let wide = typy_rt_ctypes_string_buffer(&raw const CHAR, init, inline(5).unwrap()).value;
        assert_eq!(class_of(wide).length, 5);
        drop_object(wide);
        let short = typy_rt_ctypes_string_buffer(&raw const CHAR, init, inline(1).unwrap());
        assert_eq!(message(short.exception), "byte string too long");
        let negative = typy_rt_ctypes_string_buffer(&raw const CHAR, init, inline(-3).unwrap());
        assert_eq!(
            message(negative.exception),
            "Array length must be >= 0, not -3"
        );
        crate::refcount::typy_rt_decrement(init.cast());
    }
}

#[test]
fn an_object_of_a_derived_structure_is_written_where_its_base_is() {
    let base = CDataClass {
        type_object: super::super::class_type("Point", "__main__"),
        ..class("Point", STRUCTURE, 0, 8)
    };
    let derived = CDataClass {
        type_object: super::super::class_type("Point3", "__main__"),
        item: &raw const base,
        ..class("Point3", STRUCTURE, 0, 16)
    };
    let other = CDataClass {
        type_object: super::super::class_type("Other", "__main__"),
        ..class("Other", STRUCTURE, 0, 16)
    };
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let destination = typy_rt_cdata_new(&raw const base);
        let source = typy_rt_cdata_new(&raw const derived);
        typy_rt_cdata_set_int(source, crate::word::inline(7).unwrap());
        assert!(typy_rt_cdata_copy_checked(destination, source).is_null());
        assert_eq!(int_of(typy_rt_cdata_get_int(destination)), 7);
        let unrelated = typy_rt_cdata_new(&raw const other);
        assert_eq!(
            message(typy_rt_cdata_copy_checked(destination, unrelated)),
            "incompatible types, Other instance instead of Point instance"
        );
        assert!(
            message(typy_rt_cdata_copy_checked(source, destination)).starts_with("incompatible")
        );
        for object in [destination, source, unrelated] {
            drop_object(object);
        }
    }
}

#[test]
fn classes_of_another_kind_length_type_or_item_are_of_another_shape() {
    let classes = classes();
    let longer = CDataClass {
        item: &raw const INT,
        length: 4,
        ..class("c_int_Array_4", super::super::ARRAY, 0, 12)
    };
    let doubles = CDataClass {
        item: &raw const DOUBLE,
        length: 3,
        ..class("c_double_Array_3", super::super::ARRAY, 0, 12)
    };
    let point = class("Point", STRUCTURE, 0, 12);
    let to_int = CDataClass {
        item: &raw const INT,
        ..class("LP_c_int", POINTER, 0, 8)
    };
    assert!(!super::same_shape(&classes.array, &classes.pointer));
    assert!(!super::same_shape(&classes.array, &longer));
    assert!(!super::same_shape(&classes.array, &doubles));
    assert!(!super::same_shape(&INT, &super::super::tests::ULONG));
    assert!(!super::same_shape(&point, &classes.array));
    assert!(super::same_shape(&classes.pointer, &to_int));
    // SAFETY: each object is made, used and dropped here.
    unsafe {
        let holder = typy_rt_cdata_new(&raw const classes.pointer);
        let alike = typy_rt_cdata_new(&raw const to_int);
        assert!(typy_rt_cdata_set_pointer_checked(holder, alike).is_null());
        drop_object(alike);
        drop_object(holder);
    }
}
