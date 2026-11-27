//! Iterators that `iter()` makes of the built-in iterables: a source and a position, stepped
//! with the source's own rules, as CPython's iterators are (CST-09, ADR-0014).

mod boxed;
pub(crate) use boxed::typy_rt_any_iterator;
mod copied;
pub(crate) use copied::copied;
mod instance;
mod reversed;
#[cfg(test)]
mod tests;
mod zip_many;

use crate::Raising;
use crate::dict::DictObject;
use crate::exception::{ExceptionKind, raise_bare};
use crate::header::{ITERATOR_TYPE_ID, ObjectHeader};
use crate::list::ListObject;
use crate::refcount::{typy_rt_decrement, typy_rt_increment};
use crate::set::SetObject;
use crate::string::{StrObject, code_point, length};
use crate::tuple::TupleType;
use crate::type_object::{OBJECT, TypeObject};
use crate::word::{inline, inline_value};

/// What an iterator reads, as the compiler gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IteratorKind {
    /// A list.
    List = 0,
    /// A `tuple[T, ...]`.
    Tuple = 1,
    /// A `str` with a code point outside ASCII.
    Str = 2,
    /// A `bytes`.
    Bytes = 3,
    /// A set.
    Set = 4,
    /// A dict's keys.
    DictKeys = 5,
    /// A dict's values.
    DictValues = 6,
    /// A dict's items.
    DictItems = 7,
    /// A `str` of ASCII code points only, which CPython iterates with a type of its own.
    StrAscii = 8,
    /// A range whose bounds and length fit a C `long`.
    Range = 9,
    /// A range with a bound or a length past a C `long`, which CPython iterates with a type
    /// of its own.
    LongRange = 10,
    /// A text file, which gives its lines; CPython's file is its own iterator.
    TextFile = 11,
    /// An instance of a class with `__next__`, stepped inside a loop or a call of `next()`
    /// (TYP-20); the runtime alone makes it.
    Instance = 12,
    /// `reversed()` of a list; this and the kinds below only the runtime makes (LIB-20).
    ReversedList = 13,
    /// `reversed()` of a `tuple[T, ...]`.
    ReversedTuple = 14,
    /// `reversed()` of a `str`.
    ReversedStr = 15,
    /// `reversed()` of a `bytes`.
    ReversedBytes = 16,
    /// `reversed()` of a range.
    ReversedRange = 17,
    /// `reversed()` of a dict, or of a view of its keys.
    ReversedDictKeys = 18,
    /// `reversed()` of a view of a dict's values.
    ReversedDictValues = 19,
    /// `reversed()` of a view of a dict's items.
    ReversedDictItems = 20,
    /// `zip(*iterables)` of as many iterables as a list holds (EXP-22); only the runtime
    /// makes it.
    ZipMany = 21,
    /// Each item of another iterator, its source, as an object, for an `Any` value gone over
    /// (TYP-25); only the runtime makes it.
    Boxed = 22,
    /// A bytearray, read through its buffer at each step, so a change to the bytearray shows;
    /// only the runtime makes it, for an `Any` value gone over (TYP-25).
    Bytearray = 23,
}

impl IteratorKind {
    /// Returns the kind with this code; an unknown code is a defect in the compiler.
    fn from_code(code: i64) -> Self {
        match code {
            0 => Self::List,
            1 => Self::Tuple,
            2 => Self::Str,
            3 => Self::Bytes,
            4 => Self::Set,
            5 => Self::DictKeys,
            6 => Self::DictValues,
            7 => Self::DictItems,
            8 => Self::StrAscii,
            9 => Self::Range,
            11 => Self::TextFile,
            _ => crate::libc::abort_with(b"typy runtime: an iterator has an unknown kind\n"),
        }
    }
}

