//! `class Color(Enum)` (CLS-44, ADR-0093, ADR-0116): a class derived from `enum.Enum` becomes
//! a class whose members are class variables, each an instance made where the class statement
//! runs, with the methods CPython's `EnumType` and `Enum` give it written as source the checker
//! reads as if the program had written it: `__init__`, the `name` and `value` properties,
//! `__repr__` and `__str__`, `__copy__` and `__deepcopy__`, which give the member itself, as
//! `Enum`'s do (LIB-33), and three hidden static methods, which find a member by its
//! value or its name and list the members, and which the checker calls for `Color(value)`,
//! `Color[name]`, a loop over the class, `len` and `in`. What CPython raises when the class
//! statement runs is reported with its text.

use std::fmt::Write as _;

use camino::Utf8PathBuf;
use typy_diagnostics::{Diagnostic, DiagnosticCode, Diagnostics, FileId, RuleId, Span};
use typy_source::syntax::{Constant, Expr, Identifier, Stmt};
use typy_source::{PythonFloor, SourceFile, parse};

use super::{DataclassInfo, Dataclasses, Names};
use crate::class_type::{
    ENUM_LOOKUP, ENUM_MEMBER, ENUM_MEMBERS, ENUM_MIXED, ENUM_NAMED, ENUM_VALUE, enum_static_name,
};
use crate::literal_type::LiteralValue;

mod flag;

/// The names of the methods the expansion writes, which a member may not take.
const WRITTEN: [&str; 5] = ["name", "value", "_name_", "_value_", "__init__"];

/// The written methods a class may define itself, whose definition then stands.
const OVERRIDABLE: [&str; 4] = ["__repr__", "__str__", "__copy__", "__deepcopy__"];

/// The kinds of enum class TyPy gives: `Enum`; `IntEnum` and `StrEnum`, whose members are also
/// their `int` or `str` values; and `Flag` and `IntFlag`, whose members are bits that combine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Plain,
    Int,
    Str,
    Flag,
    IntFlag,
}

impl Kind {
    fn named(name: &str) -> Option<Self> {
        match name {
            "Enum" => Some(Self::Plain),
            "IntEnum" => Some(Self::Int),
            "StrEnum" => Some(Self::Str),
            "Flag" => Some(Self::Flag),
            "IntFlag" => Some(Self::IntFlag),
            _ => None,
        }
    }

    fn is_flag(self) -> bool {
        matches!(self, Self::Flag | Self::IntFlag)
    }
}

/// One member of an enum class, in the order the class body defines it.
struct Member {
    name: Identifier,
    value: LiteralValue,
    /// Where the value is written, for a constant; `None` for `auto()`.
    written: Option<Expr>,
    /// The earlier member whose value equals this one's, which this one names (an alias).
    alias_of: Option<usize>,
    /// A flag member of `0` or of several bits, which a lookup of its value gives and the
    /// members of the class do not list (CLS-47).
    composite: bool,
}

impl Dataclasses {
    /// Gives a class derived from `enum.Enum` its members and methods; returns its name and
    /// what the checker needs of it, and `None` for any other statement and after a reported
    /// problem.
    pub(super) fn expand_enum(
        &mut self,
        statement: &mut Stmt,
        module: &str,
        names: &Names,
        diagnostics: &mut Diagnostics,
    ) -> Option<(String, DataclassInfo)> {
        let Stmt::ClassDef {
            name,
            bases,
            keywords,
            body,
            decorators,
            type_parameters,
            ..
        } = statement
        else {
            return None;
        };
        let at = name.span;
        let (kind, mixin, derived) =
            self.enum_kind((&name.name, at), bases, (module, names), diagnostics)?;
        let unique = !decorators.is_empty()
            && decorators.iter().all(|decorator| {
                names.class_key(decorator, module) == Some(("enum".to_owned(), "unique".to_owned()))
            });
        let refused = if (bases.len() > 1 && mixin.is_none() && derived.is_none())
            || !keywords.is_empty()
        {
            Some("an enum class with other bases or keywords".to_owned())
        } else if (!decorators.is_empty() && !unique) || !type_parameters.is_empty() {
            Some(
                "an enum class with decorators other than `@unique`, or type parameters".to_owned(),
            )
        } else {
            None
        };
        if let Some(refused) = refused {
            diagnostics.push(planned(at, &refused));
            // The base is reported here, so the class check does not report it again.
            bases.clear();
            return None;
        }
        let members = members(body, (module, names, kind), diagnostics)?;
        bases.clear();
        // A derived enum class keeps the class it derives from, whose methods it inherits.
        let derived_base = derived.is_some();
        bases.extend(derived);
        // `@unique` refuses an alias as CPython's `unique` does when the class is made.
        if unique {
            decorators.clear();
            if let Some(refused) = duplicates(&name.name, &members, at) {
                diagnostics.push(refused);
                return None;
            }
        }
        let missing = defines_missing(body);
        let class = name.name.clone();
        self.enums.insert(
            (module.to_owned(), class.clone()),
            (!members.is_empty(), kind, mixin.is_some()),
        );
        let mut expanded: Vec<Stmt> = Vec::with_capacity(body.len() + members.len() + 8);
        expanded.extend(member_variables(&class, &members, at));
        // A `__repr__`, `__str__`, `__copy__` or `__deepcopy__` the class defines replaces
        // the one `Enum` gives, as an override does in CPython.
        let own: Vec<String> = body
            .iter()
            .filter_map(|statement| match statement {
                Stmt::FunctionDef { name, .. } if OVERRIDABLE.contains(&name.name.as_str()) => {
                    Some(name.name.clone())
                }
                _ => None,
            })
            .collect();
        expanded.append(body);
        let shape = Shape {
            mixed: mixin.is_some(),
            missing,
            derived: derived_base,
        };
        let written = methods(&class, (&members, kind), shape, at);
        expanded.extend(written.into_iter().filter(
            |method| !matches!(method, Stmt::FunctionDef { name, .. } if own.contains(&name.name)),
        ));
        *body = expanded;
        // A flag keeps its composites in a module variable the class statement leaves empty.
        if kind.is_flag() {
            self.following.push(flag::composites(&class, at));
            self.following
                .extend(flag::named_composites(&class, &members, at));
        }
        Some((class, DataclassInfo::default()))
    }
}

