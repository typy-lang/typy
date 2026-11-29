//! Evaluates the constants of a header: integer constant expressions, which give enumeration
//! values, array lengths and bit widths, and the values object-like macros stand for.

use crate::token::{Token, TokenKind};

/// What an object-like macro stands for, as a Python constant.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum MacroValue {
    Integer(i128),
    Float(f64),
    Bytes(Vec<u8>),
}

/// Returns the value of the macro body `tokens`: an integer constant expression, a floating
/// constant, possibly negated, or string literals, joined; `None` for anything else.
pub(crate) fn macro_value(
    tokens: &[Token],
    named: &dyn Fn(&str) -> Option<i128>,
) -> Option<MacroValue> {
    let inner = without_parentheses(tokens);
    if !inner.is_empty() && inner.iter().all(|token| token.kind == TokenKind::String) {
        let mut bytes = Vec::new();
        for token in inner {
            bytes.extend(string_bytes(&token.text)?);
        }
        return Some(MacroValue::Bytes(bytes));
    }
    let (negated, number) = match inner {
        [sign, number] if sign.is("-") => (true, number),
        [number] => (false, number),
        _ => return integer(tokens, named).map(MacroValue::Integer),
    };
    if number.kind == TokenKind::Number
        && let Some(value) = float(&number.text)
    {
        return Some(MacroValue::Float(if negated { -value } else { value }));
    }
    integer(tokens, named).map(MacroValue::Integer)
}

/// Returns `tokens` without the parentheses that enclose all of them.
fn without_parentheses(tokens: &[Token]) -> &[Token] {
    let mut inner = tokens;
    while let [first, middle @ .., last] = inner
        && first.is("(")
        && last.is(")")
        && closes_at_end(inner)
    {
        inner = middle;
    }
    inner
}

/// Returns true when the parenthesis that opens `tokens` closes at its last token.
fn closes_at_end(tokens: &[Token]) -> bool {
    let mut depth = 0_i32;
    for (position, token) in tokens.iter().enumerate() {
        if token.is("(") {
            depth += 1;
        } else if token.is(")") {
            depth -= 1;
            if depth == 0 {
                return position == tokens.len() - 1;
            }
        }
    }
    false
}

/// Returns the value of the integer constant expression `tokens`, reading names through
/// `named`; `None` when it is not one.
pub(crate) fn integer(tokens: &[Token], named: &dyn Fn(&str) -> Option<i128>) -> Option<i128> {
    let mut reader = Reader {
        tokens,
        position: 0,
        named,
    };
    let value = reader.conditional()?;
    (reader.position == tokens.len()).then_some(value)
}

/// Reads an expression from `tokens` by precedence.
struct Reader<'tokens, 'named> {
    tokens: &'tokens [Token],
    position: usize,
    named: &'named dyn Fn(&str) -> Option<i128>,
}

impl Reader<'_, '_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn eat(&mut self, text: &str) -> bool {
        if self.peek().is_some_and(|token| token.is(text)) {
            self.position += 1;
            return true;
        }
        false
    }

    /// Reads `test ? then : otherwise`, or a binary expression.
    fn conditional(&mut self) -> Option<i128> {
        let test = self.binary(0)?;
        if !self.eat("?") {
            return Some(test);
        }
        let then = self.conditional()?;
        if !self.eat(":") {
            return None;
        }
        let otherwise = self.conditional()?;
        Some(if test == 0 { otherwise } else { then })
    }

    /// Reads a binary expression of operators that bind at least as `level`.
    fn binary(&mut self, level: u8) -> Option<i128> {
        let mut left = self.unary()?;
        loop {
            let Some((operator, binds)) = self.peek().and_then(|token| binding(&token.text)) else {
                return Some(left);
            };
            if binds < level {
                return Some(left);
            }
            self.position += 1;
            let right = self.binary(binds + 1)?;
            left = apply(operator, left, right)?;
        }
    }

    /// Reads a unary expression, a cast to an integer type, or a primary one.
    fn unary(&mut self) -> Option<i128> {
        if self.eat("-") {
            return self.unary()?.checked_neg();
        }
        if self.eat("+") {
            return self.unary();
        }
        if self.eat("~") {
            return Some(!self.unary()?);
        }
        if self.eat("!") {
            return Some(i128::from(self.unary()? == 0));
        }
        if self.eat("(") {
            // A cast to an integer type keeps the value, as every cast a header's constants
            // make does.
            if self.peek().is_some_and(|token| is_type_word(&token.text)) {
                while self.peek().is_some_and(|token| is_type_word(&token.text)) {
                    self.position += 1;
                }
                if !self.eat(")") {
                    return None;
                }
                return self.unary();
            }
            let value = self.conditional()?;
            return self.eat(")").then_some(value);
        }
        let token = self.peek()?.clone();
        self.position += 1;
        match token.kind {
            TokenKind::Number => integer_literal(&token.text),
            TokenKind::Character => character(&token.text),
            TokenKind::Identifier => (self.named)(&token.text),
            _ => None,
        }
    }
}

