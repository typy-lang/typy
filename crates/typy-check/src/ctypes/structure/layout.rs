//! The layout of a structure or a union, as CPython 3.15 computes it in `ctypes._layout`: GCC's,
//! which Linux and macOS use, or Microsoft's when `_layout_` or `_pack_` asks for it (FFI-11).

use super::{BitField, StructureClass, StructureField, StructureLayout};
use crate::ctypes::{CData, CType};

/// The class attributes a layout reads: `_pack_`, `_align_` and `_layout_`, each `None` when
/// the class and its bases do not set it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct LayoutOptions {
    /// `_pack_`: the largest alignment a field takes.
    pub(crate) pack: Option<u64>,
    /// `_align_`: the least alignment of the whole.
    pub(crate) align: Option<u64>,
    /// `_layout_`: `Some(true)` for `"ms"`, `Some(false)` for `"gcc-sysv"`.
    pub(crate) microsoft: Option<bool>,
}

impl LayoutOptions {
    /// Returns these options, each taken from `base` where this class does not set it, as a
    /// class attribute is inherited.
    #[must_use]
    pub(crate) fn inheriting(self, base: Option<&StructureClass>) -> Self {
        let Some(base) = base else {
            return self;
        };
        Self {
            pack: self.pack.or(base.options.pack),
            align: self.align.or(base.options.align),
            microsoft: self.microsoft.or(base.options.microsoft),
        }
    }

    /// Returns whether CPython warns that `_pack_` without `_layout_` asks for Microsoft's
    /// layout, a warning that names the removal of that default in Python 3.19.
    #[must_use]
    pub(crate) const fn warns(self) -> bool {
        self.microsoft.is_none() && matches!(self.pack, Some(pack) if pack != 0)
    }
}

/// A field a layout places: its name, its class, and its width in bits for a bit field.
pub(crate) struct FieldRequest {
    pub(crate) name: String,
    pub(crate) class: CData,
    pub(crate) bits: Option<u32>,
}

/// Why CPython refuses a layout when the class is made, with its message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LayoutError(pub(crate) String);

/// Returns whether a bit field of class `class` is allowed: an integer or a `c_bool`.
fn takes_bits(class: &CData) -> bool {
    matches!(
        class.scalar(),
        Some(
            CType::Int8
                | CType::UInt8
                | CType::Int16
                | CType::UInt16
                | CType::Int32
                | CType::UInt32
                | CType::Int64
                | CType::UInt64
                | CType::Bool
        )
    )
}

fn round_down(value: i64, multiple: i64) -> i64 {
    value.div_euclid(multiple) * multiple
}

fn round_up(value: i64, multiple: i64) -> i64 {
    (value + multiple - 1).div_euclid(multiple) * multiple
}

