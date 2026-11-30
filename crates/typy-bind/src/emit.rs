//! Writes the module of `ctypes` declarations for a header: its constants, the library, a
//! class for each structure and union its declarations need, its typedefs, and the
//! `argtypes` and `restype` of each function. A declaration with no `ctypes` form is left
//! out, with the reason.

mod records;
mod types;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::c_type::CType;
use crate::constant::{MacroValue, macro_value};
use crate::declaration::{Declaration, DeclarationKind};
use crate::token::{Macro, Place};
use crate::{Skipped, python};
use types::Types;
pub(crate) use types::known_names;

/// What the module is written from.
pub(crate) struct Input<'input> {
    /// The file names of the headers, which the module's docstring names.
    pub(crate) headers: &'input [&'input str],
    /// The name of the library to load, or `None` for `CDLL(None)`.
    pub(crate) library: Option<&'input str>,
    pub(crate) declarations: &'input [Declaration],
    pub(crate) constants: &'input BTreeMap<String, i128>,
    pub(crate) macros: &'input [Macro],
}

/// Returns the module's text and the declarations of the header it leaves out.
pub(crate) fn write(input: &Input<'_>) -> (String, Vec<Skipped>) {
    let mut skipped = Vec::new();
    let typedefs = typedefs(input.declarations);
    let tables = records::Tables::of(input.declarations, &typedefs);
    let mut text = format!(
        "\"\"\"The ctypes declarations of {}, written by typy bind {}.\"\"\"\n\nimport ctypes\n\n",
        listed(input.headers),
        env!("CARGO_PKG_VERSION")
    );
    let mut taken: BTreeSet<String> = ["ctypes", "library"].map(str::to_owned).into();
    constants(input, &mut taken, &mut text, &mut skipped);
    let library = input
        .library
        .map_or_else(|| "None".to_owned(), python::string);
    let _ = writeln!(text, "library = ctypes.CDLL({library})\n");
    let (classes, left_out) = tables.write(input.declarations, &mut taken, &mut text, &mut skipped);
    let types = Types {
        typedefs: &typedefs,
        classes: &classes,
        left_out: &left_out,
    };
    aliases(
        input.declarations,
        &types,
        &mut taken,
        &mut text,
        &mut skipped,
    );
    functions(input.declarations, &types, &mut text, &mut skipped);
    (text.trim_end().to_owned() + "\n", skipped)
}

