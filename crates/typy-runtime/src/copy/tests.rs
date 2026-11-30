//! Tests of `copy`: shallow and deep copies of each kind of object, the memo, cycles and the
//! objects that cannot be copied.
#![allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, aligned for every type, and starts with its header"
)]

use super::{typy_rt_system_copy, typy_rt_system_deepcopy};
use crate::dict::DictObject;
use crate::header::{ObjectHeader, TUPLE_TYPE_ID};
use crate::list::{ItemKind, ItemType, ListObject, OPEN_ITEMS, new_list, typy_rt_list_append};
use crate::refcount::typy_rt_decrement;
use crate::tuple::{Field, TupleType};
use crate::type_object::{OBJECT, TypeObject, type_of};
use crate::word::inline;

fn word(value: i64) -> u64 {
    inline(value).unwrap().cast_unsigned()
}

fn address(object: *const impl Sized) -> u64 {
    object.expose_provenance() as u64
}

fn object_at(item: u64) -> *mut ObjectHeader {
    core::ptr::with_exposed_provenance_mut(usize::try_from(item).unwrap())
}

/// Returns a list of `ints`.
fn ints(values: &[i64]) -> *mut ListObject {
    let list = new_list(ItemKind::Int, 0);
    for value in values {
        // SAFETY: the list is live, and an inline word holds no reference.
        unsafe { typy_rt_list_append(list, word(*value)) };
    }
    list
}

/// Returns a list of the objects `items`, each with a reference of the list's own.
fn objects(items: &[*mut ObjectHeader]) -> *mut ListObject {
    let list = new_list(ItemKind::Object, 0);
    for item in items {
        // SAFETY: the list is live, and so is each object.
        unsafe { typy_rt_list_append(list, address(*item)) };
    }
    list
}

fn copy(object: *mut ObjectHeader) -> *mut ObjectHeader {
    // SAFETY: the object is live.
    let made = unsafe { typy_rt_system_copy(object) };
    assert!(made.exception.is_null());
    made.value
}

fn deep(object: *mut ObjectHeader, memo: *mut DictObject) -> *mut ObjectHeader {
    // SAFETY: the object is live, and the memo null or a live `dict[int, Any]`.
    let made = unsafe { typy_rt_system_deepcopy(object, memo) };
    assert!(made.exception.is_null());
    made.value
}

fn item(list: *mut ObjectHeader, index: usize) -> u64 {
    // SAFETY: each test reads an index below the list's length.
    unsafe { (*list.cast::<ListObject>()).item(index) }
}

fn count(object: *mut ObjectHeader) -> u32 {
    // SAFETY: each test passes a live object.
    unsafe { (*object).reference_count }
}

fn release(objects: &[*mut ObjectHeader]) {
    for object in objects {
        // SAFETY: each test gives up its own references.
        unsafe { typy_rt_decrement(*object) };
    }
}

fn message(exception: *mut crate::ExceptionObject) -> String {
    // SAFETY: the exception is live; its text is a new string.
    unsafe {
        let text = crate::exception::typy_rt_exception_str(exception.cast()).value;
        let string = (0..crate::string::length(text))
            .map(|index| char::from_u32(crate::string::code_point(text, index)).unwrap())
            .collect();
        typy_rt_decrement(text.cast());
        typy_rt_decrement(exception.cast());
        string
    }
}

#[test]
fn a_string_is_its_own_copy_and_its_own_deep_copy() {
    let text = crate::string::from_str("text").cast::<ObjectHeader>();
    let shallow = copy(text);
    let deeper = deep(text, core::ptr::null_mut());
    assert!(core::ptr::eq(shallow, text) && core::ptr::eq(deeper, text));
    assert_eq!(count(text), 3);
    release(&[shallow, deeper, text]);
}

#[test]
fn a_copy_of_a_list_is_a_new_list_of_the_same_items() {
    let inner = ints(&[1]).cast::<ObjectHeader>();
    let list = objects(&[inner]).cast::<ObjectHeader>();
    let shallow = copy(list);
    assert!(!core::ptr::eq(shallow, list));
    assert_eq!(item(shallow, 0), address(inner));
    assert_eq!(count(inner), 3);
    release(&[shallow, list, inner]);
}

#[test]
fn a_deep_copy_of_a_list_copies_its_lists_and_keeps_shared_ones_shared() {
    let inner = ints(&[1, 2]).cast::<ObjectHeader>();
    let list = objects(&[inner, inner]).cast::<ObjectHeader>();
    let deeper = deep(list, core::ptr::null_mut());
    let (first, second) = (item(deeper, 0), item(deeper, 1));
    assert_ne!(first, address(inner));
    assert_eq!(first, second);
    assert_eq!(item(object_at(first), 1), word(2));
    // The copy's two items are one list, held twice; the memo was released.
    assert_eq!(count(object_at(first)), 2);
    assert_eq!(count(inner), 3);
    release(&[deeper, list, inner]);
}

#[test]
fn a_deep_copy_of_a_list_that_holds_itself_holds_itself() {
    let list = new_list(ItemKind::Object, 0);
    // SAFETY: the list is live, and it takes a reference to itself.
    unsafe { typy_rt_list_append(list, address(list)) };
    let deeper = deep(list.cast(), core::ptr::null_mut());
    assert_eq!(item(deeper, 0), address(deeper));
    // Each list holds itself, so each is left with the reference it holds; breaking the cycle
    // frees it.
    for cycle in [deeper, list.cast()] {
        // SAFETY: the list is live and holds one item, itself.
        unsafe {
            (*cycle.cast::<ListObject>()).length = 0;
            typy_rt_decrement(cycle);
            typy_rt_decrement(cycle);
        }
    }
}

