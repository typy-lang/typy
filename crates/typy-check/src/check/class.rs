//! Module-level classes: their names, their bases, the attributes they declare or `__init__`
//! assigns, and their methods (CLS-01, CLS-02, CLS-03, CLS-13).

use std::collections::BTreeMap;

use typy_diagnostics::{Diagnostic, DiagnosticCode, Diagnostics, RuleId, Span};
use typy_source::syntax::{Constant, Expr, Identifier, Stmt};

use super::annotation::{AnnotationName, AnnotationScope, annotation_type, is_protocol};
use super::definition::{
    Definition, FunctionParts, MethodKind, Owner, defined_twice, definition,
    resolve_type_parameters,
};
use super::generic_class::finish_generic_class;
use super::overriding::Override;
use crate::class_type::{InstanceClass, Operators};
use crate::exception::{BuiltinException, ExceptionClass};
use crate::typed::{ClassId, FunctionId, FunctionSignature, SignatureParameter};
use crate::types::{Type, TypeObjectOf};

mod class_method_override;

/// An attribute of a class: declared in the class body, or assigned in `__init__`, whose
/// check gives it its type.
#[derive(Clone, Debug)]
pub(crate) struct AttributeInfo {
    pub(crate) name: String,
    /// The type; unknown until `__init__` assigns an attribute the class body does not declare.
    pub(crate) ty: Option<Type>,
}

/// A class while the program is checked.
#[derive(Clone, Debug)]
pub(crate) struct ClassInfo {
    pub(crate) id: ClassId,
    pub(crate) name: String,
    /// The base when it is a class of the program, whose attributes come first.
    pub(crate) base: Option<ClassId>,
    /// How many of the attributes come from the base.
    pub(crate) inherited: usize,
    /// The class as an exception class, when it derives from one (CLS-03).
    pub(crate) exception: Option<ExceptionClass>,
    pub(crate) attributes: Vec<AttributeInfo>,
    pub(crate) methods: Vec<(String, FunctionId)>,
    /// The methods without a result annotation whose results their `return` statements give,
    /// with where each name stands (TYP-26).
    pub(crate) inferred_methods: Vec<(FunctionId, Span)>,
    pub(crate) init: Option<FunctionId>,
    /// The class variables the class body gives a value, each held as the module variable
    /// `Class.name` (CLS-11, ADR-0024).
    pub(crate) class_variables: Vec<String>,
    /// The class variables a protocol declares without a value, each with its type, which a
    /// class that satisfies the protocol holds (GEN-17).
    pub(crate) class_variable_members: Vec<(String, Type)>,
    /// The copies of the class methods the class has, each by its name (ADR-0025).
    pub(crate) class_methods: Vec<(String, FunctionId)>,
    /// The copy each class method of the class is made from, by its name: the one of the
    /// class that defines it, so two classes run one body when they name the same.
    pub(crate) class_method_origins: Vec<(String, FunctionId)>,
    /// The static methods the class defines (CLS-06).
    pub(crate) static_methods: Vec<String>,
    /// The methods with type parameters the class defines, each called through its copies
    /// rather than the class's method table (GEN-01).
    pub(crate) generic_methods: Vec<String>,
    /// The properties the class defines, each a getter among the methods, and its setter, when
    /// it has one, as the method `name.setter` (CLS-06).
    pub(crate) properties: Vec<String>,
    /// Each method that overrides one held otherwise in a base, by its name, with the base
    /// method and itself, which a call through the base reaches through an adapter (CLS-04).
    pub(crate) adapted: Vec<(String, FunctionId, FunctionId)>,
    /// The class methods the class defines again held otherwise than its base's, by name,
    /// whose bridges a call through the base's bridge reaches through an adapter (CLS-52).
    pub(crate) adapted_class_methods: Vec<String>,
    /// The adapter of each such method, by its name.
    pub(crate) adapters: Vec<(String, FunctionId)>,
    /// Each generic method that overrides a method without type parameters, by its name,
    /// with the types the base method's signature gives its type parameters; the copy for
    /// them takes the base method's place in the method table (GEN-16).
    pub(crate) solved_overrides: Vec<(String, Vec<Type>)>,
    /// Each method that overrides a generic one and is fitted to each copy of it when the
    /// copy is made, by its name: one held otherwise, one with other type parameters, and one
    /// of or under a generic class (GEN-16).
    pub(crate) per_copy_overrides: Vec<(String, Span)>,
    /// The bridge of each static method of the class's own, by its name: a method that takes
    /// the instance first, which the method table holds in the static method's place (CLS-06).
    pub(crate) static_bridges: Vec<(String, FunctionId)>,
    /// The positions of the class's own attributes the class body gives a default, each held
    /// as the module variable `Class.name`.
    pub(crate) defaults: Vec<usize>,
    /// Why the fields of the class's instances are assigned only by the `__init__` written
    /// for it, when they are: a frozen dataclass (CLS-05) or a named tuple (CLS-27).
    pub(crate) frozen: Option<Frozen>,
    /// Whether `@dataclass` wrote the class's `__init__`.
    pub(crate) generated_init: bool,
    /// What the class body assigns to `__match_args__`, which a class pattern's positional
    /// sub-patterns name: the names of a tuple of `str` literals, or where a value of another
    /// form is assigned; `None` when the body assigns none, so the base's apply (CST-06).
    pub(crate) match_args: Option<Result<Vec<String>, Span>>,
    /// Whether the class's `__init__` uses the instance other than through its attributes,
    /// once checked.
    pub(crate) init_uses_instance: bool,
    /// The attributes `__init__` declares `Final`, each by its position with the statement
    /// that alone assigns it (TYP-08).
    pub(crate) final_attributes: Vec<(usize, Span)>,
    /// Whether `abc.ABC` is the class's base or an ancestor's, so `@abstractmethod` makes the
    /// methods it marks abstract (CLS-45).
    pub(crate) abstract_base: bool,
    /// The abstract methods the class has without an override, by name in sorted order; an
    /// instance is made only of a class that has none (CLS-45).
    pub(crate) abstract_methods: Vec<String>,
    /// The class's own abstract methods that take the instance and whose bodies give no
    /// value, so no call runs them directly (CLS-45).
    pub(crate) empty_abstract: Vec<String>,
    /// The keys of a class derived from `typing.TypedDict`, its bases' first, or `None` for
    /// any other class (TYP-32).
    pub(crate) typed_keys: Option<Vec<crate::TypedKey>>,
    pub(crate) span: Span,
}

/// What makes the fields of a class's instances frozen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Frozen {
    /// `@dataclass(frozen=True)` (CLS-05).
    Dataclass,
    /// A named tuple or a class derived from one (CLS-27).
    NamedTuple,
}

impl ClassInfo {
    /// Returns the position of an attribute.
    pub(crate) fn attribute(&self, name: &str) -> Option<usize> {
        self.attributes
            .iter()
            .position(|attribute| attribute.name == name)
    }

    /// Returns the name messages show: a class written for `map` or `filter` is the built-in
    /// of that name (ADR-0089).
    pub(crate) fn shown_name(&self) -> &str {
        super::builtin_iterators::built_in_class(&self.name).unwrap_or(&self.name)
    }

    /// Returns a method by its name.
    pub(crate) fn method(&self, name: &str) -> Option<FunctionId> {
        self.methods
            .iter()
            .find(|(each, _)| each == name)
            .map(|(_, id)| *id)
    }
}

/// A `class` statement, with its ID in source order.
pub(super) struct ClassStatement<'tree> {
    pub(super) id: ClassId,
    pub(super) name: &'tree Identifier,
    pub(super) base: Option<&'tree Expr>,
    /// The keyword arguments of the class, such as `total=False` of a `TypedDict` class.
    pub(super) keywords: &'tree [typy_source::syntax::Keyword],
    pub(super) body: &'tree [Stmt],
    /// The type parameters of a generic class (GEN-01).
    pub(super) type_parameters: &'tree [typy_source::syntax::TypeParameter],
    pub(super) span: Span,
}

/// Collects the module's classes in source order, numbered from `first`, the number of
/// classes of the modules checked before it.
pub(super) fn collect_classes<'tree>(
    statements: &'tree [Stmt],
    first: usize,
    diagnostics: &mut Diagnostics,
) -> Vec<ClassStatement<'tree>> {
    let mut classes: Vec<ClassStatement<'tree>> = Vec::new();
    for statement in statements {
        let Stmt::ClassDef {
            name,
            bases,
            keywords,
            body,
            type_parameters,
            span,
            ..
        } = statement
        else {
            continue;
        };
        if classes.iter().any(|class| class.name.name == name.name) {
            diagnostics.push(defined_twice(name));
            continue;
        }
        classes.push(ClassStatement {
            id: ClassId(u32::try_from(first + classes.len()).unwrap_or(u32::MAX)),
            name,
            base: bases.first(),
            keywords,
            body,
            type_parameters,
            span: *span,
        });
    }
    classes
}

/// The classes a base may name: those of the modules checked before, by ID, with the type of
/// their instances, and the names an annotation may use for them.
pub(super) struct BaseScope<'names> {
    pub(super) known: &'names BTreeMap<ClassId, Type>,
    pub(super) class_ids: &'names BTreeMap<String, ClassId>,
    pub(super) modules: &'names BTreeMap<String, BTreeMap<String, ClassId>>,
    /// The names of `typing` and the modules imported, which name `Protocol` (GEN-04).
    pub(super) names: &'names BTreeMap<String, AnnotationName>,
    pub(super) standard: &'names BTreeMap<String, String>,
}

/// Resolves each class's base, in source order, and returns the type of each class's
/// instances: an exception for a class derived from a built-in exception class or from a
/// class of the program that is one (CLS-03), otherwise an instance whose chain holds the
/// classes of the program it derives from (CLS-04, ADR-0021). A base that cannot be resolved
/// is reported, and the class derives from `object`, so its uses are still checked.
pub(super) fn class_types(
    classes: &[ClassStatement<'_>],
    scope: &BaseScope<'_>,
    diagnostics: &mut Diagnostics,
) -> BTreeMap<ClassId, Type> {
    let mut found: BTreeMap<ClassId, Type> = BTreeMap::new();
    for class in classes {
        let name = class.name.name.clone();
        let protocol = class
            .base
            .is_some_and(|base| is_protocol(base, scope.names, scope.standard));
        // A class derived from `typing.TypedDict` makes dicts (TYP-32).
        if class
            .base
            .is_some_and(|base| super::typed_dict::is_typed_dict(base, scope.names, scope.standard))
        {
            found.insert(class.id, Type::typed_dict(class.id, name, Vec::new()));
            continue;
        }
        let ty = class
            .base
            .filter(|_| !protocol)
            .and_then(|base| derived_type(class, base, scope, &found, diagnostics))
            .unwrap_or_else(|| {
                Type::instance(InstanceClass {
                    operators: Operators::of(method_names(class.body), Operators::default()),
                    protocol,
                    ..InstanceClass::root(class.id, name)
                })
            });
        // `total` is a keyword of a `TypedDict` class only; CPython raises `TypeError` for any
        // other class's (TYP-32).
        if let Some(keyword) = class.keywords.first()
            && !matches!(ty, Type::TypedDict(_))
        {
            diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(404),
                    keyword.span,
                    "`total` is a keyword of a `TypedDict` class only: CPython raises `TypeError` \
                     for any other class",
                )
                .with_rule(RuleId::TYP_32),
            );
        }
        found.insert(class.id, ty);
    }
    found
}

