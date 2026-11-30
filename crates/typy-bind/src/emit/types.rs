//! Turns C types into the `ctypes` expressions a module writes for them.

use std::collections::BTreeMap;

use crate::c_type::{CType, RecordKind, Signedness, Width};

/// The `ctypes` class each common typedef of the C library names, which the module writes
/// without reading the system headers that define it.
const KNOWN: [(&str, &str); 21] = [
    ("size_t", "ctypes.c_size_t"),
    ("ssize_t", "ctypes.c_ssize_t"),
    ("ptrdiff_t", "ctypes.c_ssize_t"),
    ("intptr_t", "ctypes.c_ssize_t"),
    ("uintptr_t", "ctypes.c_size_t"),
    ("int8_t", "ctypes.c_int8"),
    ("int16_t", "ctypes.c_int16"),
    ("int32_t", "ctypes.c_int32"),
    ("int64_t", "ctypes.c_int64"),
    ("uint8_t", "ctypes.c_uint8"),
    ("uint16_t", "ctypes.c_uint16"),
    ("uint32_t", "ctypes.c_uint32"),
    ("uint64_t", "ctypes.c_uint64"),
    ("wchar_t", "ctypes.c_wchar"),
    ("bool", "ctypes.c_bool"),
    ("intmax_t", "ctypes.c_int64"),
    ("uintmax_t", "ctypes.c_uint64"),
    ("off_t", "ctypes.c_int64"),
    ("time_t", "ctypes.c_int64"),
    ("pid_t", "ctypes.c_int32"),
    ("uid_t", "ctypes.c_uint32"),
];

/// Returns the names `KNOWN` gives classes, which the reader takes as typedefs.
pub(crate) fn known_names() -> impl Iterator<Item = String> {
    KNOWN.iter().map(|(name, _)| (*name).to_owned())
}

/// What the module knows when it writes a type: the typedefs, the class each record is
/// written as, and the records the module leaves out, with why.
pub(crate) struct Types<'tables> {
    pub(crate) typedefs: &'tables BTreeMap<String, CType>,
    pub(crate) classes: &'tables BTreeMap<String, String>,
    pub(crate) left_out: &'tables BTreeMap<String, String>,
}

/// Why a type has no `ctypes` expression.
pub(crate) type Reason = String;

impl Types<'_> {
    /// Returns the `ctypes` expression of `ty`.
    pub(crate) fn expression(&self, ty: &CType) -> Result<String, Reason> {
        Ok(match ty {
            CType::Named(name) => return self.named(name),
            CType::Char(Signedness::Plain) => "ctypes.c_char".to_owned(),
            CType::Char(Signedness::Signed) => "ctypes.c_byte".to_owned(),
            CType::Char(Signedness::Unsigned) => "ctypes.c_ubyte".to_owned(),
            CType::Integer(width, signed) => integer(*width, *signed).to_owned(),
            CType::Bool => "ctypes.c_bool".to_owned(),
            CType::Float => "ctypes.c_float".to_owned(),
            CType::Double => "ctypes.c_double".to_owned(),
            CType::Enum => "ctypes.c_int".to_owned(),
            CType::Record(_, tag) => return self.record(tag),
            CType::Pointer(target) => return self.pointer(target),
            CType::Array(item, Some(length)) => format!("({} * {length})", self.expression(item)?),
            CType::Array(_, None) => return Err("an array without a length".to_owned()),
            CType::LongDouble => {
                return Err("`long double`, which has no `ctypes` class TyPy compiles".to_owned());
            }
            CType::Void => return Err("a value of `void`".to_owned()),
            CType::Function(_) => return Err("a function held by value".to_owned()),
        })
    }

    /// Returns the expression of a result of type `ty`: `None` for `void`.
    pub(crate) fn result(&self, ty: &CType) -> Result<String, Reason> {
        if self.resolved(ty) == &CType::Void {
            return Ok("None".to_owned());
        }
        self.expression(ty)
    }

    /// Returns the expression of a pointer to `target`: the string types of `char` and
    /// `wchar_t`, `c_void_p`, a `CFUNCTYPE` class of a function, or `POINTER`.
    fn pointer(&self, target: &CType) -> Result<String, Reason> {
        if matches!(target, CType::Named(name) if name == "wchar_t") {
            return Ok("ctypes.c_wchar_p".to_owned());
        }
        Ok(match self.resolved(target) {
            CType::Char(Signedness::Plain | Signedness::Signed) => "ctypes.c_char_p".to_owned(),
            CType::Void => "ctypes.c_void_p".to_owned(),
            CType::Function(signature) => {
                if signature.variadic {
                    return Err(
                        "a pointer to a function of a variable number of arguments".to_owned()
                    );
                }
                let mut parts = vec![self.result(&signature.result)?];
                for parameter in &signature.parameters {
                    parts.push(self.expression(parameter)?);
                }
                format!("ctypes.CFUNCTYPE({})", parts.join(", "))
            }
            _ => format!("ctypes.POINTER({})", self.expression(target)?),
        })
    }

    /// Returns the expression of the typedef `name`: the class `KNOWN` gives it, the class of
    /// the record it names, or the expression of its type.
    fn named(&self, name: &str) -> Result<String, Reason> {
        if let Some((_, class)) = KNOWN.iter().find(|(known, _)| *known == name) {
            return Ok((*class).to_owned());
        }
        match self.typedefs.get(name) {
            Some(ty) => self.expression(ty),
            None => Err(format!(
                "the type `{name}`, which the header does not define"
            )),
        }
    }

    /// Returns the class of the record `tag`.
    fn record(&self, tag: &str) -> Result<String, Reason> {
        if let Some(reason) = self.left_out.get(tag) {
            return Err(reason.clone());
        }
        self.classes
            .get(tag)
            .cloned()
            .ok_or_else(|| format!("the record `{tag}`, which the module leaves out"))
    }

    /// Returns `ty` after the typedefs it names, except those `KNOWN` gives a class.
    pub(crate) fn resolved<'ty>(&'ty self, mut ty: &'ty CType) -> &'ty CType {
        for _ in 0..64 {
            match ty {
                CType::Named(name) if !KNOWN.iter().any(|(known, _)| known == name) => {
                    match self.typedefs.get(name) {
                        Some(next) => ty = next,
                        None => return ty,
                    }
                }
                _ => return ty,
            }
        }
        ty
    }
}

/// Returns the `ctypes` class of an integer of `width`.
const fn integer(width: Width, signed: bool) -> &'static str {
    match (width, signed) {
        (Width::Short, true) => "ctypes.c_short",
        (Width::Short, false) => "ctypes.c_ushort",
        (Width::Int, true) => "ctypes.c_int",
        (Width::Int, false) => "ctypes.c_uint",
        (Width::Long, true) => "ctypes.c_long",
        (Width::Long, false) => "ctypes.c_ulong",
        (Width::LongLong, true) => "ctypes.c_longlong",
        (Width::LongLong, false) => "ctypes.c_ulonglong",
    }
}

/// Returns the base class of a record of `kind`.
pub(crate) const fn base(kind: RecordKind) -> &'static str {
    match kind {
        RecordKind::Struct => "ctypes.Structure",
        RecordKind::Union => "ctypes.Union",
    }
}
