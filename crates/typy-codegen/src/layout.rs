//! The binary layout of values and static objects that generated code shares with the runtime (detailed design section 10.2).

/// The reference count of an object that is never freed; the runtime does not write it.
pub const IMMORTAL: u32 = u32::MAX;
/// The type ID of `str` objects.
pub const STR_TYPE_ID: u32 = 1;
/// The type ID of a `bytes` object, a `str` object of one byte per code point.
pub const BYTES_TYPE_ID: u32 = 6;
/// The type ID of exception objects.
pub const EXCEPTION_TYPE_ID: u32 = 2;

/// The bytes of an exception's fixed part, which a class's attributes follow; the runtime's
/// `exception::PREFIX`, which its tests pin to this number.
pub(crate) const EXCEPTION_PREFIX: u32 = 96;
/// The bytes of a dict object, which the attributes of an instance of a class derived from
/// `dict` follow; the runtime's `DictObject`, whose size its tests pin to this number (CLS-48).
pub(crate) const DICT_PREFIX: u32 = 96;
/// The bytes of a list object, which the attributes of an instance of a class derived from
/// `list` follow; the runtime's `ListObject`, whose size its tests pin to this number (CLS-48).
pub(crate) const LIST_PREFIX: u32 = 56;
/// The type ID of large integers.
pub const BIG_INT_TYPE_ID: u32 = 3;
/// The type ID of a type object, such as a class's (ADR-0012).
pub(crate) const TYPE_TYPE_ID: u32 = 10;
/// The type ID of a module object (MOD-10).
pub(crate) const MODULE_TYPE_ID: u32 = 15;
/// The type ID of a type alias object (SMT-12).
pub(crate) const TYPE_ALIAS_TYPE_ID: u32 = 19;
/// The type ID of a function object (FUN-05, ADR-0060).
pub(crate) const FUNCTION_TYPE_ID: u32 = 24;
/// The type ID of the object of a built-in function used as a value, laid out as a
/// function object (FUN-08, ADR-0077).
pub(crate) const BUILTIN_FUNCTION_TYPE_ID: u32 = 28;
/// The type ID of the object of a method of a built-in type read through the type, such as
/// `str.upper`, laid out as a function object (FUN-08, ADR-0077).
pub(crate) const METHOD_DESCRIPTOR_TYPE_ID: u32 = 29;
/// The type ID of the object of a built-in type called as a function, such as `int` in
/// `key=int`, laid out as a function object (FUN-14, ADR-0077).
pub(crate) const BUILTIN_TYPE_FUNCTION_TYPE_ID: u32 = 31;
/// The type ID of a typing value, such as `list[int]` read as a value (TYP-18).
pub(crate) const TYPING_VALUE_TYPE_ID: u32 = 36;
/// The type ID of a library a `ctypes` declaration loads: the header, then its name as a
/// `str`, or null for `CDLL(None)` (FFI-09, ADR-0164).
pub(crate) const FOREIGN_LIBRARY_TYPE_ID: u32 = 39;
/// The type ID of a C function held as a value, laid out as a function object (FFI-09,
/// ADR-0164).
pub(crate) const FOREIGN_FUNCTION_TYPE_ID: u32 = 40;
/// The smallest integer held inline: -2^62.
pub const INLINE_MIN: i128 = -(1 << 62);
/// The largest integer held inline: 2^62 - 1.
pub const INLINE_MAX: i128 = (1 << 62) - 1;

/// How an integer constant is held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntEncoding {
    /// A tagged word: the value shifted left by one, with the lowest bit set.
    Inline(i64),
    /// A large integer: its sign and its magnitude as 64-bit limbs, least significant first.
    Big {
        /// True for a negative value.
        negative: bool,
        /// The magnitude; the last limb is not zero.
        limbs: Vec<u64>,
    },
}

/// Returns the encoding of an integer written as decimal digits with an optional leading `-`.
#[must_use]
pub fn encode_int(text: &str) -> IntEncoding {
    let (negative, digits) = text
        .strip_prefix('-')
        .map_or((false, text), |rest| (true, rest));
    if let Ok(magnitude) = digits.parse::<i128>() {
        let value = if negative { -magnitude } else { magnitude };
        if (INLINE_MIN..=INLINE_MAX).contains(&value) {
            let word = i64::try_from(value).unwrap_or(0);
            return IntEncoding::Inline(word.wrapping_shl(1) | 1);
        }
    }
    let mut limbs: Vec<u64> = vec![0];
    for digit in digits.bytes().filter(u8::is_ascii_digit) {
        let mut carry = u128::from(digit - b'0');
        for limb in &mut limbs {
            let product = u128::from(*limb) * 10 + carry;
            *limb = u64::try_from(product & u128::from(u64::MAX)).unwrap_or(0);
            carry = product >> 64;
        }
        if carry > 0 {
            limbs.push(u64::try_from(carry).unwrap_or(0));
        }
    }
    // A limb is added only for a carry, so the top limb is never zero.
    IntEncoding::Big { negative, limbs }
}

/// The width of each code point of a string, chosen as the narrowest that holds every code point (PEP 393).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrKind {
    /// One byte: code points up to U+00FF.
    Latin1 = 1,
    /// Two bytes: code points up to U+FFFF.
    Ucs2 = 2,
    /// Four bytes.
    Ucs4 = 4,
}

/// Returns a string's kind and its code points.
#[must_use]
pub fn encode_str(text: &str) -> (StrKind, Vec<u32>) {
    let points: Vec<u32> = text.chars().map(u32::from).collect();
    (str_kind(&points), points)
}

/// Returns the narrowest kind that holds every code point of `points`.
#[must_use]
pub(crate) fn str_kind(points: &[u32]) -> StrKind {
    let largest = points.iter().copied().max().unwrap_or(0);
    if largest <= 0xFF {
        StrKind::Latin1
    } else if largest <= 0xFFFF {
        StrKind::Ucs2
    } else {
        StrKind::Ucs4
    }
}

#[cfg(test)]
mod tests;