/// Returns the type of the instances of a class with a base other than `object`, or `None`
/// for `object` and for a base that is reported.
fn derived_type(
    class: &ClassStatement<'_>,
    base: &Expr,
    scope: &BaseScope<'_>,
    found: &BTreeMap<ClassId, Type>,
    diagnostics: &mut Diagnostics,
) -> Option<Type> {
    let name = class.name.name.clone();
    let span = base.span();
    let (written, base_id) = match base {
        Expr::Name { id, .. } if id == "object" => return None,
        Expr::Name { id, .. } => {
            if let Some(builtin) = BuiltinException::named(id) {
                if !builtin.can_be_called() {
                    diagnostics.push(
                        Diagnostic::new(
                            DiagnosticCode::error(417),
                            span,
                            format!("a class cannot derive from `{id}` in TyPy"),
                        )
                        .with_rule(RuleId::EXC_12)
                        .with_help("derive from `ValueError` instead"),
                    );
                    return None;
                }
                return Some(Type::Exception(ExceptionClass::program(
                    class.id,
                    name,
                    Vec::new(),
                    builtin,
                )));
            }
            (id.clone(), scope.class_ids.get(id).copied())
        }
        Expr::Attribute {
            value, attribute, ..
        } => match value.as_ref() {
            Expr::Name { id, .. } => (
                format!("{id}.{}", attribute.name),
                scope
                    .modules
                    .get(id)
                    .and_then(|classes| classes.get(&attribute.name))
                    .copied(),
            ),
            _ => (String::new(), None),
        },
        // A copy of a generic class is read once the generic classes are noted (ADR-0040).
        Expr::Subscript { .. } => return None,
        _ => (String::new(), None),
    };
    let Some(base_id) = base_id else {
        diagnostics.push(unsupported_base(span));
        return None;
    };
    if base_id >= class.id {
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(306),
                span,
                format!("`{written}` is defined after the class that derives from it"),
            )
            .with_rule(RuleId::TYP_12),
        );
        return None;
    }
    match found.get(&base_id).or_else(|| scope.known.get(&base_id))? {
        // A class derived from a `TypedDict` class is one too, with its keys (TYP-32).
        Type::TypedDict(parent) => {
            let mut ancestors = vec![parent.id];
            ancestors.extend(parent.ancestors.iter().copied());
            Some(Type::typed_dict(class.id, name, ancestors))
        }
        Type::Exception(ExceptionClass::Class(parent)) => {
            let mut chain = vec![(base_id, parent.name.clone())];
            chain.extend(parent.ancestors.iter().cloned());
            Some(Type::Exception(ExceptionClass::program(
                class.id,
                name,
                chain,
                parent.builtin,
            )))
        }
        Type::Instance(parent) => {
            let mut ancestors = vec![(base_id, parent.name.clone())];
            ancestors.extend(parent.ancestors.iter().cloned());
            Some(Type::instance(InstanceClass {
                id: class.id,
                name,
                ancestors,
                operators: Operators::of(method_names(class.body), parent.operators),
                generic: None,
                protocol: false,
                builtin: parent.builtin.clone(),
            }))
        }
        _ => None,
    }
}

/// Returns the names of the methods a class body defines.
pub(super) fn method_names(body: &[Stmt]) -> impl Iterator<Item = &str> {
    body.iter().filter_map(|statement| match statement {
        Stmt::FunctionDef { name, .. } => Some(name.name.as_str()),
        _ => None,
    })
}

/// Returns the operator methods of the class whose instances are `instance`.
fn instance_operators(instance: &Type) -> Operators {
    match instance {
        Type::Instance(class) => class.operators,
        _ => Operators::default(),
    }
}

/// Returns the built-in `dict` or `list` a class whose instances are `instance` derives from.
fn built_in_base(instance: &Type) -> Option<&Type> {
    match instance {
        Type::Instance(class) => class.builtin.as_deref(),
        _ => None,
    }
}

/// The methods that read or write the items of a `dict` or a `list`, which typed code runs as
/// the built-in's wherever an instance of a class derived from it is held (ADR-0145).
const ITEM_METHODS: [&str; 6] = [
    "__getitem__",
    "__setitem__",
    "__iter__",
    "__len__",
    "__contains__",
    "__bool__",
];

/// Returns E0201 for a method of a class derived from `built_in`, `dict` or `list`, that
/// defines one of the methods that read or write its items again, or `__eq__` without
/// `__ne__`, whose `!=` CPython compares as the built-in (CLS-49, ADR-0145).
fn refused_override(
    name: &Identifier,
    built_in: &Type,
    operators: Operators,
) -> Option<Diagnostic> {
    let container = if matches!(built_in, Type::Dict(..)) {
        "dict"
    } else {
        "list"
    };
    let text = name.name.as_str();
    if text == "__eq__" && !operators.differs() {
        return Some(
            Diagnostic::new(
                DiagnosticCode::error(201),
                name.span,
                format!(
                    "a class derived from `{container}` defining `__eq__` without `__ne__` is \
                     planned for TyPy 1.0 (CLS-58)"
                ),
            )
            .with_rule(RuleId::CLS_58)
            .with_help(format!(
                "define `__ne__` too; CPython's `!=` of such a class compares as the \
                 `{container}` does, not through `__eq__`"
            )),
        );
    }
    if !ITEM_METHODS.contains(&text) {
        return None;
    }
    Some(
        Diagnostic::new(
            DiagnosticCode::error(201),
            name.span,
            format!(
                "a class derived from `{container}` defining `{text}` again is planned for \
                 TyPy 1.0 (CLS-58)"
            ),
        )
        .with_rule(RuleId::CLS_58)
        .with_help(format!(
            "typed code reads and writes the items of a `{container}` as the built-in does; \
             give the method another name"
        )),
    )
}

/// Returns the error for a base other than `object`, an exception class or a class of the
/// program: a built-in type such as `list`, or an expression that names no class.
pub(super) fn unsupported_base(span: Span) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::error(201),
        span,
        "a class derives from `object`, an exception class or a class of the program in TyPy \
         (CLS-04)",
    )
    .with_rule(RuleId::CLS_04)
}

/// The special methods a class may define: `__init__`, `__str__` and `__repr__`, and from 0.3
/// `__iter__` and `__next__` (CST-08) and `__enter__` and `__exit__` (CST-05). Any other name that starts and ends with two
/// underscores changes how Python treats the instances, and waits for the operator methods of
/// 0.4 (CLS-07).
const SPECIAL_METHODS: [&str; 75] = [
    "__init__",
    "__str__",
    "__repr__",
    "__iter__",
    "__next__",
    "__enter__",
    "__exit__",
    "__eq__",
    "__ne__",
    "__lt__",
    "__le__",
    "__gt__",
    "__ge__",
    "__hash__",
    "__add__",
    "__radd__",
    "__sub__",
    "__rsub__",
    "__mul__",
    "__rmul__",
    "__matmul__",
    "__rmatmul__",
    "__truediv__",
    "__rtruediv__",
    "__floordiv__",
    "__rfloordiv__",
    "__mod__",
    "__rmod__",
    "__pow__",
    "__rpow__",
    "__lshift__",
    "__rlshift__",
    "__rshift__",
    "__rrshift__",
    "__and__",
    "__rand__",
    "__or__",
    "__ror__",
    "__xor__",
    "__rxor__",
    "__neg__",
    "__pos__",
    "__invert__",
    "__abs__",
    "__len__",
    "__getitem__",
    "__setitem__",
    "__delitem__",
    "__contains__",
    "__bool__",
    "__iadd__",
    "__isub__",
    "__imul__",
    "__imatmul__",
    "__itruediv__",
    "__ifloordiv__",
    "__imod__",
    "__ipow__",
    "__ilshift__",
    "__irshift__",
    "__iand__",
    "__ior__",
    "__ixor__",
    // The numeric conversions and rounding, which `float()`, `int()`, `round()`, `math` and
    // `divmod()` call, and `__format__`, which formatting calls (CLS-50).
    "__float__",
    "__int__",
    "__round__",
    "__floor__",
    "__ceil__",
    "__trunc__",
    "__divmod__",
    "__rdivmod__",
    "__format__",
    // The path of an object, which `os.fspath`, `os.path` and `open` call (CLS-53).
    "__fspath__",
    // A class's own copies, which `copy.copy` and `copy.deepcopy` call (LIB-33).
    "__copy__",
    "__deepcopy__",
];

/// The classes a module's class bodies may name: each by its name, the type of each one's
/// instances, and the classes of the modules checked before, indexed by ID.
pub(super) struct KnownClasses<'known> {
    pub(super) ids: &'known BTreeMap<String, ClassId>,
    pub(super) instances: &'known BTreeMap<ClassId, Type>,
    pub(super) earlier: &'known [ClassInfo],
    /// The signatures of the functions of the modules checked before, indexed by ID.
    pub(super) signatures: &'known [FunctionSignature],
    /// The generic classes and their copies (ADR-0028).
    pub(super) copies: &'known std::cell::RefCell<crate::body::ClassCopies>,
    /// The methods that return `T | NotImplementedType` (CLS-21).
    pub(super) giving_way: &'known super::not_implemented::GivingWay,
    /// The generic functions of the modules checked before, with their type parameters.
    pub(super) generics: &'known BTreeMap<FunctionId, crate::body::Generic>,
}

/// The classes of a module, their methods' definitions and the overloads of those that have
/// them.
pub(super) type Members<'tree> = (
    Vec<ClassInfo>,
    Vec<Definition<'tree>>,
    super::overloads::Overloaded,
);

/// Collects each class's attributes and methods; the methods become definitions whose IDs
/// follow `first_function`. Returns with them the signatures of the overloads of each
/// method that has them, by its ID (TYP-29).
pub(super) fn collect_members<'tree>(
    known: &KnownClasses<'_>,
    classes: &[ClassStatement<'tree>],
    (names, stubs): (&crate::check::ImportedNames, &super::overloads::Overloads),
    floor_defers: bool,
    (first_function, copies): (usize, &mut ClassMethodCopies<'tree>),
    diagnostics: &mut Diagnostics,
) -> Members<'tree> {
    let mut infos = Vec::new();
    let mut methods: Vec<Definition<'tree>> = Vec::new();
    let mut overloads = Vec::new();
    for class in classes {
        let mut own_class_methods: Vec<&'tree Stmt> = Vec::new();
        let in_scope = super::generic_class::parameters_in_scope(known.copies, class.id);
        let scope = class_scope(known, names, floor_defers, class.id, &in_scope);
        let first_method = methods.len();
        let instance = class_instance(known, class);
        let classes = Classes::of(known, &infos);
        let mut info = new_info(class, &instance, classes);
        if let Type::TypedDict(_) = &instance {
            let read = (known, &scope, classes, names);
            infos.push(typed_info(class, info, read, diagnostics));
            continue;
        }
        let owner = Owner {
            id: class.id,
            instance,
            takes_instance: true,
        };
        let generic = !in_scope.is_empty() || is_protocol_class(&owner.instance);
        let read = (&owner, &scope, generic, stubs, class.name.name.as_str());
        for statement in class.body {
            match (statement, FunctionParts::of(statement)) {
                (Stmt::AnnAssign { .. } | Stmt::Assign { .. } | Stmt::TypeAlias { .. }, _) => {
                    let target = (&mut info, &owner.instance);
                    class_body_name(statement, target, &scope, names, diagnostics);
                }
                (_, Some(parts)) => {
                    let name = &parts.name.name;
                    let kind = parts.method_kind();
                    if let Some(refused) = refused_method(&parts, &info, &owner.instance) {
                        diagnostics.push(refused);
                        continue;
                    }
                    if is_protocol_class(&owner.instance) {
                        note_protocol_member(&mut info, &parts);
                    }
                    if kind == MethodKind::Class {
                        own_class_methods.push(statement);
                        continue;
                    }
                    let id = FunctionId(
                        u32::try_from(first_function + methods.len()).unwrap_or(u32::MAX),
                    );
                    // A special method takes no decorator, so `__init__` is an instance method.
                    if name == "__init__" {
                        note_init(&parts, id, &mut info, names);
                    }
                    let mut method = method_definition(
                        &parts,
                        &kind,
                        id,
                        &mut info,
                        &owner,
                        &scope,
                        diagnostics,
                    );
                    give_way(&mut method, (known, class.span), parts.name, diagnostics);
                    check_accessor(
                        &kind,
                        &method,
                        &info,
                        &methods,
                        first_function,
                        parts.name,
                        diagnostics,
                    );
                    let local = (known, methods.as_slice(), first_function);
                    let overriding = (&method, kind == MethodKind::Static, id);
                    note_override(
                        &mut info,
                        classes,
                        local,
                        overriding,
                        parts.name,
                        diagnostics,
                    );
                    check_special_method(&method, parts.name, diagnostics);
                    let made = (id, kind == MethodKind::Static);
                    overloads.extend(method_overloads(made, read, parts.name, diagnostics));
                    methods.push(method);
                }
                _ => {}
            }
        }
        let made = (
            own_class_methods.as_slice(),
            &mut methods,
            first_function,
            first_method,
        );
        let at = (known, classes, &scope, class.name.span, stubs);
        finish_class(&mut info, at, &mut overloads, copies, made, diagnostics);
        infos.push(info);
    }
    copies.end_module(known.ids, names);
    (infos, methods, overloads)
}

