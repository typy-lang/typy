//! The methods of the built-in collections an `Any` value reaches, and the arguments each
//! takes, with CPython 3.15's `TypeError` for any others (TYP-25).

use crate::dict::DictObject;
use crate::exception::{ExceptionKind, ExceptionObject};
use crate::header::{DICT_TYPE_ID, LIST_TYPE_ID, ObjectHeader, SET_TYPE_ID, TUPLE_TYPE_ID};
use crate::message::MessageBuffer;
use crate::string::StrObject;

/// The collection a method belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Owner {
    List,
    Tuple,
    Dict,
    Set,
}

impl Owner {
    /// Returns the collection `object` is, or `None` for another object.
    ///
    /// # Safety
    ///
    /// `object` points to a live object.
    unsafe fn of(object: *mut ObjectHeader) -> Option<Self> {
        // SAFETY: the caller's guarantee.
        match unsafe { (*object).type_id } {
            LIST_TYPE_ID => Some(Self::List),
            TUPLE_TYPE_ID => Some(Self::Tuple),
            DICT_TYPE_ID => Some(Self::Dict),
            SET_TYPE_ID => Some(Self::Set),
            _ => None,
        }
    }

    /// Returns the name of the type, as CPython's messages give it.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Tuple => "tuple",
            Self::Dict => "dict",
            Self::Set => "set",
        }
    }
}

/// How a method takes its positional arguments, which decides how CPython words the error
/// for any other number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Takes {
    /// None: `list.clear() takes no arguments (1 given)`.
    Nothing,
    /// One: `list.append() takes exactly one argument (0 given)`.
    One,
    /// From the first number to the second: `pop expected at most 1 argument, got 2`.
    Between(usize, usize),
    /// Any number, each an iterable.
    Many,
    /// None, and the keywords `key` and `reverse`: `list.sort`.
    Keywords,
}

/// A method an `Any` value reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Method {
    Append,
    Extend,
    Insert,
    Remove,
    Pop,
    Clear,
    Index,
    Count,
    Reverse,
    Copy,
    Sort,
    Keys,
    Values,
    Items,
    Get,
    PopItem,
    SetDefault,
    Update,
    Add,
    Discard,
    Union,
    Intersection,
    Difference,
    SymmetricDifference,
    IsSubset,
    IsSuperset,
    IsDisjoint,
    IntersectionUpdate,
    DifferenceUpdate,
    SymmetricDifferenceUpdate,
}

/// A method of a collection, under its name, with the arguments it takes.
#[derive(Debug)]
pub(super) struct Entry {
    pub(super) owner: Owner,
    pub(super) name: &'static str,
    pub(super) takes: Takes,
    pub(super) method: Method,
}

/// Returns the entry of a method.
const fn entry(owner: Owner, name: &'static str, takes: Takes, method: Method) -> Entry {
    Entry {
        owner,
        name,
        takes,
        method,
    }
}

/// Each method an `Any` value reaches, as CPython 3.15 defines it.
static METHODS: [Entry; 40] = {
    use Method as M;
    use Owner::{Dict, List, Set, Tuple};
    use Takes::{Between, Keywords, Many, Nothing, One};
    [
        entry(List, "append", One, M::Append),
        entry(List, "extend", One, M::Extend),
        entry(List, "insert", Between(2, 2), M::Insert),
        entry(List, "remove", One, M::Remove),
        entry(List, "pop", Between(0, 1), M::Pop),
        entry(List, "clear", Nothing, M::Clear),
        entry(List, "index", Between(1, 3), M::Index),
        entry(List, "count", One, M::Count),
        entry(List, "reverse", Nothing, M::Reverse),
        entry(List, "copy", Nothing, M::Copy),
        entry(List, "sort", Keywords, M::Sort),
        entry(Tuple, "index", Between(1, 3), M::Index),
        entry(Tuple, "count", One, M::Count),
        entry(Dict, "keys", Nothing, M::Keys),
        entry(Dict, "values", Nothing, M::Values),
        entry(Dict, "items", Nothing, M::Items),
        entry(Dict, "get", Between(1, 2), M::Get),
        entry(Dict, "pop", Between(1, 2), M::Pop),
        entry(Dict, "popitem", Nothing, M::PopItem),
        entry(Dict, "setdefault", Between(1, 2), M::SetDefault),
        entry(Dict, "update", Between(0, 1), M::Update),
        entry(Dict, "clear", Nothing, M::Clear),
        entry(Dict, "copy", Nothing, M::Copy),
        entry(Set, "add", One, M::Add),
        entry(Set, "remove", One, M::Remove),
        entry(Set, "discard", One, M::Discard),
        entry(Set, "pop", Nothing, M::Pop),
        entry(Set, "clear", Nothing, M::Clear),
        entry(Set, "copy", Nothing, M::Copy),
        entry(Set, "union", Many, M::Union),
        entry(Set, "intersection", Many, M::Intersection),
        entry(Set, "difference", Many, M::Difference),
        entry(Set, "symmetric_difference", One, M::SymmetricDifference),
        entry(Set, "update", Many, M::Update),
        entry(Set, "issubset", One, M::IsSubset),
        entry(Set, "issuperset", One, M::IsSuperset),
        entry(Set, "isdisjoint", One, M::IsDisjoint),
        entry(Set, "intersection_update", Many, M::IntersectionUpdate),
        entry(Set, "difference_update", Many, M::DifferenceUpdate),
        entry(
            Set,
            "symmetric_difference_update",
            One,
            M::SymmetricDifferenceUpdate,
        ),
    ]
};