/// The kind of an enum class, its kind as a mixin, and the enum class without members it
/// derives from, if any.
type EnumKind = (Kind, Option<Kind>, Option<Expr>);

impl Dataclasses {
    /// Returns the kind of the enum class `class`, at `at`, from its `bases`: an enum class
    /// derived from one without members takes its kind and its methods (CLS-47), and one with
    /// members cannot be derived from, as CPython raises; `None` for a class that is no enum
    /// class, or after a reported problem.
    fn enum_kind(
        &self,
        (class, at): (&str, Span),
        bases: &mut Vec<Expr>,
        (module, names): (&str, &Names),
        diagnostics: &mut Diagnostics,
    ) -> Option<EnumKind> {
        let inherited = bases.iter().find_map(|base| {
            let key = names.class_key(base, module)?;
            Some((key.1.clone(), *self.enums.get(&key)?, base.clone()))
        });
        match inherited {
            Some((base, (true, ..), _)) => {
                diagnostics.push(class_error(
                    at,
                    &format!("<enum '{class}'> cannot extend <enum '{base}'>"),
                ));
                bases.clear();
                None
            }
            Some((_, (false, kind, mixed), base)) if bases.len() == 1 && !kind.is_flag() => {
                Some((kind, mixed.then_some(kind), Some(base)))
            }
            Some(_) => {
                diagnostics.push(planned(
                    at,
                    "an enum class derived from an enum class without members and other bases",
                ));
                bases.clear();
                None
            }
            None => {
                let enum_name =
                    bases
                        .iter()
                        .find_map(|base| match names.class_key(base, module) {
                            Some((from, kind)) if from == "enum" => Some(kind),
                            _ => None,
                        })?;
                let Some(kind) = Kind::named(&enum_name) else {
                    let what = format!("a class derived from `enum.{enum_name}`");
                    diagnostics.push(planned(at, &what));
                    bases.clear();
                    return None;
                };
                // `class Color(str, Enum)` and `class Level(int, Enum)` are mixins (CLS-47).
                let mixin = mixin_kind(bases, kind);
                Some((mixin.unwrap_or(kind), mixin, None))
            }
        }
    }
}