/// Adds the copies of a class's own class methods to `methods` and checks those that
/// override a base's, then reports names its members give twice, and finishes a generic
/// class's methods.
fn finish_class<'tree>(
    info: &mut ClassInfo,
    (known, classes, scope, name, stubs): (
        &KnownClasses<'_>,
        Classes<'_>,
        &AnnotationScope<'_>,
        Span,
        &super::overloads::Overloads,
    ),
    overloads: &mut super::overloads::Overloaded,
    copies: &mut ClassMethodCopies<'tree>,
    (own_class_methods, methods, first_function, first_method): (
        &[&'tree Stmt],
        &mut Vec<Definition<'tree>>,
        usize,
        usize,
    ),
    diagnostics: &mut Diagnostics,
) {
    let mut collected = Collected {
        methods: &mut *methods,
        first_function,
        overloads: (stubs, overloads),
    };
    copies.make(
        own_class_methods,
        info,
        (known, scope),
        &mut collected,
        diagnostics,
    );
    let signatures = Signatures {
        earlier: known.signatures,
        local: methods,
        first_function,
        generics: known.generics,
    };
    class_method_override::note_class_method_overrides(
        info,
        classes,
        signatures,
        own_class_methods,
        diagnostics,
    );
    report_name_conflicts(info, name, diagnostics);
    finish_generic_class(info, &mut methods[first_method..], known.copies);
}

/// Reports a method that does not fit the base method it overrides, and notes the adapter a
/// call through the base reaches the override by.
fn note_override(
    info: &mut ClassInfo,
    classes: Classes<'_>,
    (known, methods, first_function): (&KnownClasses<'_>, &[Definition<'_>], usize),
    (method, is_static, id): (&Definition<'_>, bool, FunctionId),
    name: &Identifier,
    diagnostics: &mut Diagnostics,
) {
    let signatures = Signatures {
        earlier: known.signatures,
        local: methods,
        first_function,
        generics: known.generics,
    };
    match check_override(info, classes, signatures, (method, is_static), name) {
        Err(diagnostic) => diagnostics.push(*diagnostic),
        Ok(checked) => {
            // A call through the base reaches the override through an adapter.
            if let Some(base) = checked.adapted {
                info.adapted.push((name.name.clone(), base, id));
            }
            if let Some(arguments) = checked.solved {
                info.solved_overrides.push((name.name.clone(), arguments));
            }
            if checked.per_copy {
                info.per_copy_overrides.push((name.name.clone(), name.span));
            }
        }
    }
}

/// What the overloads of a class's methods are read with: the class as their owner, its
/// annotation scope, whether it is generic or a protocol, the module's overloads and the
/// class's name.
type MethodScope<'scope> = (
    &'scope Owner,
    &'scope AnnotationScope<'scope>,
    bool,
    &'scope super::overloads::Overloads,
    &'scope str,
);

/// Returns the signatures of a method's overloads by its ID; in a generic class they name
/// its type parameters, which each copy replaces (TYP-29, TYP-35).
fn method_overloads(
    (id, is_static): (FunctionId, bool),
    (owner, scope, _, overloads, class): MethodScope<'_>,
    name: &Identifier,
    diagnostics: &mut Diagnostics,
) -> Option<(FunctionId, Vec<FunctionSignature>)> {
    let stubs = overloads.of_method(class, &name.name);
    if stubs.is_empty() {
        return None;
    }
    // A static method's overloads take no instance (TYP-35).
    let owner = Owner {
        id: owner.id,
        instance: owner.instance.clone(),
        takes_instance: !is_static,
    };
    let signatures =
        super::definition::overload_signatures(stubs, Some(&owner), scope, diagnostics);
    Some((id, signatures))
}

/// Returns whether the instances of a class are a protocol's.
fn is_protocol_class(instance: &Type) -> bool {
    super::protocol::is_protocol(instance)
}

/// Returns the type of a class's instances, as the class types gave it.
fn class_instance(known: &KnownClasses<'_>, class: &ClassStatement<'_>) -> Type {
    known
        .instances
        .get(&class.id)
        .cloned()
        .unwrap_or_else(|| Type::instance(InstanceClass::root(class.id, &class.name.name)))
}

/// The classes collected so far: those of the modules checked before, indexed by ID, and the
/// module's own classes before the one being collected; and the copies of generic classes, which
/// are read through their generic class (ADR-0040).
#[derive(Clone, Copy)]
struct Classes<'infos> {
    earlier: &'infos [ClassInfo],
    local: &'infos [ClassInfo],
    copies: &'infos std::cell::RefCell<crate::body::ClassCopies>,
}

impl<'infos> Classes<'infos> {
    /// Returns the classes collected before the module's and `local`, its own so far.
    fn of(known: &KnownClasses<'infos>, local: &'infos [ClassInfo]) -> Self {
        Self {
            earlier: known.earlier,
            local,
            copies: known.copies,
        }
    }

    /// Returns a class collected before, or for a copy of a generic class the generic class,
    /// whose members the copy has; a base is defined before the class, so it is one.
    fn get(self, class: ClassId) -> Option<&'infos ClassInfo> {
        let class = self
            .copies
            .borrow()
            .copy(class)
            .map_or(class, |copy| copy.root);
        self.earlier
            .get(class.0 as usize)
            .or_else(|| self.local.iter().find(|info| info.id == class))
    }

    /// Returns true when a type parameter is one of a generic class's.
    fn is_class_parameter(self, parameter: &crate::generic::TypeParameter) -> bool {
        self.copies
            .borrow()
            .roots
            .values()
            .any(|generic| generic.parameters.contains(parameter))
    }

    /// Returns true when a class is a generic class, collected or before.
    fn is_generic(self, class: ClassId) -> bool {
        self.copies.borrow().roots.contains_key(&class)
    }

    /// Returns the type parameters' owner and the type arguments of a copy of a generic class,
    /// or `None` for any other class.
    fn arguments(self, class: ClassId) -> Option<(Span, Vec<Type>)> {
        let copies = self.copies.borrow();
        let copy = copies.copy(class)?;
        let owner = copies.roots.get(&copy.root)?.parameters.first()?.owner;
        Some((owner, copy.arguments.clone()))
    }

    /// Returns `ty` as a member of the copy `class` has it, with its type arguments in place of
    /// the generic class's parameters; `ty` itself for any other class.
    fn as_member_of(self, class: ClassId, ty: &Type) -> Type {
        match self.arguments(class) {
            Some((owner, arguments)) => self.copies.borrow_mut().substitute(ty, owner, &arguments),
            None => ty.clone(),
        }
    }
}

/// Returns the class's information before its body is read: a class whose base is a class of
/// the program holds its base's attributes first, so each keeps its place (ADR-0021).
fn new_info(class: &ClassStatement<'_>, instance: &Type, classes: Classes<'_>) -> ClassInfo {
    let (base, exception) = match instance {
        Type::Exception(exception) => (
            match exception {
                ExceptionClass::Class(program) => program.ancestors.first().map(|(base, _)| *base),
                ExceptionClass::Builtin(_) => None,
            },
            Some(exception.clone()),
        ),
        Type::Instance(own) => (own.ancestors.first().map(|(base, _)| *base), None),
        _ => (None, None),
    };
    let attributes: Vec<AttributeInfo> = base
        .and_then(|base| Some((base, classes.get(base)?)))
        .map_or_else(Vec::new, |(base, info)| {
            info.attributes
                .iter()
                .map(|attribute| AttributeInfo {
                    name: attribute.name.clone(),
                    ty: attribute
                        .ty
                        .as_ref()
                        .map(|ty| classes.as_member_of(base, ty)),
                })
                .collect()
        });
    ClassInfo {
        id: class.id,
        name: class.name.name.clone(),
        base,
        inherited: attributes.len(),
        exception,
        attributes,
        methods: Vec::new(),
        inferred_methods: Vec::new(),
        init: None,
        class_variables: Vec::new(),
        class_variable_members: Vec::new(),
        class_methods: Vec::new(),
        class_method_origins: Vec::new(),
        static_methods: Vec::new(),
        generic_methods: Vec::new(),
        properties: Vec::new(),
        defaults: Vec::new(),
        adapted: Vec::new(),
        adapted_class_methods: Vec::new(),
        adapters: Vec::new(),
        solved_overrides: Vec::new(),
        per_copy_overrides: Vec::new(),
        static_bridges: Vec::new(),
        frozen: None,
        generated_init: false,
        match_args: None,
        init_uses_instance: false,
        final_attributes: Vec::new(),
        abstract_base: false,
        abstract_methods: Vec::new(),
        empty_abstract: Vec::new(),
        typed_keys: None,
        span: class.span,
    }
}

/// Returns the information of a `TypedDict` class, which has keys, its base's and then its
/// own, and no members (TYP-32).
fn typed_info(
    class: &ClassStatement<'_>,
    mut info: ClassInfo,
    (known, scope, classes, names): (
        &KnownClasses<'_>,
        &AnnotationScope<'_>,
        Classes<'_>,
        &crate::check::ImportedNames,
    ),
    diagnostics: &mut Diagnostics,
) -> ClassInfo {
    let base = typed_base_keys(class, known.ids, scope, classes);
    info.typed_keys = Some(super::typed_dict::read_keys(
        class,
        base,
        (scope, names),
        diagnostics,
    ));
    info
}

/// Returns the keys of the `TypedDict` class a `TypedDict` class derives from, named alone or
/// through its module, or none for `typing.TypedDict` itself (TYP-32).
fn typed_base_keys(
    class: &ClassStatement<'_>,
    ids: &BTreeMap<String, ClassId>,
    scope: &AnnotationScope<'_>,
    classes: Classes<'_>,
) -> Vec<crate::TypedKey> {
    let base = match class.base {
        Some(Expr::Name { id, .. }) => ids.get(id).copied(),
        Some(Expr::Attribute {
            value, attribute, ..
        }) => match value.as_ref() {
            Expr::Name { id, .. } => scope
                .modules
                .get(id)
                .and_then(|module| module.get(&attribute.name))
                .copied(),
            _ => None,
        },
        _ => None,
    };
    base.and_then(|base| classes.get(base))
        .and_then(|info| info.typed_keys.clone())
        .unwrap_or_default()
}

/// Returns the type parameters an annotation in the body of the class whose instances are
/// `instance` may name: the class's own, and `Self` in a class other than a protocol, the
/// class an attribute is read through (TYP-36).
fn body_parameters(in_scope: &BTreeMap<String, Type>, instance: &Type) -> BTreeMap<String, Type> {
    let mut parameters = in_scope.clone();
    if !super::protocol::is_protocol(instance) {
        parameters.insert(
            crate::self_type::SELF_PARAMETER.to_owned(),
            Type::self_of(instance.clone()),
        );
    }
    parameters
}

/// Returns the classes an annotation in a class body may name; the class's own name is bound
/// only after its body runs.
fn class_scope<'known>(
    known: &KnownClasses<'known>,
    names: &'known crate::check::ImportedNames,
    floor_defers: bool,
    class: ClassId,
    parameters: &'known BTreeMap<String, Type>,
) -> AnnotationScope<'known> {
    AnnotationScope {
        classes: known.ids,
        instances: known.instances,
        modules: &names.modules,
        module_aliases: &names.module_aliases,
        imported_aliases: &names.aliases,
        parameters,
        copies: known.copies,
        names: &names.names,
        standard: &names.standard,
        structures: &names.structures,
        bound: if floor_defers { u32::MAX } else { class.0 },
    }
}

/// Notes a class's `__init__`, and the attributes it assigns that the class body does not
/// declare.
fn note_init(
    parts: &FunctionParts<'_>,
    id: FunctionId,
    info: &mut ClassInfo,
    names: &crate::check::ImportedNames,
) {
    info.init = Some(id);
    for attribute in initialized_attributes(parts) {
        if info.attribute(&attribute).is_none() {
            info.attributes.push(AttributeInfo {
                name: attribute,
                ty: None,
            });
        }
    }
    let is_instance = |id: &str| {
        parts
            .parameters
            .first()
            .is_some_and(|instance| instance.name.name == id)
    };
    // Only a statement of the body itself declares one, so it runs once per instance.
    for statement in parts.body {
        if let Stmt::AnnAssign {
            target: Expr::Attribute {
                value, attribute, ..
            },
            annotation,
            value: Some(_),
            span,
            ..
        } = statement
            && matches!(value.as_ref(), Expr::Name { id, .. } if is_instance(id))
            && super::annotation::final_type(annotation, &names.names, &names.standard).is_some()
            && let Some(index) = info.attribute(&attribute.name)
        {
            info.final_attributes.push((index, *span));
        }
    }
}