/// An iterator: a heap object with the iterator type ID.
#[repr(C)]
#[derive(Debug)]
pub(crate) struct IteratorObject {
    header: ObjectHeader,
    kind: IteratorKind,
    /// The source, with a reference of its own; null once the iterator is exhausted, as CPython
    /// drops its source then.
    source: *mut ObjectHeader,
    /// The next index, slot or entry to read.
    position: usize,
    /// The number of items of a set or dict when the iterator was made.
    length: usize,
    /// How many entries of a dict the iterator has given.
    visited: usize,
    /// The current item, borrowed from the source or from the iterator.
    current: u64,
    /// The current item of a `str`, a string of one code point the iterator owns.
    held: *mut StrObject,
    /// The current item of a range, an `int` word the iterator owns; 0 when there is none.
    number: i64,
    /// The layout of a dict's items, and room for the current one.
    pair_type: *const TupleType,
    pair: *mut u8,
    /// The current item of a zip of a list of iterables, a tuple the iterator owns; null
    /// otherwise.
    owned: *mut ObjectHeader,
}

/// Returns a type of iterator with CPython's name: hashed by identity and written as
/// `<name object at 0x...>`.
const fn iterator_type(name: &'static str) -> TypeObject {
    TypeObject {
        hash: Some(crate::instance::typy_rt_identity_hash),
        repr: Some(iterator_repr),
        ..TypeObject::new(name, &raw const OBJECT)
    }
}

static LIST_ITERATOR: TypeObject = iterator_type("list_iterator");
static ZIP: TypeObject = iterator_type("zip");
static TUPLE_ITERATOR: TypeObject = iterator_type("tuple_iterator");
static STR_ITERATOR: TypeObject = iterator_type("str_iterator");
static STR_ASCII_ITERATOR: TypeObject = iterator_type("str_ascii_iterator");
static BYTES_ITERATOR: TypeObject = iterator_type("bytes_iterator");
static BYTEARRAY_ITERATOR: TypeObject = iterator_type("bytearray_iterator");
static SET_ITERATOR: TypeObject = iterator_type("set_iterator");
static DICT_KEY_ITERATOR: TypeObject = iterator_type("dict_keyiterator");
static DICT_VALUE_ITERATOR: TypeObject = iterator_type("dict_valueiterator");
static DICT_ITEM_ITERATOR: TypeObject = iterator_type("dict_itemiterator");
static RANGE_ITERATOR: TypeObject = iterator_type("range_iterator");
static LONG_RANGE_ITERATOR: TypeObject = iterator_type("longrange_iterator");
/// What `iter()` of a text file gives: CPython's file is its own iterator, so the type is
/// named as the file's is.
/// The type of the iterator that steps an instance, which only the runtime holds.
static INSTANCE_ITERATOR: TypeObject = iterator_type("iterator");
static LIST_REVERSE_ITERATOR: TypeObject = iterator_type("list_reverseiterator");
static REVERSED: TypeObject = iterator_type("reversed");
static DICT_REVERSE_KEY_ITERATOR: TypeObject = iterator_type("dict_reversekeyiterator");
static DICT_REVERSE_VALUE_ITERATOR: TypeObject = iterator_type("dict_reversevalueiterator");
static DICT_REVERSE_ITEM_ITERATOR: TypeObject = iterator_type("dict_reverseitemiterator");
static TEXT_FILE_ITERATOR: TypeObject = TypeObject {
    module: "_io".as_ptr(),
    module_length: 3,
    ..iterator_type("TextIOWrapper")
};

