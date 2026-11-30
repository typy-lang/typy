//! Reads declarators, which wrap a declaration's type in pointers, arrays and functions
//! around the name they declare, or around none in a parameter or a cast.

use super::specifiers::is_specifier_word;
use super::{Parser, Read, Unreadable};
use crate::c_type::{CType, Signature};
use crate::token::TokenKind;

/// One step from a declaration's type towards the declared name's.
enum Derivation {
    Pointer,
    Array(Option<u64>),
    Function(Vec<CType>, bool),
}

impl Parser<'_> {
    /// Reads a declarator of the type `base` and returns the name it declares, if any, with
    /// its type.
    pub(super) fn declarator(&mut self, base: CType) -> Read<(Option<String>, CType)> {
        let (name, derivations) = self.derivations()?;
        let ty = derivations
            .into_iter()
            .fold(base, |ty, derivation| match derivation {
                Derivation::Pointer => CType::Pointer(Box::new(ty)),
                Derivation::Array(length) => CType::Array(Box::new(ty), length),
                Derivation::Function(parameters, variadic) => {
                    CType::Function(Box::new(Signature {
                        result: ty,
                        parameters,
                        variadic,
                    }))
                }
            });
        Ok((name, ty))
    }

    /// Returns the declarator's name and its derivations, in the order they apply to the
    /// type: the pointers written first, then the suffixes from the last, then those of a
    /// declarator in parentheses.
    fn derivations(&mut self) -> Read<(Option<String>, Vec<Derivation>)> {
        let mut derivations = Vec::new();
        loop {
            self.skip_extensions();
            if self.eat("*") {
                derivations.push(Derivation::Pointer);
                while self.peek().is_some_and(|token| {
                    matches!(
                        token.text.as_str(),
                        "const" | "volatile" | "__const" | "_Atomic" | "restrict"
                    )
                }) {
                    self.position += 1;
                }
                continue;
            }
            break;
        }
        self.skip_extensions();
        let (name, inner) = if self.peek_is("(") && self.nested_follows() {
            self.position += 1;
            let nested = self.derivations()?;
            self.expect(")")?;
            nested
        } else if let Some(token) = self
            .peek()
            .filter(|token| token.kind == TokenKind::Identifier && !is_specifier_word(&token.text))
        {
            let name = token.text.clone();
            self.position += 1;
            (Some(name), Vec::new())
        } else {
            (None, Vec::new())
        };
        let mut suffixes = Vec::new();
        loop {
            self.skip_extensions();
            if self.eat("[") {
                if self.eat("]") {
                    suffixes.push(Derivation::Array(None));
                    continue;
                }
                let length = self.constant_until(&["]"])?;
                self.expect("]")?;
                let length = u64::try_from(length).map_err(|_| Unreadable)?;
                suffixes.push(Derivation::Array(Some(length)));
            } else if self.eat("(") {
                let (parameters, variadic) = self.parameters()?;
                suffixes.push(Derivation::Function(parameters, variadic));
            } else {
                break;
            }
        }
        derivations.extend(suffixes.into_iter().rev());
        derivations.extend(inner);
        Ok((name, derivations))
    }

    /// Returns true when the `(` at the reader's position opens a declarator in parentheses,
    /// rather than the parameters of a function without a name.
    fn nested_follows(&self) -> bool {
        match self.tokens.get(self.position + 1) {
            Some(token) if token.is("*") || token.is("(") || token.is("^") => true,
            Some(token) if token.kind == TokenKind::Identifier => {
                !(self.typedefs.contains(&token.text) || is_specifier_word(&token.text))
            }
            _ => false,
        }
    }

    /// Reads a function's parameter list after its `(`: each parameter's type, as C adjusts
    /// it, and whether `...` ends the list.
    fn parameters(&mut self) -> Read<(Vec<CType>, bool)> {
        let mut parameters = Vec::new();
        if self.eat(")") {
            return Ok((parameters, false));
        }
        if self.peek_is("void")
            && self
                .tokens
                .get(self.position + 1)
                .is_some_and(|token| token.is(")"))
        {
            self.position += 2;
            return Ok((parameters, false));
        }
        loop {
            if self.eat("...") {
                self.expect(")")?;
                return Ok((parameters, true));
            }
            let specifiers = self.specifiers()?;
            let (_, ty) = self.declarator(specifiers.ty)?;
            parameters.push(ty.adjusted());
            self.skip_extensions();
            if self.eat(",") {
                continue;
            }
            self.expect(")")?;
            return Ok((parameters, false));
        }
    }
}