/// The methods collected so far, whose IDs follow `first_function`.
struct Collected<'methods, 'tree> {
    methods: &'methods mut Vec<Definition<'tree>>,
    first_function: usize,
    /// The module's overloads, and the signatures read for the class methods that have them
    /// (TYP-35).
    overloads: (
        &'methods super::overloads::Overloads,
        &'methods mut super::overloads::Overloaded,
    ),
}

/// A class method a class has: its `def`, the copy of the class that defines it, that class's
/// module, and the types the parameters of a generic class it comes through stand for
/// (GEN-15).
type Inherited<'tree> = (&'tree Stmt, FunctionId, String, Vec<(String, Type)>);

/// The class methods each class of the program has, its own and those it inherits, each with
/// the copy of the class that defines it and that class's module; and the names each module
/// checked so far gives its annotations, which a copy made in another module reads
/// (ADR-0025, ADR-0037).
#[derive(Default)]
pub(crate) struct ClassMethodCopies<'tree> {
    by_class: BTreeMap<ClassId, Vec<Inherited<'tree>>>,
    names: BTreeMap<String, (BTreeMap<String, ClassId>, crate::check::ImportedNames)>,
    module: String,
}

impl<'tree> ClassMethodCopies<'tree> {
    /// Starts the copies of the module `module`.
    pub(crate) fn begin_module(&mut self, module: &str) {
        module.clone_into(&mut self.module);
    }

    /// Keeps the names of the module just collected, for copies its class methods get in
    /// modules checked after it.
    fn end_module(
        &mut self,
        classes: &BTreeMap<String, ClassId>,
        names: &crate::check::ImportedNames,
    ) {
        self.names
            .insert(self.module.clone(), (classes.clone(), names.clone()));
    }

    /// Makes a copy, for the class `info` describes, of each class method it has: its own, and
    /// each one a base defines that it does not define again. A copy of a class method of
    /// another module reads its signature in that module's names, and notes the module, whose
    /// names its body is checked in (ADR-0037).
    fn make(
        &mut self,
        own: &[&'tree Stmt],
        info: &mut ClassInfo,
        (known, scope): (&KnownClasses<'_>, &AnnotationScope<'_>),
        collected: &mut Collected<'_, 'tree>,
        diagnostics: &mut Diagnostics,
    ) {
        let visible = self.visible(own, info.base, known);
        let class_object = match &info.exception {
            Some(exception) => TypeObjectOf::Exception(exception.clone()),
            None => TypeObjectOf::Instance(info.id, info.name.clone()),
        };
        let owner = Owner {
            id: info.id,
            instance: TypeObjectOf::type_of(Some(class_object)),
            takes_instance: true,
        };
        let mut made = Vec::new();
        // Each statement is a `def`, since only methods are copied.
        for (statement, parts, origin, module, arguments) in
            visible
                .into_iter()
                .filter_map(|(statement, origin, module, arguments)| {
                    // A class's own `def` has no copy it is made from.
                    let origin = (origin != FunctionId(u32::MAX)).then_some(origin);
                    Some((
                        statement,
                        FunctionParts::of(statement)?,
                        origin,
                        module,
                        arguments,
                    ))
                })
        {
            let id = FunctionId(
                u32::try_from(collected.first_function + collected.methods.len())
                    .unwrap_or(u32::MAX),
            );
            // An inherited copy repeats the signature of the copy it is made from, whose
            // errors are reported there.
            let mut repeated = Diagnostics::new();
            let sink = if origin.is_some() {
                &mut repeated
            } else {
                &mut *diagnostics
            };
            let home = (module != self.module).then(|| module.clone());
            // A copy of another module's class method reads its annotations there.
            let remote = home.as_ref().and_then(|home| self.names.get(home));
            let read_in = match remote {
                Some((classes, names)) => AnnotationScope {
                    classes,
                    modules: &names.modules,
                    module_aliases: &names.module_aliases,
                    imported_aliases: &names.aliases,
                    names: &names.names,
                    standard: &names.standard,
                    structures: &names.structures,
                    bound: u32::MAX,
                    ..class_scope(known, names, true, info.id, scope.parameters)
                },
                None => *scope,
            };
            // A copy of a class method is its class's own, so `Self` is that class (TYP-30).
            let mut with_self = read_in.parameters.clone();
            if let Some(instance) = known.instances.get(&info.id)
                && !super::protocol::is_protocol(instance)
            {
                with_self.insert(
                    crate::self_type::SELF_PARAMETER.to_owned(),
                    instance.clone(),
                );
            }
            with_self.extend(arguments.iter().cloned());
            let read_in = AnnotationScope {
                parameters: &with_self,
                ..read_in
            };
            let mut method = class_method_definition(&parts, &owner, &read_in, sink);
            // A class's own class method with overloads takes them; a copy in a derived class
            // reads them through the class method it is made from (TYP-35).
            let written = collected
                .overloads
                .0
                .of_method(&info.name, &parts.name.name);
            if origin.is_none() && !written.is_empty() {
                let signatures =
                    super::definition::overload_signatures(written, Some(&owner), &read_in, sink);
                collected.overloads.1.push((id, signatures));
            }
            method.type_arguments.clone_from(&arguments);
            if !method.type_parameters.is_empty() {
                info.generic_methods.push(parts.name.name.clone());
            }
            method.home = home;
            // A parameter that names a protocol makes the copy generic, as its own type
            // parameters do (GEN-09).
            super::protocol::protocol_parameters(&mut method, false);
            method.qualified_name = format!("{}.{}", info.name, parts.name.name);
            method.copy_of = origin;
            info.class_methods.push((parts.name.name.clone(), id));
            info.class_method_origins
                .push((parts.name.name.clone(), origin.unwrap_or(id)));
            made.push((statement, origin.unwrap_or(id), module, arguments));
            collected.methods.push(method);
        }
        self.by_class.insert(info.id, made);
    }
}

impl<'tree> ClassMethodCopies<'tree> {
    /// Returns the class methods a class has: its own `def`s, then each one its base has
    /// that it does not define again; through a copy of a generic class, the generic class's,
    /// its type parameters standing for the copy's arguments (GEN-15). A class's own `def`
    /// takes `FunctionId(u32::MAX)` as the copy it is made from, since it is made from none.
    fn visible(
        &self,
        own: &[&'tree Stmt],
        base: Option<ClassId>,
        known: &KnownClasses<'_>,
    ) -> Vec<Inherited<'tree>> {
        let name_of = |statement: &Stmt| match statement {
            Stmt::FunctionDef { name, .. } => name.name.clone(),
            _ => String::new(),
        };
        let own_names: Vec<String> = own.iter().map(|statement| name_of(statement)).collect();
        let mut visible: Vec<Inherited<'tree>> = own
            .iter()
            .map(|statement| {
                (
                    *statement,
                    FunctionId(u32::MAX),
                    self.module.clone(),
                    Vec::new(),
                )
            })
            .collect();
        let (from, through) = through_copy(base, known);
        if let Some(inherited) = from.and_then(|base| self.by_class.get(&base)) {
            visible.extend(
                inherited
                    .iter()
                    .filter(|(statement, ..)| !own_names.contains(&name_of(statement)))
                    .map(|(statement, origin, module, arguments)| {
                        let mut arguments = arguments.clone();
                        arguments.extend(through.iter().cloned());
                        (*statement, *origin, module.clone(), arguments)
                    }),
            );
        }
        visible
    }
}

/// Returns the class whose class methods a class with the base `base` inherits, and, when
/// the base is a copy of a generic class, the generic class with the copy's arguments for its
/// type parameters (GEN-15).
fn through_copy(
    base: Option<ClassId>,
    known: &KnownClasses<'_>,
) -> (Option<ClassId>, Vec<(String, Type)>) {
    let Some(base) = base else {
        return (None, Vec::new());
    };
    let copies = known.copies.borrow();
    let Some(copy) = copies.copy(base) else {
        return (Some(base), Vec::new());
    };
    let arguments = copies.roots[&copy.root]
        .parameters
        .iter()
        .map(|parameter| parameter.name.clone())
        .zip(copy.arguments.iter().cloned())
        .collect();
    (Some(copy.root), arguments)
}

/// Returns the definition of a class method for one class, read in `scope` with its own type
/// parameters in scope too (GEN-09).
fn class_method_definition<'tree>(
    parts: &FunctionParts<'tree>,
    owner: &Owner,
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Definition<'tree> {
    let type_parameters =
        resolve_type_parameters(parts.type_parameters, parts.span, scope, diagnostics);
    let mut in_scope = scope.parameters.clone();
    in_scope.extend(
        type_parameters
            .iter()
            .map(|parameter| (parameter.name.clone(), Type::parameter(parameter.clone()))),
    );
    let method_scope = AnnotationScope {
        parameters: &in_scope,
        ..*scope
    };
    let mut method = definition(parts, (Some(owner), false), &method_scope, diagnostics);
    method.type_parameters = type_parameters;
    method
}

/// Widens the return type of a method that may return `NotImplemented`, as the scan of the
/// program found, to take it (CLS-21).
fn give_way(
    method: &mut Definition<'_>,
    (known, class): (&KnownClasses<'_>, Span),
    name: &Identifier,
    diagnostics: &mut Diagnostics,
) {
    if !known.giving_way.contains(&(class, name.name.clone())) {
        return;
    }
    let declared = std::mem::replace(&mut method.signature.returns, Type::Error);
    if matches!(declared, Type::Optional(_) | Type::NoneType) {
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(201),
                name.span,
                format!(
                    "`{}` returns `None` and `NotImplemented`, and an operator method that may \
                     return both is planned for TyPy 0.14 (CLS-33)",
                    name.name
                ),
            )
            .with_rule(RuleId::CLS_33),
        );
    }
    method.signature.returns = Type::union(vec![declared, Type::NotImplemented]);
}

/// Notes a protocol's member whose body is trivial as abstract: a class derived from the
/// protocol defines it itself, as PEP 544 type checkers read it (GEN-17).
fn note_protocol_member(info: &mut ClassInfo, parts: &FunctionParts<'_>) {
    let name = &parts.name.name;
    if super::is_trivial_body(parts.body) && !info.abstract_methods.contains(name) {
        info.abstract_base = true;
        info.abstract_methods.push(name.clone());
    }
}

/// Returns the name a method is held under: its own, or `name.setter` for the setter of the
/// property `name`, beside its getter, under a name no Python name can be (CLS-06).
fn registered_name(kind: &MethodKind, name: &str) -> String {
    match kind {
        MethodKind::Setter(property) => format!("{property}.setter"),
        _ => name.to_owned(),
    }
}

