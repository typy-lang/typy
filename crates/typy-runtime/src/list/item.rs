//! The types of list items, and how each is stored, counted, compared and written as text. An
//! item of a fixed kind is eight bytes: an `int` word, the bits of a `float`, a `bool` as 0 or
//! 1, a pointer, or 0 for `None`. A tuple is stored inline, as many words as its descriptor
//! says, and crosses the runtime's interface as the address of its bytes (ADR-0001, ADR-0009).

use crate::Raising;
use crate::header::ObjectHeader;
use crate::string::StrObject;
use crate::tuple::TupleType;
use crate::type_object::type_of;
use crate::word::inline;

/// How a list stores its items. The compiler passes the code of the kind it chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum ItemKind {
    /// An `int` word: inline, or a pointer to a large integer.
    Int = 0,
    /// The bits of a `float`.
    Float = 1,
    /// A `bool`, 0 or 1.
    Bool = 2,
    /// A pointer to a `str` or a `list`.
    Object = 3,
    /// `None`, stored as 0.
    NoneValue = 4,
    /// A tuple, stored inline as its descriptor lays it out.
    Tuple = 5,
    /// An `int | None`: an `int` word, or 0 for `None` (ADR-0011).
    OptionalInt = 6,
    /// A `float | None`: the bits of a `float`, or the reserved signalling NaN for `None`.
    OptionalFloat = 7,
    /// A `bool | None`: 0 or 1, or 2 for `None`.
    OptionalBool = 8,
    /// An object `| None`: a pointer, or null for `None`.
    OptionalObject = 9,
    /// A `tuple | None`: a two-item tuple of a presence flag and the tuple, as its descriptor
    /// lays out the pair.
    OptionalTuple = 10,
    /// A union with a member held by value: a tuple of an `int` tag and a slot for each
    /// member, as its descriptor lays it out, read as the member the tag names (ADR-0027).
    Union = 11,
}

/// The code of items of an open type, `object` or `Any`, held as objects (TYP-25).
pub(crate) const OPEN_ITEMS: u32 = 12;

impl ItemKind {
    /// Returns the kind with this code; an unknown code is a defect in the compiler.
    pub(crate) fn from_code(code: u32) -> Self {
        match code {
            0 => Self::Int,
            1 => Self::Float,
            2 => Self::Bool,
            // Items of an open type, `object` or `Any`, are objects too; the code a collection
            // keeps tells a write through `Any` that any value fits (TYP-25, ADR-0126).
            3 | OPEN_ITEMS => Self::Object,
            4 => Self::NoneValue,
            5 => Self::Tuple,
            6 => Self::OptionalInt,
            7 => Self::OptionalFloat,
            8 => Self::OptionalBool,
            9 => Self::OptionalObject,
            10 => Self::OptionalTuple,
            11 => Self::Union,
            _ => crate::libc::abort_with(b"typy runtime: a list has an unknown item kind\n"),
        }
    }
}

/// The type of a list's items: a kind, and for a tuple its descriptor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ItemType {
    kind: ItemKind,
    tuple: *const TupleType,
    /// Whether the items are of an open type, `object` or `Any`: objects of any type, which
    /// a write through `Any` may add to (TYP-25, ADR-0126).
    open: bool,
}

impl From<ItemKind> for ItemType {
    fn from(kind: ItemKind) -> Self {
        Self {
            kind,
            tuple: core::ptr::null(),
            open: false,
        }
    }
}

impl ItemType {
    /// Returns the type whose kind has the code `kind`, with the descriptor `tuple` for tuples.
    pub(crate) fn of(kind: u32, tuple: *const TupleType) -> Self {
        if kind == OPEN_ITEMS {
            return Self {
                open: true,
                ..Self::from(ItemKind::Object)
            };
        }
        match ItemKind::from_code(kind) {
            ItemKind::Tuple => Self::tuple(tuple),
            kind @ (ItemKind::OptionalTuple | ItemKind::Union) => Self {
                kind,
                tuple,
                open: false,
            },
            kind => Self::from(kind),
        }
    }

    /// Returns the code a collection keeps for this type: its kind's, or the code of open
    /// items.
    pub(crate) fn code(self) -> u32 {
        if self.open {
            OPEN_ITEMS
        } else {
            self.kind as u32
        }
    }

    /// Returns whether the items are of an open type, which takes any object.
    pub(crate) const fn is_open(self) -> bool {
        self.open
    }