/// Returns the layout of a pair of an `int` and an object.
fn pair_layout() -> &'static TupleType {
    let fields = Box::leak(Box::new([
        Field::plain(ItemKind::Int, 0),
        Field::plain(ItemKind::Object, 8),
    ]));
    Box::leak(Box::new(TupleType {
        size: 16,
        length: 2,
        fields: fields.as_ptr(),
    }))
}

#[test]
fn a_deep_copy_of_tuples_held_by_value_copies_the_objects_they_hold() {
    let layout = pair_layout();
    let inner = ints(&[7]).cast::<ObjectHeader>();
    let list = new_list(ItemType::tuple(layout), 0);
    let pair = [word(1), address(inner)];
    // SAFETY: the list is live, and the pair is a live tuple of its layout.
    unsafe { typy_rt_list_append(list, address(pair.as_ptr())) };
    let deeper = deep(list.cast(), core::ptr::null_mut());
    // SAFETY: the copy holds one pair, at its first slot.
    let copied = unsafe { core::slice::from_raw_parts((*deeper.cast::<ListObject>()).items, 2) };
    assert_eq!(copied[0], word(1));
    assert_ne!(copied[1], address(inner));
    assert_eq!(item(object_at(copied[1]), 0), word(7));
    release(&[deeper, list.cast(), inner]);
}

#[test]
fn a_tuple_of_atomic_items_is_its_own_deep_copy_and_one_of_a_list_is_new() {
    let atomic = ints(&[1, 2]);
    // SAFETY: the list is live and nothing else holds it.
    unsafe { crate::list::typy_rt_tuple_seal(atomic) };
    let same = deep(atomic.cast(), core::ptr::null_mut());
    assert!(core::ptr::eq(same, atomic.cast()));
    let inner = ints(&[3]).cast::<ObjectHeader>();
    let holder = objects(&[inner]);
    // SAFETY: as above.
    unsafe { crate::list::typy_rt_tuple_seal(holder) };
    let made = deep(holder.cast(), core::ptr::null_mut());
    assert!(!core::ptr::eq(made, holder.cast()));
    // SAFETY: the copy is live.
    assert_eq!(unsafe { (*made).type_id }, TUPLE_TYPE_ID);
    assert_ne!(item(made, 0), address(inner));
    release(&[same, atomic.cast(), made, holder.cast(), inner]);
}

#[test]
fn a_deep_copy_notes_each_copy_and_keeps_the_originals_in_the_memo() {
    let memo = super::memo::new();
    let inner = ints(&[1]).cast::<ObjectHeader>();
    let list = objects(&[inner]).cast::<ObjectHeader>();
    let deeper = deep(list, memo);
    // SAFETY: the memo is live.
    unsafe {
        assert_eq!((*memo).used, 3);
        assert_eq!(super::memo::find(memo, list), Some(deeper));
        assert_eq!(
            super::memo::find(memo, inner),
            Some(object_at(item(deeper, 0)))
        );
        // A second copy through the memo is the first.
        let again = deep(list, memo);
        assert!(core::ptr::eq(again, deeper));
        release(&[again]);
    }
    release(&[memo.cast(), deeper, list, inner]);
}

/// Returns a class `Box` whose instances hold one object and one `int`.
fn class() -> &'static TypeObject {
    let fields = Box::leak(Box::new([
        Field::plain(ItemKind::Object, 0),
        Field::plain(ItemKind::Int, 8),
    ]));
    let layout = Box::leak(Box::new(TupleType {
        size: 16,
        length: 2,
        fields: fields.as_ptr(),
    }));
    let mut class = TypeObject::new("Box", &raw const OBJECT);
    class.fields = layout;
    Box::leak(Box::new(class))
}

/// Returns an instance of `class` holding `held` and the `int` 5.
fn instance(class: &'static TypeObject, held: *mut ObjectHeader) -> *mut ObjectHeader {
    // SAFETY: the class has a descriptor; the instance takes a reference to `held`.
    unsafe {
        let instance = crate::instance::typy_rt_instance_new(class);
        let attributes = instance.add(1).cast::<u64>();
        crate::refcount::typy_rt_increment(held);
        attributes.write(address(held));
        attributes.add(1).write(word(5));
        instance.cast()
    }
}

fn attribute(instance: *mut ObjectHeader, index: usize) -> u64 {
    // SAFETY: each test reads an attribute of an instance of `class`.
    unsafe {
        instance
            .cast::<crate::instance::InstanceObject>()
            .add(1)
            .cast::<u64>()
            .add(index)
            .read()
    }
}