/// Records a method in its class, under the name it is held under, and returns its
/// definition; a static method's first parameter is not the instance.
fn method_definition<'tree>(
    parts: &FunctionParts<'tree>,
    kind: &MethodKind,
    id: FunctionId,
    info: &mut ClassInfo,
    owner: &Owner,
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> Definition<'tree> {
    let name = &parts.name.name;
    let registered = registered_name(kind, name);
    info.methods.push((registered.clone(), id));
    match kind {
        MethodKind::Static => info.static_methods.push(name.clone()),
        MethodKind::Getter => info.properties.push(name.clone()),
        _ => {}
    }
    let method_owner = Owner {
        id: owner.id,
        instance: owner.instance.clone(),
        takes_instance: *kind != MethodKind::Static,
    };
    // A method's annotations name its own type parameters and its class's.
    let type_parameters =
        resolve_type_parameters(parts.type_parameters, parts.span, scope, diagnostics);
    let mut in_scope = scope.parameters.clone();
    in_scope.extend(
        type_parameters
            .iter()
            .map(|parameter| (parameter.name.clone(), Type::parameter(parameter.clone()))),
    );
    // An instance method of a class that is neither generic nor a protocol may leave its
    // result out, which its `return` statements give (TYP-26). The result of a special
    // method, a property, and a static or class method is read before any body is checked:
    // the first two are part of what the class offers, and the others have a bridge made with
    // their signature.
    let special = name.starts_with("__") && name.ends_with("__");
    let plain = matches!(
        kind,
        MethodKind::Instance | MethodKind::Static | MethodKind::Class
    );
    let infers = *kind == MethodKind::Instance
        && !special
        && in_scope.is_empty()
        && !super::protocol::is_protocol(&owner.instance);
    // `Self` in a method, a static method among them, is the class the method is called
    // through (TYP-30, TYP-36), and in a protocol the class that satisfies it; a class
    // method's copies are each their own class's.
    if *kind != MethodKind::Class {
        in_scope.insert(
            crate::self_type::SELF_PARAMETER.to_owned(),
            Type::self_of(owner.instance.clone()),
        );
    }
    let method_scope = AnnotationScope {
        parameters: &in_scope,
        ..*scope
    };
    let mut method = definition(
        parts,
        (Some(&method_owner), infers),
        &method_scope,
        diagnostics,
    );
    if infers && parts.returns.is_none() {
        info.inferred_methods.push((id, parts.name.span));
    }
    method.type_parameters = type_parameters;
    // A parameter that names a protocol makes the method generic; a special method or a
    // property has one body, so its parameter takes protocol values (ADR-0041).
    super::protocol::protocol_parameters(&mut method, special || !plain);
    // A property, and a special method no operator passes a value its type parameters name,
    // is called with nothing that gives them, so each takes its default; one that takes such
    // values needs a default for each type parameter they do not name (GEN-16).
    if !method.type_parameters.is_empty() && (special || !plain) {
        let given = given_by_operands(name, &method);
        if given.is_empty() {
            take_defaults(&mut method, parts.name, diagnostics);
        } else if let Some(missing) = method
            .type_parameters
            .iter()
            .find(|parameter| parameter.default.is_none() && !given.contains(parameter))
        {
            diagnostics.push(no_default(parts.name, &missing.name));
        }
    }
    if !method.type_parameters.is_empty() {
        info.generic_methods.push(registered.clone());
    }
    if registered != *name {
        method.qualified_name = format!("{}.{registered}", info.name);
        method.name = registered;
    }
    method
}

/// Returns why a method of the class whose instances are `instance` cannot be defined, if it
/// cannot: the class already defines it, it is a special method planned with the operator
/// methods or one its built-in base runs, or it has no `self`.
fn refused_method(
    parts: &FunctionParts<'_>,
    info: &ClassInfo,
    instance: &Type,
) -> Option<Diagnostic> {
    let name = &parts.name.name;
    let kind = &parts.method_kind();
    let registered = registered_name(kind, name);
    let built_in = built_in_base(instance);
    let refuse = |code: u16, message: String| {
        Some(
            Diagnostic::new(DiagnosticCode::error(code), parts.name.span, message)
                .with_rule(RuleId::CLS_06),
        )
    };
    if info.method(&registered).is_some() {
        return Some(defined_twice(parts.name));
    }
    let special = name.starts_with("__") && name.ends_with("__");
    if let Some(built_in) = built_in
        && let Some(refused) = refused_override(parts.name, built_in, instance_operators(instance))
    {
        return Some(refused);
    }
    // A class derived from `dict` gives a missing key's value (CLS-48).
    let missing = name == "__missing__" && matches!(built_in, Some(Type::Dict(..)));
    if special && !missing && !SPECIAL_METHODS.contains(&name.as_str()) {
        return Some(planned_method(parts.name));
    }
    if special && *kind != MethodKind::Instance {
        return refuse(
            404,
            format!("the special method `{name}` takes no decorator"),
        );
    }
    match kind {
        MethodKind::Class if parts.parameters.is_empty() => refuse(
            404,
            format!("the class method `{name}` takes the class, `cls`, first"),
        ),
        MethodKind::Static => None,
        MethodKind::Setter(property) if property != name => refuse(
            404,
            format!("the setter of the property `{property}` is a method named `{property}`"),
        ),
        MethodKind::Setter(property) if !info.properties.contains(property) => refuse(
            404,
            format!(
                "`@{property}.setter` follows the `@property` that defines `{property}` in the same class"
            ),
        ),
        _ if parts.parameters.is_empty() => Some(
            Diagnostic::new(
                DiagnosticCode::error(404),
                parts.name.span,
                format!("the method `{name}` takes the instance, `self`, first"),
            )
            .with_rule(RuleId::CLS_06)
            .with_help("add `self`, or decorate the function with `@staticmethod`"),
        ),
        _ => None,
    }
}

/// Checks the signature of a property's getter, which takes only the instance, and of its
/// setter, which takes the instance and a value of the getter's type and returns `None`.
fn check_accessor(
    kind: &MethodKind,
    method: &Definition<'_>,
    info: &ClassInfo,
    methods: &[Definition<'_>],
    first_function: usize,
    name: &Identifier,
    diagnostics: &mut Diagnostics,
) {
    let signature = &method.signature;
    let problem = match kind {
        MethodKind::Getter if signature.parameters.len() != 1 => {
            Some(format!("the property `{}` takes only `self`", name.name))
        }
        MethodKind::Setter(property) => {
            let getter = info
                .method(property)
                .and_then(|id| (id.0 as usize).checked_sub(first_function))
                .and_then(|local| methods.get(local))
                .map(|getter| getter.signature.returns.clone());
            let fits = signature.parameters.len() == 2
                && signature.returns.matches(&Type::NoneType)
                && getter.is_none_or(|ty| signature.parameters[1].ty.matches(&ty));
            (!fits).then(|| {
                format!(
                    "the setter of `{property}` takes `self` and a value of the property's type, \
                     and returns `None`"
                )
            })
        }
        _ => None,
    };
    if let Some(message) = problem {
        diagnostics.push(
            Diagnostic::new(DiagnosticCode::error(404), name.span, message)
                .with_rule(RuleId::CLS_06),
        );
    }
}

/// The signatures of the functions collected so far: those of the modules checked before,
/// indexed by ID, and the module's methods, whose IDs follow `first_function`.
#[derive(Clone, Copy)]
struct Signatures<'definitions, 'tree> {
    earlier: &'definitions [FunctionSignature],
    local: &'definitions [Definition<'tree>],
    first_function: usize,
    generics: &'definitions BTreeMap<FunctionId, crate::body::Generic>,
}

impl<'definitions> Signatures<'definitions, '_> {
    fn get(self, id: FunctionId) -> Option<&'definitions FunctionSignature> {
        (id.0 as usize)
            .checked_sub(self.first_function)
            .map_or_else(
                || self.earlier.get(id.0 as usize),
                |local| self.local.get(local).map(|base| &base.signature),
            )
    }

    /// Returns the type parameters of a function: none for one that is not generic.
    fn type_parameters(self, id: FunctionId) -> &'definitions [crate::generic::TypeParameter] {
        (id.0 as usize)
            .checked_sub(self.first_function)
            .map_or_else(
                || {
                    self.generics
                        .get(&id)
                        .map_or(&[][..], |generic| generic.parameters.as_slice())
                },
                |local| {
                    self.local
                        .get(local)
                        .map_or(&[][..], |base| base.type_parameters.as_slice())
                },
            )
    }
}

/// Returns why a method does not fit the base method it overrides, if it overrides one and
/// does not fit; a constructor runs on its own class only, so `__init__` is not compared.
/// Checks a method against the base method it overrides, if it overrides one, and returns
/// the base method when a call through it needs an adapter to reach the override (CLS-04).
fn check_override(
    info: &ClassInfo,
    classes: Classes<'_>,
    signatures: Signatures<'_, '_>,
    (method, static_own): (&Definition<'_>, bool),
    name: &Identifier,
) -> Result<CheckedOverride, Box<Diagnostic>> {
    let none = CheckedOverride {
        adapted: None,
        solved: None,
        per_copy: false,
    };
    // A hidden method of an enum class, whose name has a space, is called on its own class
    // only, never through a base (CLS-47).
    if name.name == "__init__" || name.name.starts_with(' ') {
        return Ok(none);
    }
    let Some((base_id, base_class, through)) = inherited_method(classes, info.base, &name.name)
    else {
        return Ok(none);
    };
    let Some(base) = signatures.get(base_id) else {
        return Ok(none);
    };
    // A generic method overrides one with as many type parameters, each copy of the one taking
    // the place of the other's copy for the same arguments; it is compared with its own
    // parameters named as the base's (GEN-09).
    // A method of a generic class is generic over the class's parameters too, which a copy
    // gives; only a method's own count.
    let base_parameters: Vec<crate::generic::TypeParameter> = signatures
        .type_parameters(base_id)
        .iter()
        .filter(|parameter| !classes.is_class_parameter(parameter))
        .cloned()
        .collect();
    let base = &seen_through(classes, base, &through);
    let solved = solved_override(info, method, base, (name, base_class), &base_parameters)?;
    let own_signature = if let Some(arguments) = &solved {
        instantiated_signature(method, arguments)
    } else if method.type_parameters.is_empty() && base_parameters.is_empty() {
        method.signature.clone()
    } else {
        let fits = method.type_parameters.len() == base_parameters.len()
            && through.is_empty()
            && !classes.is_generic(info.id);
        // A method with other type parameters, or of or under a generic class, is fitted to
        // each copy of the generic method when the copy is made (GEN-16).
        if !fits {
            return Ok(CheckedOverride {
                adapted: None,
                solved: None,
                per_copy: !base_parameters.is_empty(),
            });
        }
        as_parameters_of(&method.signature, &method.type_parameters, &base_parameters)
    };
    // A static method is reached through an instance by its bridge, which takes the instance
    // first, so it is compared as a method that takes one (CLS-06).
    let static_base = nearest_is_static(classes, info.base, &name.name);
    let as_method = |signature: &FunctionSignature, is_static: bool| {
        let mut signature = signature.clone();
        if is_static {
            signature.parameters.insert(
                0,
                SignatureParameter {
                    name: "self".to_owned(),
                    ty: Type::Error,
                    default: None,
                    default_call: None,
                    kind: typy_source::syntax::ParameterKind::Normal,
                },
            );
        }
        signature
    };
    let (own, base) = (
        as_method(&own_signature, static_own),
        as_method(base, static_base),
    );
    let fit = Override {
        name: &format!("{}.{}", info.name, name.name),
        signature: &own,
        base_name: &format!("{base_class}.{}", name.name),
        base: &base,
        span: name.span,
    }
    .check()?;
    // Each copy of a generic method held otherwise gets an adapter of its own (GEN-16).
    if fit == super::overriding::Fit::Adapted && !base_parameters.is_empty() {
        return Ok(CheckedOverride {
            adapted: None,
            solved: None,
            per_copy: true,
        });
    }
    if fit == super::overriding::Fit::Adapted && (static_own || static_base) {
        return Err(Box::new(
            Diagnostic::new(
                DiagnosticCode::error(201),
                name.span,
                format!(
                    "a static method that overrides `{base_class}.{}`, or is overridden, with a \
                     parameter or result held otherwise is planned for TyPy 0.14 (CLS-35)",
                    name.name
                ),
            )
            .with_rule(RuleId::CLS_35),
        ));
    }
    Ok(CheckedOverride {
        adapted: (fit == super::overriding::Fit::Adapted).then_some(base_id),
        solved,
        per_copy: false,
    })
}

/// Returns the signature of a base method as the class reaches it through the copies of
/// generic classes `through`, the copy nearest the method first (ADR-0040).
fn seen_through(
    classes: Classes<'_>,
    base: &FunctionSignature,
    through: &[ClassId],
) -> FunctionSignature {
    let mut base = base.clone();
    for copy in through.iter().rev() {
        base = FunctionSignature {
            parameters: base
                .parameters
                .iter()
                .map(|parameter| SignatureParameter {
                    ty: classes.as_member_of(*copy, &parameter.ty),
                    ..parameter.clone()
                })
                .collect(),
            returns: classes.as_member_of(*copy, &base.returns),
        };
    }
    base
}

/// Returns, for a generic method that overrides one without type parameters, the types the
/// base method's signature gives its own, which a call through the base takes; `None` for
/// any other method (GEN-16).
fn solved_override(
    info: &ClassInfo,
    method: &Definition<'_>,
    base: &FunctionSignature,
    (name, base_class): (&Identifier, &str),
    base_parameters: &[crate::generic::TypeParameter],
) -> Result<Option<Vec<Type>>, Box<Diagnostic>> {
    if method.type_parameters.is_empty() || !base_parameters.is_empty() {
        return Ok(None);
    }
    solved_by_base(method, base).map(Some).map_err(|()| {
        Box::new(
            Diagnostic::new(
                DiagnosticCode::error(404),
                name.span,
                format!(
                    "`{}.{}` overrides `{base_class}.{}`, whose signature gives each of its \
                     type parameters a type, and this one gives some none",
                    info.name, name.name, name.name
                ),
            )
            .with_rule(RuleId::GEN_16),
        )
    })
}

/// What checking a method against the one it overrides found: the base method a call through
/// the base reaches the override by through an adapter, and for a generic method over one
/// without type parameters, the types the base gives them (CLS-04, GEN-16).
struct CheckedOverride {
    adapted: Option<FunctionId>,
    solved: Option<Vec<Type>>,
    /// A method fitted to each copy of the generic one it overrides when the copy is made.
    per_copy: bool,
}

/// Returns the types the signature of `base` gives the type parameters of `method`, which
/// overrides it, or an error when it gives one none (GEN-16).
fn solved_by_base(method: &Definition<'_>, base: &FunctionSignature) -> Result<Vec<Type>, ()> {
    let owner = method
        .type_parameters
        .first()
        .map_or(method.span, |first| first.owner);
    let mut solved = vec![None; method.type_parameters.len()];
    for (own, given) in method
        .signature
        .parameters
        .iter()
        .zip(&base.parameters)
        .skip(1)
    {
        crate::generic::infer(&own.ty, &given.ty, owner, &mut solved);
    }
    crate::generic::infer(&method.signature.returns, &base.returns, owner, &mut solved);
    solved.into_iter().collect::<Option<Vec<Type>>>().ok_or(())
}

/// The special methods an operator, a subscript or `in` calls with a value, whose type
/// parameters that value may give (GEN-16).
const OPERAND_METHODS: [&str; 46] = [
    "__eq__",
    "__ne__",
    "__lt__",
    "__le__",
    "__gt__",
    "__ge__",
    "__add__",
    "__radd__",
    "__sub__",
    "__rsub__",
    "__mul__",
    "__rmul__",
    "__matmul__",
    "__rmatmul__",
    "__truediv__",
    "__rtruediv__",
    "__floordiv__",
    "__rfloordiv__",
    "__mod__",
    "__rmod__",
    "__pow__",
    "__rpow__",
    "__lshift__",
    "__rlshift__",
    "__rshift__",
    "__rrshift__",
    "__and__",
    "__rand__",
    "__or__",
    "__ror__",
    "__xor__",
    "__rxor__",
    "__iadd__",
    "__isub__",
    "__imul__",
    "__imatmul__",
    "__itruediv__",
    "__ifloordiv__",
    "__imod__",
    "__ipow__",
    "__ilshift__",
    "__irshift__",
    "__iand__",
    "__ior__",
    "__ixor__",
    "__getitem__",
];

/// Returns the type parameters of the special method `name` that the types of the values an
/// operator, a subscript or `in` passes it name, which each call gives; none for a method
/// called with no value.
fn given_by_operands(name: &str, method: &Definition<'_>) -> Vec<crate::generic::TypeParameter> {
    let called_with_values = OPERAND_METHODS.contains(&name)
        || matches!(name, "__setitem__" | "__delitem__" | "__contains__");
    if !called_with_values {
        return Vec::new();
    }
    let mut given = Vec::new();
    for parameter in method.signature.parameters.iter().skip(1) {
        parameter.ty.visit(&mut |each| {
            if let Type::Parameter(named) = each
                && method.type_parameters.contains(named)
                && !given.contains(named.as_ref())
            {
                given.push(named.as_ref().clone());
            }
        });
    }
    given
}

/// Returns the report of a type parameter `missing` of the method `name` that no value a call
/// passes gives and that has no default (GEN-16).
fn no_default(name: &Identifier, missing: &str) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::error(404),
        name.span,
        format!(
            "no value a call of `{}` passes gives its type parameter `{missing}`, so it takes \
             its default, and it has none",
            name.name
        ),
    )
    .with_rule(RuleId::GEN_16)
    .with_help(format!(
        "give it a default, `def {}[{missing} = object]`, which Python 3.13 and later accept",
        name.name
    ))
}

