//! Tests of `body::import`.

#[test]
fn each_name_a_refusal_lists_is_one_the_module_gives() {
    for module in ["typing", "collections.abc", "types", "dataclasses"] {
        for name in super::given_names(module) {
            assert!(
                crate::check::annotation_name(module, name).is_some(),
                "{module}.{name}"
            );
        }
    }
}

#[test]
fn the_help_of_a_module_not_provided_lists_every_public_module_typy_provides() {
    let help = super::provided_modules();
    for module in [
        "`abc`",
        "`ctypes`",
        "`itertools`",
        "`math`",
        "`os.path`",
        "`typing`",
    ] {
        assert!(help.contains(module), "{module} in {help}");
    }
    assert!(!help.contains("`_"), "{help}");
    assert!(help.starts_with("TyPy provides `abc`, "), "{help}");
    assert!(help.ends_with(" and `warnings`"), "{help}");
}

#[test]
fn a_module_read_as_a_value_is_shown_with_a_name_it_gives() {
    assert_eq!(super::first_given("typing"), Some("Iterator"));
    assert_eq!(super::first_given("types"), Some("TracebackType"));
    assert_eq!(super::first_given("collections"), None);
}
