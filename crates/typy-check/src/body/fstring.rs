//! Checks f-strings: each replacement field formats a value of any type, with its
//! conversion and its format specification, whose own fields are checked the same way
//! (LEX-07).

use typy_diagnostics::Span;
use typy_source::syntax;

use super::BodyChecker;
use crate::typed::{Conversion, FStringPart, FormattedValue, TypedExpr, TypedExprKind};
use crate::types::Type;

impl BodyChecker<'_> {
    /// Checks an f-string, which is a `str`.
    pub(super) fn fstring(&mut self, parts: &[syntax::FStringPart], span: Span) -> TypedExpr {
        let parts = self.fstring_parts(parts);
        Self::typed(TypedExprKind::FString(parts), Type::Str, span)
    }

    fn fstring_parts(&mut self, parts: &[syntax::FStringPart]) -> Vec<FStringPart> {
        let mut checked = Vec::with_capacity(parts.len());
        for part in parts {
            match part {
                syntax::FStringPart::Literal(text) => {
                    checked.push(FStringPart::Literal(text.clone()));
                }
                syntax::FStringPart::Field(field) => {
                    // `{x = }` writes its text, then `repr(x)` unless it has a conversion or
                    // a format specification.
                    if let Some(debug) = &field.debug {
                        checked.push(FStringPart::Literal(debug.clone()));
                    }
                    // `args` and `code` are written as text here, `repr` for `!r` and a
                    // debug field without a format, so no conversion follows.
                    let repr = field.conversion == Some('r')
                        || (field.conversion.is_none()
                            && field.debug.is_some()
                            && field.spec.is_none());
                    let written = match field.conversion {
                        None | Some('s' | 'r') => self.written_part(&field.value, repr),
                        _ => None,
                    };
                    if let Some(value) = written {
                        let spec = field.spec.as_ref().map(|spec| self.fstring_parts(spec));
                        checked.push(FStringPart::Field(Box::new(FormattedValue {
                            value,
                            conversion: None,
                            spec,
                        })));
                        continue;
                    }
                    let value = self.expression(&field.value);
                    self.check_typing_text(&value);
                    let conversion = match field.conversion {
                        Some('s') => Some(Conversion::Str),
                        Some('r') => Some(Conversion::Repr),
                        Some('a') => Some(Conversion::Ascii),
                        _ if field.debug.is_some() && field.spec.is_none() => {
                            Some(Conversion::Repr)
                        }
                        _ => None,
                    };
                    let spec = field.spec.as_ref().map(|spec| self.fstring_parts(spec));
                    // A member of an `IntEnum` or a `StrEnum` formats as its value, by its
                    // value's `__format__` (CLS-44).
                    let mixed = self.enum_mixed(&value);
                    let value = if conversion.is_none() && spec.is_some() && !mixed {
                        self.enum_value(value)
                    } else {
                        value
                    };
                    // A mixin member formats as the text `str()` gives it (CLS-47).
                    let conversion = if mixed && conversion.is_none() && spec.is_some() {
                        Some(Conversion::Str)
                    } else {
                        conversion
                    };
                    checked.push(FStringPart::Field(Box::new(FormattedValue {
                        value,
                        conversion,
                        spec,
                    })));
                }
            }
        }
        checked
    }
}
