//! Tests of copies of iterators: each kind at its position, and the type of an exhausted one.
#![allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, aligned for every type, and starts with its header"
)]

use super::super::reversed::typy_rt_iterator_reversed;
use super::super::{
    IteratorObject, typy_rt_any_iterator, typy_rt_iterable_iterator, typy_rt_iterator_advance,
    typy_rt_iterator_item, zip_many::typy_rt_zip_many,
};
use crate::header::ObjectHeader;
use crate::list::{ItemKind, ListObject, new_list, typy_rt_list_append};
use crate::refcount::typy_rt_decrement;
use crate::word::inline;

fn word(value: i64) -> u64 {
    inline(value).unwrap().cast_unsigned()
}

fn ints(values: &[i64]) -> *mut ListObject {
    let list = new_list(ItemKind::Int, 0);
    for value in values {
        // SAFETY: the list is live, and an inline word holds no reference.
        unsafe { typy_rt_list_append(list, word(*value)) };
    }
    list
}

/// Returns the next item of `iterator`, or `None` at its end.
fn next(iterator: *mut IteratorObject) -> Option<u64> {
    // SAFETY: each test passes a live iterator.
    unsafe {
        typy_rt_iterator_advance(iterator, inline(0).unwrap())
            .value
            .then(|| typy_rt_iterator_item(iterator))
    }
}

fn copied(iterator: *mut IteratorObject, deep: bool) -> *mut IteratorObject {
    // SAFETY: each test passes a live iterator.
    let made = unsafe {
        if deep {
            crate::copy::typy_rt_system_deepcopy(iterator.cast(), core::ptr::null_mut())
        } else {
            crate::copy::typy_rt_system_copy(iterator.cast())
        }
    };
    assert!(made.exception.is_null());
    made.value.cast()
}

fn name(iterator: *mut IteratorObject) -> &'static str {
    // SAFETY: each test passes a live iterator.
    unsafe { super::super::type_of(iterator) }.name()
}

fn release(objects: &[*mut IteratorObject]) {
    for object in objects {
        // SAFETY: each test gives up its own references.
        unsafe { typy_rt_decrement(object.cast()) };
    }
}

#[test]
fn an_exhausted_iterator_copies_to_an_empty_one_of_cpython_s_type() {
    let text = crate::string::from_str("ab").cast::<ObjectHeader>();
    let numbers = ints(&[1]);
    // SAFETY: each source is live; each iterator holds it until it ends.
    unsafe {
        let range = crate::range::object::typy_rt_range_new(
            inline(0).unwrap(),
            inline(1).unwrap(),
            inline(1).unwrap(),
        )
        .value
        .cast::<ObjectHeader>();
        let cases = [
            (text, "str_ascii_iterator"),
            (numbers.cast(), "list_iterator"),
            (range, "range_iterator"),
        ];
        for (source, expected) in cases {
            let iterator = typy_rt_iterable_iterator(source, core::ptr::null()).value;
            while next(iterator).is_some() {}
            let made = copied(iterator, false);
            assert_eq!(name(made), expected);
            assert_eq!(next(made), None);
            release(&[made, iterator]);
        }
        typy_rt_decrement(range);
    }
    // SAFETY: the test gives up its references.
    unsafe {
        typy_rt_decrement(text);
        typy_rt_decrement(numbers.cast());
    }
}

#[test]
fn an_exhausted_reversed_tuple_copies_as_cpython_s_reversed_refuses_it() {
    let numbers = ints(&[1]);
    // SAFETY: the list is live and sealed before anything holds it.
    unsafe {
        crate::list::typy_rt_tuple_seal(numbers);
        let iterator = typy_rt_iterator_reversed(numbers.cast(), core::ptr::null());
        while next(iterator).is_some() {}
        let made = crate::copy::typy_rt_system_copy(iterator.cast());
        assert!(made.value.is_null());
        typy_rt_decrement(made.exception.cast());
        release(&[iterator]);
        typy_rt_decrement(numbers.cast());
    }
}

#[test]
fn a_reversed_list_iterator_copies_at_its_position() {
    let numbers = ints(&[1, 2, 3]);
    // SAFETY: the list is live; the iterator holds it.
    unsafe {
        let iterator = typy_rt_iterator_reversed(numbers.cast(), core::ptr::null());
        assert_eq!(next(iterator), Some(word(3)));
        let made = copied(iterator, true);
        assert_eq!(next(made), Some(word(2)));
        release(&[made, iterator]);
        typy_rt_decrement(numbers.cast());
    }
}

