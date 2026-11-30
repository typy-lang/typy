//! Reads the declaration specifiers of a declaration: its storage class, and the type the
//! type specifiers, a typedef name, a structure, a union or an enumeration give.

use std::collections::BTreeMap;

use super::{Parser, Read, Unreadable};
use crate::c_type::{CType, RecordKind, Signedness, Width};
use crate::declaration::{Declaration, DeclarationKind, Field};
use crate::token::TokenKind;

/// What a declaration's specifiers say: its type, whether it declares typedefs, and whether
/// it is `static` or `inline`, which no library exports.
pub(super) struct Specifiers {
    pub(super) ty: CType,
    pub(super) typedef: bool,
    pub(super) local: bool,
}

/// How many times each type specifier word is written, by the word: `signed` for each of
/// its spellings, and `other` for a type no `ctypes` class has.
#[derive(Default)]
struct Words(BTreeMap<&'static str, u8>);

impl Words {
    /// Notes `word`, and returns false when it is no type specifier.
    fn note(&mut self, word: &str) -> bool {
        let key = match word {
            "void" => "void",
            "char" => "char",
            "short" => "short",
            "int" => "int",
            "long" => "long",
            "float" => "float",
            "double" => "double",
            "signed" | "__signed" | "__signed__" => "signed",
            "unsigned" => "unsigned",
            "_Bool" => "_Bool",
            "_Complex" | "__complex__" | "_Imaginary" | "__int128" | "_Float128" | "__float128"
            | "_Float16" | "_Float32" | "_Float64" | "_Float32x" | "_Float64x" => "other",
            _ => return false,
        };
        *self.0.entry(key).or_insert(0) += 1;
        true
    }

    fn has(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    fn any(&self) -> bool {
        !self.0.is_empty()
    }

    /// Returns the type the words give, or `None` for one with no `ctypes` class.
    fn ty(&self) -> Option<CType> {
        let signed = !self.has("unsigned");
        let long = self.0.get("long").copied().unwrap_or(0);
        Some(if self.has("other") {
            return None;
        } else if self.has("void") {
            CType::Void
        } else if self.has("_Bool") {
            CType::Bool
        } else if self.has("char") {
            CType::Char(match (self.has("signed"), self.has("unsigned")) {
                (true, _) => Signedness::Signed,
                (_, true) => Signedness::Unsigned,
                _ => Signedness::Plain,
            })
        } else if self.has("float") {
            CType::Float
        } else if self.has("double") {
            if long > 0 {
                CType::LongDouble
            } else {
                CType::Double
            }
        } else if self.has("short") {
            CType::Integer(Width::Short, signed)
        } else if long == 1 {
            CType::Integer(Width::Long, signed)
        } else if long >= 2 {
            CType::Integer(Width::LongLong, signed)
        } else {
            CType::Integer(Width::Int, signed)
        })
    }
}

/// Returns true for a word only a declaration's specifiers or qualifiers are.
pub(super) fn is_specifier_word(word: &str) -> bool {
    let mut words = Words::default();
    words.note(word)
        || matches!(
            word,
            "struct"
                | "union"
                | "enum"
                | "typedef"
                | "extern"
                | "static"
                | "inline"
                | "register"
                | "auto"
                | "const"
                | "volatile"
                | "__const"
                | "__volatile__"
                | "_Atomic"
                | "_Thread_local"
                | "__thread"
        )
}

impl Parser<'_> {
    /// Reads the specifiers that start a declaration or a parameter.
    pub(super) fn specifiers(&mut self) -> Read<Specifiers> {
        let mut words = Words::default();
        let (mut typedef, mut local) = (false, false);
        let mut ty: Option<CType> = None;
        loop {
            self.skip_extensions();
            let Some(token) = self.peek() else {
                break;
            };
            if token.kind != TokenKind::Identifier {
                break;
            }
            let word = token.text.clone();
            match word.as_str() {
                "typedef" => typedef = true,
                "static" | "inline" => local = true,
                "extern" | "register" | "auto" | "_Thread_local" | "__thread" | "const"
                | "volatile" | "__const" | "__volatile__" | "_Atomic" => {}
                "struct" | "union" => {
                    self.position += 1;
                    let kind = if word == "struct" {
                        RecordKind::Struct
                    } else {
                        RecordKind::Union
                    };
                    ty = Some(self.record(kind)?);
                    continue;
                }
                "enum" => {
                    self.position += 1;
                    ty = Some(self.enumeration()?);
                    continue;
                }
                _ if words.note(&word) => {}
                _ if ty.is_none() && !words.any() && self.typedefs.contains(&word) => {
                    ty = Some(CType::Named(word));
                }
                _ => break,
            }
            self.position += 1;
        }
        let ty = match ty {
            Some(ty) if !words.any() => ty,
            None if words.any() => words.ty().ok_or(Unreadable)?,
            _ => return Err(Unreadable),
        };
        Ok(Specifiers { ty, typedef, local })
    }

    /// Reads a structure or a union after its keyword: its tag, and its fields when they
    /// follow. A packed or aligned one has a layout `ctypes` gives otherwise, so it cannot be
    /// read.
    fn record(&mut self, kind: RecordKind) -> Read<CType> {
        let place = self.place_of(self.position);
        if self.record_attributes() {
            return Err(Unreadable);
        }
        let tag = match self.peek() {
            Some(token) if token.kind == TokenKind::Identifier => {
                let tag = token.text.clone();
                self.position += 1;
                tag
            }
            _ => {
                self.anonymous += 1;
                format!("<anonymous {}>", self.anonymous)
            }
        };
        if !self.eat("{") {
            if tag.starts_with('<') {
                return Err(Unreadable);
            }
            self.declarations.push(Declaration {
                kind: DeclarationKind::Record {
                    kind,
                    tag: tag.clone(),
                    fields: None,
                },
                place,
            });
            return Ok(CType::Record(kind, tag));
        }
        let mut fields = Vec::new();
        while !self.eat("}") {
            if self.eat(";") {
                continue;
            }
            self.fields(&mut fields)?;
        }
        if self.record_attributes() {
            return Err(Unreadable);
        }
        self.declarations.push(Declaration {
            kind: DeclarationKind::Record {
                kind,
                tag: tag.clone(),
                fields: Some(fields),
            },
            place,
        });
        Ok(CType::Record(kind, tag))
    }

    /// Reads the fields one declaration in a record declares.
    fn fields(&mut self, fields: &mut Vec<Field>) -> Read<()> {
        let specifiers = self.specifiers()?;
        if self.eat(";") {
            // A record without a declarator is an anonymous member.
            fields.push(Field {
                name: None,
                ty: specifiers.ty,
                bits: None,
            });
            return Ok(());
        }
        loop {
            let (name, ty) = if self.peek_is(":") {
                (None, specifiers.ty.clone())
            } else {
                self.declarator(specifiers.ty.clone())?
            };
            let bits = if self.eat(":") {
                let width = self.constant_until(&[",", ";"])?;
                Some(u32::try_from(width).map_err(|_| Unreadable)?)
            } else {
                None
            };
            self.skip_extensions();
            fields.push(Field { name, ty, bits });
            if self.eat(",") {
                continue;
            }
            return self.expect(";");
        }
    }

    /// Passes over the attributes before or after a record's body, and returns true when one
    /// packs or aligns it.
    fn record_attributes(&mut self) -> bool {
        let start = self.position;
        self.skip_extensions();
        self.tokens[start..self.position]
            .iter()
            .any(|token| token.text.contains("packed") || token.text.contains("aligned"))
    }

    /// Reads an enumeration after its keyword, keeping the values of its constants; its
    /// values are `int`.
    fn enumeration(&mut self) -> Read<CType> {
        let place = self.place_of(self.position);
        self.skip_extensions();
        if self
            .peek()
            .is_some_and(|token| token.kind == TokenKind::Identifier)
        {
            self.position += 1;
        }
        if !self.eat("{") {
            return Ok(CType::Enum);
        }
        let mut constants = Vec::new();
        let mut next = 0_i128;
        while !self.eat("}") {
            let Some(token) = self.peek() else {
                return Err(Unreadable);
            };
            if token.kind != TokenKind::Identifier {
                return Err(Unreadable);
            }
            let name = token.text.clone();
            self.position += 1;
            self.skip_extensions();
            if self.eat("=") {
                next = self.constant_until(&[",", "}"])?;
            }
            self.constants.insert(name.clone(), next);
            constants.push((name, next));
            next = next.checked_add(1).ok_or(Unreadable)?;
            if !self.eat(",") && !self.peek_is("}") {
                return Err(Unreadable);
            }
        }
        self.declarations.push(Declaration {
            kind: DeclarationKind::Enum { constants },
            place,
        });
        Ok(CType::Enum)
    }
}
