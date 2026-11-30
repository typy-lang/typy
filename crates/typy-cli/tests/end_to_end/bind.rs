//! End-to-end tests of `typy bind`: the header of a C library the test builds is bound, and
//! CPython and the TyPy program call the library through the module with the same source
//! (FFI-07, ADR-0166).

use std::process::{Command, Output};

use camino::{Utf8Path, Utf8PathBuf};

/// The header of the library: constants, an enumeration, structures, a function pointer, an
/// opaque structure and functions, with a variadic function and a variable `typy bind` leaves
/// out.
const HEADER: &str = r#"#ifndef SHAPES_H
#define SHAPES_H
#include <stddef.h>
#include <stdint.h>
#include <stdbool.h>

#define SHAPES_VERSION 3
#define SHAPES_LIMIT (1 << 10)
#define SHAPES_SCALE 2.5
#define SHAPES_NAME "shapes"
#define SHAPES_MAX(a, b) ((a) > (b) ? (a) : (b))

typedef enum { CIRCLE, SQUARE = 4, TRIANGLE } kind_t;

struct point {
    double x, y;
};

typedef struct node {
    int value;
    struct node *next;
    unsigned flags : 3;
    char name[16];
} node_t;

typedef int (*compare_fn)(const void *, const void *);
typedef struct opaque opaque_t;

int area(const struct point *a, size_t count);
double scale(double value, float factor);
void reset(node_t *node);
const char *describe(kind_t kind);
bool sort_nodes(node_t **nodes, size_t count, compare_fn compare);
uint64_t checksum(const uint8_t *data, size_t length);
opaque_t *open_shape(const char *path);
int printf_like(const char *format, ...);
extern int shapes_errors;
static inline int twice(int x) { return 2 * x; }
#endif
"#;

/// The library's source.
const SOURCE: &str = r#"#include "shapes.h"
#include <string.h>
#include <stdlib.h>
int shapes_errors = 0;
int area(const struct point *a, size_t count) { double s = 0; for (size_t i = 0; i < count; i++) s += a[i].x * a[i].y; return (int)s; }
double scale(double value, float factor) { return value * factor; }
void reset(node_t *node) { node->value = 0; node->flags = 0; node->name[0] = 0; }
const char *describe(kind_t kind) { return kind == CIRCLE ? "circle" : kind == SQUARE ? "square" : "triangle"; }
bool sort_nodes(node_t **nodes, size_t count, compare_fn compare) { qsort(nodes, count, sizeof(node_t *), compare); return true; }
uint64_t checksum(const uint8_t *data, size_t length) { uint64_t s = 0; for (size_t i = 0; i < length; i++) s = s * 31 + data[i]; return s; }
struct opaque { int x; };
opaque_t *open_shape(const char *path) { static struct opaque o; o.x = (int)strlen(path); return &o; }
int printf_like(const char *format, ...) { return 0; }
"#;

/// A program that calls the library through the module `typy bind` writes.
const PROGRAM: &str = r#"import ctypes

import shapes

points = (shapes.point * 2)(shapes.point(2.0, 3.0), shapes.point(1.5, 2.0))
print(shapes.library.area(points, 2), shapes.library.scale(2.0, 1.5))
node = shapes.node()
node.value = 7
node.flags = 5
node.name = b"first"
print(node.value, node.flags, node.name, ctypes.sizeof(shapes.node))
shapes.library.reset(ctypes.byref(node))
print(node.value, node.flags, node.name)
print(shapes.library.describe(shapes.SQUARE), shapes.SHAPES_LIMIT, shapes.SHAPES_NAME, shapes.SHAPES_SCALE)
data = (ctypes.c_uint8 * 3)(1, 2, 3)
print(shapes.library.checksum(data, 3))
print(bool(shapes.library.open_shape(b"four")), shapes.TRIANGLE)
"#;

/// What the program writes.
const EXPECTED: &str =
    "9 3.0\n7 5 b'first' 40\n0 0 b''\nb'square' 1024 b'shapes' 2.5\n1026\nTrue 5\n";

/// The CPython that loads the library, as in the tests of structures.
const PYTHON: &str = "python3.15";

#[cfg(target_os = "macos")]
const SHARED: (&str, &[&str], &str) = (
    "libshapes.dylib",
    &["-dynamiclib", "-Wl,-install_name,libshapes.dylib"],
    "DYLD_LIBRARY_PATH",
);

