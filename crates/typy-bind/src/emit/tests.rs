//! Tests of the module the writer writes.

use crate::bind_preprocessed;

/// Returns the module and the reasons of what it leaves out, for `source` as the one header
/// `shapes.h` holds it, after a system header that defines `struct timeval`.
fn module(source: &str, library: Option<&str>) -> (String, Vec<String>) {
    let text = format!(
        "# 1 \"/usr/include/sys/time.h\" 1 3\nstruct timeval {{ long tv_sec; long tv_usec; }};\n\
         typedef struct __hidden hidden_t;\nstruct __hidden {{ int x; }};\n\
         # 1 \"/work/shapes.h\" 1\n{source}\n"
    );
    let bound = bind_preprocessed(
        &text,
        (
            &["/work/shapes.h".to_owned()],
            &["include/shapes.h".to_owned()],
        ),
        library,
    );
    let skipped = bound
        .skipped
        .iter()
        .map(|each| format!("{}: {}", each.line, each.message))
        .collect();
    (bound.module, skipped)
}

#[test]
fn a_header_becomes_its_constants_classes_aliases_and_declarations() {
    let (text, skipped) = module(
        "#define LIMIT (1 << 4)\n#define SCALE 2.5\n#define NAME \"shapes\"\n#define GUARD\n\
         typedef enum { CIRCLE, SQUARE = 16 } kind_t;\n\
         struct point { double x, y; };\n\
         typedef struct node { int value; struct node *next; unsigned flags : 3; char name[4]; } node_t;\n\
         typedef int (*compare_fn)(const void *, const void *);\n\
         typedef struct opaque opaque_t;\n\
         int area(const struct point *points, size_t count);\n\
         void sort(node_t **nodes, compare_fn compare);\n\
         opaque_t *open(const char *path, struct timeval *when);\n\
         unsigned char *bytes(void);\n\
         wchar_t *text(wchar_t c);",
        Some("libshapes.so.1"),
    );
    let expected = r#""""The ctypes declarations of shapes.h, written by typy bind VERSION."""

import ctypes

CIRCLE = 0
SQUARE = 16
LIMIT = 16
SCALE = 2.5
NAME = b"shapes"

library = ctypes.CDLL("libshapes.so.1")


class timeval(ctypes.Structure):
    _fields_ = [
        ("tv_sec", ctypes.c_long),
        ("tv_usec", ctypes.c_long),
    ]


class point(ctypes.Structure):
    _fields_ = [
        ("x", ctypes.c_double),
        ("y", ctypes.c_double),
    ]


class node(ctypes.Structure):
    pass


node._fields_ = [
    ("value", ctypes.c_int),
    ("next", ctypes.POINTER(node)),
    ("flags", ctypes.c_uint, 3),
    ("name", (ctypes.c_char * 4)),
]


class opaque(ctypes.Structure):
    pass


kind_t = ctypes.c_int
node_t = node
compare_fn = ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p)
opaque_t = opaque

library.area.argtypes = [ctypes.POINTER(point), ctypes.c_size_t]
library.area.restype = ctypes.c_int
library.sort.argtypes = [ctypes.POINTER(ctypes.POINTER(node)), ctypes.CFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p)]
library.sort.restype = None
library.open.argtypes = [ctypes.c_char_p, ctypes.POINTER(timeval)]
library.open.restype = ctypes.POINTER(opaque)
library.bytes.argtypes = []
library.bytes.restype = ctypes.POINTER(ctypes.c_ubyte)
library.text.argtypes = [ctypes.c_wchar]
library.text.restype = ctypes.c_wchar_p
"#
    .replace("VERSION", env!("CARGO_PKG_VERSION"));
    assert_eq!(text, expected);
    assert!(skipped.is_empty(), "{skipped:?}");
}

#[test]
fn a_declaration_with_no_ctypes_form_is_left_out_with_its_reason() {
    let (text, skipped) = module(
        "#define MAX(a, b) ((a) > (b) ? (a) : (b))\n#define BROKEN foo bar\n\
         int printf_like(const char *format, ...);\n\
         extern int counter;\n\
         long double precise(long double value);\n\
         union number { int i; float f; };\n\
         int take(union number n);\n\
         struct flexible { int count; int items[]; };\n\
         int use(struct flexible *f);\n\
         struct with_bool { _Bool on : 1; };\n\
         int lambda(int x);\n\
         enum { from = 1 };\n\
         typedef long double wide_t;\n\
         typedef int (*variadic_fn)(int, ...);\n\
         @ unreadable ;\n\
         int library(void);\n\
         #define ctypes 3",
        None,
    );
    assert!(text.contains("library = ctypes.CDLL(None)"), "{text}");
    assert!(text.contains("class number(ctypes.Union):"), "{text}");
    assert!(text.contains("library.library.argtypes = []"), "{text}");
    assert!(
        !text.contains("printf_like") && !text.contains("precise"),
        "{text}"
    );
    assert_eq!(
        skipped,
        [
            "1: the macro `MAX` takes parameters",
            "2: the macro `BROKEN` stands for no constant",
            "3: the function `printf_like` takes a variable number of arguments",
            "4: the variable `counter` has no `ctypes` declaration TyPy compiles",
            "5: the function `precise` takes or returns `long double`, which has no `ctypes` class TyPy compiles",
            "7: the function `take` takes or returns the union `number` by value",
            "8: the record `flexible`, of an array without a length is left out",
            "9: the function `use` takes or returns the record `flexible`, of an array without a length",
            "10: the record `with_bool`, of a bit field of a type other than an integer is left out",
            "11: the function `lambda` has the name of a Python keyword",
            "12: `from` is a Python keyword",
            "13: the type `wide_t` is `long double`, which has no `ctypes` class TyPy compiles",
            "14: the type `variadic_fn` is a pointer to a function of a variable number of arguments",
            "15: a declaration `typy bind` cannot read",
            "17: the module names `ctypes` already",
        ]
    );
}

