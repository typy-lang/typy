//! Splits the C preprocessor's output into tokens, each marked with its place in a header
//! `typy bind` was given, or none for a line of a file those headers include, and keeps the
//! `#define` lines of those headers.

use crate::token::{Macro, Place, Token, TokenKind};

/// The tokens and the macros of the preprocessed headers.
#[derive(Debug, Default)]
pub(crate) struct Lexed {
    /// Every token of the translation unit, in order.
    pub(crate) tokens: Vec<Token>,
    /// The macros the headers themselves define, in order, last definition kept.
    pub(crate) macros: Vec<Macro>,
}

/// Returns the tokens of `text`, the output of `cc -E -dD`, where `header` gives the
/// position of the header `typy bind` was given whose path a line marker names, or `None`
/// for any other file.
pub(crate) fn lex(text: &str, header: &dyn Fn(&str) -> Option<usize>) -> Lexed {
    let mut lexed = Lexed::default();
    // The place the next line of text is, or `None` inside another file.
    let mut place: Option<Place> = None;
    for raw in text.lines() {
        let trimmed = raw.trim_start();
        if let Some(directive) = trimmed.strip_prefix('#') {
            place = directive_line(directive, header, place, &mut lexed);
            continue;
        }
        lex_line(raw, place, &mut lexed.tokens);
        place = next_line(place);
    }
    lexed
}

/// Returns the place of the line after `place`.
const fn next_line(place: Option<Place>) -> Option<Place> {
    match place {
        Some(Place { header, line }) => Some(Place {
            header,
            line: line + 1,
        }),
        None => None,
    }
}

/// Reads a directive line: a line marker `# N "file" flags` sets where the next line comes
/// from; a `#define` of a header is kept; any other directive is passed over.
fn directive_line(
    directive: &str,
    header: &dyn Fn(&str) -> Option<usize>,
    place: Option<Place>,
    lexed: &mut Lexed,
) -> Option<Place> {
    let directive = directive.trim_start();
    if let Some(rest) = directive.strip_prefix("define") {
        if let (Some(place), Some(defined)) = (place, define(rest)) {
            lexed.macros.retain(|each| each.name != defined.name);
            lexed.macros.push(Macro { place, ..defined });
        }
        return next_line(place);
    }
    if let Some(rest) = directive.strip_prefix("undef") {
        let name = rest.trim();
        lexed.macros.retain(|each| each.name != name);
        return next_line(place);
    }
    let mut parts = directive.splitn(2, ' ');
    let number = parts.next().and_then(|first| first.parse::<u32>().ok());
    let file = parts
        .next()
        .and_then(|rest| rest.trim_start().strip_prefix('"'))
        .and_then(|rest| rest.split_once('"'))
        .map(|(file, _)| file);
    match (number, file) {
        (Some(line), Some(file)) => header(file).map(|header| Place { header, line }),
        _ => next_line(place),
    }
}

/// Returns the macro a `#define` line defines: its name, its parameters for a function-like
/// macro, and the tokens of its body.
fn define(rest: &str) -> Option<Macro> {
    let rest = rest.strip_prefix(' ')?;
    let end = rest
        .find(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .unwrap_or(rest.len());
    let (name, after) = rest.split_at(end);
    if name.is_empty() {
        return None;
    }
    // A parenthesis right after the name makes a function-like macro.
    let function_like = after.starts_with('(');
    let body = if function_like {
        after.split_once(')').map_or("", |(_, body)| body)
    } else {
        after
    };
    let mut tokens = Vec::new();
    lex_line(body, None, &mut tokens);
    Some(Macro {
        name: name.to_owned(),
        function_like,
        body: tokens,
        place: Place { header: 0, line: 0 },
    })
}

/// Appends the tokens of one line of text, at `place`.
fn lex_line(text: &str, place: Option<Place>, tokens: &mut Vec<Token>) {
    let characters: Vec<char> = text.chars().collect();
    let mut position = 0;
    while position < characters.len() {
        let character = characters[position];
        if character.is_whitespace() {
            position += 1;
            continue;
        }
        let start = position;
        let kind = if (character == 'L' || character == 'u' || character == 'U')
            && matches!(characters.get(position + 1), Some('"' | '\''))
        {
            position = quoted_end(&characters, position + 1, characters[position + 1]);
            TokenKind::Wide
        } else if character.is_ascii_alphabetic() || character == '_' {
            position = scan(&characters, position, |each| {
                each.is_ascii_alphanumeric() || each == '_'
            });
            TokenKind::Identifier
        } else if character.is_ascii_digit()
            || (character == '.'
                && characters
                    .get(position + 1)
                    .is_some_and(char::is_ascii_digit))
        {
            position = number_end(&characters, position);
            TokenKind::Number
        } else if character == '"' || character == '\'' {
            position = quoted_end(&characters, position, character);
            if character == '"' {
                TokenKind::String
            } else {
                TokenKind::Character
            }
        } else {
            position += punctuator_length(&characters[position..]);
            TokenKind::Punctuator
        };
        tokens.push(Token {
            kind,
            text: characters[start..position].iter().collect(),
            place,
        });
    }
}

/// Returns the position after the run of characters from `start` that `keeps` accepts.
fn scan(characters: &[char], start: usize, keeps: impl Fn(char) -> bool) -> usize {
    let mut position = start;
    while position < characters.len() && keeps(characters[position]) {
        position += 1;
    }
    position
}

/// Returns the position after a number: digits, letters of a suffix or a hexadecimal
/// number, dots, and the sign of an exponent.
fn number_end(characters: &[char], start: usize) -> usize {
    let hexadecimal =
        characters.get(start) == Some(&'0') && matches!(characters.get(start + 1), Some('x' | 'X'));
    let mut position = start;
    while position < characters.len() {
        let character = characters[position];
        // A number starts with a digit or a dot, so a sign follows some character of it.
        let exponent_sign = matches!(character, '+' | '-')
            && characters[position - 1].to_ascii_lowercase() == if hexadecimal { 'p' } else { 'e' };
        if character.is_ascii_alphanumeric() || character == '.' || exponent_sign {
            position += 1;
        } else {
            break;
        }
    }
    position
}

/// Returns the position after a string or character literal opened at `start` by `quote`,
/// or the end of the line when it is not closed.
fn quoted_end(characters: &[char], start: usize, quote: char) -> usize {
    let mut position = start + 1;
    while position < characters.len() {
        match characters[position] {
            '\\' => position += 2,
            each if each == quote => return position + 1,
            _ => position += 1,
        }
    }
    characters.len()
}

/// Returns the length of the punctuator at the start of `rest`, the longest C has.
fn punctuator_length(rest: &[char]) -> usize {
    const THREE: [&str; 3] = ["...", "<<=", ">>="];
    const TWO: [&str; 19] = [
        "->", "++", "--", "<<", ">>", "<=", ">=", "==", "!=", "&&", "||", "*=", "/=", "%=", "+=",
        "-=", "&=", "^=", "|=",
    ];
    let starts = |text: &str| {
        text.chars().count() <= rest.len() && text.chars().zip(rest).all(|(a, b)| a == *b)
    };
    if THREE.iter().any(|each| starts(each)) {
        3
    } else if TWO.iter().any(|each| starts(each)) {
        2
    } else {
        1
    }
}

#[cfg(test)]
mod tests;
