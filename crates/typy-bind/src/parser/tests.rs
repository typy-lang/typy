//! Tests of the declaration reader.

use super::Parser;
use crate::c_type::{CType, RecordKind, Signature, Signedness, Width};
use crate::declaration::{DeclarationKind, Field};
use crate::lexer::lex;

/// Returns what the declarations of `source`, as one header holds it, declare.
fn read(source: &str) -> Vec<DeclarationKind> {
    let lexed = lex(&format!("# 1 \"h\"\n{source}\n"), &|path| {
        (path == "h").then_some(0)
    });
    let (declarations, _) = Parser::new(&lexed.tokens, ["size_t".to_owned()]).read();
    declarations
        .into_iter()
        .map(|declaration| declaration.kind)
        .collect()
}

fn int() -> CType {
    CType::Integer(Width::Int, true)
}

fn pointer(to: CType) -> CType {
    CType::Pointer(Box::new(to))
}

fn function(result: CType, parameters: Vec<CType>, variadic: bool) -> CType {
    CType::Function(Box::new(Signature {
        result,
        parameters,
        variadic,
    }))
}

#[test]
fn functions_take_their_parameters_as_c_adjusts_them() {
    let found = read(
        "int f(void); char *g(const char *s, int n[4]); \
         void h(int (*cb)(int, double), ...); size_t k();",
    );
    let expected = [
        DeclarationKind::Function {
            name: "f".to_owned(),
            signature: Signature {
                result: int(),
                parameters: vec![],
                variadic: false,
            },
        },
        DeclarationKind::Function {
            name: "g".to_owned(),
            signature: Signature {
                result: pointer(CType::Char(Signedness::Plain)),
                parameters: vec![pointer(CType::Char(Signedness::Plain)), pointer(int())],
                variadic: false,
            },
        },
        DeclarationKind::Function {
            name: "h".to_owned(),
            signature: Signature {
                result: CType::Void,
                parameters: vec![pointer(function(int(), vec![int(), CType::Double], false))],
                variadic: true,
            },
        },
        DeclarationKind::Function {
            name: "k".to_owned(),
            signature: Signature {
                result: CType::Named("size_t".to_owned()),
                parameters: vec![],
                variadic: false,
            },
        },
    ];
    assert_eq!(found, expected);
}