/// Returns the names of `headers` as a sentence lists them: `a.h`, `a.h and b.h`.
fn listed(headers: &[&str]) -> String {
    match headers {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// Returns each typedef of the translation unit, by name: its first declaration, as C11
/// allows a typedef to be declared again with the same type, such as `typedef foo foo;`,
/// which would otherwise name itself.
fn typedefs(declarations: &[Declaration]) -> BTreeMap<String, CType> {
    let mut typedefs = BTreeMap::new();
    for declaration in declarations {
        if let DeclarationKind::Typedef { name, ty } = &declaration.kind {
            typedefs.entry(name.clone()).or_insert_with(|| ty.clone());
        }
    }
    typedefs
}

/// Writes the header's enumeration constants and the values of its object-like macros.
fn constants(
    input: &Input<'_>,
    taken: &mut BTreeSet<String>,
    text: &mut String,
    skipped: &mut Vec<Skipped>,
) {
    let mut written = false;
    let mut values: BTreeMap<String, i128> = BTreeMap::new();
    for declaration in input.declarations {
        let (DeclarationKind::Enum { constants }, Some(line)) =
            (&declaration.kind, declaration.place)
        else {
            continue;
        };
        for (name, value) in constants {
            if name_taken(name, line, taken, skipped) {
                continue;
            }
            let _ = writeln!(text, "{name} = {value}");
            values.insert(name.clone(), *value);
            written = true;
        }
    }
    for defined in input.macros {
        // An empty macro guards against including the header twice, and stands for nothing.
        if defined.body.is_empty() {
            continue;
        }
        if defined.function_like {
            skipped.push(Skipped::at(
                defined.place,
                format!("the macro `{}` takes parameters", defined.name),
            ));
            continue;
        }
        let named = |name: &str| {
            values
                .get(name)
                .or_else(|| input.constants.get(name))
                .copied()
        };
        let Some(value) = macro_value(&defined.body, &named) else {
            skipped.push(Skipped::at(
                defined.place,
                format!("the macro `{}` stands for no constant", defined.name),
            ));
            continue;
        };
        if name_taken(&defined.name, defined.place, taken, skipped) {
            continue;
        }
        let shown = match value {
            MacroValue::Integer(number) => {
                values.insert(defined.name.clone(), number);
                number.to_string()
            }
            MacroValue::Float(number) => python::float(number),
            MacroValue::Bytes(bytes) => python::bytes(&bytes),
        };
        let _ = writeln!(text, "{} = {shown}", defined.name);
        written = true;
    }
    if written {
        text.push('\n');
    }
}

/// Writes an alias for each typedef of the header, other than one that only names the class
/// of its record.
fn aliases(
    declarations: &[Declaration],
    types: &Types<'_>,
    taken: &mut BTreeSet<String>,
    text: &mut String,
    skipped: &mut Vec<Skipped>,
) {
    let mut written = false;
    let mut aliased = BTreeSet::new();
    for declaration in declarations {
        let (DeclarationKind::Typedef { name, ty }, Some(line)) =
            (&declaration.kind, declaration.place)
        else {
            continue;
        };
        // A typedef declared again with its type has its alias already.
        if !aliased.insert(name.clone()) {
            continue;
        }
        let expression = match types.expression(ty) {
            Ok(expression) => expression,
            Err(reason) => {
                skipped.push(Skipped::at(line, format!("the type `{name}` is {reason}")));
                continue;
            }
        };
        if expression == *name || name_taken(name, line, taken, skipped) {
            continue;
        }
        let _ = writeln!(text, "{name} = {expression}");
        written = true;
    }
    if written {
        text.push('\n');
    }
}

/// Writes the `argtypes` and `restype` of each function the header declares.
fn functions(
    declarations: &[Declaration],
    types: &Types<'_>,
    text: &mut String,
    skipped: &mut Vec<Skipped>,
) {
    for declaration in declarations {
        let Some(line) = declaration.place else {
            continue;
        };
        let (name, signature) = match &declaration.kind {
            DeclarationKind::Function { name, signature } => (name, signature),
            DeclarationKind::Variable { name } => {
                skipped.push(Skipped::at(
                    line,
                    format!("the variable `{name}` has no `ctypes` declaration TyPy compiles"),
                ));
                continue;
            }
            DeclarationKind::Unreadable => {
                skipped.push(Skipped::at(
                    line,
                    "a declaration `typy bind` cannot read".to_owned(),
                ));
                continue;
            }
            _ => continue,
        };
        if python::is_keyword(name) {
            skipped.push(Skipped::at(
                line,
                format!("the function `{name}` has the name of a Python keyword"),
            ));
            continue;
        }
        if signature.variadic {
            skipped.push(Skipped::at(
                line,
                format!("the function `{name}` takes a variable number of arguments"),
            ));
            continue;
        }
        let parameters: Result<Vec<String>, String> = signature
            .parameters
            .iter()
            .map(|parameter| by_value(types, parameter))
            .collect();
        let declared = parameters.and_then(|parameters| {
            let result = match types.resolved(&signature.result) {
                CType::Void => "None".to_owned(),
                _ => by_value(types, &signature.result)?,
            };
            Ok((parameters, result))
        });
        match declared {
            Ok((parameters, result)) => {
                let _ = writeln!(
                    text,
                    "library.{name}.argtypes = [{}]",
                    parameters.join(", ")
                );
                let _ = writeln!(text, "library.{name}.restype = {result}");
            }
            Err(reason) => {
                skipped.push(Skipped::at(
                    line,
                    format!("the function `{name}` takes or returns {reason}"),
                ));
            }
        }
    }
}

/// Returns the expression of a parameter or a result of type `ty`, which a union cannot be,
/// since a union passed by value is no structure the C calling convention lays out alike.
fn by_value(types: &Types<'_>, ty: &CType) -> Result<String, String> {
    if let CType::Record(crate::c_type::RecordKind::Union, tag) = types.resolved(ty) {
        return Err(format!("the union `{tag}` by value"));
    }
    types.expression(ty)
}

/// Returns true, noting why, when `name` cannot be a name of the module: a Python keyword, or
/// a name the module gives already.
fn name_taken(
    name: &str,
    line: Place,
    taken: &mut BTreeSet<String>,
    skipped: &mut Vec<Skipped>,
) -> bool {
    if python::is_keyword(name) {
        skipped.push(Skipped::at(line, format!("`{name}` is a Python keyword")));
        return true;
    }
    if !taken.insert(name.to_owned()) {
        skipped.push(Skipped::at(
            line,
            format!("the module names `{name}` already"),
        ));
        return true;
    }
    false
}

#[cfg(test)]
mod tests;