/// Gives each type parameter of `method` its default, the method then having none; one
/// without a default is reported and stands for an error (GEN-16).
fn take_defaults(method: &mut Definition<'_>, name: &Identifier, diagnostics: &mut Diagnostics) {
    let parameters = std::mem::take(&mut method.type_parameters);
    let solved = crate::generic::with_defaults(&parameters, vec![None; parameters.len()]);
    if let Some((missing, _)) = parameters
        .iter()
        .zip(&solved)
        .find(|(_, solution)| solution.is_none())
    {
        diagnostics.push(no_default(name, &missing.name));
    }
    let arguments: Vec<Type> = solved
        .into_iter()
        .map(|solution| solution.unwrap_or(Type::Error))
        .collect();
    let owner = parameters.first().map_or(method.span, |first| first.owner);
    method.signature = substituted_signature(&method.signature, owner, &arguments);
    method.type_arguments.extend(
        parameters
            .iter()
            .map(|parameter| parameter.name.clone())
            .zip(arguments),
    );
}

/// Returns the signature of a generic method with its type parameters given `arguments`.
fn instantiated_signature(method: &Definition<'_>, arguments: &[Type]) -> FunctionSignature {
    let owner = method
        .type_parameters
        .first()
        .map_or(method.span, |first| first.owner);
    substituted_signature(&method.signature, owner, arguments)
}

/// Returns `signature` with each type parameter of `owner` given its argument.
fn substituted_signature(
    signature: &FunctionSignature,
    owner: Span,
    arguments: &[Type],
) -> FunctionSignature {
    FunctionSignature {
        parameters: signature
            .parameters
            .iter()
            .map(|parameter| SignatureParameter {
                ty: parameter.ty.substituted(owner, arguments),
                ..parameter.clone()
            })
            .collect(),
        returns: signature.returns.substituted(owner, arguments),
    }
}

/// Returns `signature` with each of the method's own type parameters, `own`, named as the
/// parameter at its position in `base`, so it compares with the method it overrides (GEN-09).
fn as_parameters_of(
    signature: &FunctionSignature,
    own: &[crate::generic::TypeParameter],
    base: &[crate::generic::TypeParameter],
) -> FunctionSignature {
    let Some(owner) = own.first().map(|parameter| parameter.owner) else {
        return signature.clone();
    };
    let named: Vec<Type> = base.iter().cloned().map(Type::parameter).collect();
    FunctionSignature {
        parameters: signature
            .parameters
            .iter()
            .map(|parameter| SignatureParameter {
                ty: parameter.ty.substituted(owner, &named),
                ..parameter.clone()
            })
            .collect(),
        returns: signature.returns.substituted(owner, &named),
    }
}

/// Returns true when the nearest class from `base` up that defines `name` defines it as a
/// static method.
fn nearest_is_static(classes: Classes<'_>, base: Option<ClassId>, name: &str) -> bool {
    std::iter::successors(base.and_then(|class| classes.get(class)), |info| {
        info.base.and_then(|class| classes.get(class))
    })
    .find(|info| info.method(name).is_some())
    .is_some_and(|info| info.static_methods.iter().any(|each| each == name))
}

/// Returns the method `name` of `base` or of the nearest class it derives from that defines
/// it, with that class's name and the copies of generic classes the search went through,
/// nearest first.
fn inherited_method<'infos>(
    classes: Classes<'infos>,
    base: Option<ClassId>,
    name: &str,
) -> Option<(FunctionId, &'infos str, Vec<ClassId>)> {
    let mut current = base;
    let mut through = Vec::new();
    while let Some(class) = current {
        let info = classes.get(class)?;
        if classes.arguments(class).is_some() {
            through.push(class);
        }
        if let Some(method) = info.method(name) {
            return Some((method, &info.name, through));
        }
        current = info.base;
    }
    None
}

/// Reports a name a class gives two meanings: a class variable that is also an attribute or a
/// method, or an attribute that is also a method.
fn report_name_conflicts(info: &ClassInfo, span: Span, diagnostics: &mut Diagnostics) {
    for name in &info.class_variables {
        if info.attribute(name).is_some() || info.method(name).is_some() {
            diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(202),
                    span,
                    format!(
                        "`{}.{name}` is a class variable and also an attribute or a method",
                        info.name
                    ),
                )
                .with_rule(RuleId::STD_04),
            );
        }
    }
    for (name, _) in &info.methods {
        if info.attribute(name).is_some() {
            diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(202),
                    span,
                    format!("`{}.{name}` is both an attribute and a method", info.name),
                )
                .with_rule(RuleId::STD_04),
            );
        }
    }
}

/// Declares what an annotation or an assignment in a class body names: an attribute, with
/// or without a default, or a class variable (CLS-01, CLS-11, ADR-0024).
fn class_body_name(
    statement: &Stmt,
    (info, instance): (&mut ClassInfo, &Type),
    scope: &AnnotationScope<'_>,
    names: &crate::check::ImportedNames,
    diagnostics: &mut Diagnostics,
) {
    let protocol = is_protocol_class(instance);
    let with_self = body_parameters(scope.parameters, instance);
    let scope = &AnnotationScope {
        parameters: &with_self,
        ..*scope
    };
    match statement {
        Stmt::AnnAssign {
            target: Expr::Name { id, span },
            annotation,
            value,
            ..
        } => {
            // A `Final` the class body gives a value is a class variable, as PEP 591 has it.
            let class_var =
                super::annotation::class_var_type(annotation, &names.names, &names.standard)
                    .is_some()
                    || super::annotation::final_type(annotation, &names.names, &names.standard)
                        .is_some();
            // A refused value leaves the attribute declared with its default, so its uses are
            // still checked; the program is not compiled.
            let refused = value.as_ref().is_some_and(|value| {
                refuse_shared_parameter(
                    (id, annotation, value),
                    class_var,
                    info,
                    scope,
                    diagnostics,
                )
            });
            if class_var && value.is_some() {
                if !refused {
                    info.class_variables.push(id.clone());
                }
                return;
            }
            // `ClassVar[T]` without a value is a class variable the module assigns after the
            // class statement, as CPython's `date.min = date(1, 1, 1)` is (CLS-51).
            if !protocol
                && value.is_none()
                && let Some(super::annotation::ClassVarAnnotation::Typed(_)) =
                    super::annotation::class_var_type(annotation, &names.names, &names.standard)
            {
                info.class_variables.push(id.clone());
                return;
            }
            // A protocol's class variable without a value says what a class that satisfies
            // the protocol holds (GEN-17).
            if protocol
                && let Some(super::annotation::ClassVarAnnotation::Typed(inner)) =
                    super::annotation::class_var_type(annotation, &names.names, &names.standard)
            {
                let ty = annotation_type(inner, scope, diagnostics);
                info.class_variable_members.push((id.clone(), ty));
                return;
            }
            let ty = annotation_type(annotation, scope, diagnostics);
            declare(info, id, Some(ty), *span, diagnostics);
            if value.is_some() {
                default_value(info, id);
            }
        }
        Stmt::Assign { targets, value, .. } => {
            if let [Expr::Name { id, .. }] = targets.as_slice() {
                if id == "__match_args__" {
                    info.match_args = Some(match_arg_names(value));
                }
                info.class_variables.push(id.clone());
            }
        }
        // A class's alias is a class variable that holds an alias object (TYP-18).
        Stmt::TypeAlias { name, .. } => info.class_variables.push(name.name.clone()),
        _ => {}
    }
}

/// Reports a value a generic class's body gives whose annotation names a type parameter of
/// the class and that no copy may share: a class variable, which PEP 526 gives no type
/// parameter, or a default other than a constant of the declared type. One value is shared
/// by every copy, as CPython shares it, held as an `object` that each copy's instances read
/// as their own type (GEN-11, ADR-0132). Returns true when it reports one.
fn refuse_shared_parameter(
    (id, annotation, value): (&str, &Expr, &Expr),
    class_var: bool,
    info: &ClassInfo,
    scope: &AnnotationScope<'_>,
    diagnostics: &mut Diagnostics,
) -> bool {
    let Some(parameter) = scope
        .parameters
        .keys()
        .find(|name| super::generic_class::annotation_names(annotation, &[name]))
    else {
        return false;
    };
    let message = if class_var {
        format!(
            "a class variable of `{}` names no type parameter of its class, as PEP 526 has it, \
             and this one names `{parameter}`",
            info.name
        )
    } else if let Some(constant) = super::definition::constant_of(value) {
        let declared = annotation_type(annotation, scope, &mut Diagnostics::new());
        if constant.ty().is_assignable_to(&declared) {
            return false;
        }
        format!(
            "`{id}` is declared as {declared}, and its default is {}",
            constant.ty().with_article()
        )
    } else {
        format!(
            "the default of `{id}` in the generic class `{}` is shared by every copy, so it is a \
             constant, such as `None`",
            info.name
        )
    };
    diagnostics.push(
        Diagnostic::new(DiagnosticCode::error(408), value.span(), message)
            .with_rule(RuleId::GEN_11)
            .with_help(format!(
                "declare `{id}` without a value and assign it in `__init__`"
            )),
    );
    true
}