#[test]
fn a_copy_of_an_instance_is_of_its_class_with_its_attributes() {
    let class = class();
    let held = ints(&[1]).cast::<ObjectHeader>();
    let original = instance(class, held);
    let shallow = copy(original);
    let deeper = deep(original, core::ptr::null_mut());
    // SAFETY: the copies are live.
    unsafe {
        assert!(core::ptr::eq(type_of(shallow), class));
        assert!(core::ptr::eq(type_of(deeper), class));
    }
    assert_eq!(attribute(shallow, 0), address(held));
    assert_eq!(attribute(shallow, 1), word(5));
    assert_ne!(attribute(deeper, 0), address(held));
    assert_eq!(item(object_at(attribute(deeper, 0)), 0), word(1));
    release(&[shallow, deeper, original, held]);
}

#[test]
fn a_deep_copy_of_an_instance_that_holds_itself_holds_its_copy() {
    let class = class();
    let placeholder = ints(&[]).cast::<ObjectHeader>();
    let original = instance(class, placeholder);
    // SAFETY: the instance is live; it gives up the placeholder and holds itself.
    unsafe {
        let attributes = original.cast::<crate::instance::InstanceObject>().add(1);
        attributes.cast::<u64>().write(address(original));
        crate::refcount::typy_rt_increment(original);
        typy_rt_decrement(placeholder);
    }
    let deeper = deep(original, core::ptr::null_mut());
    assert_eq!(attribute(deeper, 0), address(deeper));
    for cycle in [deeper, original] {
        // SAFETY: the instance holds itself once; writing over the attribute breaks the cycle.
        unsafe {
            let attributes = cycle.cast::<crate::instance::InstanceObject>().add(1);
            attributes.cast::<u64>().write(0);
            typy_rt_decrement(cycle);
            typy_rt_decrement(cycle);
        }
    }
    release(&[placeholder]);
}

#[test]
fn a_class_copy_slot_gives_the_copy() {
    unsafe extern "C" fn same(object: *mut ObjectHeader) -> crate::Raising<*mut ObjectHeader> {
        // SAFETY: the copier passes a live object.
        unsafe { crate::refcount::typy_rt_increment(object) };
        crate::Raising::ok(object)
    }
    unsafe extern "C" fn same_deep(
        object: *mut ObjectHeader,
        memo: *mut DictObject,
    ) -> crate::Raising<*mut ObjectHeader> {
        assert!(!memo.is_null());
        // SAFETY: as above.
        unsafe { same(object) }
    }
    let mut class = TypeObject::new("Own", &raw const OBJECT);
    class.fields = class_fields();
    class.copy = Some(same);
    class.deep_copy = Some(same_deep);
    let class: &'static TypeObject = Box::leak(Box::new(class));
    let held = ints(&[]).cast::<ObjectHeader>();
    let original = instance(class, held);
    let shallow = copy(original);
    let deeper = deep(original, core::ptr::null_mut());
    assert!(core::ptr::eq(shallow, original) && core::ptr::eq(deeper, original));
    release(&[shallow, deeper, original, held]);
}

fn class_fields() -> &'static TupleType {
    // SAFETY: `class` gives a class with a descriptor.
    unsafe { &*class().fields }
}

#[test]
fn a_dict_view_cannot_be_copied() {
    let dict = crate::dict::new_dict(
        ItemType::from(ItemKind::Int),
        ItemType::from(ItemKind::Int),
        0,
    );
    // SAFETY: the dict is live; the view holds it.
    unsafe {
        let view = crate::dict::typy_rt_dict_view(dict, inline(0).unwrap()).cast::<ObjectHeader>();
        let made = typy_rt_system_copy(view);
        assert_eq!(message(made.exception), "cannot pickle 'dict_keys' object");
        let made = typy_rt_system_deepcopy(view, core::ptr::null_mut());
        assert_eq!(message(made.exception), "cannot pickle 'dict_keys' object");
        release(&[view, dict.cast()]);
    }
}

#[test]
fn a_deep_copy_of_a_dict_copies_its_values_and_keeps_its_keys() {
    let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
    let dict = crate::dict::new_dict(ItemType::from(ItemKind::Int), open, 0);
    let value = ints(&[4]).cast::<ObjectHeader>();
    // SAFETY: the dict is live, and an inline key needs no reference.
    unsafe {
        let key = word(1);
        crate::dict::insert(
            dict,
            key,
            crate::hash::int(key.cast_signed()),
            address(value),
        );
    }
    let deeper = deep(dict.cast(), core::ptr::null_mut()).cast::<DictObject>();
    // SAFETY: the copy is live and holds one entry.
    unsafe {
        assert_eq!((*deeper).used, 1);
        assert_eq!((*deeper).key(0), word(1));
        let copied = object_at((*deeper).value(0));
        assert!(!core::ptr::eq(copied, value));
        assert_eq!(item(copied, 0), word(4));
    }
    release(&[deeper.cast(), dict.cast(), value]);
}

#[test]
fn a_deep_copy_of_a_set_is_a_new_set_of_its_items() {
    let set = crate::set::new_set(ItemType::from(ItemKind::Int));
    // SAFETY: the set is live, and an inline item needs no reference.
    unsafe {
        for value in [1, 2, 3] {
            let item = word(value);
            crate::set::add(set, item, crate::hash::int(item.cast_signed()));
        }
    }
    let deeper = deep(set.cast(), core::ptr::null_mut()).cast::<crate::set::SetObject>();
    assert!(!core::ptr::eq(deeper, set));
    // SAFETY: both sets are live.
    unsafe {
        assert_eq!((*deeper).used, 3);
        assert!(crate::set::typy_rt_set_compare(
            deeper,
            set,
            word(0).cast_signed()
        ));
    }
    release(&[deeper.cast(), set.cast()]);
}