#[cfg(not(target_os = "macos"))]
const SHARED: (&str, &[&str], &str) = ("libshapes.so", &["-shared", "-fPIC"], "LD_LIBRARY_PATH");

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A directory with the header, the library's source and the program, set to find the library
/// in `lib`.
fn project() -> (tempfile::TempDir, Utf8PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let root = Utf8PathBuf::from_path_buf(directory.path().to_owned()).unwrap();
    std::fs::create_dir(root.join("lib")).unwrap();
    std::fs::write(root.join("shapes.h"), HEADER).unwrap();
    std::fs::write(root.join("shapes.c"), SOURCE).unwrap();
    std::fs::write(root.join("app.py"), PROGRAM).unwrap();
    std::fs::write(root.join("typy.toml"), "library-paths = [\"lib\"]\n").unwrap();
    (directory, root)
}

/// Runs `typy` with `arguments` in `root`.
fn typy(root: &Utf8Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typy"))
        .args(arguments)
        .current_dir(root)
        .env("TYPY_HOME", root.join("home"))
        .output()
        .unwrap()
}

#[test]
fn ffi_07_a_bound_header_is_called_alike_by_cpython_and_typy() {
    let (_directory, root) = project();
    let compiled = Command::new("cc")
        .args(SHARED.1)
        .args(["-o", &format!("lib/{}", SHARED.0), "shapes.c"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(compiled.status.success(), "{}", text(&compiled.stderr));
    let bound = typy(
        &root,
        &["bind", "shapes.h", "--library", SHARED.0, "-o", "shapes.py"],
    );
    assert!(bound.status.success(), "{}", text(&bound.stderr));
    let warnings = text(&bound.stderr);
    assert_eq!(warnings.matches("warning[W0701]").count(), 3, "{warnings}");
    assert!(warnings.contains("--> shapes.h:36:1"), "{warnings}");
    // The module beside the program is imported, so CPython keeps the script's directory on
    // its path, which `-I` would leave out.
    let oracle = Command::new(PYTHON)
        .args(["-E", "-s", "app.py"])
        .current_dir(&root)
        .env(SHARED.2, root.join("lib"))
        .output()
        .unwrap();
    assert_eq!(text(&oracle.stdout), EXPECTED, "{}", text(&oracle.stderr));
    let built = typy(&root, &["build", "app.py", "-o", "app"]);
    assert!(built.status.success(), "{}", text(&built.stderr));
    let run = Command::new(root.join("app"))
        .env(SHARED.2, root.join("lib"))
        .output()
        .unwrap();
    assert_eq!(text(&run.stdout), EXPECTED, "{}", text(&run.stderr));
}

#[test]
fn ffi_07_bind_writes_standard_output_and_stops_on_a_denied_warning_or_a_refused_header() {
    let (_directory, root) = project();
    std::fs::create_dir(root.join("include")).unwrap();
    std::fs::write(root.join("include/extra.h"), "int extra(int x);\n").unwrap();
    std::fs::write(
        root.join("options.h"),
        "#include <extra.h>\n#ifdef FEATURE\nint feature(void);\n#endif\n",
    )
    .unwrap();
    std::fs::write(root.join("broken.h"), "#include \"nowhere.h\"\n").unwrap();
    let written = typy(&root, &["bind", "shapes.h", "-A", "W0701"]);
    assert!(written.status.success(), "{}", text(&written.stderr));
    assert!(text(&written.stdout).contains("library = ctypes.CDLL(None)"));
    assert_eq!(text(&written.stderr), "");
    let denied = typy(
        &root,
        &["bind", "shapes.h", "-D", "W0701", "-o", "denied.py"],
    );
    assert_eq!(denied.status.code(), Some(1));
    assert!(text(&denied.stderr).contains("error[W0701]"));
    assert!(!root.join("denied.py").exists());
    let options = typy(
        &root,
        &[
            "bind",
            "options.h",
            "include/extra.h",
            "-I",
            "include",
            "--define",
            "FEATURE=1",
        ],
    );
    assert!(options.status.success(), "{}", text(&options.stderr));
    let module = text(&options.stdout);
    assert!(module.contains("library.feature.argtypes = []"), "{module}");
    assert!(
        module.contains("library.extra.argtypes = [ctypes.c_int]"),
        "{module}"
    );
    let missing = typy(&root, &["bind", "missing.h"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(text(&missing.stderr).contains("error[E0105]"));
    let refused = typy(&root, &["bind", "broken.h"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(text(&refused.stderr).contains("error[E0704]"));
    let unwritable = typy(
        &root,
        &["bind", "shapes.h", "-A", "W0701", "-o", "no/such/dir.py"],
    );
    assert_eq!(unwritable.status.code(), Some(1));
    assert!(text(&unwritable.stderr).contains("error[E0106]"));
}