/// Takes the members out of an enum class's body, in order, and returns them; reports a
/// member CPython refuses, and a form TyPy takes from a later release. The names `_ignore_`
/// lists are no members and leave the class, and `_order_` is checked against the members'
/// order (CLS-47).
fn members(
    body: &mut Vec<Stmt>,
    (module, names, kind): (&str, &Names, Kind),
    diagnostics: &mut Diagnostics,
) -> Option<Vec<Member>> {
    let ignored = match ignored_names(body) {
        Ok(ignored) => ignored,
        Err(refused) => {
            diagnostics.push(*refused);
            return None;
        }
    };
    let mut members: Vec<Member> = Vec::new();
    let mut order: Option<(String, Span)> = None;
    let mut failed = false;
    for statement in std::mem::take(body) {
        let assigned = match assignments(&statement) {
            Assignments::Members(assigned) => assigned,
            Assignments::Kept => {
                if let Some(refused) = refused_statement(&statement) {
                    diagnostics.push(refused);
                    failed = true;
                }
                body.push(statement);
                continue;
            }
            Assignments::Dropped => continue,
            Assignments::Refused(refused) => {
                diagnostics.push(*refused);
                failed = true;
                continue;
            }
        };
        // A dunder name is no member, and since Python 3.11 neither is a private name,
        // `__secret`, which the class keeps as a plain class variable.
        if assigned.iter().all(|(name, _)| name.name.starts_with("__")) {
            body.push(statement);
            continue;
        }
        for (name, value) in assigned {
            if ignored.contains(&name.name) {
                continue;
            }
            if name.name == "_order_" {
                order = order_text(value).map(|text| (text, name.span));
                continue;
            }
            let added = if let Some(first) = alias_target(&statement, &name, &members) {
                alias(name, first, &members)
            } else {
                member(name, value, &members, (module, names, kind))
            };
            match added {
                Ok(member) => members.push(member),
                Err(diagnostic) => {
                    diagnostics.push(*diagnostic);
                    failed = true;
                }
            }
        }
    }
    if let Some((text, span)) = order
        && let Some(refused) = order_refused(&text, &members, span)
    {
        diagnostics.push(refused);
        failed = true;
    }
    (!failed).then_some(members)
}

/// What a statement of an enum class body gives.
enum Assignments<'statement> {
    /// Members, each name with its value.
    Members(Vec<(Identifier, &'statement Expr)>),
    /// A statement the class keeps, such as a method.
    Kept,
    /// A statement that gives nothing, such as an annotation without a value.
    Dropped,
    /// A form TyPy refuses.
    Refused(Box<Diagnostic>),
}

/// Returns the members a statement of an enum class body assigns: each target of
/// `X = Y = value`, each name of `A, B = a, b`, and an annotated `X: T = value`, as CPython
/// makes each a member (CLS-47).
fn assignments(statement: &Stmt) -> Assignments<'_> {
    let named = |expression: &Expr| match expression {
        Expr::Name { id, span } => Some(Identifier {
            name: id.clone(),
            span: *span,
        }),
        _ => None,
    };
    match statement {
        Stmt::AnnAssign {
            target,
            value: Some(value),
            ..
        } => match named(target) {
            Some(name) => Assignments::Members(vec![(name, value)]),
            None => Assignments::Kept,
        },
        Stmt::AnnAssign { value: None, .. } => Assignments::Dropped,
        Stmt::Assign { targets, value, .. } => {
            if let Some(names) = targets.iter().map(named).collect::<Option<Vec<_>>>() {
                return Assignments::Members(names.into_iter().map(|name| (name, value)).collect());
            }
            let paired = match (targets.as_slice(), value) {
                (
                    [Expr::Tuple { elements, .. } | Expr::List { elements, .. }],
                    Expr::Tuple {
                        elements: values, ..
                    },
                ) if elements.len() == values.len() => elements
                    .iter()
                    .zip(values)
                    .map(|(element, value)| Some((named(element)?, value)))
                    .collect::<Option<Vec<_>>>(),
                _ => None,
            };
            paired.map_or_else(
                || {
                    Assignments::Refused(Box::new(planned(
                        statement.span(),
                        "an enum member assigned from a value unpacked other than from a tuple \
                         display of as many values",
                    )))
                },
                Assignments::Members,
            )
        }
        _ => Assignments::Kept,
    }
}

/// Returns the position of the first member a statement of several targets, `X = Y = value`,
/// assigned, when `name` is a later one, which names the same member.
fn alias_target(statement: &Stmt, name: &Identifier, members: &[Member]) -> Option<usize> {
    let Stmt::Assign { targets, .. } = statement else {
        return None;
    };
    let [Expr::Name { id: first, .. }, ..] = targets.as_slice() else {
        return None;
    };
    if *first == name.name || targets.len() < 2 {
        return None;
    }
    members.iter().position(|member| member.name.name == *first)
}

/// Returns the member `name`, another name of the member at `first`.
fn alias(name: Identifier, first: usize, members: &[Member]) -> Result<Member, Box<Diagnostic>> {
    if let Some(earlier) = members.iter().find(|each| each.name.name == name.name) {
        return Err(Box::new(class_error(
            name.span,
            &format!("'{}' already defined as {}", name.name, earlier.value),
        )));
    }
    let canonical = members[first].alias_of.unwrap_or(first);
    Ok(Member {
        name,
        value: members[first].value.clone(),
        written: members[first].written.clone(),
        alias_of: Some(canonical),
        composite: false,
    })
}