    /// Returns the type of the values an optional item holds when it is not `None`, or `None`
    /// for a type that is not optional.
    pub(crate) fn base(self) -> Option<Self> {
        Some(match self.kind {
            ItemKind::OptionalInt => Self::from(ItemKind::Int),
            ItemKind::OptionalFloat => Self::from(ItemKind::Float),
            ItemKind::OptionalBool => Self::from(ItemKind::Bool),
            ItemKind::OptionalObject => Self::from(ItemKind::Object),
            // SAFETY: an optional tuple's descriptor is the pair of its flag and its tuple,
            // which may be a union.
            ItemKind::OptionalTuple => unsafe { crate::tuple::field_type(self.tuple, 1) },
            _ => return None,
        })
    }

    /// Returns whether an optional item is `None`.
    ///
    /// # Safety
    ///
    /// `item` is a live item of this optional type.
    pub(crate) unsafe fn is_none(self, item: u64) -> bool {
        match self.kind {
            ItemKind::OptionalFloat => item == NONE_FLOAT,
            ItemKind::OptionalBool => item == 2,
            // SAFETY: the caller passes the address of a live pair; its flag is item 0.
            ItemKind::OptionalTuple => unsafe { crate::tuple::field(self.tuple, item, 0) == 0 },
            _ => item == 0,
        }
    }

    /// Returns the value an optional item holds that is not `None`: the item itself, or for a
    /// tuple the address of the tuple inside the pair.
    ///
    /// # Safety
    ///
    /// `item` is a live item of this optional type.
    unsafe fn unwrapped(self, item: u64) -> u64 {
        match self.kind {
            // SAFETY: the caller passes the address of a live pair; its tuple is item 1.
            ItemKind::OptionalTuple => unsafe { crate::tuple::field(self.tuple, item, 1) },
            _ => item,
        }
    }

    /// Returns what an item holds: itself for a type that is not optional, `None`, or the value
    /// of an optional item with the value's type.
    ///
    /// # Safety
    ///
    /// `item` is a live item of this type.
    unsafe fn held(self, item: u64) -> Held {
        if self.kind == ItemKind::Union {
            // SAFETY: the caller passes the address of a live union; its tag, an inline
            // `int`, names the slot after it that holds the value.
            return unsafe {
                let tag = crate::word::inline_value(
                    crate::tuple::field(self.tuple, item, 0).cast_signed(),
                );
                let slot = usize::try_from(tag).unwrap_or(0) + 1;
                Held::Value(
                    crate::tuple::field_type(self.tuple, slot),
                    crate::tuple::field(self.tuple, item, slot),
                )
            };
        }
        let Some(base) = self.base() else {
            return Held::Plain;
        };
        // SAFETY: the caller's guarantee.
        unsafe {
            if self.is_none(item) {
                Held::None
            } else {
                Held::Value(base, self.unwrapped(item))
            }
        }
    }

    /// Returns the value an item holds with the value's type: the item itself for a type that
    /// is not optional or a union, and `None` for `None` of an optional item.
    ///
    /// # Safety
    ///
    /// `item` is a live item of this type.
    pub(crate) unsafe fn held_value(self, item: u64) -> Option<(Self, u64)> {
        // SAFETY: the caller's guarantee.
        match unsafe { self.held(item) } {
            Held::Plain => Some((self, item)),
            Held::None => None,
            // A union's member may itself be optional.
            // SAFETY: the value is a live item of its type.
            Held::Value(ty, value) => unsafe { ty.held_value(value) },
        }
    }

    /// Returns the type of tuple items laid out by `tuple`.
    pub(crate) const fn tuple(tuple: *const TupleType) -> Self {
        Self {
            kind: ItemKind::Tuple,
            tuple,
            open: false,
        }
    }

    /// Returns the kind.
    pub(crate) const fn kind(self) -> ItemKind {
        self.kind
    }

    /// Returns the descriptor of tuple items, or null.
    pub(crate) const fn descriptor(self) -> *const TupleType {
        self.tuple
    }

    /// Returns the number of eight-byte words an item takes.
    pub(crate) fn words(self) -> usize {
        match self.kind {
            // SAFETY: a tuple item type always has a live descriptor, emitted by the compiler.
            ItemKind::Tuple | ItemKind::OptionalTuple | ItemKind::Union => unsafe {
                (*self.tuple).words()
            },
            _ => 1,
        }
    }

