//! Reads the declarations of a preprocessed header: functions, variables, typedefs,
//! structures, unions and enumerations. The extensions of GCC and clang that system headers
//! use are passed over, a function's body is skipped, and a declaration the reader cannot
//! read is passed over to its end, so one it does not know never stops the others.

mod declarator;
mod specifiers;

use std::collections::{BTreeMap, BTreeSet};

use crate::c_type::CType;
use crate::declaration::{Declaration, DeclarationKind};
use crate::token::{Place, Token, TokenKind};

/// The reader's state over the tokens of one header.
pub(crate) struct Parser<'tokens> {
    tokens: &'tokens [Token],
    position: usize,
    /// The names typedefs have given so far, which a declaration's type may be.
    typedefs: BTreeSet<String>,
    /// The values of the enumeration constants so far, which constant expressions read.
    constants: BTreeMap<String, i128>,
    /// The declarations read so far, in order.
    declarations: Vec<Declaration>,
    /// The number of anonymous records so far, which name each.
    anonymous: u32,
}

/// The reason a declaration cannot be read, which ends it.
#[derive(Debug)]
pub(crate) struct Unreadable;

/// The result of reading part of a declaration.
pub(crate) type Read<T> = Result<T, Unreadable>;

impl<'tokens> Parser<'tokens> {
    /// Returns a reader over `tokens` that knows the names of `known` as typedefs.
    pub(crate) fn new(tokens: &'tokens [Token], known: impl IntoIterator<Item = String>) -> Self {
        Self {
            tokens,
            position: 0,
            typedefs: known.into_iter().collect(),
            constants: BTreeMap::new(),
            declarations: Vec::new(),
            anonymous: 0,
        }
    }

    /// Reads every declaration and returns them, with the values of the enumeration
    /// constants.
    pub(crate) fn read(mut self) -> (Vec<Declaration>, BTreeMap<String, i128>) {
        while self.position < self.tokens.len() {
            if self.eat(";") {
                continue;
            }
            let start = self.position;
            let place = self.place_of(start);
            if self.external_declaration().is_err() {
                self.recover(start);
                self.declarations.push(Declaration {
                    kind: DeclarationKind::Unreadable,
                    place,
                });
            }
        }
        (self.declarations, self.constants)
    }

    /// Reads one declaration at file scope, with its declarators, or a function definition.
    fn external_declaration(&mut self) -> Read<()> {
        let place = self.place_of(self.position);
        let specifiers = self.specifiers()?;
        if self.eat(";") {
            return Ok(());
        }
        loop {
            let (name, ty) = self.declarator(specifiers.ty.clone())?;
            self.skip_extensions();
            if self.peek_is("{") {
                // A function defined in the header is `static inline`, which no library
                // exports.
                self.skip_group()?;
                return Ok(());
            }
            if self.eat("=") {
                self.skip_initializer();
            }
            let name = name.ok_or(Unreadable)?;
            let kind = if specifiers.typedef {
                self.typedefs.insert(name.clone());
                DeclarationKind::Typedef { name, ty }
            } else {
                match ty {
                    CType::Function(signature) if !specifiers.local => DeclarationKind::Function {
                        name,
                        signature: *signature,
                    },
                    CType::Function(_) => DeclarationKind::Unreadable,
                    _ if specifiers.local => DeclarationKind::Unreadable,
                    _ => DeclarationKind::Variable { name },
                }
            };
            if kind != DeclarationKind::Unreadable {
                self.declarations.push(Declaration { kind, place });
            }
            if self.eat(",") {
                continue;
            }
            return if self.eat(";") {
                Ok(())
            } else {
                Err(Unreadable)
            };
        }
    }

    /// Passes over the rest of a declaration the reader could not read: to the `;` outside
    /// braces that ends it, or past a brace group at file scope, and always past one token.
    /// Parentheses are not counted, so one left open ends with its declaration.
    fn recover(&mut self, start: usize) {
        self.position = start;
        let mut depth = 0_i32;
        while let Some(token) = self.tokens.get(self.position) {
            self.position += 1;
            if token.kind != TokenKind::Punctuator {
                continue;
            }
            match token.text.as_str() {
                "{" => depth += 1,
                "}" => {
                    depth -= 1;
                    if depth <= 0 && !self.declarator_follows() {
                        return;
                    }
                }
                ";" if depth <= 0 => return,
                _ => {}
            }
        }
    }