/// Returns the names `_ignore_` lists, a `str` of names or a list or tuple of `str`
/// constants, which are no members and leave the class, as CPython deletes them.
fn ignored_names(body: &[Stmt]) -> Result<Vec<String>, Box<Diagnostic>> {
    let mut ignored = vec!["_ignore_".to_owned()];
    for statement in body {
        let Stmt::Assign { targets, value, .. } = statement else {
            continue;
        };
        if !matches!(targets.as_slice(), [Expr::Name { id, .. }] if id == "_ignore_") {
            continue;
        }
        let texts: Option<Vec<String>> = match value {
            Expr::Constant {
                value: Constant::Str(text),
                ..
            } => Some(vec![text.clone()]),
            Expr::List { elements, .. } | Expr::Tuple { elements, .. } => elements
                .iter()
                .map(|element| match element {
                    Expr::Constant {
                        value: Constant::Str(text),
                        ..
                    } => Some(text.clone()),
                    _ => None,
                })
                .collect(),
            _ => None,
        };
        let Some(texts) = texts else {
            return Err(Box::new(planned(
                value.span(),
                "an `_ignore_` other than a `str` or a list or tuple of `str` constants",
            )));
        };
        ignored.extend(texts.iter().flat_map(|text| {
            text.replace(',', " ")
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        }));
    }
    Ok(ignored)
}

/// Returns the text `_order_` is assigned, a `str` constant.
fn order_text(value: &Expr) -> Option<String> {
    match value {
        Expr::Constant {
            value: Constant::Str(text),
            ..
        } => Some(text.clone()),
        _ => None,
    }
}

/// Returns the error CPython raises when the names of the members, other than aliases, are
/// not in the order `_order_` lists.
fn order_refused(text: &str, members: &[Member], span: Span) -> Option<Diagnostic> {
    let listed: Vec<String> = text
        .replace(',', " ")
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let defined: Vec<&str> = members
        .iter()
        .filter(|member| member.alias_of.is_none())
        .map(|member| member.name.name.as_str())
        .collect();
    if defined == listed {
        return None;
    }
    let shown = |names: Vec<&str>| {
        let quoted: Vec<String> = names.iter().map(|name| format!("'{name}'")).collect();
        format!("[{}]", quoted.join(", "))
    };
    Some(class_error(
        span,
        &format!(
            "member order does not match _order_: {} and {}",
            shown(defined),
            shown(listed.iter().map(String::as_str).collect())
        ),
    ))
}

/// Returns the member `name = value`, after the members before it, or why it is refused.
fn member(
    name: Identifier,
    value: &Expr,
    before: &[Member],
    (module, names, kind): (&str, &Names, Kind),
) -> Result<Member, Box<Diagnostic>> {
    if let Some(earlier) = before.iter().find(|each| each.name.name == name.name) {
        return Err(Box::new(class_error(
            name.span,
            &format!("'{}' already defined as {}", name.name, earlier.value),
        )));
    }
    if is_sunder(&name.name) {
        return Err(Box::new(value_error(
            name.span,
            &format!(
                "_sunder_ names, such as '{}', are reserved for future Enum use",
                name.name
            ),
        )));
    }
    if WRITTEN.contains(&name.name.as_str()) {
        return Err(Box::new(planned(
            name.span,
            &format!("an enum member named `{}`", name.name),
        )));
    }
    let (is_auto, value) = match auto_call(value, (module, names)) {
        // `auto(value)` gives the member that value (CLS-47).
        Some(Auto::Given(given)) => (false, given),
        Some(Auto::Next) => (true, value),
        None => (false, value),
    };
    let (mut value, mut written) = if is_auto && kind == Kind::Str {
        // `StrEnum`'s `auto()` gives the member's name in lower case.
        (LiteralValue::Str(name.name.to_lowercase()), None)
    } else if is_auto && kind.is_flag() {
        (next_bit(before, name.span)?, None)
    } else if is_auto {
        (next_value(before, name.span)?, None)
    } else {
        let found = LiteralValue::of_written(value).ok_or_else(|| {
            Box::new(planned(
                value.span(),
                "an enum member whose value is not an `int`, `str`, `bytes` or `bool` constant \
                 or `auto()`",
            ))
        })?;
        (found, Some(value.clone()))
    };
    // An `IntEnum` member makes its value an `int` as `int()` reads a `str` (CLS-47).
    if kind == Kind::Int
        && let LiteralValue::Str(text) = &value
    {
        let Some(digits) = int_of_text(text) else {
            return Err(Box::new(value_error(
                name.span,
                &format!("invalid literal for int() with base 10: {value}"),
            )));
        };
        value = LiteralValue::Int(digits);
        written = None;
    }
    match (kind, &value) {
        (Kind::Int, LiteralValue::Int(_))
        | (Kind::Str, LiteralValue::Str(_) | LiteralValue::StrPoints(_))
        | (Kind::Plain, _) => {}
        (Kind::Flag | Kind::IntFlag, LiteralValue::Int(digits))
            if digits.parse::<u128>().is_ok() => {}
        (Kind::Flag | Kind::IntFlag, _) => {
            return Err(Box::new(planned(
                name.span,
                "a flag member whose value is not a non-negative `int`",
            )));
        }
        (Kind::Str, other) => {
            return Err(Box::new(class_error(
                name.span,
                &format!("{other} is not a string"),
            )));
        }
        (Kind::Int, _) => {
            return Err(Box::new(planned(
                name.span,
                "an `IntEnum` member whose value is not an `int` constant",
            )));
        }
    }
    let alias_of = before
        .iter()
        .position(|each| each.alias_of.is_none() && each.value.equals(&value));
    let composite = kind.is_flag()
        && !matches!(&value, LiteralValue::Int(digits)
            if digits.parse::<u128>().is_ok_and(u128::is_power_of_two));
    Ok(Member {
        name,
        value,
        written,
        alias_of,
        composite,
    })
}