    /// Returns the item stored at `slot`: its eight bytes, or for a tuple the slot's address.
    ///
    /// # Safety
    ///
    /// `slot` points to an item of this type.
    pub(crate) unsafe fn load(self, slot: *const u64) -> u64 {
        match self.kind {
            ItemKind::Tuple | ItemKind::OptionalTuple | ItemKind::Union => {
                slot.expose_provenance() as u64
            }
            // SAFETY: the caller passes a slot that holds an item.
            _ => unsafe { *slot },
        }
    }

    /// Writes `item` into `slot`, without counting a reference: its eight bytes, or for a
    /// tuple the words at the address `item` holds.
    ///
    /// # Safety
    ///
    /// `slot` has room for an item of this type, and `item` is one, which does not overlap it.
    pub(crate) unsafe fn store(self, slot: *mut u64, item: u64) {
        // SAFETY: the caller passes a slot with room for the item and a live item.
        unsafe {
            match self.kind {
                ItemKind::Tuple | ItemKind::OptionalTuple | ItemKind::Union => {
                    core::ptr::copy_nonoverlapping(address(item), slot, self.words());
                }
                _ => *slot = item,
            }
        }
    }

    /// Adds a reference to every object an item holds.
    ///
    /// # Safety
    ///
    /// `item` is a live item of this type.
    pub(crate) unsafe fn retain(self, item: u64) {
        // SAFETY: the caller passes a live item; its bits are an `int` word, a pointer or an
        // address.
        unsafe {
            match self.kind {
                ItemKind::Int | ItemKind::OptionalInt => {
                    crate::refcount::typy_rt_int_increment(item.cast_signed());
                }
                ItemKind::Object | ItemKind::OptionalObject => {
                    crate::refcount::typy_rt_increment(pointer(item));
                }
                ItemKind::Tuple => crate::tuple::retain(self.tuple, item),
                // Only the value held is live: an optional tuple's pair holds nothing for
                // `None`, and a union only the slot its tag names.
                ItemKind::OptionalTuple | ItemKind::Union => {
                    if let Held::Value(ty, value) = self.held(item) {
                        ty.retain(value);
                    }
                }
                ItemKind::Float
                | ItemKind::Bool
                | ItemKind::NoneValue
                | ItemKind::OptionalFloat
                | ItemKind::OptionalBool => {}
            }
        }
    }

    /// Drops a reference to every object an item holds.
    ///
    /// # Safety
    ///
    /// `item` is a live item of this type that the caller holds references for.
    pub(crate) unsafe fn release(self, item: u64) {
        // SAFETY: the caller passes a live item it holds references for.
        unsafe {
            match self.kind {
                ItemKind::Int | ItemKind::OptionalInt => {
                    crate::refcount::typy_rt_int_decrement(item.cast_signed());
                }
                ItemKind::Object | ItemKind::OptionalObject => {
                    crate::refcount::typy_rt_decrement(pointer(item));
                }
                ItemKind::Tuple => crate::tuple::release(self.tuple, item),
                ItemKind::OptionalTuple | ItemKind::Union => {
                    if let Held::Value(ty, value) = self.held(item) {
                        ty.release(value);
                    }
                }
                ItemKind::Float
                | ItemKind::Bool
                | ItemKind::NoneValue
                | ItemKind::OptionalFloat
                | ItemKind::OptionalBool => {}
            }
        }
    }