/// Returns the names a `__match_args__` tuple of `str` literals holds, or where a value of
/// another form is.
fn match_arg_names(value: &Expr) -> Result<Vec<String>, Span> {
    let Expr::Tuple { elements, .. } = value else {
        return Err(value.span());
    };
    elements
        .iter()
        .map(|element| match element {
            Expr::Constant {
                value: Constant::Str(name),
                ..
            } => Ok(name.clone()),
            other => Err(other.span()),
        })
        .collect()
}

/// Notes that the class body gives the attribute `name` a default, which an instance, and
/// an exception once the runtime makes it, holds before `__init__` runs (ADR-0024).
fn default_value(info: &mut ClassInfo, name: &str) {
    // A subclass may give an inherited attribute a default of its own, which its instances
    // hold in place of the base's.
    if let Some(index) = info.attribute(name) {
        info.defaults.push(index);
    }
}

/// Declares an attribute in the class body; a second declaration is an error.
fn declare(
    info: &mut ClassInfo,
    name: &str,
    ty: Option<Type>,
    span: Span,
    diagnostics: &mut Diagnostics,
) {
    if let Some(index) = info.attribute(name).filter(|index| *index < info.inherited) {
        // A subclass may declare an attribute of its base again with the same type, so code
        // that knows only the base reads it at the same place with the same type (ADR-0021).
        let base = info.attributes[index].ty.clone();
        if base.as_ref() == ty.as_ref() {
            return;
        }
        let message = match base {
            Some(base) => format!(
                "`{}.{name}` is declared as {}, but its base declares it as {base}",
                info.name,
                ty.map_or_else(|| "something else".to_owned(), |ty| ty.to_string()),
            ),
            None => format!(
                "`{}.{name}` is declared again, but its base assigns it without declaring it",
                info.name
            ),
        };
        let diagnostic =
            Diagnostic::new(DiagnosticCode::error(202), span, message).with_rule(RuleId::CLS_04);
        diagnostics.push(if info.attributes[index].ty.is_none() {
            diagnostic.with_help(format!("declare `{name}` in the body of the base class"))
        } else {
            diagnostic
        });
        return;
    }
    if info.attribute(name).is_some() {
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(202),
                span,
                format!("`{}.{name}` is declared more than once", info.name),
            )
            .with_rule(RuleId::STD_04),
        );
        return;
    }
    info.attributes.push(AttributeInfo {
        name: name.to_owned(),
        ty,
    });
}

/// Checks the signature of a special method the runtime or a statement calls: `__str__`,
/// `__repr__`, `__exit__`, `__iter__`, `__next__` and `__enter__`.
fn check_special_method(method: &Definition<'_>, name: &Identifier, diagnostics: &mut Diagnostics) {
    match name.name.as_str() {
        "__str__" | "__repr__" => check_text_method(method, name, diagnostics),
        "__exit__" => check_exit(method, name, diagnostics),
        "__eq__" | "__ne__" | "__lt__" | "__le__" | "__gt__" | "__ge__" => {
            check_comparison(method, name, diagnostics);
        }
        "__len__" | "__bool__" | "__getitem__" | "__setitem__" | "__delitem__" | "__contains__" => {
            check_container_method(method, name, diagnostics);
        }
        "__neg__" | "__pos__" | "__invert__" | "__abs__"
            if method.signature.parameters.len() != 1 =>
        {
            diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(404),
                    name.span,
                    format!("`{}` takes only `self`", name.name),
                )
                .with_rule(RuleId::CLS_07),
            );
        }
        arithmetic if is_binary_method(arithmetic) && method.signature.parameters.len() != 2 => {
            diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(404),
                    name.span,
                    format!("`{}` takes `self` and the other operand", name.name),
                )
                .with_rule(RuleId::CLS_07),
            );
        }
        "__float__" | "__int__" | "__floor__" | "__ceil__" | "__trunc__" | "__round__"
        | "__format__" => check_number_method(method, name, diagnostics),
        "__copy__" | "__deepcopy__" => check_copy_method(method, name, diagnostics),
        "__fspath__"
            if method.signature.parameters.len() != 1
                || !matches!(
                    method.signature.returns,
                    Type::Str | Type::Bytes | Type::Parameter(_)
                ) =>
        {
            diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(404),
                    name.span,
                    "`__fspath__` takes only `self` and returns a str or a bytes",
                )
                .with_rule(RuleId::CLS_53),
            );
        }
        "__hash__"
            if method.signature.parameters.len() != 1
                || !method.signature.returns.matches(&Type::Int) =>
        {
            diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(404),
                    name.span,
                    "`__hash__` takes only `self` and returns an int",
                )
                .with_rule(RuleId::CLS_07),
            );
        }
        "__iter__" | "__next__" | "__enter__" if method.signature.parameters.len() != 1 => {
            diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::error(404),
                    name.span,
                    format!("`{}` takes only `self`", name.name),
                )
                .with_rule(RuleId::CST_08),
            );
        }
        _ => {}
    }
}

/// Checks the signature of a numeric conversion, a rounding method or `__format__`: `__float__`
/// returns a `float` and `__int__` an `int`, `__floor__`, `__ceil__` and `__trunc__` take only
/// `self`, `__round__` takes `self` and the number of digits `round()` may pass, and
/// `__format__` takes `self` and the specification and returns a `str` (CLS-50).
fn check_number_method(method: &Definition<'_>, name: &Identifier, diagnostics: &mut Diagnostics) {
    let signature = &method.signature;
    let count = signature.parameters.len();
    let (fits, written) = match name.name.as_str() {
        "__float__" => (
            count == 1 && signature.returns.matches(&Type::Float),
            "takes only `self` and returns a float",
        ),
        "__int__" => (
            count == 1 && signature.returns.matches(&Type::Int),
            "takes only `self` and returns an int",
        ),
        "__round__" => (
            (1..=2).contains(&count),
            "takes `self` and the number of digits `round` may pass",
        ),
        "__format__" => (
            count == 2
                && signature.parameters[1].ty.matches(&Type::Str)
                && signature.returns.matches(&Type::Str),
            "takes `self` and a format specification, a str, and returns a str",
        ),
        _ => (count == 1, "takes only `self`"),
    };
    if !fits {
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(404),
                name.span,
                format!("`{}` {written}", name.name),
            )
            .with_rule(RuleId::CLS_50),
        );
    }
}

/// Checks the signature of `__copy__` and `__deepcopy__`: each returns the class or `Self`,
/// since `copy.copy` and `copy.deepcopy` give a value of the type they were given, `__copy__`
/// takes only `self`, and `__deepcopy__` takes `self` and the memo, a `dict[int, Any]`, which
/// the runtime passes (LIB-33, ADR-0152).
fn check_copy_method(method: &Definition<'_>, name: &Identifier, diagnostics: &mut Diagnostics) {
    let signature = &method.signature;
    let own = match &signature.returns {
        Type::SelfType(_) => true,
        Type::Instance(instance) => {
            Some(instance.id) == method.class
                || instance
                    .generic
                    .as_ref()
                    .is_some_and(|(generic, _)| Some(*generic) == method.class)
        }
        _ => false,
    };
    // The memo holds its values as objects, as a `dict[int, object]` holds them too.
    let memo = |ty: &Type| {
        matches!(ty, Type::Dict(key, value)
            if **key == Type::Int && matches!(**value, Type::Any | Type::Object))
    };
    let (fits, written) = if name.name == "__copy__" {
        (
            own && signature.parameters.len() == 1,
            "takes only `self` and returns the class or `Self`",
        )
    } else {
        (
            own && signature.parameters.len() == 2 && memo(&signature.parameters[1].ty),
            "takes `self` and the memo, a dict[int, Any], and returns the class or `Self`",
        )
    };
    if !fits {
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(404),
                name.span,
                format!("`{}` {written}", name.name),
            )
            .with_rule(RuleId::LIB_33),
        );
    }
}

/// Returns true for the methods of the binary arithmetic and bitwise operators and their
/// reflected forms, such as `__add__` and `__radd__` (CLS-07).
pub(super) fn is_binary_method(name: &str) -> bool {
    let Some(bare) = name
        .strip_prefix("__")
        .and_then(|rest| rest.strip_suffix("__"))
    else {
        return false;
    };
    // A reflected method and an in-place one take the operands a binary one does (CLS-20).
    let bare = bare
        .strip_prefix('r')
        .or_else(|| bare.strip_prefix('i'))
        .filter(|rest| BINARY.contains(rest))
        .unwrap_or(bare);
    BINARY.contains(&bare)
}

/// The binary operators' method names without their underscores.
const BINARY: [&str; 14] = [
    "add", "sub", "mul", "matmul", "truediv", "floordiv", "mod", "pow", "lshift", "rshift", "and",
    "or", "xor", "divmod",
];

/// Checks a container method's signature: `__len__` returns an `int` and `__bool__` and
/// `__contains__` a `bool`, `__setitem__` and `__delitem__` return `None`, and each takes
/// `self` and the values its operation passes (CLS-07).
fn check_container_method(
    method: &Definition<'_>,
    name: &Identifier,
    diagnostics: &mut Diagnostics,
) {
    let signature = &method.signature;
    let (parameters, returns, written) = match name.name.as_str() {
        "__len__" => (1, Some(Type::Int), "takes only `self` and returns an int"),
        "__bool__" => (1, Some(Type::Bool), "takes only `self` and returns a bool"),
        "__contains__" => (
            2,
            Some(Type::Bool),
            "takes `self` and an item, and returns a bool",
        ),
        "__getitem__" => (2, None, "takes `self` and a key"),
        "__setitem__" => (
            3,
            Some(Type::NoneType),
            "takes `self`, a key and a value, and returns `None`",
        ),
        _ => (
            2,
            Some(Type::NoneType),
            "takes `self` and a key, and returns `None`",
        ),
    };
    let fits = signature.parameters.len() == parameters
        && returns.is_none_or(|returns| signature.returns.matches(&returns));
    if !fits {
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(404),
                name.span,
                format!("`{}` {written}", name.name),
            )
            .with_rule(RuleId::CLS_07),
        );
    }
}

/// A comparison method takes `self` and one more value, of a type that accepts every instance
/// of its class, so a comparison inside a container always calls it with one, and returns a
/// `bool` (CLS-07, ADR-0026).
fn check_comparison(method: &Definition<'_>, name: &Identifier, diagnostics: &mut Diagnostics) {
    let signature = &method.signature;
    let fits = signature.parameters.len() == 2
        && takes_value(&signature.parameters[1].ty, &signature.parameters[0].ty)
        && signature.returns.implemented().matches(&Type::Bool);
    if !fits {
        let class = signature
            .parameters
            .first()
            .map(|parameter| parameter.ty.clone());
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(404),
                name.span,
                format!(
                    "`{}` takes `self` and a value its class's instances are, and returns a bool",
                    name.name
                ),
            )
            .with_rule(RuleId::CLS_07)
            .with_help(class.map_or_else(String::new, |class| {
                format!(
                    "write `def {}(self, other: \"{class}\") -> bool:`",
                    name.name
                )
            })),
        );
    }
}

/// Returns true when a parameter of type `declared` takes a value of type `value`: a type
/// parameter takes one its bound or a constraint takes, and any value when it has neither,
/// since each call gives it the value's type (GEN-16).
fn takes_value(declared: &Type, value: &Type) -> bool {
    match declared {
        Type::Parameter(parameter) if parameter.constraints.is_empty() => parameter
            .bound
            .as_ref()
            .is_none_or(|bound| value.is_assignable_to(bound)),
        Type::Parameter(parameter) => parameter
            .constraints
            .iter()
            .any(|constraint| value.is_assignable_to(constraint)),
        _ => value.is_assignable_to(declared),
    }
}

