//! Reads a `ctypes.Structure` or `ctypes.Union` subclass at module level: its `_fields_`, with
//! bit fields, its `_pack_`, `_align_`, `_layout_` and `_anonymous_`, and the statements that
//! define its methods and class variables (FFI-03, FFI-11, ADR-0049).

use typy_diagnostics::{Diagnostic, DiagnosticCode, Diagnostics, RuleId, Span};
use typy_source::syntax::{Constant, Expr, Identifier, Stmt};

use super::{Types, refused};
use crate::ctypes::{FieldRequest, LayoutOptions, StructureClass};

/// The prefix of the hidden name a structure class statement binds its name to.
const HIDDEN: &str = "<structure ";

/// Returns the hidden name of the structure class numbered `id`, which no source can write.
pub(crate) fn hidden_name(id: u32) -> String {
    format!("{HIDDEN}{id}>")
}

/// Returns the number of the structure class a hidden name stands for.
pub(crate) fn hidden_id(name: &str) -> Option<u32> {
    name.strip_prefix(HIDDEN)?.strip_suffix('>')?.parse().ok()
}

/// Returns the error for a form of a structure class planned for 1.0 (FFI-16).
pub(super) fn planned(span: Span, what: &str) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::error(201),
        span,
        format!("{what} is planned for TyPy 1.0 (FFI-16)"),
    )
    .with_rule(RuleId::FFI_16)
}

/// The parts of a structure class statement its declaration is read from.
pub(super) struct ClassParts<'class> {
    /// The class body.
    pub(super) body: &'class [Stmt],
    /// Whether it has decorators, keywords or type parameters.
    pub(super) decorated: bool,
    /// The whole statement.
    pub(super) span: Span,
}

/// What a structure class statement declares.
pub(super) struct ClassReading<'class> {
    /// The fields `_fields_` lists, or `None` when the body assigns none.
    pub(super) fields: Option<Vec<FieldRequest>>,
    /// `_pack_`, `_align_` and `_layout_`.
    pub(super) options: LayoutOptions,
    /// The names `_anonymous_` lists, with where it is.
    pub(super) anonymous: Option<(Vec<String>, Span)>,
    /// The statements that define methods and class variables, in order.
    pub(super) members: Vec<&'class Stmt>,
}

/// Returns whether `statement` assigns the class attribute `name` alone.
fn assigns<'statement>(statement: &'statement Stmt, name: &str) -> Option<&'statement Expr> {
    match statement {
        Stmt::Assign { targets, value, .. } if matches!(targets.as_slice(), [Expr::Name { id, .. }] if id == name) => {
            Some(value)
        }
        _ => None,
    }
}

/// Returns the special attribute `statement` assigns, of those a layout reads.
fn special(statement: &Stmt) -> Option<(&'static str, &Expr)> {
    ["_fields_", "_pack_", "_align_", "_layout_", "_anonymous_"]
        .into_iter()
        .find_map(|name| assigns(statement, name).map(|value| (name, value)))
}

/// Returns the non-negative integer literal `value` holds for the attribute `name`, after
/// reporting another value with CPython's message.
fn count(
    types: &Types<'_>,
    (name, value): (&str, &Expr),
    diagnostics: &mut Diagnostics,
) -> Option<u64> {
    let Some(given) = types.lengths.value(value) else {
        diagnostics.push(refused(
            value.span(),
            format!("{name} must be an integer"),
            RuleId::FFI_11,
            "write the value as an integer literal, or a name declared `Final` before",
        ));
        return None;
    };
    let Ok(count) = u64::try_from(given) else {
        diagnostics.push(refused(
            value.span(),
            format!("{name} must be a non-negative integer"),
            RuleId::FFI_11,
            "give a value of 0 or more",
        ));
        return None;
    };
    Some(count)
}

/// Reads one special attribute into `reading`.
fn read_special<'class>(
    types: &Types<'_>,
    (name, value): (&str, &'class Expr),
    reading: &mut ClassReading<'class>,
    diagnostics: &mut Diagnostics,
) {
    match name {
        "_fields_" => reading.fields = Some(fields(types, value, diagnostics)),
        "_pack_" => reading.options.pack = count(types, (name, value), diagnostics),
        "_align_" => reading.options.align = count(types, (name, value), diagnostics),
        "_layout_" => match value {
            Expr::Constant {
                value: Constant::Str(layout),
                ..
            } if layout == "ms" || layout == "gcc-sysv" => {
                reading.options.microsoft = Some(layout == "ms");
            }
            Expr::Constant {
                value: Constant::Str(layout),
                ..
            } => diagnostics.push(refused(
                value.span(),
                format!("unknown _layout_: '{layout}'"),
                RuleId::FFI_11,
                "write `\"ms\"` or `\"gcc-sysv\"`",
            )),
            _ => diagnostics.push(refused(
                value.span(),
                "`_layout_` is a string literal".to_owned(),
                RuleId::FFI_11,
                "write `\"ms\"` or `\"gcc-sysv\"`",
            )),
        },
        _ => {
            let names = match value {
                Expr::List { elements, .. } | Expr::Tuple { elements, .. } => elements
                    .iter()
                    .map(|element| match element {
                        Expr::Constant {
                            value: Constant::Str(name),
                            ..
                        } => Some(name.clone()),
                        _ => None,
                    })
                    .collect::<Option<Vec<String>>>(),
                _ => None,
            };
            match names {
                Some(names) => reading.anonymous = Some((names, value.span())),
                None => diagnostics.push(refused(
                    value.span(),
                    "`_anonymous_` is a list of field names written in the class".to_owned(),
                    RuleId::FFI_11,
                    "list the names, as `_anonymous_ = (\"inner\",)`",
                )),
            }
        }
    }
}