/// Returns the type of an iterator.
///
/// # Safety
///
/// `iterator` points to a live iterator.
pub(crate) unsafe fn type_of(iterator: *const IteratorObject) -> &'static TypeObject {
    // SAFETY: the caller's guarantee.
    match unsafe { (*iterator).kind } {
        IteratorKind::List => &LIST_ITERATOR,
        IteratorKind::ZipMany => &ZIP,
        // An iterator of `Any` items is the one it wraps, for `type()` and `repr`.
        IteratorKind::Boxed => {
            // SAFETY: the caller's guarantee; a wrapped iterator is live until dropped.
            let source = unsafe { (*iterator).source };
            if source.is_null() {
                &INSTANCE_ITERATOR
            } else {
                // SAFETY: the source is a live iterator or generator.
                unsafe { crate::type_object::type_of(source) }
            }
        }
        IteratorKind::Tuple => &TUPLE_ITERATOR,
        IteratorKind::Str => &STR_ITERATOR,
        IteratorKind::StrAscii => &STR_ASCII_ITERATOR,
        IteratorKind::Bytes => &BYTES_ITERATOR,
        IteratorKind::Bytearray => &BYTEARRAY_ITERATOR,
        IteratorKind::Set => &SET_ITERATOR,
        IteratorKind::DictKeys => &DICT_KEY_ITERATOR,
        IteratorKind::DictValues => &DICT_VALUE_ITERATOR,
        IteratorKind::DictItems => &DICT_ITEM_ITERATOR,
        IteratorKind::Range | IteratorKind::ReversedRange => &RANGE_ITERATOR,
        IteratorKind::LongRange => &LONG_RANGE_ITERATOR,
        IteratorKind::TextFile => &TEXT_FILE_ITERATOR,
        IteratorKind::Instance => &INSTANCE_ITERATOR,
        IteratorKind::ReversedList => &LIST_REVERSE_ITERATOR,
        IteratorKind::ReversedTuple | IteratorKind::ReversedStr | IteratorKind::ReversedBytes => {
            &REVERSED
        }
        IteratorKind::ReversedDictKeys => &DICT_REVERSE_KEY_ITERATOR,
        IteratorKind::ReversedDictValues => &DICT_REVERSE_VALUE_ITERATOR,
        IteratorKind::ReversedDictItems => &DICT_REVERSE_ITEM_ITERATOR,
    }
}

/// Writes an iterator as CPython's `object.__repr__` does, and a file's as the file.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]
unsafe extern "C" fn iterator_repr(object: *mut ObjectHeader) -> Raising<*mut StrObject> {
    // SAFETY: the type of the object says it is an iterator.
    let ty = unsafe { type_of(object.cast()) };
    // SAFETY: the type of the object says it is an iterator, whose source is null or live.
    let iterator = unsafe { &*object.cast::<IteratorObject>() };
    // A file is its own iterator, so the iterator shows as the file while it has one.
    if iterator.kind == IteratorKind::TextFile
        && !iterator.source.is_null()
        && let Some(repr) = crate::text_file::TEXT_FILE.repr
    {
        // SAFETY: the source of a file's iterator is a live text file.
        return unsafe { repr(iterator.source) };
    }
    Raising::ok(crate::instance::object_text(object, "", ty.name()))
}

/// Returns a new iterator of `kind` over `source`, which it takes a reference to. A dict's
/// items come with `pair_type`, the layout of the tuple of a key and a value, which the
/// iterator builds each item in; it is null for any other kind. A `str` of ASCII code points
/// only makes CPython's `str_ascii_iterator`.
///
/// # Safety
///
/// `source` points to a live object of the kind's type: a list or tuple, a `str`, a `bytes`, a
/// set, a dict or a range, and `kind` is an `int` word of an `IteratorKind`.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_iterator_new(
    source: *mut ObjectHeader,
    kind: i64,
    pair_type: *const TupleType,
) -> *mut IteratorObject {
    let mut kind = IteratorKind::from_code(inline_value(kind));
    // SAFETY: the caller's guarantee for each kind.
    let length = unsafe {
        typy_rt_increment(source);
        match kind {
            IteratorKind::Set => (*source.cast::<SetObject>()).used,
            IteratorKind::DictKeys | IteratorKind::DictValues | IteratorKind::DictItems => {
                (*source.cast::<DictObject>()).used
            }
            IteratorKind::Str => {
                let text = source.cast::<StrObject>();
                if (0..length(text)).all(|index| code_point(text, index) < 0x80) {
                    kind = IteratorKind::StrAscii;
                }
                0
            }
            IteratorKind::Range => {
                if !crate::range::fits_long(source.cast()) {
                    kind = IteratorKind::LongRange;
                }
                0
            }
            _ => 0,
        }
    };
    // SAFETY: the caller's guarantee for the descriptor of the pair.
    unsafe { made(source, kind, (0, length), pair_type) }
}

