//! Deep copies (LIB-33, ADR-0152): each object is copied once, through the memo, in the order
//! of CPython 3.15's `deepcopy`. A list, a dict and an instance are noted in the memo before
//! their parts are copied, so a cycle through them ends; a tuple whose items are all their
//! own copies is its own copy.

use super::{Copied, memo, reconstruct, slot_result};
use crate::ExceptionObject;
use crate::allocator::{allocate, free};
use crate::dict::DictObject;
use crate::header::{
    BIG_INT_TYPE_ID, BOOL_OBJECT_TYPE_ID, BOXED_FLOAT_TYPE_ID, BOXED_INT_TYPE_ID,
    BUILTIN_FUNCTION_TYPE_ID, BUILTIN_METHOD_TYPE_ID, BUILTIN_TYPE_FUNCTION_TYPE_ID,
    BYTEARRAY_TYPE_ID, BYTES_TYPE_ID, CDATA_TYPE_ID, CELL_TYPE_ID, DICT_TYPE_ID, EXCEPTION_TYPE_ID,
    FUNCTION_TYPE_ID, INSTANCE_TYPE_ID, ITERATOR_TYPE_ID, LIST_TYPE_ID, METHOD_DESCRIPTOR_TYPE_ID,
    METHOD_TYPE_ID, NONE_OBJECT_TYPE_ID, NOT_IMPLEMENTED_TYPE_ID, ObjectHeader, RANGE_TYPE_ID,
    SET_TYPE_ID, SLICE_TYPE_ID, STR_TYPE_ID, TUPLE_TYPE_ID, TYPE_ALIAS_TYPE_ID, TYPE_TYPE_ID,
    TYPING_VALUE_TYPE_ID,
};
use crate::list::{ItemKind, ItemType, ListObject};
use crate::refcount::{typy_rt_decrement, typy_rt_increment};
use crate::set::SetObject;
use crate::word::{inline, inline_value};

/// A deep copy in progress: the memo it notes each copy in.
pub(crate) struct Deep {
    memo: *mut DictObject,
    /// Whether the memo was made for this copy, which releases it when it is done.
    owned: bool,
}

impl Deep {
    /// Returns a deep copy that notes copies in `memo`, or in a memo of its own when `memo`
    /// is null.
    pub(super) fn new(memo: *mut DictObject) -> Self {
        if memo.is_null() {
            Self {
                memo: memo::new(),
                owned: true,
            }
        } else {
            Self { memo, owned: false }
        }
    }

    /// Releases the memo when the copy made it.
    pub(super) fn finish(self) {
        if self.owned {
            // SAFETY: the copy holds the only reference to the memo it made.
            unsafe { typy_rt_decrement(self.memo.cast()) };
        }
    }

    /// Returns the deep copy of `object`, with a reference of its own: the object itself when
    /// it is atomic, the copy the memo holds for it, or a new copy, which the memo then holds
    /// with the original kept alive.
    ///
    /// # Safety
    ///
    /// `object` points to a live object.
    pub(crate) unsafe fn object(&mut self, object: *mut ObjectHeader) -> Copied {
        // SAFETY: the caller's guarantee; the header says what the object is.
        unsafe {
            if is_atomic((*object).type_id) {
                typy_rt_increment(object);
                return Ok(object);
            }
            let overflow = crate::stack::typy_rt_check_stack();
            if !overflow.is_null() {
                return Err(overflow);
            }
            if let Some(found) = memo::find(self.memo, object) {
                typy_rt_increment(found);
                return Ok(found);
            }
            let copy = self.made(object)?;
            if !core::ptr::eq(copy, object) {
                memo::note(self.memo, object, copy);
                memo::keep_alive(self.memo, object);
            }
            Ok(copy)
        }
    }