    /// Returns `left == right` for two items of this type, as CPython compares them.
    #[allow(
        clippy::float_cmp,
        reason = "Python's `==` on floats is IEEE equality, under which `nan` is not equal to itself"
    )]
    ///
    /// # Safety
    ///
    /// Both are live items of this type.
    pub(crate) unsafe fn equal(self, left: u64, right: u64) -> bool {
        // SAFETY: the caller passes live items of this type.
        match unsafe { (self.held(left), self.held(right)) } {
            (Held::Plain, _) | (_, Held::Plain) => {}
            (Held::None, Held::None) => return true,
            (Held::Value(left_type, left), Held::Value(right_type, right)) => {
                // SAFETY: both are live values of their types.
                return unsafe { values_equal(left_type, left, right_type, right) };
            }
            _ => return false,
        }
        let equal_code = inline(0).unwrap_or(1);
        match self.kind {
            ItemKind::Bool => left == right,
            ItemKind::NoneValue => true,
            ItemKind::Float => same_float(left, right),
            // SAFETY: the caller passes live `int` words.
            ItemKind::Int => unsafe {
                crate::int::typy_rt_int_compare(left.cast_signed(), right.cast_signed(), equal_code)
            },
            // SAFETY: the caller passes pointers to live objects of one type.
            ItemKind::Object => unsafe { same_or_equal(pointer(left), pointer(right)) },
            // SAFETY: the caller passes the addresses of two live tuples of this layout.
            ItemKind::Tuple => unsafe { crate::tuple::equal(self.tuple, left, right) },
            _ => unreachable!("an optional item is compared by its base"),
        }
    }

    /// Returns whether `left` and `right` stand in the comparison whose code is the `int` word
    /// `comparison`, as CPython orders two items of this type: numbers by value, and strings,
    /// lists and tuples item by item. `None` is not ordered; the checker refuses it.
    ///
    /// # Safety
    ///
    /// Both are live items of this type.
    #[allow(
        clippy::float_cmp,
        reason = "Python's comparisons on floats are IEEE comparisons, under which `nan` is unordered"
    )]
    pub(crate) unsafe fn order(self, left: u64, right: u64, comparison: i64) -> bool {
        // The checker orders no optional item; only a list whose items are all values reaches
        // here, and two `None` items are equal.
        // SAFETY: the caller passes live items of this type.
        match unsafe { (self.held(left), self.held(right)) } {
            (Held::Plain, _) | (_, Held::Plain) => {}
            (Held::Value(base, left), Held::Value(_, right)) => {
                // SAFETY: both are live values of the optional type's base.
                return unsafe { base.order(left, right, comparison) };
            }
            _ => return crate::compare::holds(core::cmp::Ordering::Equal, comparison),
        }
        match self.kind {
            ItemKind::Bool | ItemKind::NoneValue => {
                crate::compare::holds(left.cmp(&right), comparison)
            }
            ItemKind::Float => {
                let (left, right) = (f64::from_bits(left), f64::from_bits(right));
                match crate::word::inline_value(comparison) {
                    0 => left == right,
                    1 => left != right,
                    2 => left < right,
                    3 => left <= right,
                    4 => left > right,
                    _ => left >= right,
                }
            }
            // SAFETY: the caller passes live `int` words.
            ItemKind::Int => unsafe {
                crate::int::typy_rt_int_compare(left.cast_signed(), right.cast_signed(), comparison)
            },
            // SAFETY: the caller passes pointers to live objects of one type.
            ItemKind::Object => unsafe { objects_order(pointer(left), pointer(right), comparison) },
            // SAFETY: the caller passes the addresses of two live tuples of this layout.
            ItemKind::Tuple => unsafe { crate::tuple::order(self.tuple, left, right, comparison) },
            _ => unreachable!("an optional item is ordered by its base"),
        }
    }

    /// Returns `hash(item)`, the value CPython gives an equal item (ADR-0010). A list is not
    /// hashable, and the checker refuses one where a hash is needed.
    ///
    /// # Safety
    ///
    /// `item` is a live item of this type.
    pub(crate) unsafe fn hash(self, item: u64) -> i64 {
        // SAFETY: the caller passes a live item of this type.
        match unsafe { self.held(item) } {
            Held::None => return crate::hash::NONE,
            // SAFETY: a live value of the optional type's base.
            Held::Value(base, value) => return unsafe { base.hash(value) },
            Held::Plain => {}
        }
        match self.kind {
            ItemKind::Bool => i64::from(item != 0),
            ItemKind::NoneValue => crate::hash::NONE,
            ItemKind::Float => crate::hash::float(f64::from_bits(item)),
            // SAFETY: the caller passes a live `int` word.
            ItemKind::Int => unsafe { crate::hash::int(item.cast_signed()) },
            // SAFETY: the caller passes a pointer to a live object.
            ItemKind::Object => unsafe { object_hash(pointer(item)) },
            // SAFETY: the caller passes the address of a live tuple of this layout.
            ItemKind::Tuple => unsafe { crate::tuple::hash(self.tuple, item) },
            _ => unreachable!("an optional item is hashed by its base"),
        }
    }

    /// Returns the name CPython's messages give the class of an item: `int`, `float`, `bool`,
    /// `NoneType`, `tuple`, or an object's class, `_io.TextIOWrapper` for a text file.
    ///
    /// # Safety
    ///
    /// `item` is a live item of this type.
    pub(crate) unsafe fn class_name(self, item: u64) -> &'static str {
        // SAFETY: the caller passes a live item of this type.
        let Some((ty, value)) = (unsafe { self.held_value(item) }) else {
            return "NoneType";
        };
        match ty.kind {
            ItemKind::Int | ItemKind::OptionalInt => "int",
            ItemKind::Float | ItemKind::OptionalFloat => "float",
            ItemKind::Bool | ItemKind::OptionalBool => "bool",
            ItemKind::NoneValue => "NoneType",
            ItemKind::Tuple | ItemKind::OptionalTuple => "tuple",
            // SAFETY: a live object, whose header names its type.
            ItemKind::Object | ItemKind::OptionalObject | ItemKind::Union => unsafe {
                let object = pointer(value);
                if (*object).type_id == crate::header::TEXT_FILE_TYPE_ID {
                    "_io.TextIOWrapper"
                } else {
                    crate::type_object::type_of(object).name()
                }
            },
        }
    }

    /// Returns the truth of an item, as `bool(item)` gives it: a number is true when it is not
    /// zero, a `str`, a list or a tuple when it is not empty, and `None` never.
    ///
    /// # Safety
    ///
    /// `item` is a live item of this type.
    pub(crate) unsafe fn is_true(self, item: u64) -> bool {
        // SAFETY: the caller passes a live item of this type.
        match unsafe { self.held(item) } {
            Held::None => return false,
            // SAFETY: a live value of the optional type's base.
            Held::Value(base, value) => return unsafe { base.is_true(value) },
            Held::Plain => {}
        }
        match self.kind {
            ItemKind::Bool => item != 0,
            ItemKind::NoneValue => false,
            // A large integer is never zero, because zero is always inline.
            ItemKind::Int => item.cast_signed() != inline(0).unwrap_or(1),
            ItemKind::Float => f64::from_bits(item) != 0.0,
            // SAFETY: the caller passes a pointer to a live object.
            ItemKind::Object => unsafe { object_is_true(pointer(item)) },
            // SAFETY: a tuple item type always has a live descriptor.
            ItemKind::Tuple => unsafe { (*self.tuple).length != 0 },
            _ => unreachable!("an optional item is tested by its base"),
        }
    }

    /// Returns `repr(item)`; only an `int` of more than 4300 digits raises.
    ///
    /// # Safety
    ///
    /// `item` is a live item of this type.
    pub(crate) unsafe fn repr(self, item: u64) -> Raising<*mut StrObject> {
        // SAFETY: the caller passes a live item of this type.
        match unsafe { self.held(item) } {
            Held::None => return Raising::ok(crate::string::from_str("None")),
            // SAFETY: a live value of the optional type's base.
            Held::Value(base, value) => return unsafe { base.repr(value) },
            Held::Plain => {}
        }
        match self.kind {
            // SAFETY: the caller passes a live `int` word.
            ItemKind::Int => unsafe { crate::int::typy_rt_int_to_str(item.cast_signed()) },
            ItemKind::Float => {
                Raising::ok(crate::float::typy_rt_float_to_str(f64::from_bits(item)))
            }
            ItemKind::Bool => Raising::ok(crate::string::from_str(if item == 0 {
                "False"
            } else {
                "True"
            })),
            ItemKind::NoneValue => Raising::ok(crate::string::from_str("None")),
            // SAFETY: the caller passes a pointer to a live object.
            ItemKind::Object => unsafe { object_repr(pointer(item)) },
            // SAFETY: the caller passes the address of a live tuple of this layout.
            ItemKind::Tuple => unsafe { crate::tuple::repr(self.tuple, item) },
            _ => unreachable!("an optional item is written by its base"),
        }
    }
}