/// Returns a new iterator of `kind` over `source`, whose reference it takes over, at
/// `position`, with `length`, the count a set or dict is checked against.
///
/// # Safety
///
/// `pair_type` is null or a live tuple descriptor of the pair of a dict's items.
unsafe fn made(
    source: *mut ObjectHeader,
    kind: IteratorKind,
    (position, length): (usize, usize),
    pair_type: *const TupleType,
) -> *mut IteratorObject {
    let pair = if pair_type.is_null() {
        core::ptr::null_mut()
    } else {
        // SAFETY: the caller's guarantee.
        crate::allocator::allocate(usize::try_from(unsafe { (*pair_type).size }).unwrap_or(8))
    };
    #[allow(
        clippy::cast_ptr_alignment,
        reason = "malloc returns memory aligned for every type"
    )]
    let iterator =
        crate::allocator::allocate(core::mem::size_of::<IteratorObject>()).cast::<IteratorObject>();
    // SAFETY: the allocation holds an iterator.
    unsafe {
        iterator.write(IteratorObject {
            header: ObjectHeader::new(ITERATOR_TYPE_ID),
            kind,
            source,
            position,
            length,
            visited: 0,
            current: 0,
            held: core::ptr::null_mut(),
            number: 0,
            pair_type,
            pair,
            owned: core::ptr::null_mut(),
        });
    }
    iterator
}

/// Returns a new iterator over `source`, held as an `Iterable[T]`, of the kind its header
/// says (TYP-15): a list, a tuple, a `str`, a `bytes`, a set, a dict, a view of a dict, which
/// the iterator reads through its dict, or a range; an iterator gives itself, with a
/// reference of its own. `pair_type` is the layout of the items of a view of items. An
/// instance of a class of the program gives what its `__iter__` returns, as a `for` loop
/// asks CPython's `iter()`, and an instance that iterator is is stepped through a wrapper
/// (TYP-20); the exception `__iter__` raises comes back.
///
/// # Safety
///
/// `source` points to a live object of one of those types, and `pair_type` is a live tuple
/// descriptor when it is a view of items.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_iterable_iterator(
    source: *mut ObjectHeader,
    pair_type: *const TupleType,
) -> Raising<*mut IteratorObject> {
    // SAFETY: the caller's guarantee; the header says what the object is.
    unsafe {
        if (*source).type_id == crate::header::INSTANCE_TYPE_ID {
            let iterator = match instance::iter(source) {
                Some(found) if !found.exception.is_null() => {
                    return Raising::error(core::ptr::null_mut(), found.exception);
                }
                Some(found) => found.value,
                None => {
                    typy_rt_increment(source);
                    source
                }
            };
            if instance::steps(iterator) {
                return Raising::ok(instance::wrap(iterator));
            }
            return Raising::ok(iterator.cast());
        }
        Raising::ok(builtin_iterator(source, pair_type))
    }
}

/// Returns a new iterator that steps `source`, held as an `Iterator[T]`, for `next()`: the
/// iterator itself, with a reference of its own, or a wrapper of an instance of a class with
/// `__next__`, which `next()` calls without asking `__iter__` first, as CPython does (TYP-20).
///
/// # Safety
///
/// `source` points to a live iterator, generator or such an instance.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_iterator_stepper(
    source: *mut ObjectHeader,
) -> *mut IteratorObject {
    // SAFETY: the caller's guarantee.
    unsafe {
        typy_rt_increment(source);
        if instance::steps(source) {
            return instance::wrap(source);
        }
    }
    source.cast()
}

/// Returns `iter(source)` of a value held as an `Iterable[T]`: what the instance's `__iter__`
/// returns, as it is, so `iter(it) is it` holds for an iterator class (TYP-20), or the
/// iterator `typy_rt_iterable_iterator` makes of any other object.
///
/// # Safety
///
/// As for `typy_rt_iterable_iterator`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_iter(
    source: *mut ObjectHeader,
    pair_type: *const TupleType,
) -> Raising<*mut ObjectHeader> {
    // SAFETY: the caller's guarantee.
    unsafe {
        if (*source).type_id == crate::header::INSTANCE_TYPE_ID
            && let Some(found) = instance::iter(source)
        {
            return found;
        }
        let made = typy_rt_iterable_iterator(source, pair_type);
        Raising {
            value: made.value.cast(),
            exception: made.exception,
        }
    }
}

