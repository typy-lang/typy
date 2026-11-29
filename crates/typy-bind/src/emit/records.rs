//! Writes a class for each structure and union a header's declarations need: in an order
//! that lays out a record held by value before the record that holds it, with a record a
//! pointer reaches before its definition declared first and its `_fields_` assigned later.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::types::{Types, base};
use crate::c_type::{CType, RecordKind};
use crate::declaration::{Declaration, DeclarationKind, Field};
use crate::token::Place;
use crate::{Skipped, python};

/// The records of a translation unit: each definition, each tag declared without one, and
/// the name each typedef of an anonymous record gives it.
pub(super) struct Tables<'input> {
    definitions: BTreeMap<String, (RecordKind, &'input [Field], Option<Place>)>,
    declared: BTreeMap<String, RecordKind>,
    /// The tags in the order the header and its files declare them.
    order: Vec<String>,
    typedefs: &'input BTreeMap<String, CType>,
}

impl<'input> Tables<'input> {
    /// Returns the records `declarations` declare.
    pub(super) fn of(
        declarations: &'input [Declaration],
        typedefs: &'input BTreeMap<String, CType>,
    ) -> Self {
        let mut tables = Self {
            definitions: BTreeMap::new(),
            declared: BTreeMap::new(),
            order: Vec::new(),
            typedefs,
        };
        for declaration in declarations {
            let DeclarationKind::Record { kind, tag, fields } = &declaration.kind else {
                continue;
            };
            if !tables.order.contains(tag) {
                tables.order.push(tag.clone());
            }
            match fields {
                Some(fields) => {
                    tables.definitions.entry(tag.clone()).or_insert((
                        *kind,
                        fields.as_slice(),
                        declaration.place,
                    ));
                }
                None => {
                    tables.declared.entry(tag.clone()).or_insert(*kind);
                }
            }
        }
        tables
    }

