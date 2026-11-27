//! The forms of typed Python a later release gives: each refusal names the release and the
//! requirement that plan it (ADR-0090 to ADR-0097).

use crate::common::messages;

fn planned(name: &str, release: &str, rule: &str) -> (String, String, String) {
    (
        "E0201".to_owned(),
        format!("`{name}` is planned for TyPy {release} ({rule})"),
        rule.to_owned(),
    )
}

fn planned_module(name: &str, release: &str, rule: &str) -> (String, String, String) {
    (
        "E0201".to_owned(),
        format!("the module `{name}` is planned for TyPy {release} ({rule})"),
        rule.to_owned(),
    )
}

#[test]
fn each_typing_form_of_a_later_release_names_it() {
    let found = messages("from typing import TypedDict, Required, NotRequired, ReadOnly\n");
    assert_eq!(
        found,
        [
            planned("typing.TypedDict", "0.13", "TYP-32"),
            planned("typing.Required", "0.13", "TYP-32"),
            planned("typing.NotRequired", "0.13", "TYP-32"),
            planned("typing.ReadOnly", "0.13", "TYP-32"),
        ]
    );
}

#[test]
fn each_standard_library_module_of_a_later_release_names_it() {
    let cases = [
        ("warnings", "0.13", "LIB-38"),
        ("json", "0.14", "LIB-36"),
        ("functools", "0.14", "LIB-36"),
    ];
    for (module, release, rule) in cases {
        assert_eq!(
            messages(&format!("import {module}\n")),
            [planned_module(module, release, rule)],
            "{module}"
        );
    }
}

#[test]
fn each_name_of_collections_of_a_later_release_names_it() {
    for name in [
        "ChainMap",
        "UserDict",
        "UserList",
        "UserString",
        "namedtuple",
    ] {
        assert_eq!(
            messages(&format!("from collections import {name}\n")),
            [(
                "E0201".to_owned(),
                format!("`collections.{name}` is planned for TyPy 0.14 (LIB-41)"),
                "LIB-41".to_owned(),
            )],
            "{name}"
        );
    }
}

#[test]
fn each_name_of_os_beyond_its_path_names_is_planned_for_1_0() {
    for source in [
        "from os import listdir\n",
        "import os\nprint(os.listdir('.'))\n",
    ] {
        assert_eq!(
            messages(source),
            [planned("os.listdir", "1.0", "LIB-07")],
            "{source}"
        );
    }
    // A name `os` never had is no name of it.
    let found = messages("import os\nprint(os.nosuchname)\n");
    assert_eq!(found[0].0, "E0425");
}

#[test]
fn doctest_is_planned_for_2_0() {
    assert_eq!(
        messages("import doctest\n"),
        [(
            "E0201".to_owned(),
            "the module `doctest` is planned for TyPy 2.0 (LIB-48)".to_owned(),
            "LIB-48".to_owned(),
        )]
    );
}

#[test]
fn a_typing_name_of_a_later_release_is_planned_only_from_typing() {
    let found =
        messages("from collections.abc import Literal, overload, Self, TypeIs, Any, TypedDict\n");
    assert_eq!(found.len(), 6, "{found:?}");
    assert!(
        found
            .iter()
            .all(|(code, text, _)| code == "E0425" && text.starts_with("TyPy's `collections.abc`")),
        "{found:?}"
    );
}

#[test]
fn a_name_collections_never_had_is_no_name_of_it() {
    let found = messages("import collections\nprint(collections.nosuchname)\n");
    assert_eq!(found[0].0, "E0425");
}

#[test]
fn the_paths_of_windows_are_planned_for_0_14() {
    for name in ["PureWindowsPath", "WindowsPath"] {
        assert_eq!(
            messages(&format!("from pathlib import {name}\n")),
            [planned(&format!("pathlib.{name}"), "0.14", "LIB-43")],
            "{name}"
        );
    }
}

#[test]
fn args_and_kwargs_of_a_parameter_specification_read_as_values_are_planned_for_1_1() {
    let source = "from collections.abc import Callable\n\n\n\
                  def wrap[**P](function: Callable[P, int]) -> Callable[P, int]:\n    \
                  def inner(*args: P.args, **kwargs: P.kwargs) -> int:\n        \
                  print(len(args), kwargs)\n        \
                  return function(*args, **kwargs)\n\n    \
                  return inner\n";
    let found = messages(source);
    let expected: Vec<(String, String, String)> = ["args", "kwargs"]
        .iter()
        .map(|name| {
            (
                "E0201".to_owned(),
                format!(
                    "`{name}` of `*args: P.args, **kwargs: P.kwargs` read as a value is \
                     planned for TyPy 1.1 (GEN-20)"
                ),
                "GEN-20".to_owned(),
            )
        })
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn args_and_kwargs_of_a_parameter_specification_passed_on_whole_are_accepted() {
    let source = "from collections.abc import Callable\n\n\n\
                  def wrap[**P](function: Callable[P, int]) -> Callable[P, int]:\n    \
                  def inner(*args: P.args, **kwargs: P.kwargs) -> int:\n        \
                  return function(*args, **kwargs)\n\n    \
                  return inner\n\n\n\
                  def add(first: int, second: int) -> int:\n    \
                  return first + second\n\n\n\
                  print(wrap(add)(1, second=2))\n";
    assert_eq!(messages(source), []);
}