/// Returns the value `auto()` gives after the members `before`: one more than the largest,
/// or `1` for the first. After a value that is not an `int`, CPython 3.12 gives `1` with a
/// warning and later versions raise `TypeError`, so TyPy refuses it.
fn next_value(before: &[Member], span: Span) -> Result<LiteralValue, Box<Diagnostic>> {
    let mut largest: Option<i128> = None;
    for member in before {
        let number = match &member.value {
            LiteralValue::Int(digits) => digits.parse::<i128>().ok(),
            LiteralValue::Bool(flag) => Some(i128::from(*flag)),
            _ => None,
        };
        let Some(number) = number else {
            return Err(Box::new(
                Diagnostic::new(
                    DiagnosticCode::error(202),
                    span,
                    format!(
                        "`auto()` after the value {} gives `1` with a warning before Python 3.13 \
                         and raises `TypeError` from 3.13",
                        member.value
                    ),
                )
                .with_rule(RuleId::CLS_44)
                .with_help("write the member's value"),
            ));
        };
        largest = Some(largest.map_or(number, |largest| largest.max(number)));
    }
    let next = largest.map_or(Some(1), |largest| largest.checked_add(1));
    next.map(|next| LiteralValue::Int(next.to_string()))
        .ok_or_else(|| Box::new(planned(span, "`auto()` after a value beyond 128 bits")))
}

/// Returns the value `auto()` gives a flag after the members `before`: the bit above the
/// highest bit they use, or `1` for the first.
fn next_bit(before: &[Member], span: Span) -> Result<LiteralValue, Box<Diagnostic>> {
    let highest = before
        .iter()
        .filter_map(|member| match &member.value {
            LiteralValue::Int(digits) => digits.parse::<u128>().ok(),
            _ => None,
        })
        .max();
    let next = match highest {
        None => Some(1u128),
        Some(highest) => 1u128.checked_shl(128 - highest.leading_zeros()),
    };
    next.map(|next| LiteralValue::Int(next.to_string()))
        .ok_or_else(|| Box::new(planned(span, "`auto()` after a value beyond 128 bits")))
}

/// Returns the error for a statement an enum class body may not hold in TyPy 0.12: a method
/// CPython's enum machinery calls when it makes or looks up members, and an annotated
/// assignment, which CPython makes a member.
fn refused_statement(statement: &Stmt) -> Option<Diagnostic> {
    match statement {
        Stmt::FunctionDef { name, .. }
            if matches!(
                name.name.as_str(),
                "__init__" | "__new__" | "_generate_next_value_" | "__init_subclass__"
            ) =>
        {
            Some(planned(
                name.span,
                &format!("`{}` in an enum class", name.name),
            ))
        }
        Stmt::FunctionDef { name, .. } if WRITTEN.contains(&name.name.as_str()) => Some(planned(
            name.span,
            &format!("a method named `{}` in an enum class", name.name),
        )),
        Stmt::AnnAssign { span, .. } => Some(planned(*span, "an annotated enum member")),
        _ => None,
    }
}

