//! Tests of a request bound through the C preprocessor, and of what stops one.

use camino::Utf8PathBuf;

use super::{BindError, BindRequest, bind};

/// Returns a directory that holds `files`, each written with its text.
fn directory(files: &[(&str, &str)]) -> (tempfile::TempDir, Utf8PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let root = Utf8PathBuf::from_path_buf(directory.path().to_owned()).unwrap();
    for (name, text) in files {
        std::fs::write(root.join(name), text).unwrap();
    }
    (directory, root)
}

#[test]
fn a_header_and_the_headers_it_names_are_bound_with_their_includes_and_defines() {
    let (_directory, root) = directory(&[
        (
            "shapes.h",
            "#include \"extra.h\"\n#include <stddef.h>\nint area(size_t count);\n#ifdef WIDE\nint wide(void);\n#endif\n",
        ),
        ("extra.h", "int extra(int x);\n#define EXTRA_LIMIT 9\n"),
    ]);
    let request = BindRequest::new(vec![root.join("shapes.h"), root.join("extra.h")])
        .with_library(Some("libshapes.so".to_owned()))
        .with_include(vec![root.clone()])
        .with_defines(vec!["WIDE=1".to_owned()])
        .with_compiler("cc".to_owned());
    assert_eq!(request.headers().len(), 2);
    let bound = bind(&request).unwrap();
    for wanted in [
        "library = ctypes.CDLL(\"libshapes.so\")",
        "library.area.argtypes = [ctypes.c_size_t]",
        "library.wide.argtypes = []",
        "library.extra.argtypes = [ctypes.c_int]",
        "EXTRA_LIMIT = 9",
        "declarations of shapes.h and extra.h,",
    ] {
        assert!(bound.module.contains(wanted), "{wanted}:\n{}", bound.module);
    }
    assert!(bound.skipped.is_empty(), "{:?}", bound.skipped);
}

#[test]
fn a_missing_header_a_missing_compiler_and_a_refused_include_stop_the_binding() {
    let (_directory, root) = directory(&[("broken.h", "#include \"nowhere.h\"\n")]);
    let missing = bind(&BindRequest::new(vec![root.join("missing.h")]));
    assert!(
        matches!(missing, Err(BindError::Header { ref header, .. }) if header.ends_with("missing.h"))
    );
    let no_compiler = bind(
        &BindRequest::new(vec![root.join("broken.h")])
            .with_compiler("typy-no-such-compiler".to_owned()),
    );
    assert_eq!(
        no_compiler,
        Err(BindError::CompilerNotFound {
            compiler: "typy-no-such-compiler".to_owned()
        })
    );
    assert_eq!(
        no_compiler.unwrap_err().to_string(),
        "the C toolchain program `typy-no-such-compiler` was not found"
    );
    let refused = bind(&BindRequest::new(vec![root.join("broken.h")])).unwrap_err();
    let BindError::Preprocessor {
        ref command,
        ref stderr,
        ..
    } = refused
    else {
        panic!("the preprocessor refuses the header: {refused:?}");
    };
    assert!(command.starts_with("cc -E -dD"), "{command}");
    assert!(stderr.contains("nowhere.h"), "{stderr}");
    assert!(
        refused
            .to_string()
            .starts_with("the C preprocessor `cc -E` failed with")
    );
    let unreadable = BindError::Header {
        header: "a.h".to_owned(),
        reason: "denied".to_owned(),
    };
    assert_eq!(unreadable.to_string(), "`a.h` cannot be read: denied");
}

#[test]
fn a_compiler_that_cannot_run_stops_the_binding() {
    let (_directory, root) = directory(&[("a.h", "int a(void);\n")]);
    let refused = bind(&BindRequest::new(vec![root.join("a.h")]).with_compiler(root.to_string()));
    let Err(BindError::Preprocessor { reason, .. }) = refused else {
        panic!("a directory is no compiler: {refused:?}");
    };
    assert!(reason.starts_with("cannot run: "), "{reason}");
}