    /// Writes the class of each record the header's declarations need, and returns the
    /// class of each record by its tag, with the records left out and why.
    pub(super) fn write(
        &self,
        declarations: &[Declaration],
        taken: &mut BTreeSet<String>,
        text: &mut String,
        skipped: &mut Vec<Skipped>,
    ) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
        let classes = self.classes();
        let needed = self.needed(declarations);
        let mut left_out = BTreeMap::new();
        for tag in &needed {
            if classes
                .get(tag)
                .is_some_and(|class| python::is_keyword(class))
            {
                left_out.insert(
                    tag.clone(),
                    format!("the record `{tag}`, whose name is a Python keyword"),
                );
            }
        }
        // A record whose field has no `ctypes` form is left out, and so is each record that
        // holds it, until no more are.
        loop {
            let before = left_out.len();
            for tag in &needed {
                if left_out.contains_key(tag) {
                    continue;
                }
                let types = Types {
                    typedefs: self.typedefs,
                    classes: &classes,
                    left_out: &left_out,
                };
                if let Err(reason) = self.fields(tag, &types) {
                    left_out.insert(tag.clone(), format!("the record `{tag}`, of {reason}"));
                }
            }
            if left_out.len() == before {
                break;
            }
        }
        for tag in &needed {
            if let (Some(reason), Some((_, _, Some(line)))) =
                (left_out.get(tag), self.definitions.get(tag))
            {
                skipped.push(Skipped::at(*line, format!("{reason} is left out")));
            }
        }
        let types = Types {
            typedefs: self.typedefs,
            classes: &classes,
            left_out: &left_out,
        };
        let kept: Vec<&String> = needed
            .iter()
            .filter(|tag| !left_out.contains_key(*tag))
            .collect();
        let mut declared_first: BTreeSet<String> = BTreeSet::new();
        let mut written: BTreeSet<String> = BTreeSet::new();
        for tag in self.by_value_order(&kept) {
            let class = &classes[tag];
            taken.insert(class.clone());
            // A record kept has the `ctypes` form of each field.
            let (fields, anonymous) = self.fields(tag, &types).unwrap_or_default();
            // A record a pointer reaches before its class is written is declared first.
            for reached in self.pointed(tag) {
                if !written.contains(&reached) && declared_first.insert(reached.clone()) {
                    blank_lines(text);
                    let _ = writeln!(
                        text,
                        "class {}({}):\n    pass",
                        classes[&reached],
                        base(self.kind(&reached))
                    );
                }
            }
            // Python changes a name that starts with two underscores inside a class body, so
            // fields that name such a class are assigned after the class.
            if !declared_first.contains(tag) && fields.iter().any(|field| mangled(field)) {
                blank_lines(text);
                let _ = writeln!(text, "class {class}({}):\n    pass", base(self.kind(tag)));
                declared_first.insert(tag.clone());
            }
            write_class(
                text,
                (class, self.kind(tag)),
                &fields,
                &anonymous,
                declared_first.contains(tag),
            );
            written.insert(tag.clone());
        }
        if !written.is_empty() {
            blank_lines(text);
        }
        (classes, left_out)
    }

    /// Returns the class name of each record: its tag, or for an anonymous one the typedef
    /// that names it, or else its number.
    fn classes(&self) -> BTreeMap<String, String> {
        let mut classes = BTreeMap::new();
        for tag in &self.order {
            if !tag.starts_with('<') {
                classes.insert(tag.clone(), tag.clone());
                continue;
            }
            let named = self
                .typedefs
                .iter()
                .find(|(_, ty)| matches!(ty, CType::Record(_, of) if of == tag));
            // An anonymous record no typedef names, such as a member of another, is named by
            // its number.
            let class = named.map_or_else(
                || {
                    let number = tag
                        .trim_matches(['<', '>'])
                        .trim_start_matches("anonymous ");
                    format!("_anonymous_{number}")
                },
                |(name, _)| name.clone(),
            );
            classes.insert(tag.clone(), class);
        }
        classes
    }

    /// Returns the tags of the records the header's own declarations reach, through their
    /// types and the fields of the records they reach, in the order they are declared.
    fn needed(&self, declarations: &[Declaration]) -> Vec<String> {
        let mut reached = BTreeSet::new();
        let mut pending = Vec::new();
        for declaration in declarations.iter().filter(|each| each.place.is_some()) {
            match &declaration.kind {
                DeclarationKind::Function { signature, .. } => {
                    self.reach(&signature.result, &mut pending);
                    for parameter in &signature.parameters {
                        self.reach(parameter, &mut pending);
                    }
                }
                DeclarationKind::Typedef { ty, .. } => self.reach(ty, &mut pending),
                DeclarationKind::Record {
                    tag,
                    fields: Some(_),
                    ..
                } => pending.push(tag.clone()),
                _ => {}
            }
        }
        while let Some(tag) = pending.pop() {
            if !reached.insert(tag.clone()) {
                continue;
            }
            if let Some((_, fields, _)) = self.definitions.get(&tag) {
                for field in *fields {
                    self.reach(&field.ty, &mut pending);
                }
            }
        }
        self.order
            .iter()
            .filter(|tag| reached.contains(*tag))
            .cloned()
            .collect()
    }

    /// Adds the records `ty` reaches, through typedefs, pointers, arrays and functions.
    fn reach(&self, ty: &CType, pending: &mut Vec<String>) {
        match ty {
            CType::Record(_, tag) => pending.push(tag.clone()),
            CType::Pointer(inner) | CType::Array(inner, _) => self.reach(inner, pending),
            CType::Function(signature) => {
                self.reach(&signature.result, pending);
                for parameter in &signature.parameters {
                    self.reach(parameter, pending);
                }
            }
            // The first declaration of each typedef is kept, so none names itself.
            CType::Named(name) => {
                if let Some(target) = self.typedefs.get(name) {
                    self.reach(target, pending);
                }
            }
            _ => {}
        }
    }

    /// Returns the `_fields_` entries of the record `tag`, and the names of its anonymous
    /// members, or why it has no `ctypes` form.
    fn fields(&self, tag: &str, types: &Types<'_>) -> Result<(Vec<String>, Vec<String>), String> {
        let Some((_, fields, _)) = self.definitions.get(tag) else {
            return Ok((Vec::new(), Vec::new()));
        };
        let mut entries = Vec::new();
        let mut anonymous = Vec::new();
        for (position, field) in fields.iter().enumerate() {
            let expression = types.expression(&field.ty)?;
            let name = match &field.name {
                Some(name) => name.clone(),
                None if field.bits.is_some() => format!("_unnamed_{position}"),
                None => {
                    let name = format!("_anonymous_{position}");
                    anonymous.push(name.clone());
                    name
                }
            };
            entries.push(match field.bits {
                Some(bits) => {
                    if !matches!(
                        types.resolved(&field.ty),
                        CType::Integer(..) | CType::Char(_) | CType::Enum
                    ) {
                        return Err("a bit field of a type other than an integer".to_owned());
                    }
                    format!("({}, {expression}, {bits})", python::string(&name))
                }
                None => format!("({}, {expression})", python::string(&name)),
            });
        }
        Ok((entries, anonymous))
    }

    /// Returns the tags of the records `tag`'s fields reach through a pointer.
    fn pointed(&self, tag: &str) -> Vec<String> {
        let mut found = Vec::new();
        if let Some((_, fields, _)) = self.definitions.get(tag) {
            for field in *fields {
                pointer_targets(&field.ty, false, self.typedefs, &mut found);
            }
        }
        found
    }

    /// Returns `kept` in an order that puts each record a field holds by value before the
    /// record that holds it.
    fn by_value_order<'tags>(&self, kept: &[&'tags String]) -> Vec<&'tags String> {
        let mut ordered: Vec<&String> = Vec::new();
        let mut visiting = BTreeSet::new();
        for tag in kept {
            self.visit(tag, kept, &mut visiting, &mut ordered);
        }
        ordered
    }

    fn visit<'tags>(
        &self,
        tag: &'tags String,
        kept: &[&'tags String],
        visiting: &mut BTreeSet<&'tags str>,
        ordered: &mut Vec<&'tags String>,
    ) {
        if ordered.contains(&tag) || !visiting.insert(tag.as_str()) {
            return;
        }
        if let Some((_, fields, _)) = self.definitions.get(tag) {
            let mut held = Vec::new();
            for field in *fields {
                pointer_targets(&field.ty, true, self.typedefs, &mut held);
            }
            // A record held by value is kept whenever its holder is.
            for next in kept.iter().filter(|kept_tag| held.contains(kept_tag)) {
                self.visit(next, kept, visiting, ordered);
            }
        }
        ordered.push(tag);
    }

    fn kind(&self, tag: &str) -> RecordKind {
        self.definitions
            .get(tag)
            .map(|(kind, _, _)| *kind)
            .or_else(|| self.declared.get(tag).copied())
            .unwrap_or(RecordKind::Struct)
    }
}

