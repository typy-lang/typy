//! A `ctypes.Structure` or `ctypes.Union` subclass a module declares: its base, its fields and
//! their offsets, laid out as CPython 3.15 lays them out (FFI-03, FFI-11, ADR-0049).

mod layout;

use std::sync::{Arc, OnceLock, Weak};

pub(crate) use layout::{FieldRequest, LayoutOptions, lay_out};

use super::{CData, Prototype};

/// A structure or union class. Its layout is fixed once, when its `_fields_` are read, which
/// may be after its class statement, so a pointer to it named in its own `_fields_` reaches the
/// finished class. Two classes are one only when they are one declaration, so a class is
/// compared and hashed by its number. A field refers to the classes behind its pointers
/// without holding them, so a class that points to itself is freed with the program, which
/// holds every class (ADR-0172).
#[derive(Clone)]
pub struct StructureClass {
    /// Its number in the program, which tells apart two classes of one name.
    pub id: u32,
    /// The class's name.
    pub name: String,
    /// The module that declares it, which its `repr` names.
    pub module: String,
    /// Whether it is a `ctypes.Union` subclass, whose fields all start at its start.
    pub union: bool,
    /// The structure or union class it derives from, whose fields come first.
    pub base: Option<Arc<StructureClass>>,
    /// Its `_pack_`, `_align_` and `_layout_`, its base's where it sets none.
    pub(crate) options: LayoutOptions,
    /// The methods and class variables its class body defines, each a module function or
    /// variable of its module under the name `member_name` gives.
    pub members: Vec<StructureMember>,
    /// The cell of its layout, held by the class and every copy of it, and not by the copy a
    /// field keeps of a class behind a pointer.
    laid_out: Option<Arc<OnceLock<StructureLayout>>>,
    /// The same cell, which the copy a field keeps refers to without holding it.
    layout_cell: Weak<OnceLock<StructureLayout>>,
}

/// A method or a class variable a structure class defines (FFI-11).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StructureMember {
    /// Its name in the class.
    pub name: String,
    /// What it is.
    pub kind: MemberKind,
}

/// What a member of a structure class is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MemberKind {
    /// A method, which takes the object first.
    Method,
    /// A static method.
    Static,
    /// A class method, which takes the class first.
    Class,
    /// A property, with whether it has a setter, whose function's name ends with `=`.
    Property {
        /// Whether `@name.setter` defines a setter.
        setter: bool,
    },
    /// A class variable.
    Variable,
}

/// Where a class's fields lie.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct StructureLayout {
    /// Every field, the base's first, in the order `_fields_` lists them.
    pub(crate) fields: Vec<StructureField>,
    /// The positions of the fields `_anonymous_` names, whose own fields read through this
    /// class.
    pub(crate) anonymous: Vec<usize>,
    /// The bytes of an object, a multiple of its alignment.
    pub(crate) size: u64,
    /// The alignment of an object.
    pub(crate) align: u64,
}

/// A field of a structure or union class.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StructureField {
    /// The field's name.
    pub name: String,
    /// Its class, of the integer that holds it for a bit field, with each structure behind a
    /// pointer or in a prototype referred to, not held.
    class: CData,
    /// Its offset from the start of the object, of the integer that holds it for a bit field.
    pub offset: u64,
    /// For a bit field, where its bits lie in that integer.
    pub bits: Option<BitField>,
}

/// The bits of a bit field within the integer that holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BitField {
    /// The first bit, counted from the least significant.
    pub offset: u32,
    /// The number of bits.
    pub size: u32,
}

impl PartialEq for StructureClass {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for StructureClass {}

impl std::hash::Hash for StructureClass {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

impl std::fmt::Debug for StructureClass {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}#{}", self.name, self.id)
    }
}

impl StructureClass {
    /// Returns the class `name` of `module` as its class statement declares it, before its
    /// fields are laid out.
    #[must_use]
    pub(crate) fn declared(
        (id, name, module): (u32, &str, &str),
        union: bool,
        base: Option<Arc<Self>>,
        (options, members): (LayoutOptions, Vec<StructureMember>),
    ) -> Self {
        let cell = Arc::new(OnceLock::new());
        Self {
            id,
            name: name.to_owned(),
            module: module.to_owned(),
            union,
            options: options.inheriting(base.as_deref()),
            base,
            members,
            layout_cell: Arc::downgrade(&cell),
            laid_out: Some(cell),
        }
    }

    /// Returns a copy of the class that refers to its layout without holding it.
    fn referred(&self) -> Self {
        Self {
            laid_out: None,
            ..self.clone()
        }
    }

    /// Returns the class, holding its layout where it only referred to it.
    fn held(this: &Arc<Self>) -> Arc<Self> {
        if this.laid_out.is_some() {
            return Arc::clone(this);
        }
        let cell = this
            .layout_cell
            .upgrade()
            .expect("the program holds each structure class as long as a field points to it");
        Arc::new(Self {
            laid_out: Some(cell),
            ..Self::clone(this)
        })
    }

    /// Returns the hidden name of the module function or variable of a member of the class
    /// numbered `id`, which no source can write: `<structure N> name`.
    #[must_use]
    pub fn member_name(id: u32, name: &str) -> String {
        format!("<structure {id}> {name}")
    }

    /// Returns the number of the class and the member a hidden member name stands for.
    #[must_use]
    pub fn member_of(hidden: &str) -> Option<(u32, &str)> {
        let rest = hidden.strip_prefix("<structure ")?;
        let (id, name) = rest.split_once("> ")?;
        Some((id.parse().ok()?, name))
    }