impl ItemType {
    /// Returns `str(item)`: the text of a `str`, the `str` of an object whose type writes one,
    /// and otherwise `repr(item)`.
    ///
    /// # Safety
    ///
    /// `item` is a live item of this type.
    pub(crate) unsafe fn str(self, item: u64) -> Raising<*mut StrObject> {
        // SAFETY: the caller passes a live item of this type.
        let (kind, value) = match unsafe { self.held(item) } {
            Held::Value(base, value) => (base.kind, value),
            Held::Plain => (self.kind, item),
            Held::None => return Raising::ok(crate::string::from_str("None")),
        };
        if kind != ItemKind::Object {
            // SAFETY: the caller passes a live item of this type.
            return unsafe { self.repr(item) };
        }
        let object = pointer(value);
        // SAFETY: the item points to a live object, and its type's function takes it.
        unsafe {
            if (*object).type_id == crate::header::STR_TYPE_ID {
                crate::refcount::typy_rt_increment(object);
                return Raising::ok(object.cast());
            }
            match type_of(object).str {
                Some(str) => str(object),
                None => object_repr(object),
            }
        }
    }
}

/// What an item holds, as `ItemType::held` reads it.
enum Held {
    /// An item of a type that is not optional.
    Plain,
    /// `None` of an optional item.
    None,
    /// The value an optional item holds, with the value's type.
    Value(ItemType, u64),
}