#[test]
fn a_copy_of_a_list_iterator_goes_on_from_its_position() {
    let list = ints(&[1, 2, 3]).cast::<ObjectHeader>();
    // SAFETY: the list is live; the iterator holds it.
    unsafe {
        let iterator = crate::iterator::typy_rt_iterable_iterator(list, core::ptr::null()).value;
        assert!(crate::iterator::typy_rt_iterator_advance(iterator, word(0).cast_signed()).value);
        let shallow = copy(iterator.cast());
        let deeper = deep(iterator.cast(), core::ptr::null_mut());
        for made in [shallow, deeper] {
            let made = made.cast::<crate::iterator::IteratorObject>();
            assert!(crate::iterator::typy_rt_iterator_advance(made, word(0).cast_signed()).value);
            assert_eq!(crate::iterator::typy_rt_iterator_item(made), word(2));
        }
        assert_eq!(type_of(shallow).name(), "list_iterator");
        release(&[shallow, deeper, iterator.cast(), list]);
    }
}

#[test]
fn a_copy_of_an_exhausted_bytes_iterator_is_an_empty_tuple_iterator() {
    let bytes = crate::bytes::from_slice(b"a").cast::<ObjectHeader>();
    // SAFETY: the bytes are live; the iterator holds them until it ends.
    unsafe {
        let iterator = crate::iterator::typy_rt_iterable_iterator(bytes, core::ptr::null()).value;
        while crate::iterator::typy_rt_iterator_advance(iterator, word(0).cast_signed()).value {}
        let made = copy(iterator.cast());
        assert_eq!(type_of(made).name(), "tuple_iterator");
        let made = made.cast::<crate::iterator::IteratorObject>();
        assert!(!crate::iterator::typy_rt_iterator_advance(made, word(0).cast_signed()).value);
        release(&[made.cast(), iterator.cast(), bytes]);
    }
}

#[test]
fn a_copy_of_a_set_iterator_lists_the_items_left() {
    let set = crate::set::new_set(ItemType::from(ItemKind::Int));
    // SAFETY: the set is live; the iterator holds it.
    unsafe {
        for value in [1, 2] {
            let item = word(value);
            crate::set::add(set, item, crate::hash::int(item.cast_signed()));
        }
        let iterator =
            crate::iterator::typy_rt_iterable_iterator(set.cast(), core::ptr::null()).value;
        assert!(crate::iterator::typy_rt_iterator_advance(iterator, word(0).cast_signed()).value);
        let made = copy(iterator.cast());
        assert_eq!(type_of(made).name(), "list_iterator");
        let made = made.cast::<crate::iterator::IteratorObject>();
        assert!(crate::iterator::typy_rt_iterator_advance(made, word(0).cast_signed()).value);
        assert_eq!(crate::iterator::typy_rt_iterator_item(made), word(2));
        assert!(!crate::iterator::typy_rt_iterator_advance(made, word(0).cast_signed()).value);
        release(&[made.cast(), iterator.cast(), set.cast()]);
    }
}

/// Returns an immortal object of `type_id`, which no test frees, standing for an object the
/// copy reads only the type of.
fn standing_for(type_id: u32) -> *mut ObjectHeader {
    Box::leak(Box::new(ObjectHeader {
        reference_count: crate::header::IMMORTAL,
        type_id,
    }))
}

#[test]
fn each_object_cpython_cannot_copy_raises_its_error() {
    use crate::header::{
        GENERATOR_TYPE_ID, MODULE_TYPE_ID, TEXT_FILE_TYPE_ID, TRACEBACK_TYPE_ID,
        VERSION_INFO_TYPE_ID,
    };
    let cases = [
        (GENERATOR_TYPE_ID, "cannot pickle 'generator' object"),
        (MODULE_TYPE_ID, "cannot pickle 'module' object"),
        (TRACEBACK_TYPE_ID, "cannot pickle 'traceback' object"),
        (TEXT_FILE_TYPE_ID, "cannot pickle 'TextIOWrapper' instances"),
        (
            VERSION_INFO_TYPE_ID,
            "cannot create 'sys.version_info' instances",
        ),
    ];
    for (type_id, expected) in cases {
        let object = standing_for(type_id);
        // SAFETY: the object is immortal; each copy reads only its type.
        unsafe {
            assert_eq!(message(typy_rt_system_copy(object).exception), expected);
            let made = typy_rt_system_deepcopy(object, core::ptr::null_mut());
            assert_eq!(message(made.exception), expected);
        }
    }
}

/// Returns the message of the exception a deep copy of `object` raised.
fn deep_failure(object: *mut ObjectHeader) -> String {
    // SAFETY: each test passes a live object a deep copy refuses a part of.
    let made = unsafe { typy_rt_system_deepcopy(object, core::ptr::null_mut()) };
    assert!(made.value.is_null());
    message(made.exception)
}