/// Returns the class variable of each member: a new instance for a member of its own, and
/// the variable of the member an alias names.
fn member_variables(class: &str, members: &[Member], at: Span) -> Vec<Stmt> {
    members
        .iter()
        .map(|member| {
            let span = member.name.span;
            let value = match member.alias_of {
                Some(canonical) => Expr::Name {
                    id: crate::check::class::class_value_variable(
                        class,
                        &members[canonical].name.name,
                    ),
                    span,
                },
                None => Expr::Call {
                    function: Box::new(Expr::Name {
                        id: format!("{ENUM_MEMBER}{class}"),
                        span: at,
                    }),
                    arguments: vec![
                        Expr::Constant {
                            value: Constant::Str(member.name.name.clone()),
                            span,
                        },
                        member
                            .written
                            .clone()
                            .unwrap_or_else(|| written_value(&member.value, span)),
                    ],
                    keywords: Vec::new(),
                    span,
                },
            };
            Stmt::Assign {
                targets: vec![Expr::Name {
                    id: member.name.name.clone(),
                    span,
                }],
                value,
                span,
            }
        })
        .collect()
}

/// Returns a constant `auto()` gives, written as an expression.
fn written_value(value: &LiteralValue, span: Span) -> Expr {
    let constant = match value {
        LiteralValue::Int(digits) => Constant::Int(digits.clone()),
        LiteralValue::Bool(flag) => Constant::Bool(*flag),
        LiteralValue::Str(text) => Constant::Str(text.clone()),
        LiteralValue::StrPoints(points) => Constant::StrPoints(points.clone()),
        LiteralValue::Bytes(bytes) => Constant::Bytes(bytes.clone()),
    };
    Expr::Constant {
        value: constant,
        span,
    }
}

/// Returns the type a member's `value` has: the union of its members' value types.
fn value_annotation(members: &[Member]) -> String {
    let mut types: Vec<&str> = Vec::new();
    for member in members {
        let name = match member.value {
            LiteralValue::Int(_) => "int",
            LiteralValue::Bool(_) => "bool",
            LiteralValue::Str(_) | LiteralValue::StrPoints(_) => "str",
            LiteralValue::Bytes(_) => "bytes",
        };
        if !types.contains(&name) {
            types.push(name);
        }
    }
    // An enum class without members holds the values of the classes derived from it.
    if types.is_empty() {
        "object".to_owned()
    } else {
        types.join(" | ")
    }
}

/// Returns the methods an enum class gets, as CPython's `Enum` and `EnumType` behave. A member
/// of an `IntEnum` or a `StrEnum` shows, hashes and tests true as its value, and has the
/// hidden method `ENUM_VALUE` that marks it as one the checker reads as its value.
/// What else than its members and kind decides the methods an enum class is written with.
#[derive(Clone, Copy)]
struct Shape {
    /// A mixin, `class C(str, Enum)` or `class C(int, Enum)`.
    mixed: bool,
    /// The class defines `_missing_`.
    missing: bool,
    /// The class derives from an enum class without members, whose order, hash and truth
    /// methods it inherits.
    derived: bool,
}

fn methods(class: &str, (members, kind): (&[Member], Kind), shape: Shape, at: Span) -> Vec<Stmt> {
    let canonical: Vec<&Member> = members
        .iter()
        .filter(|member| member.alias_of.is_none() && !member.composite)
        .collect();
    let named: Vec<&Member> = members
        .iter()
        .filter(|member| member.alias_of.is_none() && member.composite)
        .collect();
    let mut source = if kind.is_flag() {
        flag::source(class, (&canonical, &named), kind == Kind::IntFlag)
    } else {
        enum_source(class, (members, &canonical), (kind, shape))
    };
    let _ = write!(
        source,
        "@staticmethod\ndef _named_(name: str) -> '{class}':\n"
    );
    for member in members {
        let _ = write!(
            source,
            "    if name == '{0}':\n        return {class}.{0}\n",
            member.name.name
        );
    }
    let listed: Vec<String> = canonical
        .iter()
        .map(|member| format!("{class}.{}", member.name.name))
        .collect();
    let _ = write!(
        source,
        "    raise KeyError(name)\n\
         @staticmethod\ndef _members_() -> 'list[{class}]':\n    return [{}]\n\
         def __copy__(self) -> '{class}':\n    return self\n\
         def __deepcopy__(self, memo: dict[int, object]) -> '{class}':\n    return self\n",
        listed.join(", ")
    );
    let file = SourceFile::from_text(FileId(u32::MAX), Utf8PathBuf::from("<enum>"), &source);
    // The source is written above and always parses.
    let mut methods = parse(&file, PythonFloor::default())
        .map(|tree| tree.body)
        .unwrap_or_default();
    for method in &mut methods {
        method.relocate(at);
        if let Stmt::FunctionDef { name, .. } = method {
            let hidden = match name.name.as_str() {
                "_lookup_" => enum_static_name(ENUM_LOOKUP, class),
                "_named_" => enum_static_name(ENUM_NAMED, class),
                "_members_" => enum_static_name(ENUM_MEMBERS, class),
                "_value_of_" => ENUM_VALUE.to_owned(),
                "_mixed_" => ENUM_MIXED.to_owned(),
                "__hash__" => {
                    hash_by_value(method);
                    continue;
                }
                _ => continue,
            };
            name.name = hidden;
        }
    }
    if kind.is_flag() {
        flag::rename_hidden(&mut methods, class);
    }
    methods
}