/// The bits of `None` of a `float | None`: a signalling NaN that no float operation produces,
/// since every operation gives a quiet NaN (ADR-0011).
pub(crate) const NONE_FLOAT: u64 = 0x7ff4_0000_0000_0001;

/// Returns the words an item address points to.
fn address(item: u64) -> *const u64 {
    core::ptr::with_exposed_provenance(usize::try_from(item).unwrap_or(0))
}

/// Returns the object an item points to.
fn pointer(item: u64) -> *mut ObjectHeader {
    core::ptr::with_exposed_provenance_mut(usize::try_from(item).unwrap_or(0))
}

/// Returns whether an object is true: with its type's test, or true when it has none.
///
/// # Safety
///
/// `object` points to a live object.
unsafe fn object_is_true(object: *mut ObjectHeader) -> bool {
    // SAFETY: the caller passes a live object, and its type's function takes it.
    unsafe {
        match type_of(object).truth {
            Some(truth) => truth(object),
            None => true,
        }
    }
}

/// Returns whether objects of the type `type_id` are `str` or `bytes`.
const fn is_text(type_id: u32) -> bool {
    type_id == crate::header::STR_TYPE_ID || type_id == crate::header::BYTES_TYPE_ID
}

/// Returns the hash of an object of a hashable type.
///
/// # Safety
///
/// `object` points to a live object.
#[allow(
    clippy::cast_ptr_alignment,
    reason = "every object comes from malloc, a frame block or a static, aligned for every type, and starts with its header"
)]
unsafe fn object_hash(object: *mut ObjectHeader) -> i64 {
    // SAFETY: the caller passes a live object, and its type's function takes it.
    unsafe {
        // Text is the commonest key, so it is hashed without looking up its type (NFR-21).
        if is_text((*object).type_id) {
            return crate::hash::text(object.cast::<StrObject>());
        }
        match type_of(object).hash {
            Some(hash) => hash(object),
            None => crate::libc::abort_with(
                b"typy runtime: a hash was asked of an object without one\n",
            ),
        }
    }
}

/// Returns `left == right` for two values of two item types, as CPython compares them: two of
/// one type by that type, two numbers by value, two tuples item by item, and two of other
/// types never equal. The members of a union reach here with their own types (ADR-0027).
///
/// # Safety
///
/// Each is a live value of its type.
pub(crate) unsafe fn values_equal(
    left_type: ItemType,
    left: u64,
    right_type: ItemType,
    right: u64,
) -> bool {
    if left_type == right_type {
        // SAFETY: the caller's guarantee.
        return unsafe { left_type.equal(left, right) };
    }
    // An optional or a union of one type is compared with a value of another as the value it
    // holds, and `None` as `None`.
    if left_type.base().is_some()
        || right_type.base().is_some()
        || left_type.kind == ItemKind::Union
        || right_type.kind == ItemKind::Union
    {
        // SAFETY: the caller's guarantee.
        let held = unsafe { (left_type.held_value(left), right_type.held_value(right)) };
        return match held {
            (None, None) => true,
            (None, Some((ty, _))) | (Some((ty, _)), None) => ty.kind == ItemKind::NoneValue,
            // SAFETY: each is the live value an item holds.
            (Some((a, l)), Some((b, r))) => unsafe { values_equal(a, l, b, r) },
        };
    }
    match (left_type.kind, right_type.kind) {
        (ItemKind::Object, ItemKind::Object) => {
            // SAFETY: the caller passes live objects.
            unsafe { same_or_equal(pointer(left), pointer(right)) }
        }
        (ItemKind::Tuple, ItemKind::Tuple) => {
            // SAFETY: the caller passes live tuples of these layouts, whose items are live.
            unsafe {
                crate::tuple::equal_across(
                    left_type.tuple,
                    left,
                    right_type.tuple,
                    right,
                    |a, l, b, r| values_equal(a, l, b, r),
                )
            }
        }
        // A `bool` is the `int` 0 or 1.
        (ItemKind::Bool, _) => {
            // SAFETY: the caller's guarantee.
            unsafe {
                values_equal(
                    ItemType::from(ItemKind::Int),
                    int_of_bool(left),
                    right_type,
                    right,
                )
            }
        }
        (_, ItemKind::Bool) => {
            // SAFETY: the caller's guarantee.
            unsafe {
                values_equal(
                    left_type,
                    left,
                    ItemType::from(ItemKind::Int),
                    int_of_bool(right),
                )
            }
        }
        // SAFETY: the caller passes a live `int` word.
        (ItemKind::Int, ItemKind::Float) => unsafe {
            int_equals_float(left, f64::from_bits(right))
        },
        // SAFETY: the caller passes a live `int` word.
        (ItemKind::Float, ItemKind::Int) => unsafe {
            int_equals_float(right, f64::from_bits(left))
        },
        // An object item, as a collection of open items holds one, equals an item held
        // otherwise when the objects they make are equal (TYP-25).
        (ItemKind::Object, _) | (_, ItemKind::Object) => {
            // SAFETY: the caller passes live items of these types; each object is released.
            unsafe {
                let (left, right) = (left_type.object(left), right_type.object(right));
                let equal = same_or_equal(left, right);
                crate::refcount::typy_rt_decrement(left);
                crate::refcount::typy_rt_decrement(right);
                equal
            }
        }
        _ => false,
    }
}