#[test]
fn a_deep_copy_that_meets_an_object_it_cannot_copy_raises() {
    let generator = standing_for(crate::header::GENERATOR_TYPE_ID);
    let refused = "cannot pickle 'generator' object";
    let inner = ints(&[1]).cast::<ObjectHeader>();
    let list = objects(&[inner, generator]).cast::<ObjectHeader>();
    assert_eq!(deep_failure(list), refused);
    let layout = pair_layout();
    let pairs = new_list(ItemType::tuple(layout), 0);
    let pair = [word(1), address(generator)];
    // SAFETY: the list is live, and the pair is a live tuple of its layout.
    unsafe { typy_rt_list_append(pairs, address(pair.as_ptr())) };
    assert_eq!(deep_failure(pairs.cast()), refused);
    let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
    let dict = crate::dict::new_dict(ItemType::from(ItemKind::Int), open, 0);
    let set = crate::set::new_set(ItemType::from(ItemKind::Object));
    // SAFETY: the dict and the set are live; an inline key needs no reference, and the
    // generator is immortal.
    unsafe {
        let key = word(1);
        crate::dict::insert(
            dict,
            key,
            crate::hash::int(key.cast_signed()),
            address(generator),
        );
        let item = address(generator);
        let hash = crate::instance::typy_rt_identity_hash(generator);
        crate::set::add(set, item, hash);
    }
    assert_eq!(deep_failure(dict.cast()), refused);
    assert_eq!(deep_failure(set.cast()), refused);
    let held = instance(class(), generator);
    assert_eq!(deep_failure(held), refused);
    release(&[list, inner, pairs.cast(), dict.cast(), set.cast(), held]);
}

/// Returns an exception class `Problem` whose instances hold one object.
fn exception_class() -> &'static TypeObject {
    let mut class = TypeObject::new(
        "Problem",
        crate::exception::ExceptionKind::ValueError.class(),
    );
    class.fields = class_fields();
    Box::leak(Box::new(class))
}

/// The layout of one object, an exception's argument.
fn one_object() -> &'static TupleType {
    let fields = Box::leak(Box::new([Field::plain(ItemKind::Object, 0)]));
    Box::leak(Box::new(TupleType {
        size: 8,
        length: 1,
        fields: fields.as_ptr(),
    }))
}

/// Returns the argument of a one-argument exception and its first attribute.
fn exception_parts(exception: *mut ObjectHeader) -> (u64, u64) {
    let exception = exception.cast::<crate::exception::ExceptionObject>();
    // SAFETY: each test passes a live exception of `exception_class` with one argument.
    unsafe {
        let argument = (*exception).arguments.cast::<u64>().read();
        let attribute = exception
            .cast::<u8>()
            .add(crate::exception::PREFIX)
            .cast::<u64>()
            .read();
        (argument, attribute)
    }
}

#[test]
fn a_copy_of_an_exception_has_its_arguments_and_attributes() {
    let class = exception_class();
    let argument = ints(&[1]).cast::<ObjectHeader>();
    let held = ints(&[2]).cast::<ObjectHeader>();
    let words = [address(argument)];
    // SAFETY: the words are a live tuple of the layout; the exception takes its own
    // references, and its attribute takes the test's to `held`.
    let original = unsafe {
        let made =
            crate::exception::typy_rt_exception_new(class, one_object(), words.as_ptr().cast());
        let attribute = made
            .cast::<u8>()
            .add(crate::exception::PREFIX)
            .cast::<u64>();
        crate::refcount::typy_rt_increment(held);
        attribute.write(address(held));
        made.cast::<ObjectHeader>()
    };
    let shallow = copy(original);
    assert_eq!(exception_parts(shallow), (address(argument), address(held)));
    let deeper = deep(original, core::ptr::null_mut());
    let (copied, attribute) = exception_parts(deeper);
    assert_ne!(copied, address(argument));
    assert_ne!(attribute, address(held));
    assert_eq!(item(object_at(copied), 0), word(1));
    // SAFETY: the copies are live exceptions.
    unsafe { assert!(core::ptr::eq(type_of(deeper), class)) };
    release(&[shallow, deeper, original, argument, held]);
}

#[test]
fn a_copy_of_arguments_a_call_with_a_star_gave_has_its_own_layout() {
    let inner = ints(&[3]).cast::<ObjectHeader>();
    let values = objects(&[inner]);
    // SAFETY: the class is a runtime exception class, and the list is live.
    unsafe {
        let class = crate::exception::ExceptionKind::ValueError.class();
        let original = crate::exception::variadic::typy_rt_exception_from_list(class, values)
            .cast::<ObjectHeader>();
        let deeper =
            deep(original, core::ptr::null_mut()).cast::<crate::exception::ExceptionObject>();
        let layout = (*deeper).arguments_type.cast::<u8>();
        assert!(core::ptr::eq(layout, (*deeper).arguments.add(8)));
        let copied = (*deeper).arguments.cast::<u64>().read();
        assert_ne!(copied, address(inner));
        release(&[deeper.cast(), original, values.cast(), inner]);
    }
}

#[test]
fn a_copy_of_an_exception_the_runtime_raised_has_its_message() {
    let raised = crate::exception::raise(crate::exception::ExceptionKind::ValueError, "bad");
    let shallow = copy(raised.cast());
    assert_eq!(message(shallow.cast()), "bad");
    let deeper = deep(raised.cast(), core::ptr::null_mut());
    assert_eq!(message(deeper.cast()), "bad");
    release(&[raised.cast()]);
}

