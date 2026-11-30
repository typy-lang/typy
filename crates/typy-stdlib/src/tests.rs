//! Tests of `typy-stdlib`.

use super::{additions, name_added_in, names, source};

#[test]
fn each_module_has_its_source_by_its_name() {
    for name in names() {
        let text = source(name).expect("a module of the list has a source");
        assert!(
            text.starts_with("\"\"\""),
            "{name} opens with its docstring"
        );
    }
    assert_eq!(source("no_such_module"), None);
}

#[test]
fn each_addition_names_a_definition_of_its_module() {
    for (module, name, minor) in additions() {
        let text = source(module).expect("an addition is to a module TyPy gives");
        assert!(
            (13..=15).contains(&minor),
            "{module}.{name} is added by 3.{minor}"
        );
        // `Class.member(parameter)`, `Class(parameter)` and `function(parameter)` name the
        // definition before the parenthesis.
        let (path, parameter) = match name.split_once('(') {
            Some((path, rest)) => (path, rest.strip_suffix(')')),
            None => (name, None),
        };
        let (first, member) = match path.split_once('.') {
            Some((first, member)) => (first, Some(member)),
            None => (path, None),
        };
        if member.is_none() && parameter.is_none() {
            // A name may be defined in a private module the module imports it from.
            assert!(
                text.split(|c: char| !c.is_alphanumeric() && c != '_')
                    .any(|word| word == first),
                "{module} gives {first}"
            );
            continue;
        }
        let at = ["def ", "class "]
            .iter()
            .flat_map(|keyword| ["(", "[", ":"].map(|after| format!("{keyword}{first}{after}")))
            .filter_map(|opening| text.find(opening.as_str()))
            .min()
            .unwrap_or_else(|| panic!("{module} defines {first}"));
        let definition = &text[at..];
        let wanted = match member {
            Some(member) => member,
            None if definition.starts_with("class ") => "__init__",
            None => first,
        };
        let found = definition
            .find(&format!("def {wanted}("))
            .unwrap_or_else(|| panic!("{module} defines {path}"));
        let signature = &definition[found..];
        let signature = &signature[..signature.find("->").unwrap_or(signature.len())];
        if let Some(parameter) = parameter {
            assert!(
                signature.contains(&format!("{parameter}:")),
                "{module}.{path} takes {parameter}"
            );
        }
    }
}

#[test]
fn a_name_every_python_has_is_no_addition() {
    assert_eq!(name_added_in("heapq", "heapify_max"), Some(14));
    assert_eq!(name_added_in("heapq", "heappush"), None);
    assert_eq!(name_added_in("no_such_module", "heapify_max"), None);
}