/// Returns the source of the methods of an enum class that is no flag: `__init__`, `name`,
/// `value`, `__repr__`, `__str__` and the lookup by value, with those of an `IntEnum` or a
/// `StrEnum`.
fn enum_source(
    class: &str,
    (members, canonical): (&[Member], &[&Member]),
    (kind, shape): (Kind, Shape),
) -> String {
    let Shape {
        mixed,
        missing,
        derived,
    } = shape;
    let value = match kind {
        Kind::Int => "int".to_owned(),
        Kind::Str => "str".to_owned(),
        _ => value_annotation(members),
    };
    // A mixin shows as `Enum` shows a member, and `IntEnum` and `StrEnum` as the value.
    let shown = match kind {
        Kind::Int if !mixed => "str(self._value_)".to_owned(),
        Kind::Str if !mixed => "self._value_".to_owned(),
        _ => format!("'{class}.' + self._name_"),
    };
    // A class derived from an enum class without members holds its value in the base's
    // `_value_`, an `object`, and reads it back as its own type (CLS-47).
    // `type(found) is T` and not `isinstance`, since a `bool` is also an `int`.
    let read = if derived && kind == Kind::Plain {
        let mut read = "found = self._value_\n".to_owned();
        for each in value.split(" | ") {
            let _ = write!(
                read,
                "    if type(found) is {each}:\n        return found\n"
            );
        }
        let _ = write!(
            read,
            "    raise TypeError('the value of {class}.' + self._name_ + ' is not a {value}')"
        );
        read
    } else {
        "return self._value_".to_owned()
    };
    let mut source = format!(
        "def __init__(self, _name_: str, _value_: {value}) -> None:\n    \
         self._name_ = _name_\n    self._value_ = _value_\n\
         @property\ndef name(self) -> str:\n    return self._name_\n\
         @property\ndef value(self) -> {value}:\n    {read}\n\
         def __repr__(self) -> str:\n    \
         return '<{class}.' + self._name_ + ': ' + repr(self._value_) + '>'\n\
         def __str__(self) -> str:\n    return {shown}\n\
         @staticmethod\ndef _lookup_(value: {value}) -> '{class}':\n"
    );
    for member in canonical {
        let _ = write!(
            source,
            "    if value == {}:\n        return {class}.{}\n",
            member.value, member.name.name
        );
    }
    // An enum class with no members refuses every call, as `EnumType.__call__` does.
    let refusal = if canonical.is_empty() {
        format!(
            "TypeError(\"<enum '{class}'> has no members; specify `names=()` if you meant to \
             create a new, empty, enum\")"
        )
    } else {
        format!("ValueError(repr(value) + ' is not a valid {class}')")
    };
    // `_missing_` gives the member of a value no member has, or `None` for CPython's error.
    if missing && !canonical.is_empty() {
        let _ = writeln!(
            source,
            "    found = {class}._missing_(value)\n    if found is None:\n        raise {refusal}\n    \
             return found"
        );
    } else {
        let _ = writeln!(source, "    raise {refusal}");
    }
    if mixed {
        let _ = writeln!(source, "def _mixed_(self) -> bool:\n    return True");
    }
    if kind != Kind::Plain && derived {
        let _ = writeln!(
            source,
            "def _value_of_(self) -> {value}:\n    return self._value_"
        );
    } else if kind != Kind::Plain {
        let _ = write!(
            source,
            "def __lt__(self, other: '{class}') -> bool:\n    return self._value_ < other._value_\n\
             def __le__(self, other: '{class}') -> bool:\n    return self._value_ <= other._value_\n\
             def __gt__(self, other: '{class}') -> bool:\n    return self._value_ > other._value_\n\
             def __ge__(self, other: '{class}') -> bool:\n    return self._value_ >= other._value_\n\
             def __hash__(self) -> int:\n    return hash(self._value_)\n\
             def __bool__(self) -> bool:\n    return bool(self._value_)\n\
             def _value_of_(self) -> {value}:\n    return self._value_\n"
        );
    }
    source
}

/// Makes `__hash__` call the hash a set and a dict take of the value; no program names that
/// function, since `hash` is not provided.
fn hash_by_value(method: &mut Stmt) {
    if let Stmt::FunctionDef { body, .. } = method
        && let [
            Stmt::Return {
                value: Some(Expr::Call { function, .. }),
                ..
            },
        ] = body.as_mut_slice()
        && let Expr::Name { id, .. } = function.as_mut()
    {
        "<hash>".clone_into(id);
    }
}