    /// Returns the member `name` the class defines or inherits, with the class that defines
    /// it.
    #[must_use]
    pub fn member(&self, name: &str) -> Option<(&Self, &StructureMember)> {
        match self.members.iter().find(|member| member.name == name) {
            Some(member) => Some((self, member)),
            None => self.base.as_deref()?.member(name),
        }
    }

    /// Returns the structure `name` of `module` with `fields`, laid out as GCC lays out a
    /// struct.
    #[must_use]
    pub fn new(id: u32, name: &str, module: &str, fields: Vec<(String, CData)>) -> Self {
        let class = Self::declared(
            (id, name, module),
            false,
            None,
            (LayoutOptions::default(), Vec::new()),
        );
        let requests = fields
            .into_iter()
            .map(|(name, class)| FieldRequest {
                name,
                class,
                bits: None,
            })
            .collect();
        // Fields without bits always lay out.
        class.lay_out(lay_out(false, None, class.options, requests).unwrap_or_default());
        class
    }

    /// Fixes the class's layout, and returns false when it was fixed already.
    pub(crate) fn lay_out(&self, layout: StructureLayout) -> bool {
        self.cell().is_some_and(|cell| cell.set(layout).is_ok())
    }

    /// Returns the layout's cell, which a copy a field keeps of a class behind a pointer
    /// does not hold.
    fn cell(&self) -> Option<&OnceLock<StructureLayout>> {
        self.laid_out.as_deref()
    }

    /// Returns whether the class's layout is fixed.
    #[must_use]
    pub fn is_laid_out(&self) -> bool {
        self.layout().is_some()
    }

    fn layout(&self) -> Option<&StructureLayout> {
        self.cell()?.get()
    }

    /// Returns the fields, none before the layout is fixed.
    #[must_use]
    pub fn fields(&self) -> &[StructureField] {
        self.layout().map_or(&[], |layout| &layout.fields)
    }

    /// Returns the positions of the fields whose own fields read through this class.
    #[must_use]
    pub fn anonymous(&self) -> &[usize] {
        self.layout().map_or(&[], |layout| &layout.anonymous)
    }

    /// Returns the bytes of an object, 0 before the layout is fixed, as CPython's.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.layout().map_or(0, |layout| layout.size)
    }

    /// Returns the alignment of an object, 1 before the layout is fixed.
    #[must_use]
    pub fn align(&self) -> u64 {
        self.layout().map_or(1, |layout| layout.align)
    }

    /// Returns `Structure` or `Union`, the `ctypes` class it derives from.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        if self.union { "Union" } else { "Structure" }
    }

    /// Returns the field named `name`, with its position, among those the class lists and
    /// inherits.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<(usize, &StructureField)> {
        self.fields()
            .iter()
            .enumerate()
            .find(|(_, field)| field.name == name)
    }

    /// Returns the positions that lead to the field `name`: its own, or through each field
    /// `_anonymous_` names, the anonymous field's then the field's within it.
    #[must_use]
    pub fn path(&self, name: &str) -> Option<Vec<usize>> {
        if let Some((position, _)) = self.field(name) {
            return Some(vec![position]);
        }
        self.anonymous().iter().find_map(|position| {
            let CData::Structure(inner) = &self.fields()[*position].class else {
                return None;
            };
            let mut path = inner.path(name)?;
            path.insert(0, *position);
            Some(path)
        })
    }

    /// Returns whether the class is `other` or derives from it.
    #[must_use]
    pub fn derives_from(&self, other: &Self) -> bool {
        self == other
            || self
                .base
                .as_deref()
                .is_some_and(|base| base.derives_from(other))
    }
}

impl StructureField {
    /// Returns the field of class `class`, which refers to the structures behind its pointers
    /// without holding them.
    fn new(name: String, class: &CData, offset: u64, bits: Option<BitField>) -> Self {
        Self {
            name,
            class: each_structure(class, false, &|structure, behind_pointer| {
                if behind_pointer {
                    Arc::new(structure.referred())
                } else {
                    Arc::clone(structure)
                }
            }),
            offset,
            bits,
        }
    }

    /// Returns the field's class, of the integer that holds it for a bit field.
    ///
    /// # Panics
    ///
    /// When a structure class behind one of its pointers was freed, which the program that
    /// declares both prevents by holding every class (ADR-0172).
    #[must_use]
    pub fn class(&self) -> CData {
        each_structure(&self.class, false, &|structure, _| {
            StructureClass::held(structure)
        })
    }
}

/// Returns `class` with each structure class it names replaced by `replace`, which learns
/// whether the class lies behind a pointer or in a function's prototype.
fn each_structure(
    class: &CData,
    behind_pointer: bool,
    replace: &impl Fn(&Arc<StructureClass>, bool) -> Arc<StructureClass>,
) -> CData {
    match class {
        CData::Scalar(_) => class.clone(),
        CData::Pointer(target) => CData::Pointer(Box::new(each_structure(target, true, replace))),
        CData::Array(item, length) => CData::Array(
            Box::new(each_structure(item, behind_pointer, replace)),
            *length,
        ),
        CData::Structure(structure) => CData::Structure(replace(structure, behind_pointer)),
        CData::Function(prototype) => CData::Function(Box::new(Prototype {
            result: prototype
                .result
                .as_ref()
                .map(|result| each_structure(result, true, replace)),
            parameters: prototype
                .parameters
                .iter()
                .map(|parameter| each_structure(parameter, true, replace))
                .collect(),
        })),
    }
}

#[cfg(test)]
mod tests;