    /// Returns true when the token after a brace group at file scope goes on with its
    /// declaration: a `;`, a pointer, an attribute, or a name that is no type, as after a
    /// structure's body; false when a new declaration starts, as after a function's body.
    fn declarator_follows(&self) -> bool {
        self.peek().is_some_and(|token| {
            token.is(";")
                || token.is("*")
                || token.text.starts_with("__attribute")
                || (token.kind == TokenKind::Identifier
                    && !specifiers::is_specifier_word(&token.text)
                    && !self.typedefs.contains(&token.text))
        })
    }

    /// Passes over an initializer, to the `,` or `;` that ends it.
    fn skip_initializer(&mut self) {
        let mut depth = 0_i32;
        while let Some(token) = self.tokens.get(self.position) {
            if token.kind == TokenKind::Punctuator {
                match token.text.as_str() {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => depth -= 1,
                    "," | ";" if depth <= 0 => return,
                    _ => {}
                }
            }
            self.position += 1;
        }
    }

    /// Passes over a group in parentheses, brackets or braces, from its opening token.
    fn skip_group(&mut self) -> Read<()> {
        let mut depth = 0_i32;
        while let Some(token) = self.tokens.get(self.position) {
            self.position += 1;
            if token.kind != TokenKind::Punctuator {
                continue;
            }
            match token.text.as_str() {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(());
                    }
                }
                _ => {}
            }
        }
        Err(Unreadable)
    }

    /// Passes over the extensions a declaration may carry: `__attribute__((...))`,
    /// `__asm__("...")` and `__declspec(...)`.
    fn skip_extensions(&mut self) {
        while let Some(token) = self.tokens.get(self.position) {
            let name = token.text.as_str();
            if token.kind != TokenKind::Identifier {
                return;
            }
            if matches!(
                name,
                "__attribute__" | "__attribute" | "__asm__" | "__asm" | "asm" | "__declspec"
            ) {
                self.position += 1;
                if self.peek_is("(") && self.skip_group().is_err() {
                    return;
                }
            } else if matches!(
                name,
                "__extension__"
                    | "__restrict"
                    | "__restrict__"
                    | "restrict"
                    | "__inline"
                    | "__inline__"
                    | "_Noreturn"
                    | "__wur"
            ) {
                self.position += 1;
            } else {
                return;
            }
        }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn peek_is(&self, text: &str) -> bool {
        self.peek().is_some_and(|token| token.is(text))
    }

    fn eat(&mut self, text: &str) -> bool {
        if self.peek_is(text) {
            self.position += 1;
            return true;
        }
        false
    }

    fn expect(&mut self, text: &str) -> Read<()> {
        if self.eat(text) {
            Ok(())
        } else {
            Err(Unreadable)
        }
    }

    /// Returns the place of the token at `position` in a header `typy bind` was given, or
    /// `None`.
    fn place_of(&self, position: usize) -> Option<Place> {
        self.tokens.get(position).and_then(|token| token.place)
    }

    /// Returns the value of the integer constant expression that runs to the first of `ends`
    /// at depth zero, and moves past the expression.
    fn constant_until(&mut self, ends: &[&str]) -> Read<i128> {
        let start = self.position;
        let mut depth = 0_i32;
        while let Some(token) = self.tokens.get(self.position) {
            if token.kind == TokenKind::Punctuator {
                match token.text.as_str() {
                    "(" | "[" => depth += 1,
                    ")" | "]" if depth > 0 => depth -= 1,
                    text if depth == 0 && ends.contains(&text) => break,
                    _ => {}
                }
            }
            self.position += 1;
        }
        let constants = &self.constants;
        crate::constant::integer(&self.tokens[start..self.position], &|name| {
            constants.get(name).copied()
        })
        .ok_or(Unreadable)
    }
}

#[cfg(test)]
mod tests;