/// Returns the error for what CPython raises when an enum class statement runs.
/// Returns the kind of a mixin, `class C(str, Enum)` or `class C(int, Enum)`, whose members
/// are also their values and show as `Enum` shows them; `None` for any other bases.
fn mixin_kind(bases: &[Expr], kind: Kind) -> Option<Kind> {
    let [Expr::Name { id, .. }, _] = bases else {
        return None;
    };
    match (id.as_str(), kind) {
        ("str", Kind::Plain) => Some(Kind::Str),
        ("int", Kind::Plain) => Some(Kind::Int),
        _ => None,
    }
}

/// Returns CPython's `ValueError` of `@unique` for the aliases among `members`, if any.
fn duplicates(class: &str, members: &[Member], at: Span) -> Option<Diagnostic> {
    let pairs: Vec<String> = members
        .iter()
        .filter_map(|member| {
            let canonical = member.alias_of?;
            Some(format!(
                "{} -> {}",
                member.name.name, members[canonical].name.name
            ))
        })
        .collect();
    (!pairs.is_empty()).then(|| {
        value_error(
            at,
            &format!(
                "duplicate values found in <enum '{class}'>: {}",
                pairs.join(", ")
            ),
        )
    })
}

/// Returns true when the class body defines `_missing_`, which a lookup of a value no member
/// has calls, as CPython's `EnumType` does.
fn defines_missing(body: &[Stmt]) -> bool {
    body.iter().any(
        |statement| matches!(statement, Stmt::FunctionDef { name, .. } if name.name == "_missing_"),
    )
}

/// Returns true for a `_sunder_` name, which CPython reserves in an enum class body.
fn is_sunder(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() > 2
        && bytes[0] == b'_'
        && bytes[bytes.len() - 1] == b'_'
        && bytes[1] != b'_'
        && bytes[bytes.len() - 2] != b'_'
}

/// A call of `enum.auto`.
enum Auto<'value> {
    /// `auto()`, the next value.
    Next,
    /// `auto(value)`, that value.
    Given(&'value Expr),
}

/// Returns the call of `auto` that `value` is, or `None` for any other expression.
fn auto_call<'value>(value: &'value Expr, (module, names): (&str, &Names)) -> Option<Auto<'value>> {
    let Expr::Call {
        function,
        arguments,
        keywords,
        ..
    } = value
    else {
        return None;
    };
    if names.class_key(function, module) != Some(("enum".to_owned(), "auto".to_owned())) {
        return None;
    }
    match (arguments.as_slice(), keywords.as_slice()) {
        ([], []) => Some(Auto::Next),
        ([given], []) => Some(Auto::Given(given)),
        ([], [keyword])
            if keyword
                .name
                .as_ref()
                .is_some_and(|name| name.name == "value") =>
        {
            Some(Auto::Given(&keyword.value))
        }
        _ => None,
    }
}

/// Returns the digits of the `int` that `int(text)` gives, or `None` where it raises
/// `ValueError`: an optional sign and decimal digits, with single underscores between
/// them, and whitespace around them.
fn int_of_text(text: &str) -> Option<String> {
    let trimmed = text.trim();
    let (negative, digits) = match trimmed.as_bytes().first() {
        Some(b'-') => (true, &trimmed[1..]),
        Some(b'+') => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    let valid = !digits.is_empty()
        && !digits.starts_with('_')
        && !digits.ends_with('_')
        && !digits.contains("__")
        && digits
            .chars()
            .all(|each| each.is_ascii_digit() || each == '_');
    if !valid {
        return None;
    }
    let number: String = digits.chars().filter(char::is_ascii_digit).collect();
    let number = number.trim_start_matches('0');
    let number = if number.is_empty() { "0" } else { number };
    Some(if negative && number != "0" {
        format!("-{number}")
    } else {
        number.to_owned()
    })
}

/// Returns the error for a member CPython refuses with `ValueError` when the class statement
/// runs.
fn value_error(span: Span, text: &str) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::error(404),
        span,
        format!("{text}, as CPython raises `ValueError` when the class statement runs"),
    )
    .with_rule(RuleId::CLS_47)
}

fn class_error(span: Span, text: &str) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::error(404),
        span,
        format!("{text}, as CPython raises `TypeError` when the class statement runs"),
    )
    .with_rule(RuleId::CLS_44)
}

/// Returns the error for a form of enum class TyPy takes from 0.13 (CLS-47).
fn planned(span: Span, what: &str) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::error(201),
        span,
        format!("{what} is planned for TyPy 0.13 (CLS-47)"),
    )
    .with_rule(RuleId::CLS_47)
}