#[test]
fn a_record_named_with_two_underscores_is_given_its_fields_after_its_class() {
    let (text, _) = module(
        "struct __inner { int x; };\nstruct outer { struct __inner *first; struct __inner second; };\n\
         typedef struct { union { int i; float f; }; int tag; } tagged_t;\n\
         int look(struct outer *o, hidden_t *h, tagged_t t);",
        None,
    );
    assert!(
        text.contains("class outer(ctypes.Structure):\n    pass\n\n\nouter._fields_ = ["),
        "{text}"
    );
    assert!(text.contains("class __hidden(ctypes.Structure):"), "{text}");
    assert!(text.contains("class _anonymous_2(ctypes.Union):"), "{text}");
    assert!(text.contains("_anonymous_ = (\"_anonymous_0\",)"), "{text}");
    assert!(text.contains("(\"_anonymous_0\", _anonymous_2),"), "{text}");
    assert!(
        text.contains(
            "library.look.argtypes = [ctypes.POINTER(outer), ctypes.POINTER(__hidden), tagged_t]"
        ),
        "{text}"
    );
}

#[test]
fn several_headers_are_listed_and_each_ones_declarations_kept() {
    let text = "# 1 \"/work/a.h\" 1\nint first(void);\n# 1 \"/usr/include/x.h\" 1 3\nint other(void);\n\
                # 1 \"/work/b.h\" 1\nint second(void);\n# 1 \"/work/c.h\" 1\nint third(void);\n";
    let paths = ["/work/a.h", "/work/b.h", "/work/c.h"].map(str::to_owned);
    let names = ["a.h", "b.h", "c.h"].map(str::to_owned);
    let bound = bind_preprocessed(text, (&paths, &names), None);
    assert!(
        bound
            .module
            .starts_with("\"\"\"The ctypes declarations of a.h, b.h and c.h,")
    );
    assert!(bound.module.contains("library.first.") && bound.module.contains("library.third."));
    assert!(!bound.module.contains("other"));
}

#[test]
fn records_hold_each_other_by_value_and_by_pointer_in_the_order_c_lays_them_out() {
    let (text, skipped) = module(
        "typedef int count_t;\ntypedef count_t count_t;\ntypedef struct point point;\n\
         struct point { int x; };\n\
         struct a { struct c *first; struct c *second; struct point at; struct point to; };\n\
         struct c { int v; size_t *sizes; count_t n; };\n\
         struct g { union { int i; float f; }; int tag; };\n\
         struct from { int x; };\n\
         typedef void (*done_fn)(int);\n\
         struct opaque_ref { struct never *n; };\n\
         int use(struct a *a, struct g g, struct from *f, done_fn done, struct opaque_ref *o);",
        None,
    );
    let order: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("class "))
        .collect();
    assert_eq!(
        order,
        [
            "point(ctypes.Structure):",
            "c(ctypes.Structure):",
            "a(ctypes.Structure):",
            "_anonymous_1(ctypes.Union):",
            "g(ctypes.Structure):",
            "never(ctypes.Structure):",
            "opaque_ref(ctypes.Structure):",
        ],
        "{text}"
    );
    assert!(
        text.contains("    _anonymous_ = (\"_anonymous_0\",)"),
        "{text}"
    );
    assert!(
        text.contains("(\"sizes\", ctypes.POINTER(ctypes.c_size_t)),"),
        "{text}"
    );
    assert!(text.contains("count_t = ctypes.c_int"), "{text}");
    assert!(
        text.contains("done_fn = ctypes.CFUNCTYPE(None, ctypes.c_int)"),
        "{text}"
    );
    assert!(!text.contains("never._fields_"), "{text}");
    assert_eq!(
        skipped,
        [
            "8: the record `from`, whose name is a Python keyword is left out",
            "11: the function `use` takes or returns the record `from`, whose name is a Python keyword",
        ]
    );
}

#[test]
fn unnamed_bit_fields_shared_records_and_typedef_pointers_are_written() {
    let (text, skipped) = module(
        "struct p { int x; };\nstruct q { struct p a; };\nstruct r { struct p b; struct q c; };\n\
         typedef struct node node_t;\nstruct node { int v; };\n\
         struct holder { node_t *n; unsigned flags : 3; int : 5; };\n\
         struct __k { int x; };\nstruct q2 { union { int i; float f; }; struct __k *k; };\n\
         int use(struct r *r, struct holder *h, struct q2 *q);",
        None,
    );
    assert!(skipped.is_empty(), "{skipped:?}");
    let order: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("class "))
        .collect();
    assert_eq!(
        &order[..3],
        [
            "p(ctypes.Structure):",
            "q(ctypes.Structure):",
            "r(ctypes.Structure):"
        ],
        "{text}"
    );
    assert!(
        text.contains("(\"_unnamed_2\", ctypes.c_int, 5),"),
        "{text}"
    );
    assert!(text.contains("(\"n\", ctypes.POINTER(node)),"), "{text}");
    assert!(
        text.contains("q2._anonymous_ = (\"_anonymous_0\",)\nq2._fields_ = ["),
        "{text}"
    );
}