#[test]
fn a_deep_copy_of_an_exception_whose_argument_cannot_be_copied_raises() {
    let generator = standing_for(crate::header::GENERATOR_TYPE_ID);
    let words = [address(generator)];
    // SAFETY: the words are a live tuple of the layout, the generator immortal.
    let original = unsafe {
        crate::exception::typy_rt_exception_new(
            exception_class(),
            one_object(),
            words.as_ptr().cast(),
        )
    };
    assert_eq!(
        deep_failure(original.cast()),
        "cannot pickle 'generator' object"
    );
    release(&[original.cast()]);
}

#[test]
fn a_derived_list_and_dict_copy_their_class_attributes_and_items() {
    let class = class();
    let held = ints(&[1]).cast::<ObjectHeader>();
    let inner = ints(&[2]).cast::<ObjectHeader>();
    let prefix = |object: *mut ObjectHeader, size: usize| {
        // SAFETY: each object is a derived container whose attributes follow `size` bytes.
        unsafe { object.cast::<u8>().add(size).cast::<u64>() }
    };
    // SAFETY: each container is new and nothing else holds it; its attribute takes a
    // reference of its own.
    unsafe {
        let list = crate::derived::typy_rt_list_derive(new_list(ItemKind::Object, 0), class);
        typy_rt_list_append(list, address(inner));
        let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
        let empty = crate::dict::new_dict(ItemType::from(ItemKind::Int), open, 0);
        let dict = crate::derived::typy_rt_dict_derive(empty, class);
        let key = word(1);
        crate::dict::insert(
            dict,
            key,
            crate::hash::int(key.cast_signed()),
            address(inner),
        );
        let list_size = core::mem::size_of::<ListObject>();
        let dict_size = core::mem::size_of::<DictObject>();
        for (object, size) in [
            (list.cast::<ObjectHeader>(), list_size),
            (dict.cast(), dict_size),
        ] {
            crate::refcount::typy_rt_increment(held);
            prefix(object, size).write(address(held));
            prefix(object, size).add(1).write(word(5));
        }
        let shallow_list = copy(list.cast());
        let deep_list = deep(list.cast(), core::ptr::null_mut());
        assert!(core::ptr::eq(type_of(shallow_list), class));
        assert_eq!(prefix(shallow_list, list_size).read(), address(held));
        assert_eq!(item(shallow_list, 0), address(inner));
        assert_ne!(prefix(deep_list, list_size).read(), address(held));
        assert_ne!(item(deep_list, 0), address(inner));
        let shallow_dict = copy(dict.cast()).cast::<DictObject>();
        let deep_dict = deep(dict.cast(), core::ptr::null_mut()).cast::<DictObject>();
        assert!(core::ptr::eq(type_of(shallow_dict.cast()), class));
        assert_eq!((*shallow_dict).value(0), address(inner));
        assert_ne!((*deep_dict).value(0), address(inner));
        assert_eq!(prefix(deep_dict.cast(), dict_size).add(1).read(), word(5));
        release(&[
            shallow_list,
            deep_list,
            shallow_dict.cast(),
            deep_dict.cast(),
            list.cast(),
            dict.cast(),
            held,
            inner,
        ]);
    }
}

#[test]
fn a_bound_method_copies_to_one_of_its_function_and_instance() {
    let descriptor = Box::leak(Box::new(crate::function::FunctionDescriptor {
        name: crate::string::from_str("get"),
        qualified_name: crate::string::from_str("Box.get"),
        code: core::ptr::without_provenance(1),
        captures: core::ptr::null(),
        identity: core::ptr::null(),
        boxed: core::ptr::null(),
    }));
    let receiver = ints(&[1]).cast::<ObjectHeader>();
    // SAFETY: the descriptor lives for the test, and the method holds its instance.
    unsafe {
        let method = crate::method::typy_rt_method_new(address(descriptor), address(receiver))
            .cast::<ObjectHeader>();
        let shallow = copy(method);
        let deeper = deep(method, core::ptr::null_mut());
        assert!(!core::ptr::eq(shallow, method));
        assert!(core::ptr::eq(crate::method::instance_of(shallow), receiver));
        let copied = crate::method::instance_of(deeper);
        assert!(!core::ptr::eq(copied, receiver));
        assert_eq!(item(copied, 0), word(1));
        release(&[shallow, deeper, method, receiver]);
    }
}

#[test]
fn a_slice_is_its_own_copy_and_a_new_slice_when_deep() {
    // SAFETY: inline words hold no reference.
    let slice = unsafe {
        crate::slice::object::typy_rt_slice_new(word(1).cast_signed(), word(5).cast_signed(), 0)
    }
    .cast::<ObjectHeader>();
    let shallow = copy(slice);
    let deeper = deep(slice, core::ptr::null_mut());
    assert!(core::ptr::eq(shallow, slice));
    assert!(!core::ptr::eq(deeper, slice));
    // SAFETY: the copy is a live slice.
    let (bounds, _) = unsafe { crate::slice::object::parts(deeper.cast()) };
    assert_eq!(bounds, [word(1).cast_signed(), word(5).cast_signed(), 0]);
    release(&[shallow, deeper, slice]);
}

