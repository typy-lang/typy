//! Turns a C header into a Python module of `ctypes` declarations, which `typy bind` writes
//! (FFI-07, ADR-0166): the C preprocessor expands the header, the reader reads its
//! declarations, and the writer gives each one a `ctypes` form or leaves it out with the
//! reason.
#![forbid(unsafe_code)]

mod c_type;
mod constant;
mod declaration;
mod emit;
mod lexer;
mod parser;
mod preprocess;
mod python;
mod token;

use camino::{Utf8Path, Utf8PathBuf};

pub use error::BindError;

mod error;

/// What `typy bind` reads: the headers, the library their functions are in, and how to
/// preprocess them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindRequest {
    headers: Vec<Utf8PathBuf>,
    library: Option<String>,
    include: Vec<Utf8PathBuf>,
    defines: Vec<String>,
    compiler: String,
}

impl BindRequest {
    /// Returns a request for `headers`, whose functions are in the C library and the C maths
    /// library every program links, preprocessed by `cc`.
    #[must_use]
    pub fn new(headers: Vec<Utf8PathBuf>) -> Self {
        Self {
            headers,
            library: None,
            include: Vec::new(),
            defines: Vec::new(),
            compiler: "cc".to_owned(),
        }
    }

    /// Returns the request with the functions in the library `name`, which the module loads.
    #[must_use]
    pub fn with_library(mut self, name: Option<String>) -> Self {
        self.library = name;
        self
    }

    /// Returns the request with the directories the preprocessor looks in for includes.
    #[must_use]
    pub fn with_include(mut self, directories: Vec<Utf8PathBuf>) -> Self {
        self.include = directories;
        self
    }

    /// Returns the request with macros defined as `-D` defines them, `NAME` or `NAME=VALUE`.
    #[must_use]
    pub fn with_defines(mut self, defines: Vec<String>) -> Self {
        self.defines = defines;
        self
    }

    /// Returns the request preprocessed by the C compiler `compiler`.
    #[must_use]
    pub fn with_compiler(mut self, compiler: String) -> Self {
        self.compiler = compiler;
        self
    }

    /// Returns the headers, in order.
    #[must_use]
    pub fn headers(&self) -> &[Utf8PathBuf] {
        &self.headers
    }
}

/// The module `typy bind` wrote, and the declarations of the header it left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bound {
    /// The text of the module.
    pub module: String,
    /// Each declaration left out, in the order of the header.
    pub skipped: Vec<Skipped>,
}

/// A declaration of a header the module leaves out: the header, by its position in the
/// request, the line it starts on, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    /// The header, by its position in the request, from 0.
    pub header: usize,
    /// The line of the header, from 1.
    pub line: u32,
    /// Why it is left out, as a phrase: "the macro `MAX` takes parameters".
    pub message: String,
}

impl Skipped {
    pub(crate) const fn at(place: token::Place, message: String) -> Self {
        Self {
            header: place.header,
            line: place.line,
            message,
        }
    }
}

/// Preprocesses the headers of `request` and returns their module.
pub fn bind(request: &BindRequest) -> Result<Bound, BindError> {
    let mut paths = Vec::new();
    for header in &request.headers {
        let path = std::fs::canonicalize(header).map_err(|error| BindError::Header {
            header: header.to_string(),
            reason: error.to_string(),
        })?;
        paths.push(path.to_string_lossy().into_owned());
    }
    let text = preprocess::preprocess(
        &request.compiler,
        &paths,
        (&request.include, &request.defines),
    )?;
    let names: Vec<String> = request.headers.iter().map(ToString::to_string).collect();
    Ok(bind_preprocessed(
        &text,
        (&paths, &names),
        request.library.as_deref(),
    ))
}

/// Returns the module of the headers the preprocessor wrote `text` for: `paths` as its line
/// markers name them, and `names` as the module's docstring does, whose functions are in
/// `library`.
#[must_use]
pub fn bind_preprocessed(
    text: &str,
    (paths, names): (&[String], &[String]),
    library: Option<&str>,
) -> Bound {
    // A header found through an include directory that a symbolic link names, as macOS's
    // temporary directories are, is named by the link; its real path tells it apart.
    let classify = |file: &str| {
        paths.iter().position(|path| path == file).or_else(|| {
            let real = std::fs::canonicalize(file).ok()?;
            let real = real.to_string_lossy();
            paths.iter().position(|path| *path == real)
        })
    };
    let lexed = lexer::lex(text, &classify);
    let parser = parser::Parser::new(&lexed.tokens, emit::known_names());
    let (declarations, constants) = parser.read();
    let names: Vec<&str> = names
        .iter()
        .map(|name| Utf8Path::new(name).file_name().unwrap_or(name))
        .collect();
    let (module, mut skipped) = emit::write(&emit::Input {
        headers: &names,
        library,
        declarations: &declarations,
        constants: &constants,
        macros: &lexed.macros,
    });
    skipped.sort_by_key(|each| (each.header, each.line));
    Bound { module, skipped }
}

#[cfg(test)]
mod tests;