/// Returns the operator `text` names and how tightly it binds, or `None` for no binary
/// operator.
fn binding(text: &str) -> Option<(&'static str, u8)> {
    let binds = match text {
        "||" => 1,
        "&&" => 2,
        "|" => 3,
        "^" => 4,
        "&" => 5,
        "==" | "!=" => 6,
        "<" | ">" | "<=" | ">=" => 7,
        "<<" | ">>" => 8,
        "+" | "-" => 9,
        "*" | "/" | "%" => 10,
        _ => return None,
    };
    let operator = [
        "||", "&&", "|", "^", "&", "==", "!=", "<", ">", "<=", ">=", "<<", ">>", "+", "-", "*",
        "/", "%",
    ]
    .into_iter()
    .find(|each| *each == text)?;
    Some((operator, binds))
}

/// Returns `left operator right`, or `None` when it overflows or divides by zero.
fn apply(operator: &str, left: i128, right: i128) -> Option<i128> {
    Some(match operator {
        "||" => i128::from(left != 0 || right != 0),
        "&&" => i128::from(left != 0 && right != 0),
        "|" => left | right,
        "^" => left ^ right,
        "&" => left & right,
        "==" => i128::from(left == right),
        "!=" => i128::from(left != right),
        "<" => i128::from(left < right),
        ">" => i128::from(left > right),
        "<=" => i128::from(left <= right),
        ">=" => i128::from(left >= right),
        "<<" => left.checked_shl(u32::try_from(right).ok()?)?,
        ">>" => left.checked_shr(u32::try_from(right).ok()?)?,
        "+" => left.checked_add(right)?,
        "-" => left.checked_sub(right)?,
        "*" => left.checked_mul(right)?,
        "/" => left.checked_div(right)?,
        _ => left.checked_rem(right)?,
    })
}

/// Returns true for a word an integer type is written with.
fn is_type_word(text: &str) -> bool {
    matches!(
        text,
        "int" | "long" | "short" | "char" | "signed" | "unsigned" | "size_t" | "_Bool"
    ) || text.ends_with("_t") && (text.starts_with("int") || text.starts_with("uint"))
}

/// Returns the value of an integer literal: decimal, hexadecimal, octal or binary, with any
/// suffix of `u` and `l`.
pub(crate) fn integer_literal(text: &str) -> Option<i128> {
    let digits = text.trim_end_matches(['u', 'U', 'l', 'L']);
    let lower = digits.to_ascii_lowercase();
    if let Some(hexadecimal) = lower.strip_prefix("0x") {
        return i128::from_str_radix(hexadecimal, 16).ok();
    }
    if let Some(binary) = lower.strip_prefix("0b") {
        return i128::from_str_radix(binary, 2).ok();
    }
    if lower.len() > 1
        && let Some(octal) = lower.strip_prefix('0')
    {
        return i128::from_str_radix(octal, 8).ok();
    }
    lower.parse().ok()
}

/// Returns the value of a floating constant, or `None` for an integer or anything else.
fn float(text: &str) -> Option<f64> {
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("0x") || !(lower.contains('.') || lower.contains('e')) {
        return None;
    }
    lower.trim_end_matches(['f', 'l']).parse().ok()
}

/// Returns the value of a character constant such as `'a'` or `'\n'`.
fn character(text: &str) -> Option<i128> {
    let bytes = string_bytes(text)?;
    match bytes.as_slice() {
        [one] => Some(i128::from(*one)),
        _ => None,
    }
}

/// Returns the bytes a string literal or a character constant stands for, its escapes
/// read as C reads them.
pub(crate) fn string_bytes(text: &str) -> Option<Vec<u8>> {
    let inner = text.get(1..text.len().checked_sub(1)?)?;
    let mut bytes = Vec::new();
    let mut characters = inner.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '\\' {
            let mut buffer = [0_u8; 4];
            bytes.extend_from_slice(character.encode_utf8(&mut buffer).as_bytes());
            continue;
        }
        let escaped = characters.next()?;
        let byte = match escaped {
            'n' => b'\n',
            't' => b'\t',
            'r' => b'\r',
            'a' => 7,
            'b' => 8,
            'f' => 12,
            'v' => 11,
            'x' => {
                let mut value = 0_u32;
                while let Some(digit) = characters.peek().and_then(|each| each.to_digit(16)) {
                    value = value * 16 + digit;
                    characters.next();
                }
                u8::try_from(value).ok()?
            }
            digit @ '0'..='7' => {
                let mut value = digit.to_digit(8)?;
                for _ in 0..2 {
                    match characters.peek().and_then(|each| each.to_digit(8)) {
                        Some(next) => {
                            value = value * 8 + next;
                            characters.next();
                        }
                        None => break,
                    }
                }
                u8::try_from(value).ok()?
            }
            other => u8::try_from(other).ok()?,
        };
        bytes.push(byte);
    }
    Some(bytes)
}

#[cfg(test)]
mod tests;