#[test]
fn a_dict_iterator_copies_to_a_list_iterator_over_the_entries_it_has_left() {
    let open = crate::list::ItemType::from(ItemKind::Int);
    let dict = crate::dict::new_dict(open, open, 0);
    // SAFETY: the dict is live, and inline words hold no reference.
    unsafe {
        for value in [1, 2] {
            let key = word(value);
            crate::dict::insert(
                dict,
                key,
                crate::hash::int(key.cast_signed()),
                word(value * 10),
            );
        }
        for kind in [5, 6] {
            let iterator = super::super::typy_rt_iterator_new(
                dict.cast(),
                inline(kind).unwrap(),
                core::ptr::null(),
            );
            assert!(next(iterator).is_some());
            let made = copied(iterator, true);
            assert_eq!(name(made), "list_iterator");
            let expected = if kind == 5 { word(2) } else { word(20) };
            assert_eq!(next(made), Some(expected));
            assert_eq!(next(made), None);
            release(&[made, iterator]);
        }
        let reversed = typy_rt_iterator_reversed(dict.cast(), core::ptr::null());
        assert_eq!(next(reversed), Some(word(2)));
        let made = copied(reversed, false);
        assert_eq!(next(made), Some(word(1)));
        release(&[made, reversed]);
        typy_rt_decrement(dict.cast());
    }
}

#[test]
fn an_iterator_of_an_any_value_copies_the_iterator_it_wraps() {
    let numbers = ints(&[1, 2]);
    // SAFETY: the list is live; the iterators hold it.
    unsafe {
        let iterator = typy_rt_any_iterator(numbers.cast()).value;
        assert!(next(iterator).is_some());
        for deep in [false, true] {
            let made = copied(iterator, deep);
            assert_eq!(name(made), "list_iterator");
            assert!(next(made).is_some());
            release(&[made]);
        }
        while next(iterator).is_some() {}
        let made = copied(iterator, false);
        assert_eq!(next(made), None);
        release(&[made, iterator]);
        typy_rt_decrement(numbers.cast());
    }
}

#[test]
fn a_zip_copies_over_the_same_iterators_and_a_deep_one_over_their_copies() {
    let first = ints(&[1]);
    let iterables = new_list(ItemKind::Object, 0);
    // SAFETY: the lists are live; the zip holds iterators over them.
    unsafe {
        typy_rt_list_append(iterables, first.expose_provenance() as u64);
        let zip = typy_rt_zip_many(iterables, inline(0).unwrap(), 0, false).value;
        let shallow = copied(zip, false);
        assert_eq!(name(shallow), "zip");
        assert!(core::ptr::eq((*shallow).source, (*zip).source));
        let deeper = copied(zip, true);
        assert!(!core::ptr::eq((*deeper).source, (*zip).source));
        release(&[shallow, deeper, zip]);
        typy_rt_decrement(iterables.cast());
        typy_rt_decrement(first.cast());
    }
}

#[test]
fn an_iterator_of_a_file_cannot_be_copied() {
    let file = Box::leak(Box::new(ObjectHeader {
        reference_count: crate::header::IMMORTAL,
        type_id: crate::header::TEXT_FILE_TYPE_ID,
    }));
    // SAFETY: the file stands for one and is immortal; the copy reads only the kind.
    unsafe {
        let iterator = super::super::made(
            file,
            super::super::IteratorKind::TextFile,
            (0, 0),
            core::ptr::null(),
        );
        let made = crate::copy::typy_rt_system_copy(iterator.cast());
        assert!(made.value.is_null());
        let text = crate::exception::typy_rt_exception_str(made.exception.cast()).value;
        let written: String = (0..crate::string::length(text))
            .map(|index| char::from_u32(crate::string::code_point(text, index)).unwrap())
            .collect();
        assert_eq!(written, "cannot pickle 'TextIOWrapper' instances");
        typy_rt_decrement(text.cast());
        typy_rt_decrement(made.exception.cast());
        release(&[iterator]);
    }
}

#[test]
fn an_iterator_of_an_instance_copies_the_instance() {
    unsafe extern "C" fn never(_: *mut ObjectHeader, _: *mut u64) -> *mut crate::ExceptionObject {
        core::ptr::null_mut()
    }
    let fields = Box::leak(Box::new([crate::tuple::Field::plain(ItemKind::Object, 0)]));
    let layout = Box::leak(Box::new(crate::tuple::TupleType {
        size: 8,
        length: 1,
        fields: fields.as_ptr(),
    }));
    let mut class =
        crate::type_object::TypeObject::new("Steps", &raw const crate::type_object::OBJECT);
    class.fields = layout;
    class.next = Some(never);
    let class: &'static crate::type_object::TypeObject = Box::leak(Box::new(class));
    let held = ints(&[1]);
    // SAFETY: the class has a descriptor and a `next` entry; the wrapper takes the instance.
    unsafe {
        let instance = crate::instance::typy_rt_instance_new(class).cast::<ObjectHeader>();
        crate::refcount::typy_rt_increment(held.cast());
        instance
            .cast::<crate::instance::InstanceObject>()
            .add(1)
            .cast::<u64>()
            .write(held.expose_provenance() as u64);
        let iterator = super::super::instance::wrap(instance);
        for deep in [false, true] {
            let made = copied(iterator, deep);
            assert!(!core::ptr::eq((*made).source, (*iterator).source));
            assert!(core::ptr::eq(
                crate::type_object::type_of((*made).source),
                class
            ));
            release(&[made]);
        }
        release(&[iterator]);
        typy_rt_decrement(held.cast());
    }
}