#[test]
fn a_ctypes_value_copies_its_bytes_and_one_that_holds_a_pointer_is_refused() {
    let class = |name: &'static str, pointers: u64| crate::cdata::CDataClass {
        type_object: crate::cdata::class_type(name, "ctypes"),
        name: name.as_ptr(),
        name_length: name.len() as u64,
        kind: 0,
        ctype: 4,
        size: 4,
        item: core::ptr::null(),
        length: 0,
        pointers,
    };
    let (plain, holding) = (class("c_int", 0), class("c_void_p", 1));
    // SAFETY: each class lives for the test, and each value's buffer holds its size.
    unsafe {
        let value = crate::cdata::typy_rt_cdata_new(&raw const plain);
        (*value).address.cast::<i32>().write(7);
        let made = copy(value.cast()).cast::<crate::cdata::CDataObject>();
        assert_eq!((*made).address.cast::<i32>().read(), 7);
        assert_ne!((*made).address, (*value).address);
        let refused = crate::cdata::typy_rt_cdata_new(&raw const holding);
        let failed = typy_rt_system_copy(refused.cast());
        assert_eq!(
            message(failed.exception),
            "ctypes objects containing pointers cannot be pickled"
        );
        release(&[made.cast(), value.cast(), refused.cast()]);
    }
}

#[test]
fn a_memo_whose_own_entry_is_no_list_of_objects_keeps_no_original() {
    for kept in [
        crate::string::from_str("kept").cast::<ObjectHeader>(),
        ints(&[1]).cast(),
    ] {
        let memo = super::memo::new();
        // SAFETY: the memo is live, and it takes a reference of its own to `kept`.
        unsafe {
            let key = crate::word::inline(i64::try_from(memo.expose_provenance()).unwrap())
                .unwrap()
                .cast_unsigned();
            crate::dict::insert(
                memo,
                key,
                crate::hash::int(key.cast_signed()),
                address(kept),
            );
        }
        let list = ints(&[1]).cast::<ObjectHeader>();
        let deeper = deep(list, memo);
        // SAFETY: the memo is live: the copy and the entry the test put there.
        assert_eq!(unsafe { (*memo).used }, 2);
        release(&[deeper, list, memo.cast(), kept]);
    }
}

#[test]
fn a_tuple_its_items_copied_first_is_the_copy_they_made() {
    let list = new_list(ItemKind::Object, 0);
    let tuple = objects(&[list.cast()]);
    // SAFETY: both are live; the tuple is sealed before anything holds it, and the list takes
    // a reference to it.
    unsafe {
        crate::list::typy_rt_tuple_seal(tuple);
        typy_rt_list_append(list, address(tuple));
    }
    let deeper = deep(tuple.cast(), core::ptr::null_mut());
    let copied = object_at(item(deeper, 0));
    assert!(!core::ptr::eq(copied, list.cast()));
    assert_eq!(item(copied, 0), address(deeper));
}

#[test]
fn an_exception_a_copy_slot_raises_comes_out_of_the_copy() {
    unsafe extern "C" fn refusing(_: *mut ObjectHeader) -> crate::Raising<*mut ObjectHeader> {
        let error = crate::exception::raise(crate::exception::ExceptionKind::ValueError, "no");
        crate::Raising::error(core::ptr::null_mut(), error)
    }
    let mut class = TypeObject::new("Refusing", &raw const OBJECT);
    class.fields = class_fields();
    class.copy = Some(refusing);
    let class: &'static TypeObject = Box::leak(Box::new(class));
    let held = ints(&[]).cast::<ObjectHeader>();
    let original = instance(class, held);
    // SAFETY: the instance is live.
    let made = unsafe { typy_rt_system_copy(original) };
    assert_eq!(message(made.exception), "no");
    release(&[original, held]);
}

#[test]
fn a_shallow_copy_of_a_dict_is_a_new_dict_of_the_same_entries() {
    let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
    let dict = crate::dict::new_dict(ItemType::from(ItemKind::Int), open, 0);
    let value = ints(&[4]).cast::<ObjectHeader>();
    // SAFETY: the dict is live, and an inline key needs no reference.
    unsafe {
        let key = word(1);
        crate::dict::insert(
            dict,
            key,
            crate::hash::int(key.cast_signed()),
            address(value),
        );
        let made = copy(dict.cast()).cast::<DictObject>();
        assert!(!core::ptr::eq(made, dict));
        assert_eq!((*made).value(0), address(value));
        release(&[made.cast(), dict.cast(), value]);
    }
}

/// Keeps an exception as a method of a key's class would have raised it inside a slot.
fn keep_pending(text: &str) {
    let error = crate::exception::raise(crate::exception::ExceptionKind::ValueError, text);
    // SAFETY: the exception is live and its reference passes to the slot's keeping.
    unsafe { crate::slot::typy_rt_slot_failed(error) };
}

#[test]
fn an_exception_a_key_s_method_raised_comes_out_of_the_copy() {
    let open = ItemType::of(OPEN_ITEMS, core::ptr::null());
    let dict = crate::dict::new_dict(ItemType::from(ItemKind::Int), open, 0);
    let set = crate::set::new_set(ItemType::from(ItemKind::Int));
    let value = ints(&[4]).cast::<ObjectHeader>();
    // SAFETY: the dict and the set are live, and inline items need no reference.
    unsafe {
        let key = word(1);
        let hash = crate::hash::int(key.cast_signed());
        crate::dict::insert(dict, key, hash, address(value));
        crate::set::add(set, key, hash);
        keep_pending("shallow");
        assert_eq!(
            message(typy_rt_system_copy(dict.cast()).exception),
            "shallow"
        );
        keep_pending("deep dict");
        assert_eq!(deep_failure(dict.cast()), "deep dict");
        keep_pending("deep set");
        assert_eq!(deep_failure(set.cast()), "deep set");
    }
    release(&[dict.cast(), set.cast(), value]);
}

