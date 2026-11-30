//! Tests of the diagnostics of `typy bind` and the headers they point into.

use camino::Utf8PathBuf;
use typy_bind::{BindError, Bound, Skipped};
use typy_diagnostics::{FileId, Position, SourceLookup, TextOffset};

use super::{Headers, failure, warnings};

/// Returns the headers of `texts`, written in a directory of their own.
fn headers(texts: &[&str]) -> (tempfile::TempDir, Headers) {
    let directory = tempfile::tempdir().unwrap();
    let root = Utf8PathBuf::from_path_buf(directory.path().to_owned()).unwrap();
    let paths: Vec<Utf8PathBuf> = texts
        .iter()
        .enumerate()
        .map(|(index, text)| {
            let path = root.join(format!("h{index}.h"));
            std::fs::write(&path, text).unwrap();
            path
        })
        .collect();
    let mut paths = paths;
    paths.push(root.join("missing.h"));
    (directory, Headers::read(&paths))
}

#[test]
fn a_warning_points_at_its_line_of_its_header_without_the_spaces_around_it() {
    let (_directory, headers) = headers(&[
        "int a;\n  int printf_like(const char *, ...);  \n",
        "\n\nextern int b;\n",
    ]);
    let bound = Bound {
        module: String::new(),
        skipped: vec![
            Skipped {
                header: 0,
                line: 2,
                message: "the function `printf_like` takes a variable number of arguments"
                    .to_owned(),
            },
            Skipped {
                header: 1,
                line: 3,
                message: "the variable `b` has no `ctypes` declaration TyPy compiles".to_owned(),
            },
            Skipped {
                header: 1,
                line: 1,
                message: "a declaration `typy bind` cannot read".to_owned(),
            },
            Skipped {
                header: 2,
                line: 1,
                message: "the macro `MAX` takes parameters".to_owned(),
            },
        ],
    };
    let found = warnings(&bound, &headers);
    assert_eq!(found.len(), 4);
    assert_eq!(found[0].code().to_string(), "W0701");
    assert_eq!(
        found[0].message(),
        "the function `printf_like` takes a variable number of arguments, so the module leaves it out"
    );
    let span = found[0].span().unwrap();
    assert_eq!(
        headers.position(span.file(), span.start()),
        Position { line: 2, column: 3 }
    );
    assert_eq!(
        headers.line_text(span.file(), 2).trim(),
        "int printf_like(const char *, ...);"
    );
    let second = found[1].span().unwrap();
    assert_eq!(second.file(), FileId(1));
    assert!(headers.path(second.file()).ends_with("h1.h"));
    // A blank line and a header that cannot be read give no place.
    assert!(found[2].span().is_none());
    assert!(found[3].span().is_none());
}

#[test]
fn a_place_outside_the_headers_reads_as_their_start() {
    let (_directory, headers) = headers(&["int a;\n"]);
    assert_eq!(headers.path(FileId(9)), "");
    assert_eq!(
        headers.position(FileId(9), TextOffset(3)),
        Position { line: 1, column: 1 }
    );
    assert_eq!(headers.line_text(FileId(9), 1), "");
    assert_eq!(headers.line_text(FileId(0), 0), "");
    assert_eq!(headers.line_text(FileId(0), 7), "");
    assert_eq!(
        headers.position(FileId(0), TextOffset(4)),
        Position { line: 1, column: 5 }
    );
}

#[test]
fn each_error_that_stops_a_binding_has_its_code_and_help() {
    let cases = [
        (
            BindError::Header {
                header: "a.h".to_owned(),
                reason: "denied".to_owned(),
            },
            "E0105",
            "check the header's path",
        ),
        (
            BindError::CompilerNotFound {
                compiler: "cc".to_owned(),
            },
            "E0701",
            "install `cc`",
        ),
        (
            BindError::Preprocessor {
                compiler: "cc".to_owned(),
                command: "cc -E -dD -x c -".to_owned(),
                reason: "failed with exit status: 1".to_owned(),
                stderr: "fatal error: nowhere.h".to_owned(),
            },
            "E0704",
            "the command was `cc -E -dD -x c -`; it wrote:\nfatal error: nowhere.h",
        ),
        (
            BindError::Preprocessor {
                compiler: "cc".to_owned(),
                command: "cc -E".to_owned(),
                reason: "cannot run: denied".to_owned(),
                stderr: String::new(),
            },
            "E0704",
            "the command was `cc -E`\n",
        ),
    ];
    for (error, code, help) in cases {
        let diagnostic = failure(&error);
        assert_eq!(diagnostic.code().to_string(), code);
        assert!(
            diagnostic.help().unwrap_or("").starts_with(help),
            "{diagnostic:?}"
        );
        assert_eq!(diagnostic.message(), error.to_string());
    }
}
