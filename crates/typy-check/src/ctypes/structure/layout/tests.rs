//! Tests of `layout`, against the layouts CPython 3.15 gives the same declarations.

use super::{FieldRequest, LayoutOptions, lay_out};
use crate::ctypes::structure::StructureClass;
use crate::ctypes::{CData, CType};

type Case = (
    &'static str,
    bool,
    LayoutOptions,
    Vec<(&'static str, CType, Option<u32>)>,
    (u64, u64),
    Vec<(u64, Option<(u32, u32)>)>,
);

fn requests(fields: &[(&'static str, CType, Option<u32>)]) -> Vec<FieldRequest> {
    fields
        .iter()
        .map(|(name, ty, bits)| FieldRequest {
            name: (*name).to_owned(),
            class: CData::Scalar(*ty),
            bits: *bits,
        })
        .collect()
}

#[test]
#[allow(clippy::too_many_lines, reason = "one row per layout CPython gives")]
fn each_layout_places_its_fields_where_cpython_does() {
    let cases: Vec<Case> = vec![
        (
            "ms shared",
            false,
            LayoutOptions {
                microsoft: Some(true),
                ..LayoutOptions::default()
            },
            vec![("a", CType::Int32, Some(3)), ("b", CType::Int32, Some(4))],
            (4, 4),
            vec![(0, Some((0, 3))), (0, Some((3, 4)))],
        ),
        (
            "pack alone",
            false,
            LayoutOptions {
                pack: Some(1),
                ..LayoutOptions::default()
            },
            vec![("a", CType::Char, None), ("b", CType::Int32, None)],
            (5, 1),
            vec![(0, None), (1, None)],
        ),
        (
            "gcc bits",
            false,
            LayoutOptions::default(),
            vec![
                ("a", CType::UInt32, Some(3)),
                ("b", CType::Int32, Some(4)),
                ("c", CType::UInt8, Some(7)),
                ("d", CType::Int64, Some(40)),
                ("e", CType::Int16, None),
            ],
            (16, 8),
            vec![
                (0, Some((0, 3))),
                (0, Some((3, 4))),
                (1, Some((0, 7))),
                (0, Some((15, 40))),
                (8, None),
            ],
        ),
        (
            "gcc straddle",
            false,
            LayoutOptions::default(),
            vec![
                ("a", CType::Char, None),
                ("b", CType::Int32, Some(3)),
                ("c", CType::Int16, Some(4)),
                ("d", CType::Int32, Some(5)),
            ],
            (4, 4),
            vec![
                (0, None),
                (0, Some((8, 3))),
                (0, Some((11, 4))),
                (0, Some((15, 5))),
            ],
        ),
        (
            "ms bits",
            false,
            LayoutOptions {
                pack: None,
                align: None,
                microsoft: Some(true),
            },
            vec![
                ("a", CType::Char, None),
                ("b", CType::Int32, Some(3)),
                ("c", CType::Int16, Some(4)),
                ("d", CType::Int32, Some(5)),
            ],
            (16, 4),
            vec![
                (0, None),
                (4, Some((0, 3))),
                (8, Some((0, 4))),
                (12, Some((0, 5))),
            ],
        ),
        (
            "ms pack",
            false,
            LayoutOptions {
                pack: Some(2),
                align: None,
                microsoft: Some(true),
            },
            vec![
                ("a", CType::Char, None),
                ("b", CType::Int32, None),
                ("c", CType::Double, None),
            ],
            (14, 2),
            vec![(0, None), (2, None), (6, None)],
        ),
        (
            "pack one",
            false,
            LayoutOptions {
                pack: Some(1),
                align: None,
                microsoft: Some(true),
            },
            vec![("a", CType::Char, None), ("b", CType::Int32, None)],
            (5, 1),
            vec![(0, None), (1, None)],
        ),
        (
            "align",
            false,
            LayoutOptions {
                pack: None,
                align: Some(16),
                microsoft: None,
            },
            vec![("x", CType::Int32, None)],
            (16, 16),
            vec![(0, None)],
        ),
        (
            "union",
            true,
            LayoutOptions::default(),
            vec![
                ("i", CType::Int32, None),
                ("d", CType::Double, None),
                ("c", CType::Char, None),
            ],
            (8, 8),
            vec![(0, None), (0, None), (0, None)],
        ),
        (
            "union bits",
            true,
            LayoutOptions::default(),
            vec![("a", CType::UInt8, Some(3)), ("b", CType::UInt32, Some(20))],
            (4, 4),
            vec![(0, Some((0, 3))), (0, Some((0, 20)))],
        ),
        (
            "bools",
            false,
            LayoutOptions::default(),
            vec![
                ("on", CType::Bool, Some(1)),
                ("n", CType::UInt8, Some(7)),
                ("x", CType::UInt16, None),
            ],
            (4, 2),
            vec![(0, Some((0, 1))), (0, Some((1, 7))), (2, None)],
        ),
        (
            "full",
            false,
            LayoutOptions::default(),
            vec![
                ("s", CType::Int8, Some(4)),
                ("u", CType::UInt64, Some(64)),
                ("w", CType::Int64, Some(64)),
            ],
            (24, 8),
            vec![(0, Some((0, 4))), (8, Some((0, 64))), (16, Some((0, 64)))],
        ),
    ];
    for (name, union, options, fields, (size, align), places) in cases {
        let layout = lay_out(union, None, options, requests(&fields)).unwrap();
        assert_eq!((layout.size, layout.align), (size, align), "{name}");
        let found: Vec<(u64, Option<(u32, u32)>)> = layout
            .fields
            .iter()
            .map(|field| {
                (
                    field.offset,
                    field.bits.map(|bits| (bits.offset, bits.size)),
                )
            })
            .collect();
        assert_eq!(found, places, "{name}");
    }
}

#[test]
fn a_derived_class_places_its_fields_after_its_base() {
    let base = StructureClass::new(
        0,
        "Point",
        "__main__",
        vec![("x".to_owned(), CData::Scalar(CType::Int32))],
    );
    let fields = requests(&[("z", CType::Double, None)]);
    let layout = lay_out(false, Some(&base), LayoutOptions::default(), fields).unwrap();
    let names: Vec<&str> = layout
        .fields
        .iter()
        .map(|field| field.name.as_str())
        .collect();
    assert_eq!(names, ["x", "z"]);
    assert_eq!((layout.fields[1].offset, layout.size), (8, 16));
    let microsoft = LayoutOptions {
        microsoft: Some(true),
        ..LayoutOptions::default()
    };
    let fields = requests(&[("c", CType::Int8, None)]);
    let union = lay_out(true, Some(&base), microsoft, fields).unwrap();
    assert_eq!((union.fields[1].offset, union.size), (0, 4));
}

#[test]
fn a_layout_cpython_refuses_is_its_error() {
    for (options, fields, message) in [
        (
            LayoutOptions::default(),
            vec![("a", CType::Double, Some(3))],
            "bit fields not allowed for type c_double",
        ),
        (
            LayoutOptions::default(),
            vec![("a", CType::Int32, Some(0))],
            "number of bits invalid for bit field 'a'",
        ),
        (
            LayoutOptions::default(),
            vec![("a", CType::Int8, Some(9))],
            "number of bits invalid for bit field 'a'",
        ),
        (
            LayoutOptions {
                pack: Some(1),
                microsoft: Some(false),
                ..LayoutOptions::default()
            },
            vec![("a", CType::Int32, None)],
            "_pack_ is not compatible with gcc-sysv layout",
        ),
    ] {
        let error = lay_out(false, None, options, requests(&fields)).unwrap_err();
        assert_eq!(error.0, message);
    }
}

#[test]
fn options_are_inherited_and_pack_alone_warns() {
    let base = StructureClass::declared(
        (0, "B", "__main__"),
        false,
        None,
        (
            LayoutOptions {
                pack: Some(2),
                ..LayoutOptions::default()
            },
            Vec::new(),
        ),
    );
    let own = LayoutOptions {
        align: Some(8),
        ..LayoutOptions::default()
    };
    let inherited = own.inheriting(Some(&base));
    assert_eq!((inherited.pack, inherited.align), (Some(2), Some(8)));
    assert!(inherited.warns());
    assert!(!LayoutOptions::default().warns());
    let zero = LayoutOptions {
        pack: Some(0),
        ..LayoutOptions::default()
    };
    assert!(!zero.warns());
}