#[test]
fn a_deep_copy_past_the_stack_s_limit_raises_recursion_error() {
    let list = ints(&[1]).cast::<ObjectHeader>();
    let failure = crate::stack::with_limit(usize::MAX, || deep_failure(list));
    assert_eq!(failure, "maximum recursion depth exceeded");
    release(&[list]);
}

#[test]
fn an_empty_tuple_is_its_own_deep_copy_and_one_of_an_uncopied_item_raises() {
    let empty = ints(&[]);
    let generator = standing_for(crate::header::GENERATOR_TYPE_ID);
    let holder = objects(&[generator]);
    // SAFETY: both lists are live and sealed before anything else holds them.
    unsafe {
        crate::list::typy_rt_tuple_seal(empty);
        crate::list::typy_rt_tuple_seal(holder);
    }
    let same = deep(empty.cast(), core::ptr::null_mut());
    assert!(core::ptr::eq(same, empty.cast()));
    assert_eq!(
        deep_failure(holder.cast()),
        "cannot pickle 'generator' object"
    );
    release(&[same, empty.cast(), holder.cast()]);
}

std::thread_local! {
    /// The dict a slot in `a_dict_that_changes_size_while_it_is_copied_raises` changes.
    static CHANGED: core::cell::Cell<*mut DictObject> =
        const { core::cell::Cell::new(core::ptr::null_mut()) };
}

#[test]
fn a_dict_that_changes_size_while_it_is_copied_raises() {
    unsafe extern "C" fn growing(
        object: *mut ObjectHeader,
        _: *mut DictObject,
    ) -> crate::Raising<*mut ObjectHeader> {
        let dict = CHANGED.with(core::cell::Cell::get);
        // SAFETY: the test keeps the dict live, and inline items need no reference.
        unsafe {
            let key = word(2);
            let added = standing_for(crate::header::NONE_OBJECT_TYPE_ID);
            crate::dict::insert(
                dict,
                key,
                crate::hash::int(key.cast_signed()),
                address(added),
            );
            crate::refcount::typy_rt_increment(object);
        }
        crate::Raising::ok(object)
    }
    let mut class = TypeObject::new("Growing", &raw const OBJECT);
    class.fields = class_fields();
    class.deep_copy = Some(growing);
    let class: &'static TypeObject = Box::leak(Box::new(class));
    let held = ints(&[]).cast::<ObjectHeader>();
    let value = instance(class, held);
    let dict = crate::dict::new_dict(
        ItemType::from(ItemKind::Int),
        ItemType::from(ItemKind::Object),
        0,
    );
    CHANGED.with(|changed| changed.set(dict));
    // SAFETY: the dict is live, and an inline key needs no reference.
    unsafe {
        let key = word(1);
        crate::dict::insert(
            dict,
            key,
            crate::hash::int(key.cast_signed()),
            address(value),
        );
    }
    assert_eq!(
        deep_failure(dict.cast()),
        "dictionary changed size during iteration"
    );
    release(&[dict.cast(), value, held]);
}

#[test]
fn none_held_by_an_optional_item_is_its_own_copy() {
    let inner = ints(&[1]).cast::<ObjectHeader>();
    let list = new_list(ItemKind::OptionalObject, 0);
    // SAFETY: the list is live; 0 is `None` of an optional object.
    unsafe {
        typy_rt_list_append(list, 0);
        typy_rt_list_append(list, address(inner));
    }
    let deeper = deep(list.cast(), core::ptr::null_mut());
    assert_eq!(item(deeper, 0), 0);
    assert_ne!(item(deeper, 1), address(inner));
    release(&[deeper, list.cast(), inner]);
}

#[test]
fn an_optional_tuple_copies_the_tuple_it_holds() {
    let pair = pair_layout();
    let fields = Box::leak(Box::new([
        Field::plain(ItemKind::Bool, 0),
        Field {
            kind: ItemKind::Tuple as u32,
            offset: 8,
            tuple: pair,
        },
    ]));
    let layout: &'static TupleType = Box::leak(Box::new(TupleType {
        size: 24,
        length: 2,
        fields: fields.as_ptr(),
    }));
    let inner = ints(&[7]).cast::<ObjectHeader>();
    let list = new_list(ItemType::of(ItemKind::OptionalTuple as u32, layout), 0);
    let present = [1, word(1), address(inner)];
    let absent = [0_u64, 0, 0];
    // SAFETY: the list is live, and each item is a live optional tuple of its layout.
    unsafe {
        typy_rt_list_append(list, address(present.as_ptr()));
        typy_rt_list_append(list, address(absent.as_ptr()));
    }
    let deeper = deep(list.cast(), core::ptr::null_mut());
    // SAFETY: the copy holds two items of three words each.
    let copied = unsafe { core::slice::from_raw_parts((*deeper.cast::<ListObject>()).items, 6) };
    assert_eq!(copied[0] & 0xff, 1);
    assert_ne!(copied[2], address(inner));
    assert_eq!(copied[3] & 0xff, 0);
    release(&[deeper, list.cast(), inner]);
}