/// Returns a new iterator over a built-in iterable, of the kind its header says, or the
/// iterator or generator itself, with a reference of its own.
///
/// # Safety
///
/// As for `typy_rt_iterable_iterator`, for an object of the runtime.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]
unsafe fn builtin_iterator(
    source: *mut ObjectHeader,
    pair_type: *const TupleType,
) -> *mut IteratorObject {
    use crate::header::{
        BYTES_TYPE_ID, DICT_TYPE_ID, DICT_VIEW_TYPE_ID, RANGE_TYPE_ID, SET_TYPE_ID, STR_TYPE_ID,
        TUPLE_TYPE_ID,
    };
    // SAFETY: the caller's guarantee; the header says what the object is.
    unsafe {
        let (object, kind, pair) = match (*source).type_id {
            // An iterator, and a generator, is its own iterator.
            ITERATOR_TYPE_ID | crate::header::GENERATOR_TYPE_ID => {
                typy_rt_increment(source);
                return source.cast();
            }
            TUPLE_TYPE_ID => (source, IteratorKind::Tuple, core::ptr::null()),
            STR_TYPE_ID => (source, IteratorKind::Str, core::ptr::null()),
            BYTES_TYPE_ID => (source, IteratorKind::Bytes, core::ptr::null()),
            SET_TYPE_ID => (source, IteratorKind::Set, core::ptr::null()),
            DICT_TYPE_ID => (source, IteratorKind::DictKeys, core::ptr::null()),
            RANGE_TYPE_ID => (source, IteratorKind::Range, core::ptr::null()),
            crate::header::TEXT_FILE_TYPE_ID => (source, IteratorKind::TextFile, core::ptr::null()),
            DICT_VIEW_TYPE_ID => {
                let view = &*source.cast::<crate::dict::view::ViewObject>();
                let (kind, pair) = match view.kind {
                    0 => (IteratorKind::DictKeys, core::ptr::null()),
                    1 => (IteratorKind::DictValues, core::ptr::null()),
                    _ => (IteratorKind::DictItems, pair_type),
                };
                (view.dict.cast::<ObjectHeader>(), kind, pair)
            }
            _ => (source, IteratorKind::List, core::ptr::null()),
        };
        typy_rt_iterator_new(object, word(kind as usize), pair)
    }
}

/// Moves an iterator to its next item and returns true, or returns false when it has none:
/// then it drops its source, and raises `StopIteration` when `stop` is the `int` word of 1, as
/// `next()` without a default does. A set or dict that changed size raises `RuntimeError`.
///
/// # Safety
///
/// `iterator` points to a live iterator, and `stop` is an `int` word.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_iterator_advance(
    iterator: *mut IteratorObject,
    stop: i64,
) -> Raising<bool> {
    // A generator steps through its own code (ADR-0065).
    // SAFETY: every iterator starts with its header.
    if unsafe { (*iterator.cast::<ObjectHeader>()).type_id } == crate::header::GENERATOR_TYPE_ID {
        // SAFETY: the header says the object is a generator.
        return unsafe { crate::generator::advance(iterator.cast(), stop) };
    }
    // SAFETY: the caller's guarantee.
    if unsafe { (*iterator).kind } == IteratorKind::Instance {
        // SAFETY: the kind says the iterator wraps an instance.
        return unsafe { instance::advance(&mut *iterator, inline_value(stop) == 1) };
    }
    // SAFETY: the caller's guarantee.
    if unsafe { (*iterator).kind } == IteratorKind::Boxed {
        // SAFETY: the kind says the iterator wraps another.
        return unsafe { boxed::advance(&mut *iterator, inline_value(stop) == 1) };
    }
    // SAFETY: the caller's guarantee; the iterator owns a reference to its source.
    let stepped = unsafe { step(&mut *iterator) };
    match stepped {
        Err(error) => Raising::error(false, error),
        Ok(true) => Raising::ok(true),
        Ok(false) => {
            // A file is its own iterator in CPython, so it stays the source and is read
            // again by the next step.
            // SAFETY: the iterator is live.
            unsafe {
                if (*iterator).kind != IteratorKind::TextFile {
                    drop_source(&mut *iterator);
                }
            }
            if inline_value(stop) == 1 {
                Raising::error(false, raise_bare(ExceptionKind::StopIteration))
            } else {
                Raising::ok(false)
            }
        }
    }
}

