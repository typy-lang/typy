//! The tokens of a preprocessed C header, and the macros it defines.

/// What a token is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TokenKind {
    /// A name or a keyword.
    Identifier,
    /// An integer or a floating constant, with its suffix.
    Number,
    /// A string literal of `char`.
    String,
    /// A character constant.
    Character,
    /// A wide string or character literal, which no `ctypes` constant takes.
    Wide,
    /// An operator or a punctuation mark.
    Punctuator,
}

/// Where in the headers `typy bind` was given a token or a declaration is: the header, by
/// its position on the command line, and the line, from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Place {
    pub(crate) header: usize,
    pub(crate) line: u32,
}

/// One token: its kind, its text, and its place in a header `typy bind` was given, or `None`
/// for a token of a file those headers include.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Token {
    pub(crate) kind: TokenKind,
    pub(crate) text: String,
    pub(crate) place: Option<Place>,
}

impl Token {
    /// Returns true for the punctuator or the identifier `text`.
    pub(crate) fn is(&self, text: &str) -> bool {
        self.text == text && matches!(self.kind, TokenKind::Punctuator | TokenKind::Identifier)
    }
}

/// A macro a header defines with `#define`: its name, whether it takes parameters, the
/// tokens of its body, and its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Macro {
    pub(crate) name: String,
    pub(crate) function_like: bool,
    pub(crate) body: Vec<Token>,
    pub(crate) place: Place,
}