/// Returns true when a finite float is a whole number; every one of 2**63 or more is.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    reason = "below 2**63 a float converts to an i64 and back unchanged exactly when it is whole"
)]
pub(crate) fn is_whole(float: f64) -> bool {
    float.abs() >= 9_223_372_036_854_775_808.0 || (float as i64) as f64 == float
}

/// Returns the `int` word of a `bool` item, 0 or 1.
fn int_of_bool(item: u64) -> u64 {
    inline(i64::from(item != 0)).unwrap_or(1).cast_unsigned()
}

/// Returns `word == float` for an `int` and a `float`, exactly, as CPython compares them: a
/// float that is not a whole number, or not finite, equals no `int`.
///
/// # Safety
///
/// `word` is an `int` word whose large integer is live.
pub(super) unsafe fn int_equals_float(word: u64, float: f64) -> bool {
    if !float.is_finite() || !is_whole(float) {
        return false;
    }
    let converted = crate::float::typy_rt_float_to_int(float).value;
    // SAFETY: both are `int` words; the converted one is new and released here.
    unsafe {
        let equal =
            crate::int::typy_rt_int_compare(word.cast_signed(), converted, inline(0).unwrap_or(1));
        crate::refcount::typy_rt_int_decrement(converted);
        equal
    }
}

/// Returns whether two float items are the same in a container: equal, or of the same bits,
/// which is one value stored twice, as CPython finds a NaN by its identity (ADR-0171).
#[allow(
    clippy::float_cmp,
    reason = "Python's `==` on floats is IEEE equality; the same bits stand for one value stored twice"
)]
pub(crate) fn same_float(left: u64, right: u64) -> bool {
    left == right || f64::from_bits(left) == f64::from_bits(right)
}

/// Returns whether two objects are equal as a container compares its items: the same object,
/// or two `float` objects of the same bits, before `==`, as CPython's
/// `PyObject_RichCompareBool` tests identity first (ADR-0171).
///
/// # Safety
///
/// Each points to a live object with a valid header.
pub(crate) unsafe fn same_or_equal(left: *mut ObjectHeader, right: *mut ObjectHeader) -> bool {
    // SAFETY: the caller's guarantee.
    unsafe {
        core::ptr::eq(left, right)
            || crate::boxed::same_float_objects(left, right)
            || objects_equal(left, right)
    }
}

/// Returns `left == right` for two objects, as CPython compares them; without a test of its
/// own, a type's objects are equal only to themselves.
///
/// # Safety
///
/// Both point to live objects.
pub(crate) unsafe fn objects_equal(left: *mut ObjectHeader, right: *mut ObjectHeader) -> bool {
    // SAFETY: the caller passes live objects, and each type's function takes its own.
    unsafe {
        // Two strings, or two `bytes`, compare by their data without looking up their type,
        // as text is the commonest key (NFR-21).
        let type_id = (*left).type_id;
        if type_id == (*right).type_id && is_text(type_id) {
            return crate::string::narrow::same_text(left.cast(), right.cast());
        }
        // An `int`, a `float` and a `bool` compare by their numbers, also with each other, as
        // values of type `object` hold them (TYP-23).
        if crate::boxed::holds_number(left) && crate::boxed::holds_number(right) {
            return crate::boxed::numbers_equal(left, right);
        }
        let (left_type, right_type) = (type_of(left), type_of(right));
        if !core::ptr::eq(left_type, right_type) {
            // Objects of two types, as a union of objects holds them: a built-in type is equal
            // only to its own objects, and a class's `__eq__`, whose slot tests the other
            // object's class, decides for its instances, the left one first (TYP-14).
            let class_equal =
                |ty: &crate::type_object::TypeObject| ty.equal.filter(|_| !ty.fields.is_null());
            return match (class_equal(left_type), class_equal(right_type)) {
                (Some(equal), _) => equal(left, right),
                (None, Some(equal)) => equal(right, left),
                (None, None) => core::ptr::eq(left, right),
            };
        }
        match left_type.equal {
            Some(equal) => equal(left, right),
            None => core::ptr::eq(left, right),
        }
    }
}