/// Adds the records `ty` reaches by value when `by_value`, or through a pointer when not.
fn pointer_targets(
    ty: &CType,
    by_value: bool,
    typedefs: &BTreeMap<String, CType>,
    found: &mut Vec<String>,
) {
    match ty {
        CType::Record(_, tag) if by_value => found.push(tag.clone()),
        CType::Array(item, _) => pointer_targets(item, by_value, typedefs, found),
        CType::Pointer(inner) if !by_value => match inner.as_ref() {
            CType::Record(_, tag) => found.push(tag.clone()),
            CType::Named(name) => {
                if let Some(target) = typedefs.get(name) {
                    pointer_targets(
                        &CType::Pointer(Box::new(target.clone())),
                        false,
                        typedefs,
                        found,
                    );
                }
            }
            other => pointer_targets(other, false, typedefs, found),
        },
        CType::Named(name) => {
            if let Some(target) = typedefs.get(name) {
                pointer_targets(target, by_value, typedefs, found);
            }
        }
        _ => {}
    }
}

/// Returns true when the `_fields_` entry `field` names, outside its quoted field name, a name
/// that starts with two underscores and does not end with them, which Python changes inside a
/// class body.
fn mangled(field: &str) -> bool {
    let expression = field.split_once("\", ").map_or(field, |(_, rest)| rest);
    expression
        .split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .any(|name| name.starts_with("__") && !name.ends_with("__"))
}

/// Writes the class of a record, or the assignment of its `_fields_` to the class declared
/// first.
fn write_class(
    text: &mut String,
    (class, kind): (&str, RecordKind),
    fields: &[String],
    anonymous: &[String],
    declared: bool,
) {
    let listed = |items: &[String], indent: &str| {
        let mut lines = String::from("[\n");
        for item in items {
            let _ = writeln!(lines, "{indent}    {item},");
        }
        lines + indent + "]"
    };
    let anonymous: Vec<String> = anonymous.iter().map(|name| python::string(name)).collect();
    // A record declared first and never defined keeps the class it was declared with.
    if declared && fields.is_empty() {
        return;
    }
    blank_lines(text);
    if declared {
        if !anonymous.is_empty() {
            let _ = writeln!(text, "{class}._anonymous_ = ({},)", anonymous.join(", "));
        }
        let _ = writeln!(text, "{class}._fields_ = {}", listed(fields, ""));
        return;
    }
    let _ = writeln!(text, "class {class}({}):", base(kind));
    if fields.is_empty() {
        let _ = writeln!(text, "    pass");
        return;
    }
    if !anonymous.is_empty() {
        let _ = writeln!(text, "    _anonymous_ = ({},)", anonymous.join(", "));
    }
    let _ = writeln!(text, "    _fields_ = {}", listed(fields, "    "));
}

/// Ends `text` with two blank lines, which PEP 8 puts around a class and after it.
pub(super) fn blank_lines(text: &mut String) {
    let kept = text.trim_end_matches('\n').len();
    text.truncate(kept);
    text.push_str("\n\n\n");
}