/// `__str__` and `__repr__` take only the instance and return a `str`, as CPython requires
/// (CLS-08).
fn check_text_method(method: &Definition<'_>, name: &Identifier, diagnostics: &mut Diagnostics) {
    let signature = &method.signature;
    if signature.parameters.len() != 1 || !signature.returns.matches(&Type::Str) {
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(404),
                name.span,
                format!("`{}` takes only `self` and returns a str", name.name),
            )
            .with_rule(RuleId::CLS_08),
        );
    }
}

/// `__exit__` takes `self` and the three parameters of CST-10, which accept the types CPython
/// passes, and returns `None`, a `bool` or `bool | None`, a true value suppressing the
/// exception (CST-05).
fn check_exit(method: &Definition<'_>, name: &Identifier, diagnostics: &mut Diagnostics) {
    let signature = &method.signature;
    let parameters_fit = signature.parameters.len() == 4
        && signature.parameters[1..]
            .iter()
            .enumerate()
            .all(|(index, parameter)| {
                super::definition::exit_parameter(index + 1).is_assignable_to(&parameter.ty)
            });
    let returns_fit = matches!(signature.returns, Type::NoneType | Type::Bool | Type::Error)
        || signature.returns == Type::optional(Type::Bool);
    if !parameters_fit || !returns_fit {
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(404),
                name.span,
                "`__exit__` takes `self`, the class of the exception, the exception and its \
                 traceback, and returns `None` or a `bool`",
            )
            .with_rule(RuleId::CST_05),
        );
    }
}

/// Reports a special method a class may not define yet, naming the release that plans it
/// (ADR-0161), or a release after 1.0 for one no requirement plans yet.
fn planned_method(name: &Identifier) -> Diagnostic {
    let planned = match name.name.as_str() {
        "__del__" => Some(("1.0", RuleId::CLS_56)),
        "__call__" | "__index__" | "__reversed__" | "__bytes__" | "__complex__"
        | "__length_hint__" | "__init_subclass__" | "__set_name__" | "__class_getitem__" => {
            Some(("1.0", RuleId::CLS_57))
        }
        "__get__" | "__set__" | "__delete__" => Some(("1.0", RuleId::CLS_60)),
        "__aenter__" | "__aexit__" | "__aiter__" | "__anext__" | "__await__" => {
            Some(("1.1", RuleId::FUN_21))
        }
        "__getattr__" | "__getattribute__" | "__setattr__" | "__delattr__" => {
            Some(("2.0", RuleId::CLS_61))
        }
        "__new__" | "__prepare__" | "__instancecheck__" | "__subclasscheck__"
        | "__mro_entries__" => Some(("2.0", RuleId::CLS_63)),
        _ => None,
    };
    let Some((release, rule)) = planned else {
        return Diagnostic::new(
            DiagnosticCode::error(201),
            name.span,
            format!(
                "the special method `{}` is planned for a release after TyPy 1.0 (CLS-07)",
                name.name
            ),
        )
        .with_rule(RuleId::CLS_07);
    };
    Diagnostic::new(
        DiagnosticCode::error(201),
        name.span,
        format!(
            "the special method `{}` is planned for TyPy {release} ({rule})",
            name.name
        ),
    )
    .with_rule(rule)
}

/// Returns the attributes `__init__` assigns on its first parameter, in source order, at any
/// depth of its blocks; an augmented assignment reads the attribute first, so it assigns none.
fn initialized_attributes(parts: &FunctionParts<'_>) -> Vec<String> {
    fn assigned(target: &Expr, instance: &str, found: &mut Vec<String>) {
        match target {
            Expr::Attribute {
                value, attribute, ..
            } if matches!(value.as_ref(), Expr::Name { id, .. } if id == instance) => {
                if !found.contains(&attribute.name) {
                    found.push(attribute.name.clone());
                }
            }
            Expr::Tuple { elements, .. } | Expr::List { elements, .. } => {
                for element in elements {
                    assigned(element, instance, found);
                }
            }
            Expr::Starred { value, .. } => assigned(value, instance, found),
            _ => {}
        }
    }
    fn statements(body: &[Stmt], instance: &str, found: &mut Vec<String>) {
        for statement in body {
            match statement {
                Stmt::Assign { targets, .. } => {
                    for each in targets {
                        assigned(each, instance, found);
                    }
                }
                // An annotation without a value assigns nothing.
                Stmt::AnnAssign {
                    target: each,
                    value: Some(_),
                    ..
                } => assigned(each, instance, found),
                Stmt::For {
                    target: each,
                    body,
                    orelse,
                    ..
                } => {
                    assigned(each, instance, found);
                    statements(body, instance, found);
                    statements(orelse, instance, found);
                }
                Stmt::While { body, orelse, .. } | Stmt::If { body, orelse, .. } => {
                    statements(body, instance, found);
                    statements(orelse, instance, found);
                }
                Stmt::Match { cases, .. } => {
                    for case in cases {
                        statements(&case.body, instance, found);
                    }
                }
                Stmt::Try { .. } => {
                    for block in statement.try_blocks() {
                        statements(block, instance, found);
                    }
                }
                Stmt::With { body, .. } => statements(body, instance, found),
                _ => {}
            }
        }
    }
    let mut found = Vec::new();
    if let Some(instance) = parts.parameters.first() {
        statements(parts.body, &instance.name.name, &mut found);
    }
    found
}

/// A value a class body gives a name: a class variable, or the default of an instance
/// attribute, with the assignment that gives it, to the module variable `Class.name` that
/// holds it, which runs where the `class` statement runs (CLS-11, ADR-0024).
pub(crate) struct ClassValue {
    pub(crate) name: String,
    pub(crate) assignment: Stmt,
}

/// Returns the name of the module variable that holds a class's value `name`.
pub(crate) fn class_value_variable(class: &str, name: &str) -> String {
    format!("{class}.{name}")
}

/// Returns the class value of the alias `alias` a `type` statement of `class` defines: the
/// module variable `Class.alias` that holds the alias object (TYP-18).
fn alias_class_value(class: &str, alias: &Identifier, span: Span) -> ClassValue {
    ClassValue {
        name: alias.name.clone(),
        assignment: Stmt::Assign {
            targets: vec![Expr::Name {
                id: class_value_variable(class, &alias.name),
                span: alias.span,
            }],
            value: Expr::Name {
                id: class_alias_variable(class, &alias.name),
                span: alias.span,
            },
            span,
        },
    }
}

/// Returns the class value of `statement`, `name: ClassVar[T]` without a value in the body of
/// `class`: the declaration of the module variable `Class.name` of type `T`, which the module
/// assigns after the class statement (CLS-51). `None` for any other declaration.
fn declared_class_value(
    statement: &Stmt,
    class: &str,
    (names, standard): (
        &BTreeMap<String, super::annotation::AnnotationName>,
        &BTreeMap<String, String>,
    ),
) -> Option<ClassValue> {
    let Stmt::AnnAssign {
        target: Expr::Name { id, span },
        annotation,
        simple,
        span: whole,
        ..
    } = statement
    else {
        return None;
    };
    let Some(super::annotation::ClassVarAnnotation::Typed(inner)) =
        super::annotation::class_var_type(annotation, names, standard)
    else {
        return None;
    };
    Some(ClassValue {
        name: id.clone(),
        assignment: Stmt::AnnAssign {
            target: Expr::Name {
                id: class_value_variable(class, id),
                span: *span,
            },
            annotation: inner.clone(),
            value: None,
            simple: *simple,
            span: *whole,
        },
    })
}

/// Returns the hidden name a class value reads the alias its class's `type` statement
/// defines by, such as `<type alias Holder.Inner>` (TYP-18).
fn class_alias_variable(class: &str, name: &str) -> String {
    format!("<type alias {class}.{name}>")
}

/// Returns the qualified name of the class's alias the hidden name `id` reads, when it is one.
pub(crate) fn class_alias_name(id: &str) -> Option<&str> {
    id.strip_prefix("<type alias ")?.strip_suffix('>')
}

/// Returns the values a class body gives, in source order: `name = value`, and
/// `name: ClassVar[T] = value`, for a class variable, and `name: T = value` for the default
/// of an instance attribute.
pub(crate) fn class_values(
    (class, parameters): (&str, &[typy_source::syntax::TypeParameter]),
    body: &[Stmt],
    names: &BTreeMap<String, super::annotation::AnnotationName>,
    standard: &BTreeMap<String, String>,
) -> Vec<ClassValue> {
    let renamed = |id: &str, span: Span| Expr::Name {
        id: class_value_variable(class, id),
        span,
    };
    let parameters: Vec<&str> = parameters
        .iter()
        .map(|parameter| parameter.name.name.as_str())
        .collect();
    // The class variables the statements so far gave a value, by name, each with the hidden
    // variable that holds it.
    let mut earlier: BTreeMap<String, String> = BTreeMap::new();
    body.iter()
        .filter_map(|statement| match statement {
            Stmt::AnnAssign { value: None, .. } => {
                declared_class_value(statement, class, (names, standard))
            }
            // A default whose type names a type parameter of the class is one `object` every
            // copy shares, which each copy reads as its own type (GEN-11, ADR-0132).
            Stmt::AnnAssign {
                target: Expr::Name { id, span },
                annotation,
                value: Some(value),
                simple,
                span: whole,
            } if super::generic_class::annotation_names(annotation, &parameters) => {
                // Any other value is refused where the class is read.
                super::definition::constant_of(value)?;
                Some(ClassValue {
                    name: id.clone(),
                    assignment: Stmt::AnnAssign {
                        target: renamed(id, *span),
                        annotation: Expr::Name {
                            id: "object".to_owned(),
                            span: annotation.span(),
                        },
                        value: Some(value.clone()),
                        simple: *simple,
                        span: *whole,
                    },
                })
            }
            Stmt::AnnAssign {
                target: Expr::Name { id, span },
                annotation,
                value: Some(value),
                simple,
                span: whole,
            } => {
                let target = renamed(id, *span);
                let assignment =
                    match super::annotation::class_var_type(annotation, names, standard) {
                        Some(super::annotation::ClassVarAnnotation::Typed(inner)) => {
                            Stmt::AnnAssign {
                                target,
                                annotation: inner.clone(),
                                value: Some(value.clone()),
                                simple: *simple,
                                span: *whole,
                            }
                        }
                        Some(super::annotation::ClassVarAnnotation::Bare) => Stmt::Assign {
                            targets: vec![target],
                            value: value.clone(),
                            span: *whole,
                        },
                        // The default of an attribute declared with `Self` is held as a
                        // value of the class itself (TYP-36).
                        None => Stmt::AnnAssign {
                            target,
                            annotation: super::annotation::self_as_class(
                                annotation, class, names, standard,
                            ),
                            value: Some(value.clone()),
                            simple: *simple,
                            span: *whole,
                        },
                    };
                Some(ClassValue {
                    name: id.clone(),
                    assignment,
                })
            }
            // A class's alias is a class value of its own, an alias object (TYP-18).
            Stmt::TypeAlias {
                name: alias, span, ..
            } => Some(alias_class_value(class, alias, *span)),
            Stmt::Assign {
                targets,
                value,
                span,
            } => match targets.as_slice() {
                [Expr::Name { id, span: at }] => Some(ClassValue {
                    name: id.clone(),
                    assignment: Stmt::Assign {
                        targets: vec![renamed(id, *at)],
                        value: value.clone(),
                        span: *span,
                    },
                }),
                _ => None,
            },
            _ => None,
        })
        .map(|mut value| {
            read_earlier_values(&mut value, &mut earlier);
            value
        })
        .collect()
}

/// Rewrites the names of class variables given before it that the class value `value` reads,
/// then records the variable it assigns for the statements after it (CLS-11).
fn read_earlier_values(value: &mut ClassValue, earlier: &mut BTreeMap<String, String>) {
    let (target, read) = match &mut value.assignment {
        Stmt::Assign { targets, value, .. } => (targets.first(), Some(value)),
        Stmt::AnnAssign { target, value, .. } => (Some(&*target), value.as_mut()),
        _ => return,
    };
    let hidden = match target {
        Some(Expr::Name { id, .. }) => id.clone(),
        _ => return,
    };
    if let Some(read) = read {
        super::class_names::read_class_names(read, earlier);
    }
    earlier.insert(value.name.clone(), hidden);
}