fn word(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn unsigned(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

/// Where the next field goes, as `ctypes._layout` counts it.
#[derive(Default)]
struct Cursor {
    /// In GCC's layout, the next free bit; in Microsoft's, the bits used of the current unit,
    /// counted back from its end, so never positive.
    next_bit: i64,
    /// In Microsoft's layout, the end of the current unit.
    next_byte: i64,
    /// In Microsoft's layout, the bits of the current unit's type.
    last_bits: i64,
    /// The bytes the fields placed so far take.
    struct_size: i64,
}

impl Cursor {
    /// Places a field of `bit_size` bits of a type of `type_bits` bits aligned to
    /// `type_align` bytes as GCC does: at the next free bit, unless it would cross an object
    /// of its type, then at the next boundary of that type. Returns its offset and first bit.
    fn place_gcc(&mut self, bit_size: i64, type_bits: i64, type_align: i64) -> (i64, i64) {
        let type_bit_align = type_align * 8;
        let slot_end = round_down(self.next_bit, type_bit_align) + type_bits;
        if self.next_bit + bit_size > slot_end {
            self.next_bit = round_up(self.next_bit, type_bit_align);
        }
        let offset = round_down(self.next_bit, type_bit_align) / 8;
        let bit_offset = self.next_bit - 8 * offset;
        self.next_bit += bit_size;
        self.struct_size = round_up(self.next_bit, 8) / 8;
        (offset, bit_offset)
    }

    /// Places a field as Microsoft's compiler does: in the current unit when the field's type
    /// has its size and the bits fit, in a new unit otherwise. Returns its offset and first
    /// bit.
    fn place_microsoft(
        &mut self,
        bit_size: i64,
        (type_bits, type_size): (i64, i64),
        type_align: i64,
    ) -> (i64, i64) {
        if 0 < self.next_bit + bit_size || type_bits != self.last_bits {
            self.next_byte = round_up(self.next_byte, type_align) + type_size;
            self.last_bits = type_bits;
            self.next_bit = -self.last_bits;
        }
        let offset = self.next_byte - self.last_bits / 8;
        let bit_offset = self.last_bits + self.next_bit;
        self.next_bit += bit_size;
        self.struct_size = self.next_byte;
        (offset, bit_offset)
    }
}

/// Returns the layout of a structure, or of a union when `union`, of `fields` after those of
/// `base`, with `options`, or CPython's error for it.
pub(crate) fn lay_out(
    union: bool,
    base: Option<&StructureClass>,
    options: LayoutOptions,
    requests: Vec<FieldRequest>,
) -> Result<StructureLayout, LayoutError> {
    let pack = options.pack;
    let gcc = match options.microsoft {
        Some(microsoft) => !microsoft,
        None => !matches!(pack, Some(pack) if pack != 0),
    };
    if pack.is_some() && gcc {
        return Err(LayoutError(
            "_pack_ is not compatible with gcc-sysv layout".to_owned(),
        ));
    }
    let mut align = word(options.align.unwrap_or(1).max(1));
    let mut cursor = Cursor::default();
    let (mut fields, anonymous) = match base {
        Some(base) => {
            align = align.max(word(base.align()));
            cursor.struct_size = word(base.size());
            if gcc {
                cursor.next_bit = cursor.struct_size * 8;
            } else {
                cursor.next_byte = cursor.struct_size;
            }
            (base.fields().to_vec(), base.anonymous().to_vec())
        }
        None => (Vec::new(), Vec::new()),
    };
    let mut union_size = 0;
    for request in requests {
        if union {
            cursor.last_bits = 0;
            cursor.next_bit = 0;
            cursor.next_byte = 0;
        }
        let type_size = word(request.class.size());
        let bit_size = match request.bits {
            Some(bits) => {
                if !takes_bits(&request.class) {
                    return Err(LayoutError(format!(
                        "bit fields not allowed for type {}",
                        request.class.class_name()
                    )));
                }
                let bits = i64::from(bits);
                if bits <= 0 || bits > type_size * 8 {
                    return Err(LayoutError(format!(
                        "number of bits invalid for bit field '{}'",
                        request.name
                    )));
                }
                bits
            }
            None => type_size * 8,
        };
        let type_bits = type_size * 8;
        let mut type_align = word(request.class.align()).max(1);
        let (offset, bit_offset) = if gcc {
            cursor.place_gcc(bit_size, type_bits, type_align)
        } else {
            if let Some(pack) = pack.filter(|pack| *pack != 0) {
                type_align = type_align.min(word(pack));
            }
            cursor.place_microsoft(bit_size, (type_bits, type_size), type_align)
        };
        let bits = request.bits.map(|size| BitField {
            offset: u32::try_from(bit_offset).unwrap_or(0),
            size,
        });
        fields.push(StructureField {
            name: request.name,
            class: request.class,
            offset: unsigned(offset),
            bits,
        });
        align = align.max(type_align);
        if union {
            union_size = union_size.max(cursor.struct_size);
        }
    }
    let total = if union {
        union_size
    } else {
        cursor.struct_size
    };
    Ok(StructureLayout {
        fields,
        anonymous,
        size: unsigned(round_up(total, align)),
        align: unsigned(align),
    })
}

#[cfg(test)]
mod tests;