    /// Returns a new deep copy of `object`, which is not atomic and not in the memo.
    ///
    /// # Safety
    ///
    /// `object` points to a live object.
    #[allow(
        clippy::cast_ptr_alignment,
        reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
    )]
    unsafe fn made(&mut self, object: *mut ObjectHeader) -> Copied {
        // SAFETY: the caller's guarantee; the header says what the object is.
        unsafe {
            if let Some(deep_copy) = super::program_class(object).and_then(|class| class.deep_copy)
            {
                return slot_result(deep_copy(object, self.memo));
            }
            match (*object).type_id {
                LIST_TYPE_ID => {
                    let list = object.cast::<ListObject>();
                    if !(*list).class.is_null() {
                        return reconstruct::derived_list(list, Some(self));
                    }
                    let copy = crate::list::new_list((*list).item_type(), (*list).length);
                    self.note(object, copy.cast());
                    let items = self.items_into(list, copy);
                    reconstruct::finished(copy.cast(), items)
                }
                TUPLE_TYPE_ID => self.tuple(object.cast()),
                DICT_TYPE_ID => {
                    let dict = object.cast::<DictObject>();
                    if !(*dict).class.is_null() {
                        return reconstruct::derived_dict(dict, Some(self));
                    }
                    let source = &*dict;
                    let copy = crate::dict::new_dict(source.key_type(), source.value_type(), 0);
                    self.note(object, copy.cast());
                    // `y[deepcopy(key)] = deepcopy(value)` copies the value first.
                    let entries = self.entries_into(dict, copy, true);
                    reconstruct::finished(copy.cast(), entries)
                }
                SET_TYPE_ID => self.set(object.cast()),
                BYTEARRAY_TYPE_ID => {
                    Ok(crate::bytearray::typy_rt_bytearray_copy(object.cast()).cast())
                }
                INSTANCE_TYPE_ID => reconstruct::instance(object, Some(self)),
                EXCEPTION_TYPE_ID => reconstruct::exception(object.cast(), Some(self)),
                METHOD_TYPE_ID => {
                    let instance = self.object(crate::method::instance_of(object))?;
                    let copy = crate::method::bound_to(object, instance);
                    typy_rt_decrement(instance);
                    Ok(copy)
                }
                SLICE_TYPE_ID => {
                    let (bounds, _) = crate::slice::object::parts(object.cast());
                    Ok(
                        crate::slice::object::typy_rt_slice_new(bounds[0], bounds[1], bounds[2])
                            .cast(),
                    )
                }
                CDATA_TYPE_ID => crate::cdata::copied(object),
                // A library holds the functions it has read, each a pointer (FFI-09).
                crate::header::FOREIGN_LIBRARY_TYPE_ID
                | crate::header::FOREIGN_FUNCTION_TYPE_ID => {
                    Err(crate::cdata::library::not_copied())
                }
                ITERATOR_TYPE_ID => crate::iterator::copied(object.cast(), Some(self)),
                _ => super::uncopied(object),
            }
        }
    }

    /// Notes `copy` as the copy of `original` before the copy's parts are copied.
    ///
    /// # Safety
    ///
    /// Both point to live objects.
    pub(super) unsafe fn note(&mut self, original: *mut ObjectHeader, copy: *mut ObjectHeader) {
        // SAFETY: the caller's guarantee.
        unsafe { memo::note(self.memo, original, copy) };
    }

    /// Returns the deep copy of a `tuple[T, ...]`: the tuple itself when every item is its own
    /// copy, or the copy the memo holds when copying the items noted one.
    ///
    /// # Safety
    ///
    /// `tuple` points to a live tuple.
    unsafe fn tuple(&mut self, tuple: *mut ListObject) -> Copied {
        // SAFETY: the caller's guarantee; both buffers hold `length` items of one layout.
        unsafe {
            let copy = crate::list::new_list((*tuple).item_type(), (*tuple).length);
            if let Err(error) = self.items_into(tuple, copy) {
                typy_rt_decrement(copy.cast());
                return Err(error);
            }
            if let Some(found) = memo::find(self.memo, tuple.cast()) {
                typy_rt_decrement(copy.cast());
                typy_rt_increment(found);
                return Ok(found);
            }
            let words = (*tuple).length * (*tuple).words();
            let same = words == 0
                || core::slice::from_raw_parts((*tuple).items, words)
                    == core::slice::from_raw_parts((*copy).items, words);
            if same {
                typy_rt_decrement(copy.cast());
                typy_rt_increment(tuple.cast());
                return Ok(tuple.cast());
            }
            crate::list::typy_rt_tuple_seal(copy);
            Ok(copy.cast())
        }
    }

    /// Appends to `copy` the deep copy of each item of `list`, one after another, as
    /// `y.append(deepcopy(a, memo))` does; an item the list gains meanwhile is copied too.
    ///
    /// # Safety
    ///
    /// Both point to live lists of one item type.
    pub(super) unsafe fn items_into(
        &mut self,
        list: *const ListObject,
        copy: *mut ListObject,
    ) -> Result<(), *mut ExceptionObject> {
        // SAFETY: the caller's guarantee; the buffer holds one item, which holds references of
        // its own until it moves into the copy.
        unsafe {
            let item_type = (*list).item_type();
            let buffer = Buffer::new(item_type);
            let mut index = 0;
            let result = loop {
                if index >= (*list).length {
                    break Ok(());
                }
                buffer.hold((*list).item(index));
                if let Err(error) = self.in_place(item_type, buffer.address()) {
                    buffer.release();
                    break Err(error);
                }
                crate::list::reserve(copy, 1);
                item_type.store((*copy).slot((*copy).length), buffer.item());
                (*copy).length += 1;
                index += 1;
            };
            buffer.free();
            result
        }
    }

    /// Sets in `copy` the deep copy of each entry of `dict`, the value's copy made before the
    /// key's when `value_first`; a dict that changes size meanwhile raises `RuntimeError`, as
    /// iterating it does.
    ///
    /// # Safety
    ///
    /// Both point to live dicts of one key type and one value type.
    pub(super) unsafe fn entries_into(
        &mut self,
        dict: *mut DictObject,
        copy: *mut DictObject,
        value_first: bool,
    ) -> Result<(), *mut ExceptionObject> {
        // SAFETY: the caller's guarantee; each buffer holds one item with references of its
        // own until it moves into the copy.
        unsafe {
            let (key_type, value_type) = ((*dict).key_type(), (*dict).value_type());
            let (key, value) = (Buffer::new(key_type), Buffer::new(value_type));
            let length = word((*dict).used);
            let (mut position, mut visited) = (0, 0);
            let result = loop {
                let found =
                    crate::dict::typy_rt_dict_next(dict, word(position), length, word(visited));
                if !found.exception.is_null() {
                    break Err(found.exception);
                }
                let Ok(entry) = usize::try_from(inline_value(found.value)) else {
                    break Ok(());
                };
                position = entry + 1;
                visited += 1;
                key.hold(crate::dict::typy_rt_dict_key(dict, found.value));
                value.hold(crate::dict::typy_rt_dict_value(dict, found.value));
                let copied = if value_first {
                    self.in_place(value_type, value.address())
                        .and_then(|()| self.in_place(key_type, key.address()))
                } else {
                    self.in_place(key_type, key.address())
                        .and_then(|()| self.in_place(value_type, value.address()))
                };
                if let Err(error) = copied {
                    key.release();
                    value.release();
                    break Err(error);
                }
                let hash = key_type.hash(key.item());
                crate::dict::insert_entry(copy, key.item(), hash, value.item(), false);
                key.release();
                if let Err(error) = super::raised() {
                    break Err(error);
                }
            };
            key.free();
            value.free();
            result
        }
    }

    /// Returns the deep copy of a set: a new set of the copies of its items, listed before any
    /// is copied, as CPython copies a set from a list of its items.
    ///
    /// # Safety
    ///
    /// `set` points to a live set.
    unsafe fn set(&mut self, set: *mut SetObject) -> Copied {
        // SAFETY: the caller's guarantee; the list holds each item with a reference of its own,
        // and the buffer holds one copy until the new set takes it.
        unsafe {
            let item_type = (*set).item_type();
            let items = crate::list::new_list(item_type, (*set).used);
            let length = word((*set).used);
            let mut position = 0;
            loop {
                let found = crate::set::typy_rt_set_next(set, word(position), length);
                let Ok(slot) = usize::try_from(inline_value(found.value)) else {
                    break;
                };
                crate::list::reserve(items, 1);
                crate::list::push_retained(items, crate::set::typy_rt_set_item(set, found.value));
                position = slot + 1;
            }
            let copy = crate::set::new_set(item_type);
            let buffer = Buffer::new(item_type);
            let mut result = Ok(copy.cast());
            for index in 0..(*items).length {
                buffer.hold((*items).item(index));
                if let Err(error) = self.in_place(item_type, buffer.address()) {
                    buffer.release();
                    result = Err(error);
                    break;
                }
                let hash = item_type.hash(buffer.item());
                crate::set::add_item(copy, buffer.item(), hash, false);
                if let Err(error) = super::raised() {
                    result = Err(error);
                    break;
                }
            }
            buffer.free();
            typy_rt_decrement(items.cast());
            if result.is_err() {
                typy_rt_decrement(copy.cast());
            }
            result
        }
    }

    /// Replaces each object the item stored at `address`, of type `ty`, holds by its deep copy.
    /// The item holds references of its own, before and after; when a copy raises, the objects
    /// copied so far stay replaced and the others stay the original's, so the item can still
    /// be released.
    ///
    /// # Safety
    ///
    /// `address` is the address of a live item of `ty` that holds references of its own.
    pub(super) unsafe fn in_place(
        &mut self,
        ty: ItemType,
        address: u64,
    ) -> Result<(), *mut ExceptionObject> {
        // SAFETY: the caller's guarantee; each field lies inside the item, and a nested
        // descriptor lives as long as its parent.
        unsafe {
            let tuple = ty.descriptor();
            match ty.kind() {
                ItemKind::Object | ItemKind::OptionalObject => {
                    let slot = core::ptr::with_exposed_provenance_mut::<u64>(
                        usize::try_from(address).unwrap_or(0),
                    );
                    let original = core::ptr::with_exposed_provenance_mut::<ObjectHeader>(
                        usize::try_from(*slot).unwrap_or(0),
                    );
                    if original.is_null() {
                        return Ok(());
                    }
                    let copy = self.object(original)?;
                    *slot = copy.expose_provenance() as u64;
                    typy_rt_decrement(original);
                }
                ItemKind::Tuple => {
                    for index in 0..crate::tuple::length(tuple) {
                        let field = crate::tuple::field_type(tuple, index);
                        if holds_objects(field) {
                            let at = address + crate::tuple::field_offset(tuple, index);
                            self.in_place(field, at)?;
                        }
                    }
                }
                ItemKind::OptionalTuple if !ty.is_none(address) => {
                    let at = address + crate::tuple::field_offset(tuple, 1);
                    self.in_place(crate::tuple::field_type(tuple, 1), at)?;
                }
                ItemKind::Union => {
                    let tag = inline_value(crate::tuple::field(tuple, address, 0).cast_signed());
                    let slot = usize::try_from(tag).unwrap_or(0) + 1;
                    let at = address + crate::tuple::field_offset(tuple, slot);
                    self.in_place(crate::tuple::field_type(tuple, slot), at)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// Returns whether the objects of a type are their own deep copies, as CPython's
/// `_atomic_types` lists them: numbers, `bool`, `None`, `str`, `bytes`, types, ranges,
/// functions and the like.
const fn is_atomic(type_id: u32) -> bool {
    matches!(
        type_id,
        STR_TYPE_ID
            | BIG_INT_TYPE_ID
            | BYTES_TYPE_ID
            | TYPE_TYPE_ID
            | RANGE_TYPE_ID
            | TYPE_ALIAS_TYPE_ID
            | NOT_IMPLEMENTED_TYPE_ID
            | FUNCTION_TYPE_ID
            | CELL_TYPE_ID
            | BUILTIN_FUNCTION_TYPE_ID
            | METHOD_DESCRIPTOR_TYPE_ID
            | BUILTIN_METHOD_TYPE_ID
            | BUILTIN_TYPE_FUNCTION_TYPE_ID
            | BOXED_INT_TYPE_ID
            | BOXED_FLOAT_TYPE_ID
            | BOOL_OBJECT_TYPE_ID
            | NONE_OBJECT_TYPE_ID
            | TYPING_VALUE_TYPE_ID
    )
}

/// Returns whether an item of a type may hold an object; numbers, `bool` and `None` are
/// their own copies.
fn holds_objects(ty: ItemType) -> bool {
    matches!(
        ty.kind(),
        ItemKind::Object
            | ItemKind::OptionalObject
            | ItemKind::Tuple
            | ItemKind::OptionalTuple
            | ItemKind::Union
    )
}

/// Returns the `int` word of a count or a position.
fn word(value: usize) -> i64 {
    inline(i64::try_from(value).unwrap_or(i64::MAX)).unwrap_or(1)
}

/// Room for one item of a type, which holds a copy of an item while its objects are copied.
struct Buffer {
    ty: ItemType,
    words: *mut u64,
}

impl Buffer {
    /// Returns room for one item of `ty`.
    fn new(ty: ItemType) -> Self {
        #[allow(
            clippy::cast_ptr_alignment,
            reason = "malloc returns memory aligned for every type"
        )]
        let words = allocate(ty.words() * 8).cast::<u64>();
        Self { ty, words }
    }

    /// Returns the address of the item held.
    fn address(&self) -> u64 {
        self.words.expose_provenance() as u64
    }

    /// Returns the item held, as a list's item is read: its word, or a tuple's address.
    ///
    /// # Safety
    ///
    /// The buffer holds an item.
    unsafe fn item(&self) -> u64 {
        // SAFETY: the caller's guarantee.
        unsafe { self.ty.load(self.words) }
    }

    /// Holds a copy of `item`, with references of its own.
    ///
    /// # Safety
    ///
    /// `item` is a live item of the buffer's type.
    unsafe fn hold(&self, item: u64) {
        // SAFETY: the caller's guarantee; the buffer has room for the item.
        unsafe {
            self.ty.store(self.words, item);
            self.ty.retain(self.item());
        }
    }

    /// Releases the item held.
    ///
    /// # Safety
    ///
    /// The buffer holds an item with references of its own.
    unsafe fn release(&self) {
        // SAFETY: the caller's guarantee.
        unsafe { self.ty.release(self.item()) };
    }

    /// Frees the room.
    fn free(self) {
        free(self.words.cast());
    }
}
