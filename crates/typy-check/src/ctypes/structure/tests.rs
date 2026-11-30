//! Tests of `ctypes::structure`.

use super::StructureClass;
use crate::ctypes::{CData, CType};

fn structure(fields: &[(&str, CData)]) -> StructureClass {
    let fields = fields
        .iter()
        .map(|(name, class)| ((*name).to_owned(), class.clone()))
        .collect();
    StructureClass::new(0, "S", "__main__", fields)
}

#[test]
fn each_field_sits_at_the_offset_c_gives_it_and_the_size_rounds_to_the_alignment() {
    let int = CData::Scalar(CType::Int32);
    let double = CData::Scalar(CType::Double);
    let point = structure(&[("x", int.clone()), ("y", double.clone())]);
    assert_eq!((point.size(), point.align()), (16, 8));
    assert_eq!(point.fields()[1].offset, 8);
    let mixed = structure(&[
        ("a", CData::Scalar(CType::CharPointer)),
        ("b", CData::Scalar(CType::Int8)),
        ("c", CData::Scalar(CType::Int64)),
        ("d", CData::Scalar(CType::Bool)),
    ]);
    let offsets: Vec<u64> = mixed.fields().iter().map(|field| field.offset).collect();
    assert_eq!((offsets, mixed.size()), (vec![0, 8, 16, 24], 32));
    let boxed = structure(&[
        ("corner", CData::Structure(std::sync::Arc::new(point))),
        ("size", CData::Array(Box::new(int.clone()), Some(2))),
        ("tag", CData::Scalar(CType::CharPointer)),
        ("next", CData::Pointer(Box::new(double))),
    ]);
    let offsets: Vec<u64> = boxed.fields().iter().map(|field| field.offset).collect();
    assert_eq!((offsets, boxed.size()), (vec![0, 16, 24, 32], 40));
    let small = structure(&[
        ("c", CData::Scalar(CType::Int8)),
        ("s", CData::Scalar(CType::Int16)),
    ]);
    assert_eq!(
        (small.fields()[1].offset, small.size(), small.align()),
        (2, 4, 2)
    );
    let empty = structure(&[]);
    assert_eq!((empty.size(), empty.align()), (0, 1));
    assert_eq!(boxed.field("tag").map(|(index, _)| index), Some(2));
    assert_eq!(boxed.field("missing"), None);
    assert_eq!(structure(&[("x", int)]).field("x").unwrap().1.offset, 0);
}

#[test]
fn a_field_is_found_through_the_fields_anonymous_names_and_the_base() {
    let int = CData::Scalar(CType::Int32);
    let inner = std::sync::Arc::new(structure(&[("p", int.clone()), ("q", int.clone())]));
    let outer = StructureClass::declared(
        (1, "Outer", "__main__"),
        false,
        None,
        (super::LayoutOptions::default(), Vec::new()),
    );
    let mut layout = super::lay_out(
        false,
        None,
        super::LayoutOptions::default(),
        vec![
            super::FieldRequest {
                name: "t".to_owned(),
                class: int.clone(),
                bits: None,
            },
            super::FieldRequest {
                name: "inner".to_owned(),
                class: CData::Structure(std::sync::Arc::clone(&inner)),
                bits: None,
            },
        ],
    )
    .unwrap();
    // An anonymous field that holds no structure leads nowhere.
    layout.anonymous = vec![0, 1];
    assert!(outer.lay_out(layout));
    assert!(!outer.lay_out(super::StructureLayout::default()));
    assert_eq!(outer.path("q"), Some(vec![1, 1]));
    assert_eq!(outer.path("t"), Some(vec![0]));
    assert_eq!(outer.path("missing"), None);
    assert_eq!(
        (outer.kind(), format!("{outer:?}")),
        ("Structure", "Outer#1".to_owned())
    );
    let union = StructureClass::declared(
        (2, "U", "__main__"),
        true,
        Some(std::sync::Arc::new(outer)),
        (super::LayoutOptions::default(), Vec::new()),
    );
    assert_eq!((union.kind(), union.size(), union.align()), ("Union", 0, 1));
    assert!(union.member("m").is_none());
    assert_eq!(
        StructureClass::member_of("<structure 4> total"),
        Some((4, "total"))
    );
    assert_eq!(StructureClass::member_of("total"), None);
}

/// Returns a class `Node` numbered `id`, with a `c_int` field and a field that points to its own
/// class.
fn node(id: u32) -> std::sync::Arc<StructureClass> {
    let node = std::sync::Arc::new(StructureClass::declared(
        (id, "Node", "__main__"),
        false,
        None,
        (super::LayoutOptions::default(), Vec::new()),
    ));
    let pointer = CData::Pointer(Box::new(CData::Structure(std::sync::Arc::clone(&node))));
    let requests = vec![
        super::FieldRequest {
            name: "value".to_owned(),
            class: CData::Scalar(CType::Int32),
            bits: None,
        },
        super::FieldRequest {
            name: "next".to_owned(),
            class: pointer,
            bits: None,
        },
    ];
    let layout = super::lay_out(false, None, node.options, requests).unwrap();
    assert!(node.lay_out(layout));
    node
}

#[test]
fn a_field_that_points_to_its_own_class_reads_as_the_class_with_its_layout() {
    let node = node(0);
    let (_, next) = node.field("next").unwrap();
    let CData::Pointer(target) = next.class() else {
        panic!("`next` is a pointer");
    };
    let CData::Structure(target) = *target else {
        panic!("`next` points to a structure");
    };
    assert_eq!(target, node);
    assert_eq!((target.fields().len(), target.size()), (2, 16));
    assert!(target.field("next").is_some());
}

#[test]
fn a_structure_that_points_to_itself_is_freed_with_its_last_reference() {
    let node = node(0);
    let freed = std::sync::Arc::downgrade(&node);
    drop(node);
    assert!(freed.upgrade().is_none());
}

#[test]
fn a_structure_held_by_value_lives_as_long_as_the_structure_that_holds_it() {
    let inner = node(0);
    let outer = structure(&[("inner", CData::Structure(std::sync::Arc::clone(&inner)))]);
    drop(inner);
    let CData::Structure(inner) = outer.fields()[0].class() else {
        panic!("`inner` holds a structure");
    };
    assert_eq!((inner.name.as_str(), inner.size()), ("Node", 16));
}