/// Returns what a structure class statement declares, after reporting each part of it TyPy
/// does not compile.
pub(super) fn read_class<'class>(
    types: &Types<'_>,
    class: &ClassParts<'class>,
    diagnostics: &mut Diagnostics,
) -> ClassReading<'class> {
    if class.decorated {
        diagnostics.push(planned(
            class.span,
            "a `Structure` or `Union` subclass with decorators, keywords or type parameters",
        ));
    }
    let mut reading = ClassReading {
        fields: None,
        options: LayoutOptions::default(),
        anonymous: None,
        members: Vec::new(),
    };
    let mut seen: Vec<&str> = Vec::new();
    for (position, each) in class.body.iter().enumerate() {
        match each {
            Stmt::Expr {
                value:
                    Expr::Constant {
                        value: Constant::Str(_),
                        ..
                    },
                ..
            } if position == 0 => {}
            Stmt::Pass { .. } => {}
            _ if let Some((name, value)) = special(each) => {
                if seen.contains(&name) {
                    diagnostics.push(refused(
                        each.span(),
                        format!("`{name}` is assigned twice in the class"),
                        RuleId::FFI_11,
                        "assign it once",
                    ));
                    continue;
                }
                seen.push(name);
                read_special(types, (name, value), &mut reading, diagnostics);
            }
            other => reading.members.push(other),
        }
    }
    reading
}

/// Returns the fields a `_fields_` value lists, after reporting each item that is not a
/// field.
pub(super) fn fields(
    types: &Types<'_>,
    listed: &Expr,
    diagnostics: &mut Diagnostics,
) -> Vec<FieldRequest> {
    let (Expr::List { elements, .. } | Expr::Tuple { elements, .. }) = listed else {
        diagnostics.push(refused(
            listed.span(),
            "`_fields_` is a list of `(name, type)` pairs written where it is assigned".to_owned(),
            RuleId::FFI_03,
            "list each field, as `_fields_ = [(\"x\", ctypes.c_int)]`",
        ));
        return Vec::new();
    };
    let mut fields: Vec<FieldRequest> = Vec::new();
    for element in elements {
        let Some(field) = field(types, element, diagnostics) else {
            continue;
        };
        if fields.iter().any(|each| each.name == field.name) {
            diagnostics.push(refused(
                element.span(),
                format!("the field `{}` is listed twice", field.name),
                RuleId::FFI_03,
                "give each field its own name",
            ));
            continue;
        }
        fields.push(field);
    }
    fields
}

/// Returns one item of `_fields_`: a `(name, type)` pair, or a `(name, type, bits)` triple
/// of a bit field, or `None` after reporting why it is not one.
fn field(types: &Types<'_>, element: &Expr, diagnostics: &mut Diagnostics) -> Option<FieldRequest> {
    let parts = match element {
        Expr::Tuple { elements, .. } if elements.len() == 2 || elements.len() == 3 => elements,
        other => {
            diagnostics.push(refused(
                other.span(),
                "each item of `_fields_` is a `(name, type)` pair or a `(name, type, bits)` \
                 triple"
                    .to_owned(),
                RuleId::FFI_03,
                "write the field as `(\"x\", ctypes.c_int)`",
            ));
            return None;
        }
    };
    let Expr::Constant {
        value: Constant::Str(name),
        ..
    } = &parts[0]
    else {
        diagnostics.push(refused(
            parts[0].span(),
            "a field is named by a string literal".to_owned(),
            RuleId::FFI_03,
            "write the field's name in quotes, as `(\"x\", ctypes.c_int)`",
        ));
        return None;
    };
    let class = match types.declared(&parts[1], true) {
        Ok(class) => class,
        Err(diagnostic) => {
            diagnostics.push(*diagnostic);
            return None;
        }
    };
    let bits = match parts.get(2) {
        None => None,
        Some(written) => {
            let Some(bits) = types
                .lengths
                .value(written)
                .and_then(|bits| u32::try_from(bits).ok())
            else {
                diagnostics.push(refused(
                    written.span(),
                    format!("number of bits invalid for bit field '{name}'"),
                    RuleId::FFI_11,
                    "write the width as an integer literal from 1 to the bits of its type",
                ));
                return None;
            };
            Some(bits)
        }
    };
    Some(FieldRequest {
        name: name.clone(),
        class,
        bits,
    })
}

/// Returns the statement that warns, as CPython does when it makes the class, that `_pack_`
/// without `_layout_` gives Microsoft's layout: `warnings.warn(text, DeprecationWarning)`
/// through the module's hidden import, at the class statement.
pub(super) fn pack_warning(class: &StructureClass, span: Span) -> Stmt {
    let text = format!(
        "Due to '_pack_', the '{}' {} will use memory layout compatible with MSVC (Windows). \
         If this is intended, set _layout_ to 'ms'. The implicit default is deprecated and \
         slated to become an error in Python 3.19.",
        class.name,
        class.kind()
    );
    let warn = Expr::Attribute {
        value: Box::new(Expr::Name {
            id: typy_source::WARNINGS.to_owned(),
            span,
        }),
        attribute: Identifier {
            name: "warn".to_owned(),
            span,
        },
        span,
    };
    Stmt::Expr {
        value: Expr::Call {
            function: Box::new(warn),
            arguments: vec![
                Expr::Constant {
                    value: Constant::Str(text),
                    span,
                },
                Expr::Name {
                    id: "DeprecationWarning".to_owned(),
                    span,
                },
            ],
            keywords: Vec::new(),
            span,
        },
        span,
    }
}