/// Returns the entry of the method `name` of `receiver`, or `None` when the receiver is no
/// list, tuple, dict or set, or its type has no such method.
///
/// # Safety
///
/// `name` points to a live `str`, and `receiver` to a live object.
pub(super) unsafe fn lookup(
    name: *const StrObject,
    receiver: *mut ObjectHeader,
) -> Option<&'static Entry> {
    // SAFETY: the caller's guarantee.
    let (owner, name) = unsafe { (Owner::of(receiver)?, crate::string::ascii_bytes(name)?) };
    METHODS
        .iter()
        .find(|entry| entry.owner == owner && entry.name.as_bytes() == name)
}

impl Entry {
    /// Returns CPython's `TypeError` for a call with `given` positional arguments and the
    /// entries of `keywords`, or null when the method takes them.
    ///
    /// # Safety
    ///
    /// `keywords` points to a live dict of `str` keys.
    pub(super) unsafe fn refused(
        &self,
        given: usize,
        keywords: *const DictObject,
    ) -> *mut ExceptionObject {
        // SAFETY: the caller's guarantee.
        let named = unsafe { (*keywords).used };
        if self.takes == Takes::Keywords {
            // SAFETY: the caller's guarantee.
            return unsafe { sort_refused(given, keywords) };
        }
        let mut message = MessageBuffer::new();
        // Only `dict.update` takes keywords, each an entry to add.
        if named > 0 && !(self.owner == Owner::Dict && self.method == Method::Update) {
            self.qualified(&mut message);
            message.push_str(" takes no keyword arguments");
            return message.raise(ExceptionKind::TypeError);
        }
        match self.takes {
            Takes::Nothing if given > 0 => {
                self.qualified(&mut message);
                message.push_str(" takes no arguments (");
            }
            Takes::One if given != 1 => {
                self.qualified(&mut message);
                message.push_str(" takes exactly one argument (");
            }
            Takes::Between(least, most) if given < least || given > most => {
                message.push_str(self.name);
                message.push_str(" expected ");
                let bound = if given < least { least } else { most };
                if least != most {
                    message.push_str(if given < least {
                        "at least "
                    } else {
                        "at most "
                    });
                }
                message.push_number(i64::try_from(bound).unwrap_or(0));
                message.push_str(if bound == 1 {
                    " argument, got "
                } else {
                    " arguments, got "
                });
                message.push_number(i64::try_from(given).unwrap_or(0));
                return message.raise(ExceptionKind::TypeError);
            }
            _ => return core::ptr::null_mut(),
        }
        message.push_number(i64::try_from(given).unwrap_or(0));
        message.push_str(" given)");
        message.raise(ExceptionKind::TypeError)
    }

    /// Writes the method's name as CPython qualifies it: `list.append()`.
    fn qualified(&self, message: &mut MessageBuffer) {
        message.push_str(self.owner.name());
        message.push_str(".");
        message.push_str(self.name);
        message.push_str("()");
    }
}

/// Returns CPython's `TypeError` for a call of `list.sort` with positional arguments or a
/// keyword other than `key` and `reverse`, or null.
///
/// # Safety
///
/// `keywords` points to a live dict of `str` keys.
unsafe fn sort_refused(given: usize, keywords: *const DictObject) -> *mut ExceptionObject {
    let mut message = MessageBuffer::new();
    if given > 0 {
        message.push_str("sort() takes no positional arguments");
        return message.raise(ExceptionKind::TypeError);
    }
    // SAFETY: the caller's guarantee; each live key is a `str`.
    unsafe {
        for position in (*keywords).live_entries() {
            let name = core::ptr::with_exposed_provenance::<StrObject>(
                usize::try_from((*keywords).key(position)).unwrap_or(0),
            );
            let known = crate::string::ascii_bytes(name)
                .is_some_and(|text| text == b"key" || text == b"reverse");
            if !known {
                message.push_str("sort() got an unexpected keyword argument '");
                message.push_text(name);
                message.push_str("'");
                return message.raise(ExceptionKind::TypeError);
            }
        }
    }
    core::ptr::null_mut()
}