/// Returns the item `typy_rt_iterator_advance` moved to, borrowed until the next step.
///
/// # Safety
///
/// `iterator` points to a live iterator whose last step found an item.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn typy_rt_iterator_item(iterator: *const IteratorObject) -> u64 {
    // SAFETY: the caller's guarantee; every iterator starts with its header.
    unsafe {
        if (*iterator.cast::<ObjectHeader>()).type_id == crate::header::GENERATOR_TYPE_ID {
            return crate::generator::current(iterator.cast());
        }
        if (*iterator).kind == IteratorKind::Instance {
            return instance::item(&mut *iterator.cast_mut());
        }
        (*iterator).current
    }
}

/// Steps the iterator, and returns whether it found an item, or the exception its source's
/// rules raise.
///
/// # Safety
///
/// The iterator is live, and its source is null or live.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]
unsafe fn step(iterator: &mut IteratorObject) -> Result<bool, *mut crate::ExceptionObject> {
    let source = iterator.source;
    if source.is_null() {
        return Ok(false);
    }
    let position = iterator.position;
    // SAFETY: the source is live and of the kind's type.
    unsafe {
        match iterator.kind {
            // `typy_rt_iterator_advance` steps a wrapped instance, and a wrapped iterator,
            // itself.
            IteratorKind::Instance | IteratorKind::Boxed => {
                crate::libc::abort_with(b"typy runtime: an instance is stepped as a collection\n")
            }
            IteratorKind::ZipMany => return zip_many::step(iterator),
            IteratorKind::List | IteratorKind::Tuple => {
                let list = &*source.cast::<ListObject>();
                if position >= list.length {
                    return Ok(false);
                }
                iterator.current = list.item(position);
            }
            IteratorKind::Str | IteratorKind::StrAscii | IteratorKind::Bytes => {
                let text = source.cast::<StrObject>();
                if position >= length(text) {
                    return Ok(false);
                }
                text_item(iterator, text, position);
            }
            IteratorKind::Bytearray => {
                let text = (*source.cast::<crate::bytearray::BytearrayObject>()).buffer;
                if position >= length(text) {
                    return Ok(false);
                }
                text_item(iterator, text, position);
            }
            IteratorKind::Set => {
                let set = source.cast::<SetObject>();
                let found =
                    crate::set::typy_rt_set_next(set, word(position), word(iterator.length));
                if !found.exception.is_null() {
                    return Err(found.exception);
                }
                let Ok(slot) = usize::try_from(inline_value(found.value)) else {
                    return Ok(false);
                };
                iterator.current = crate::set::typy_rt_set_item(set, found.value);
                iterator.position = slot + 1;
                return Ok(true);
            }
            IteratorKind::DictKeys | IteratorKind::DictValues | IteratorKind::DictItems => {
                return dict_step(iterator, source.cast());
            }
            IteratorKind::TextFile => {
                let Some(line) = crate::text_file::loop_line(source.cast())? else {
                    return Ok(false);
                };
                let old = core::mem::replace(&mut iterator.held, line);
                if !old.is_null() {
                    typy_rt_decrement(old.cast());
                }
                iterator.current = line.expose_provenance() as u64;
            }
            IteratorKind::Range | IteratorKind::LongRange => {
                let Some(value) = crate::range::item(source.cast(), position) else {
                    return Ok(false);
                };
                range_item(iterator, value);
            }
            _ => return reversed::step(iterator),
        }
    }
    iterator.position = position + 1;
    Ok(true)
}