/// Returns whether two values of two item types stand in the comparison `comparison`, as
/// their objects order: each value boxed as its type holds it, then the two objects ordered
/// as `objects_order` orders them, with CPython's `TypeError` left with the runtime for two
/// that do not order (TYP-25).
///
/// # Safety
///
/// Each is a live value of its type.
pub(crate) unsafe fn values_order(
    left_type: ItemType,
    left: u64,
    right_type: ItemType,
    right: u64,
    comparison: i64,
) -> bool {
    // SAFETY: the caller's guarantee; both objects made here are released.
    unsafe {
        let (left, right) = (left_type.object(left), right_type.object(right));
        let ordered = objects_order(left, right, comparison);
        crate::refcount::typy_rt_decrement(left);
        crate::refcount::typy_rt_decrement(right);
        ordered
    }
}

/// Returns whether two objects stand in the comparison `comparison`, as CPython orders them:
/// two of one type, or two instances of a class and a class derived from it, through the
/// type's function, and two numbers by their values; sets order as subsets and supersets. Any
/// other pair, which an `object` or an `Any` value may hold, is not ordered: CPython's
/// `TypeError` waits with the runtime, as the error of a slot's method does (ADR-0039,
/// TYP-25).
///
/// # Safety
///
/// Both point to live objects.
unsafe fn objects_order(
    left: *mut ObjectHeader,
    right: *mut ObjectHeader,
    comparison: i64,
) -> bool {
    // SAFETY: the caller passes live objects, and a type's function takes two of its kind.
    unsafe {
        let (left_type, right_type) = (type_of(left), type_of(right));
        if let Some(order) = left_type.order
            && ordered_alike(left, right)
        {
            return order(left, right, comparison);
        }
        if crate::boxed::holds_number(left) && crate::boxed::holds_number(right) {
            return crate::boxed::numbers_compared(left, right, comparison);
        }
        crate::slot::typy_rt_slot_failed(crate::not_implemented::unordered(
            crate::compare::symbol(comparison),
            left_type,
            right_type,
        ));
        false
    }
}

/// Returns true when the order function of `left`'s type takes `right`: an object of the same
/// type, or an instance when both are instances of a class and a class derived from it.
///
/// # Safety
///
/// Both point to live objects.
unsafe fn ordered_alike(left: *mut ObjectHeader, right: *mut ObjectHeader) -> bool {
    // SAFETY: the caller's guarantee; a type's base is null or a live type.
    unsafe {
        let (left_type, right_type) = (type_of(left), type_of(right));
        if core::ptr::eq(left_type, right_type) {
            return true;
        }
        let instances = (*left).type_id == crate::header::INSTANCE_TYPE_ID
            && (*right).type_id == crate::header::INSTANCE_TYPE_ID;
        instances && (derives(left_type, right_type) || derives(right_type, left_type))
    }
}

/// Returns true when the class `class` is `base` or derives from it.
///
/// # Safety
///
/// `class` is a live type, whose bases are live or null.
unsafe fn derives(
    class: &crate::type_object::TypeObject,
    base: &crate::type_object::TypeObject,
) -> bool {
    let mut current: *const crate::type_object::TypeObject = class;
    while !current.is_null() {
        if core::ptr::eq(current, base) {
            return true;
        }
        // SAFETY: the caller's guarantee.
        current = unsafe { (*current).base };
    }
    false
}

/// Returns `repr(object)` with the function of the object's type.
///
/// # Safety
///
/// `object` points to a live object.
unsafe fn object_repr(object: *mut ObjectHeader) -> Raising<*mut StrObject> {
    // SAFETY: the caller passes a live object, and its type's function takes it.
    unsafe {
        match type_of(object).repr {
            Some(repr) => repr(object),
            None => {
                crate::libc::abort_with(b"typy runtime: a list holds an object it cannot write\n")
            }
        }
    }
}