#[test]
fn declarators_wrap_their_type_from_the_name_out() {
    let found = read(
        "typedef int (*handler)(void); typedef unsigned long long wide; \
         extern int *a[3], (*b)[3], c; signed char d; unsigned short e; long f; float g; \
         long double h; _Bool i;",
    );
    assert_eq!(
        found[0],
        DeclarationKind::Typedef {
            name: "handler".to_owned(),
            ty: pointer(function(int(), vec![], false)),
        }
    );
    assert_eq!(
        found[1],
        DeclarationKind::Typedef {
            name: "wide".to_owned(),
            ty: CType::Integer(Width::LongLong, false),
        }
    );
    let variables: Vec<&str> = found[2..]
        .iter()
        .filter_map(|kind| match kind {
            DeclarationKind::Variable { name } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(variables, ["a", "b", "c", "d", "e", "f", "g", "h", "i"]);
}

#[test]
fn records_keep_their_fields_bit_widths_and_anonymous_members() {
    let found = read(
        "struct point { double x, y; }; struct node; \
         typedef struct { unsigned flags : 3; int : 2; union { int i; float f; }; \
         struct node *next; char name[8]; } item_t;",
    );
    assert_eq!(
        found[0],
        DeclarationKind::Record {
            kind: RecordKind::Struct,
            tag: "point".to_owned(),
            fields: Some(vec![
                Field {
                    name: Some("x".to_owned()),
                    ty: CType::Double,
                    bits: None,
                },
                Field {
                    name: Some("y".to_owned()),
                    ty: CType::Double,
                    bits: None,
                },
            ]),
        }
    );
    assert_eq!(
        found[1],
        DeclarationKind::Record {
            kind: RecordKind::Struct,
            tag: "node".to_owned(),
            fields: None,
        }
    );
    let DeclarationKind::Record {
        tag,
        fields: Some(fields),
        ..
    } = &found[4]
    else {
        panic!("the anonymous structure is read: {found:?}");
    };
    assert_eq!(tag, "<anonymous 1>");
    assert_eq!(fields[0].bits, Some(3));
    assert_eq!((fields[1].name.as_deref(), fields[1].bits), (None, Some(2)));
    assert_eq!(fields[2].name, None);
    assert!(
        matches!(&fields[2].ty, CType::Record(RecordKind::Union, tag) if tag == "<anonymous 2>")
    );
    assert_eq!(
        fields[4].ty,
        CType::Array(Box::new(CType::Char(Signedness::Plain)), Some(8))
    );
    assert!(matches!(&found[5], DeclarationKind::Typedef { name, .. } if name == "item_t"));
}

#[test]
fn enumeration_constants_count_on_from_the_last_value() {
    let found = read("enum color { RED, GREEN = 4, BLUE, MIXED = BLUE * 2, };");
    assert_eq!(
        found,
        [DeclarationKind::Enum {
            constants: vec![
                ("RED".to_owned(), 0),
                ("GREEN".to_owned(), 4),
                ("BLUE".to_owned(), 5),
                ("MIXED".to_owned(), 10),
            ],
        }]
    );
}

#[test]
fn compiler_extensions_and_function_bodies_are_passed_over() {
    let found = read(
        "__extension__ typedef long long big_t; \
         extern int f(int) __attribute__((__nothrow__)) __asm__(\"f2\"); \
         static inline int twice(int x) { return 2 * x; } \
         int __attribute__((visibility(\"default\"))) g(int *__restrict p); \
         static int hidden(void); \
         _Noreturn void stop(void);",
    );
    let names: Vec<&str> = found
        .iter()
        .map(|kind| match kind {
            DeclarationKind::Typedef { name, .. }
            | DeclarationKind::Function { name, .. }
            | DeclarationKind::Variable { name } => name.as_str(),
            _ => "?",
        })
        .collect();
    assert_eq!(names, ["big_t", "f", "g", "stop"]);
}

#[test]
fn a_declaration_the_reader_cannot_read_is_passed_over_to_its_end() {
    let found = read(
        "int first; @ weird stuff; int second; \
         struct packed { int x; } __attribute__((packed)) p; \
         __int128 huge; void (*broken)(int; int third;",
    );
    let names: Vec<String> = found
        .iter()
        .map(|kind| match kind {
            DeclarationKind::Variable { name } => name.clone(),
            DeclarationKind::Unreadable => "?".to_owned(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(names, ["first", "?", "second", "?", "?", "?", "third"]);
}

#[test]
fn the_reader_reads_every_form_of_declaration_and_passes_over_the_rest() {
    let found = read(
        "; ; int x = (1 + 2), y = {1, {2}}; static int hidden_var; int a b; \
         int *const *volatile p; typedef int (myint); void take(int (size_t), int (*)(int)); \
         void mark(void *p); void block(void (^b)(void)); \
         __int128 f(void) { return 0; } int after_body; __int128 g(void) { } size_t later; \
         struct __attribute__((packed)) tight { int x; }; struct; struct a int bad; \
         unsigned size_t odd; enum color c; enum { 1 }; enum { A B }; \
         struct s { int x; } __attribute__((packed)) *ps; \
         struct t { int x; } __attribute__((aligned(8))) pt; \
         struct u { int x; } __attribute__((packed)); int after_u; \
         int arr[(2 + 3)]; int tail __attribute__ int last;",
    );
    let names: Vec<String> = found
        .iter()
        .map(|kind| match kind {
            DeclarationKind::Variable { name }
            | DeclarationKind::Typedef { name, .. }
            | DeclarationKind::Function { name, .. } => name.clone(),
            DeclarationKind::Unreadable => "?".to_owned(),
            DeclarationKind::Record { tag, .. } => format!("record {tag}"),
            DeclarationKind::Enum { .. } => "enum".to_owned(),
        })
        .collect();
    assert_eq!(
        names,
        [
            "x",
            "y",
            "a",
            "?",
            "p",
            "myint",
            "take",
            "mark",
            "?",
            "?",
            "after_body",
            "?",
            "later",
            "?",
            "?",
            "record a",
            "?",
            "size_t",
            "?",
            "c",
            "?",
            "?",
            "?",
            "?",
            "?",
            "after_u",
            "arr",
            "tail",
            "?",
        ],
        "{found:?}"
    );
}

#[test]
fn a_declaration_cut_off_at_the_end_is_unreadable() {
    for source in [
        "int broken(",
        "int z = 5",
        "int f(void) {",
        "int a __attribute__",
        "int b __attribute__ (",
        "int c[4",
        "typedef",
        "enum { A,",
        "struct s { int x;",
    ] {
        assert_eq!(
            read(source).last(),
            Some(&DeclarationKind::Unreadable),
            "{source}"
        );
    }
}

#[test]
fn a_packed_record_is_passed_over_with_what_follows_its_body() {
    let found = read(
        "struct bad { struct { int x; } inner; } __attribute__((packed)) b; \
         struct __attribute__((packed)) s3 { int x; } *ps3; \
         struct __attribute__((packed)) s4 { int x; } [3]; int after;",
    );
    let names: Vec<String> = found
        .iter()
        .map(|kind| match kind {
            DeclarationKind::Variable { name } => name.clone(),
            DeclarationKind::Unreadable => "?".to_owned(),
            other => format!("{other:?}"),
        })
        .filter(|name| !name.starts_with("Record"))
        .collect();
    assert_eq!(names, ["?", "?", "?", "?", "after"], "{found:?}");
}