/// Makes the code point or byte at `index` of `text` the iterator's current item: a byte's
/// `int` word, or a string of one code point the iterator holds.
///
/// # Safety
///
/// `text` is the iterator's live `str` or `bytes`, and `index` is below its length.
unsafe fn text_item(iterator: &mut IteratorObject, text: *const StrObject, index: usize) {
    // SAFETY: the caller's guarantee.
    let point = unsafe { code_point(text, index) };
    if matches!(
        iterator.kind,
        IteratorKind::Bytes | IteratorKind::ReversedBytes | IteratorKind::Bytearray
    ) {
        iterator.current = inline(i64::from(point)).unwrap_or(1).cast_unsigned();
        return;
    }
    // SAFETY: the word is an inline `int`.
    let character =
        unsafe { crate::string::typy_rt_chr(inline(i64::from(point)).unwrap_or(1)) }.value;
    let old = core::mem::replace(&mut iterator.held, character);
    if !old.is_null() {
        // SAFETY: the iterator held a reference to its last string.
        unsafe { typy_rt_decrement(old.cast()) };
    }
    iterator.current = character.expose_provenance() as u64;
}

/// Makes `value`, a new `int` word of a range, the iterator's current item, which it holds.
fn range_item(iterator: &mut IteratorObject, value: i64) {
    // SAFETY: the iterator held a reference to its last word.
    unsafe {
        crate::refcount::typy_rt_int_decrement(core::mem::replace(&mut iterator.number, value));
    }
    iterator.current = value.cast_unsigned();
}

/// Steps an iterator of a dict's keys, values or items, as CPython's dict iterator does.
///
/// # Safety
///
/// The iterator is live and `dict` is its live source.
unsafe fn dict_step(
    iterator: &mut IteratorObject,
    dict: *const DictObject,
) -> Result<bool, *mut crate::ExceptionObject> {
    // SAFETY: the caller's guarantee; the entry found holds an item.
    unsafe {
        let found = crate::dict::typy_rt_dict_next(
            dict,
            word(iterator.position),
            word(iterator.length),
            word(iterator.visited),
        );
        if !found.exception.is_null() {
            return Err(found.exception);
        }
        let Ok(entry) = usize::try_from(inline_value(found.value)) else {
            return Ok(false);
        };
        let key = crate::dict::typy_rt_dict_key(dict, found.value);
        let value = crate::dict::typy_rt_dict_value(dict, found.value);
        iterator.current = match iterator.kind {
            IteratorKind::DictKeys => key,
            IteratorKind::DictValues => value,
            _ => {
                let address = iterator.pair.expose_provenance() as u64;
                crate::tuple::store_field(iterator.pair_type, address, 0, key);
                crate::tuple::store_field(iterator.pair_type, address, 1, value);
                address
            }
        };
        iterator.position = entry + 1;
        iterator.visited += 1;
    }
    Ok(true)
}

/// Returns the `int` word of a count or a position.
fn word(value: usize) -> i64 {
    inline(i64::try_from(value).unwrap_or(i64::MAX)).unwrap_or(1)
}

/// Drops an exhausted iterator's source, as CPython's iterators do, so it gives nothing more.
///
/// # Safety
///
/// The iterator is live.
unsafe fn drop_source(iterator: &mut IteratorObject) {
    let source = core::mem::replace(&mut iterator.source, core::ptr::null_mut());
    if !source.is_null() {
        // SAFETY: the iterator held a reference to its source.
        unsafe { typy_rt_decrement(source) };
    }
}

/// Frees an iterator whose last reference is gone, with its source and current string.
///
/// # Safety
///
/// `iterator` points to a live iterator that nothing else refers to.
pub(crate) unsafe fn destroy(iterator: *mut IteratorObject) {
    // SAFETY: the caller's guarantee.
    unsafe {
        let object = &mut *iterator;
        if object.kind == IteratorKind::Instance && !object.source.is_null() {
            instance::release_item(object);
        }
        drop_source(object);
        if !object.held.is_null() {
            typy_rt_decrement(object.held.cast());
        }
        crate::refcount::typy_rt_int_decrement(object.number);
        if !object.pair.is_null() {
            crate::allocator::free(object.pair);
        }
        if !object.owned.is_null() {
            typy_rt_decrement(object.owned);
        }
    }
    crate::allocator::free(iterator.cast());
}
