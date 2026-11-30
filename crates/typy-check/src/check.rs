//! Checks a project and builds its typed program (detailed design section 7.2).

mod abstract_class;
mod annotation;
pub(crate) mod builtin_iterators;
mod callable_annotation;
mod class;
mod class_names;
pub(crate) mod ctypes_declarations;
mod dataclass;
pub(crate) mod decorators;

pub(crate) use abstract_class::is_trivial_body;
pub(crate) use annotation::{unhashable, unhashable_key};
pub(crate) use protocol::protocols;
pub(crate) mod class_index;
mod definition;
mod definition_order;
mod generic_base;
mod generic_body;
mod generic_class;
mod generic_copies;
#[cfg(test)]
mod generic_tests;
mod imported_name;
mod inference;
mod literal_annotation;
mod module_imports;
mod module_scope;
pub(crate) mod not_implemented;
pub(crate) mod overload_fit;
mod overloads;
pub(crate) mod overriding;
mod protocol;
mod spread_annotation;
pub(crate) mod subclass_variables;
pub(crate) mod type_alias;
mod typed_dict;
mod visit;
mod warn_place;
pub(crate) use visit::{nested_blocks, visit_expression, visit_statement};
pub(crate) use warn_place::{CALLER_PLACE_PARAMETER, constant_int, stacklevel};

use std::collections::{BTreeMap, BTreeSet};

use typy_diagnostics::{Diagnostics, SourceLookup};
use typy_source::syntax::Stmt;
use typy_source::{Module, Project};

pub(crate) use annotation::{
    ANNOTATION_MODULES, AnnotationName, AnnotationScope, Origin, annotation_name, annotation_type,
    standard_name,
};

/// The names a module's imports give its annotations: each module's classes by the name
/// bound to it, and the names of `typing`, `collections.abc` and `types` (TYP-15).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ImportedNames {
    pub(crate) modules: BTreeMap<String, BTreeMap<String, ClassId>>,
    /// For each name bound to a module of the program, that module's type aliases (SMT-10).
    pub(crate) module_aliases: BTreeMap<String, AliasTable>,
    /// The type aliases of other modules imported by name (SMT-12).
    pub(crate) aliases: AliasTable,
    pub(crate) names: BTreeMap<String, AnnotationName>,
    pub(crate) standard: BTreeMap<String, String>,
    /// The `ctypes` structure classes the module binds, which annotations name (FFI-10).
    pub(crate) structures: BTreeMap<String, crate::ctypes::CData>,
}
pub(crate) use annotation::{AliasTable, ClassVarAnnotation, ExportedAlias, final_type};
pub(crate) use class::{ClassInfo, Frozen, class_alias_name, class_value_variable, class_values};
pub(crate) use definition::{
    Definition, FunctionParts, factory_call, function_definition, function_overload_signatures,
    missing_result, resolve_type_parameters,
};
pub(crate) use generic_body::combinations;

use crate::body::{BodyChecker, Program};
use crate::exception_arguments::Creations;
use crate::subset;
use crate::typed::{ClassId, FunctionId, TypedProgram};
use crate::types::Type;
use class::{BaseScope, KnownClasses, class_types, collect_classes, collect_members};
use definition::{FunctionScope, collect_functions};
use definition_order::check_calls_follow_definitions;
use module_scope::{check_module_names, module_variables};
pub(crate) use module_scope::{declared_globals, declared_nonlocals};

impl ImportedNames {
    /// Returns the names the module's imports give its annotations.
    fn of(program: &Program, imports: &module_imports::ModuleImports) -> Self {
        Self {
            modules: program.module_classes_of(&imports.modules),
            module_aliases: program.module_aliases_of(&imports.modules),
            aliases: imports.aliases.clone(),
            names: imports.annotations.clone(),
            standard: imports.standard.clone(),
            structures: imports.structures.clone(),
        }
    }
}

/// Resolves names, checks types and the subset rules, and builds the typed program.
#[derive(Clone, Copy, Debug, Default)]
pub struct TypeChecker;

impl TypeChecker {
    /// Returns the typed program with the warnings of checking it, or every diagnostic found; a
    /// program with errors is never returned (TYP-11).
    pub fn check(project: &Project) -> Result<TypedProgram, Diagnostics> {
        // The classes that satisfy each protocol, which the check notes, last as long as it
        // (ADR-0041).
        let _fits = crate::protocol_fits::FitsScope::new([]);
        let mut diagnostics = Diagnostics::new();
        // A dataclass gets its methods, and each annotation the types its aliases stand for,
        // before anything reads the module (CLS-05, SMT-10).
        let mut dataclasses = dataclass::Dataclasses::default();
        // The `ctypes` declarations do their work when the program is compiled, so they leave
        // each module once read (ADR-0047).
        let mut foreign = BTreeMap::new();
        let mut structures = Vec::new();
        let mut overloads = BTreeMap::new();
        let mut abstracts = BTreeMap::new();
        let expanded: Vec<(Module, BTreeMap<String, type_alias::Alias>)> = project
            .modules_in_order()
            .map(|module| {
                // `ABC` and `@abstractmethod` leave the module, and the checker keeps what
                // they mark (CLS-45).
                let (read, marks) = abstract_class::read(module, &mut diagnostics);
                let mut module =
                    dataclasses.expand(read.as_ref().unwrap_or(module), &mut diagnostics);
                abstracts.insert(module.name.as_str().to_owned(), marks);
                // The overloads of a function leave the module, and the checker reads their
                // signatures (TYP-29).
                let gathered = overloads::gather(&mut module.syntax.body, &mut diagnostics);
                overloads.insert(module.name.as_str().to_owned(), gathered);
                rewrite(&mut module.syntax.body);
                let aliases = type_alias::expand(&mut module.syntax.body, &mut diagnostics);
                let (name, package) = (module.name.as_str().to_owned(), module.package());
                let reading = ctypes_declarations::ReadModule {
                    name: &name,
                    package: package.as_ref(),
                };
                let declared = ctypes_declarations::read(
                    &reading,
                    &mut module.syntax.body,
                    &mut structures,
                    &mut diagnostics,
                );
                foreign.insert(name, declared);
                (module, aliases)
            })
            .collect();
        let (modules, aliases): (Vec<Module>, Vec<_>) = expanded.into_iter().unzip();
        for module in &modules {
            diagnostics.extend(subset::check(&module.syntax));
        }
        if diagnostics.has_errors() {
            return Err(diagnostics);
        }
        // From 3.14 CPython evaluates annotations only when they are read, so a signature may
        // name a class defined below it.
        let floor_defers = project.settings().python_floor.minor() >= 14;
        let checked = Checked {
            project,
            modules: &modules,
            aliases: &aliases,
            overloads: &overloads,
            abstracts: &abstracts,
            dataclasses: &dataclasses,
            foreign: &foreign,
            structures: &structures,
            floor_defers,
        };
        // A program that reads `args` as a value is checked again with the creations of
        // exceptions the check before found, until a check finds no new one (ADR-0034).
        let mut known: Option<Creations> = None;
        let mut checks = 1;
        let (program, diagnostics) = loop {
            let mut found = diagnostics.clone();
            let program = checked.run(known.as_ref(), &mut found);
            let Some(read) = program.first_arguments_read() else {
                break (program, found);
            };
            // An error found before the creations settle may come from a type of `args` that
            // lacked one, so only a settled check's errors are reported.
            let recorded = program.creations();
            if known.as_ref().is_some_and(|known| known.covers(&recorded)) {
                break (program, found);
            }
            if checks == MAXIMUM_CHECKS {
                if !found.has_errors() {
                    found.push(unsettled_arguments(read));
                }
                break (program, found);
            }
            match &mut known {
                Some(known) => known.extend(&recorded),
                None => known = Some(recorded),
            }
            checks += 1;
        };
        if diagnostics.has_errors() {
            return Err(diagnostics);
        }
        let mut program = program.finish(project.main_module().name.as_str());
        if project.settings().library {
            let exports = crate::exports::exports(project, &program);
            let version = crate::library_version::library_version(project);
            match (exports, version) {
                (Ok(exports), Ok(version)) => {
                    program.exports = Some(exports);
                    program.library_version = version;
                }
                (exports, version) => {
                    let mut found = exports.err().unwrap_or_default();
                    if let Err(diagnostic) = version {
                        found.push(*diagnostic);
                    }
                    return Err(found);
                }
            }
        }
        program.warnings = diagnostics;
        Ok(program)
    }
}

/// The checks a program that reads `args` as a value may take before the creations of its
/// exceptions settle; one more would only find an `args` held in the arguments of an
/// exception of a related class, whose type grows with each check (EXC-17).
const MAXIMUM_CHECKS: u32 = 8;

/// Returns the error for a program whose checks keep finding new types of arguments, read
/// as `args` at `read`.
fn unsettled_arguments(read: typy_diagnostics::Span) -> typy_diagnostics::Diagnostic {
    use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId};
    Diagnostic::new(
        DiagnosticCode::error(201),
        read,
        "`args` of an exception whose arguments hold the `args` of an exception of a \
         related class, a type without end, is planned for TyPy 1.0 (EXC-17)",
    )
    .with_rule(RuleId::EXC_17)
    .with_help("pass the items of `args` to the new exception, not `args` itself")
}

/// What each check of the modules reads: the modules in the order they are checked, with
/// their type aliases and dataclasses.
struct Checked<'project> {
    project: &'project Project,
    modules: &'project [Module],
    aliases: &'project [BTreeMap<String, type_alias::Alias>],
    /// The overloads of each module's functions and methods, by the module's name (TYP-29).
    overloads: &'project BTreeMap<String, overloads::Overloads>,
    /// What `ABC` and `@abstractmethod` mark in each module, by the module's name (CLS-45).
    abstracts: &'project BTreeMap<String, abstract_class::AbstractMarks>,
    dataclasses: &'project dataclass::Dataclasses,
    /// The `ctypes` declarations of each module, by its name.
    foreign: &'project BTreeMap<String, ctypes_declarations::ModuleDeclarations>,
    /// The program's `ctypes.Structure` subclasses, numbered in the order they are read.
    structures: &'project [std::sync::Arc<crate::ctypes::StructureClass>],
    floor_defers: bool,
}

impl Checked<'_> {
    /// Checks every module into a new program, with `args` typed by the creations of
    /// exceptions `known` records, or as errors in a first check, which knows none.
    fn run(&self, known: Option<&Creations>, diagnostics: &mut Diagnostics) -> Program {
        let project = self.project;
        let mut program = Program::empty();
        program
            .foreign
            .set_declarations(self.foreign.clone(), self.structures.to_vec());
        crate::protocol_fits::reset(&program.protocol_values.fits);
        crate::protocol_fits::reset_builtins(&program.protocol_values.builtin_types);
        crate::iterator_fits::reset(&program.protocol_values.iterations);
        program.set_floor(project.settings().python_floor.minor());
        program.set_sources(project);
        program.set_platform(project.settings().platform);
        program.set_known_creations(known.cloned());
        let mut assigned = BTreeSet::new();
        for module in self.modules {
            assigned.extend(module_imports::assigned_through_modules(
                &module.syntax.body,
            ));
        }
        program.set_project(
            project
                .modules()
                .map(|module| module.name.as_str().to_owned())
                .collect(),
            project
                .standard_modules()
                .map(|module| module.as_str().to_owned())
                .collect(),
            assigned,
        );
        // Each module is checked after the modules its module-level imports need.
        program.set_subclass_variables(subclass_variables::subclass_variables(self.modules));
        program.set_derived_classes(class_index::ClassIndex::of(self.modules).derived_from());
        program.giving_way = not_implemented::not_implemented_methods(self.modules);
        let mut deferred = Vec::new();
        let mut definitions = ModuleDefinitions::new();
        let mut copies = class::ClassMethodCopies::default();
        for (module, aliases) in self.modules.iter().zip(self.aliases) {
            let path = project.path(module.file).to_owned();
            let frozen = self
                .dataclasses
                .info
                .get(module.name.as_str())
                .cloned()
                .unwrap_or_default();
            copies.begin_module(module.name.as_str());
            // A library exports the functions its main module's `__all__` names (CLI-09).
            let exported =
                if project.settings().library && module.name == project.main_module().name {
                    inference::exported_names(&module.syntax.body)
                } else {
                    BTreeSet::new()
                };
            let stubs = self
                .overloads
                .get(module.name.as_str())
                .cloned()
                .unwrap_or_default();
            let marks = self
                .abstracts
                .get(module.name.as_str())
                .cloned()
                .unwrap_or_default();
            let gathered = Gathered {
                overloads: &stubs,
                dataclasses: &frozen,
                abstracts: &marks,
            };
            let (waiting, checked) = check_module(
                &mut program,
                (module, aliases, &mut copies, &exported, gathered),
                (&path, &definitions),
                // `from __future__ import annotations` defers one module's annotations as the
                // floor defers every module's (LIB-29).
                self.floor_defers || module.syntax.defers_annotations,
                diagnostics,
            );
            deferred.extend(waiting);
            definitions.insert(module.name.as_str().to_owned(), checked);
        }
        for bodies in deferred {
            bodies.check(&mut program, &definitions, diagnostics);
        }
        // Every class that satisfies a protocol is known now (ADR-0041).
        program.write_protocol_dispatchers();
        // Every copy of a generic class is known now (GEN-14).
        program.write_copy_views();
        program.write_protocol_method_values(diagnostics);
        // Every class is known now, and whether the program imports `warnings` (LIB-38).
        program.refuse_unmade_warnings(diagnostics);
        // Every function value is known now, and each one a call of an `Any` value may run
        // gets its boxed entry (ADR-0128).
        program.write_boxed_entries(diagnostics);
        // Every built-in type the program reads as a value is known now too (ADR-0129).
        program.write_call_dispatcher(diagnostics);
        program
    }
}

/// Bodies checked once every module is, in the names of `module`: the functions of a module
/// that import a module checked after it (MOD-13), and the copies of a class method of
/// `module` that classes of other modules inherit (ADR-0037).
struct Deferred<'tree> {
    module: String,
    bodies: Vec<(FunctionId, Definition<'tree>)>,
}

/// The definitions of each module checked, with the ID of the first, which the copies of a
/// module's generic functions are made from (GEN-03, GEN-07).
type ModuleDefinitions<'tree> = BTreeMap<String, (Vec<Definition<'tree>>, usize)>;

impl Deferred<'_> {
    /// Checks the bodies, then the copies of the module's generic functions they need.
    fn check(
        self,
        program: &mut Program,
        definitions: &ModuleDefinitions<'_>,
        diagnostics: &mut Diagnostics,
    ) {
        let Some(context) = program.context_of(&self.module) else {
            return;
        };
        let current = program.swap_module_context(context);
        for (id, definition) in &self.bodies {
            check_body(program, *id, definition, diagnostics);
        }
        if let Some((own, first_function)) = definitions.get(&self.module) {
            generic_copies::check(program, (own, *first_function), definitions, diagnostics);
        }
        program.swap_module_context(current);
    }
}

/// Returns the classes a module's annotations and calls name: those it imports by name, then
/// its own.
fn class_table(
    imports: &module_imports::ModuleImports,
    classes: &[class::ClassStatement<'_>],
) -> BTreeMap<String, ClassId> {
    let mut table = imports.classes.clone();
    table.extend(
        classes
            .iter()
            .map(|class| (class.name.name.clone(), class.id)),
    );
    table
}

/// Reports the names imports bind that clash with another binding, and a module-level
/// statement that can reach a function or a class before its `def`, `class` or import runs.
fn check_bindings(
    body: &[Stmt],
    imports: &module_imports::ModuleImports,
    (classes, definitions, methods): (
        &[class::ClassStatement<'_>],
        &[Definition<'_>],
        &[Definition<'_>],
    ),
    variables: &BTreeMap<String, typy_diagnostics::Span>,
    diagnostics: &mut Diagnostics,
) {
    let defined: Vec<String> = classes
        .iter()
        .map(|class| class.name.name.clone())
        .chain(definitions.iter().map(|definition| definition.name.clone()))
        .collect();
    imports.report_clashes(&defined, variables, diagnostics);
    check_calls_follow_definitions(
        body,
        (definitions, methods),
        &imports.bound_at_top(),
        diagnostics,
    );
}

/// Checks one module into the program, its functions and classes numbered after those of
/// the modules before it.
/// Returns what the class bodies of a module may know of the program's classes.
fn known_classes<'known>(
    program: &'known Program,
    ids: &'known BTreeMap<String, ClassId>,
    instances: &'known BTreeMap<ClassId, Type>,
) -> KnownClasses<'known> {
    KnownClasses {
        ids,
        instances,
        earlier: program.classes(),
        signatures: program.signatures(),
        copies: &program.class_copies,
        giving_way: &program.giving_way,
        generics: &program.generics.functions,
    }
}

fn check_module<'tree>(
    program: &mut Program,
    (module, aliases, copies, exported, gathered): (
        &'tree Module,
        &BTreeMap<String, type_alias::Alias>,
        &mut class::ClassMethodCopies<'tree>,
        &BTreeSet<String>,
        Gathered<'_>,
    ),
    (path, earlier): (&str, &ModuleDefinitions<'tree>),
    floor_defers: bool,
    diagnostics: &mut Diagnostics,
) -> (Vec<Deferred<'tree>>, (Vec<Definition<'tree>>, usize)) {
    let tree = &module.syntax;
    let first_class = program.class_count();
    let first_function = program.function_count();
    program.prepare_module(module);
    let mut imports = module_imports::module_imports(program, &tree.body, module.name.as_str());
    imports.add_binding_variables();
    let annotations = ImportedNames::of(program, &imports);
    let classes = collect_classes(&tree.body, first_class, diagnostics);
    let class_ids = class_table(&imports, &classes);
    program.export_aliases(aliases, &class_ids, &annotations);
    let instances = module_class_types(
        program,
        (&classes, first_class),
        (&class_ids, &annotations),
        diagnostics,
    );
    let (mut definitions, function_overloads) = collect_functions(
        &tree.body,
        (first_class, first_function),
        &FunctionScope {
            classes: &class_ids,
            instances: &instances,
            names: &annotations,
            copies: &program.class_copies,
        },
        (floor_defers, gathered.overloads),
        diagnostics,
    );
    let (mut class_infos, methods, method_overloads) = collect_members(
        &known_classes(program, &class_ids, &instances),
        &classes,
        (&annotations, gathered.overloads),
        floor_defers,
        (first_function + definitions.len(), copies),
        diagnostics,
    );
    let found = (function_overloads, method_overloads);
    note_overloads(program, found, gathered.overloads);
    mark_classes(program, &mut class_infos, &classes, gathered);
    let mut variables = imports.variables.clone();
    module_variables(&tree.body, &mut variables);
    class_value_variables(&classes, (&annotations, program), &mut variables);
    let module_variable_spans = variables.clone();
    check_module_names(
        &tree.body,
        &definitions,
        &class_ids,
        &variables,
        diagnostics,
    );
    let defined = (
        classes.as_slice(),
        definitions.as_slice(),
        methods.as_slice(),
    );
    check_bindings(&tree.body, &imports, defined, &variables, diagnostics);
    let module_functions = definitions.len();
    definitions.extend(methods);

    program.begin_module(
        module,
        path,
        &definitions,
        variables.into_keys().collect(),
        class_infos,
        class_ids,
        instances,
    );
    program.make_class_copies();
    // An overload its implementation does not take is reported once (TYP-29).
    overloads::check_fits(program, &definitions, first_function, diagnostics);
    program.note_protocol_fits(None);
    program.note_iterator_classes(None);
    program.import_names(&imports.functions, annotations);
    program.import_module_functions(&imports.module_functions);
    program.declare_module_variables(&module_variable_spans, &definitions);
    program.set_rebound(imports.rebound());
    let module_body = module_statements(&tree.body);
    // Each `__init__` comes first, as it types the attributes it assigns, then the module
    // body, which types the module variables, then the other functions.
    let at = (module_functions, first_function, first_class);
    let before_look = first_look(
        program,
        (&module_body, &tree.body),
        (&mut definitions, at),
        exported,
        diagnostics,
    );
    let (body, others) = check_module_body(
        program,
        (module, &module_body),
        (&definitions, first_function, first_class),
        before_look,
        diagnostics,
    );
    let deferred = check_bodies(
        program,
        others,
        (&definitions, first_function, earlier),
        diagnostics,
    );
    program.end_module(body);
    (deferred, (definitions, first_function))
}

/// Checks each `__init__` of the module, which gives the attributes it assigns their types,
/// and returns the other definitions, by position, to be checked after the module body. The
/// `__init__` of a generic class is checked once, with its type parameters opaque, since the
/// types it gives the attributes hold for every copy.
fn check_initializers<'definitions, 'tree>(
    program: &mut Program,
    definitions: &'definitions [Definition<'tree>],
    first_function: usize,
    diagnostics: &mut Diagnostics,
) -> Vec<(usize, &'definitions Definition<'tree>)> {
    let (initializers, others): (Vec<_>, Vec<_>) = definitions
        .iter()
        .enumerate()
        .partition(|(_, definition)| definition.class.is_some() && definition.name == "__init__");
    for (index, definition) in initializers {
        program.type_arguments = definition
            .type_parameters
            .iter()
            .map(|parameter| (parameter.name.clone(), Type::parameter(parameter.clone())))
            .chain(definition.type_arguments.iter().cloned())
            .collect();
        let id = FunctionId(u32::try_from(first_function + index).unwrap_or(u32::MAX));
        BodyChecker::check_function(program, id, definition, diagnostics);
        program.type_arguments.clear();
    }
    others
}

/// Returns the statements of the module body that run when the module is imported: every one
/// but a `def`, whose function is checked on its own.
fn module_statements(body: &[Stmt]) -> Vec<&Stmt> {
    body.iter()
        .filter(|statement| !matches!(statement, Stmt::FunctionDef { .. }))
        .collect()
}

/// Checks each `__init__`, then the module body after the first look, started with the
/// import of the packages that hold the module `-m` runs (CLI-28); returns the body's function
/// and the other definitions. The results of the methods without an annotation are inferred
/// between the two, and when any is, the module variables take their types again from
/// `before_look`, so one assigned a call of such a method takes its result (TYP-26).
fn check_module_body<'definitions, 'tree>(
    program: &mut Program,
    (module, module_body): (&Module, &[&Stmt]),
    inferred_in: (&'definitions [Definition<'tree>], usize, usize),
    before_look: Vec<Type>,
    diagnostics: &mut Diagnostics,
) -> (FunctionId, Vec<(usize, &'definitions Definition<'tree>)>) {
    let (definitions, first_function, _) = inferred_in;
    let others = check_initializers(program, definitions, first_function, diagnostics);
    // The attributes `__init__` gives now have their types, which a protocol may name.
    program.note_protocol_fits(None);
    if inference::infer_methods(program, inferred_in, diagnostics) {
        program.set_module_types(before_look);
    }
    program.end_first_look();
    let body = BodyChecker::check_module(program, module_body, diagnostics);
    let start = typy_diagnostics::Span::empty(module.file, typy_diagnostics::TextOffset(0));
    program.initialise_first(body, &module.enclosing_packages(), start);
    (body, others)
}

/// Looks at the module body with its diagnostics dropped and its effects undone but the types
/// it gives the module variables, which the `__init__` methods read, so the cost of a module
/// does not grow with the modules before it. The results of the
/// module's functions without a result annotation are inferred after the look, and the body
/// is looked at again when any was, from the types before the first look, so a variable
/// assigned a call of one takes its result (TYP-26).
fn first_look(
    program: &mut Program,
    (module_body, tree_body): (&[&Stmt], &[Stmt]),
    (definitions, at): (&mut [Definition<'_>], (usize, usize, usize)),
    exported: &BTreeSet<String>,
    diagnostics: &mut Diagnostics,
) -> Vec<Type> {
    let (module_functions, first_function, first_class) = at;
    let inferred_in = (definitions, module_functions, first_function, first_class);
    let before_look = program.module_types();
    let snapshot = program.snapshot(first_class);
    BodyChecker::check_module(program, module_body, &mut Diagnostics::new());
    let inferred = inference::infer_results(program, tree_body, inferred_in, exported, diagnostics);
    let snapshot = if inferred {
        program.undo(snapshot);
        program.set_module_types(before_look.clone());
        let again = program.snapshot(first_class);
        BodyChecker::check_module(program, module_body, &mut Diagnostics::new());
        again
    } else {
        snapshot
    };
    program.keep_module_types(snapshot);
    before_look
}

/// Checks the bodies of the module's functions after the module body, then the copies of
/// generic functions that the calls need (GEN-03, GEN-07). A function that imports a module
/// checked after this one waits for it (MOD-13), and a copy of a class method of another
/// module waits to be checked in that module's names (ADR-0037).
fn check_bodies<'tree>(
    program: &mut Program,
    others: Vec<(usize, &Definition<'tree>)>,
    (definitions, first_function, earlier): (
        &[Definition<'tree>],
        usize,
        &ModuleDefinitions<'tree>,
    ),
    diagnostics: &mut Diagnostics,
) -> Vec<Deferred<'tree>> {
    let id = |index: usize| FunctionId(u32::try_from(first_function + index).unwrap_or(u32::MAX));
    let mut waiting: BTreeMap<String, Vec<(FunctionId, Definition<'tree>)>> = BTreeMap::new();
    let own = program.module_name().to_owned();
    for (index, definition) in others {
        let module = match &definition.home {
            Some(home) => home.clone(),
            None if program.imports_later_modules(definition.body) => own.clone(),
            None => {
                check_body(program, id(index), definition, diagnostics);
                continue;
            }
        };
        waiting
            .entry(module)
            .or_default()
            .push((id(index), definition.clone()));
    }
    generic_copies::check(program, (definitions, first_function), earlier, diagnostics);
    waiting
        .into_iter()
        .map(|(module, bodies)| Deferred { module, bodies })
        .collect()
}

/// Adds the module variables that hold the values the module's class bodies give, each named
/// after its class (ADR-0024).
fn class_value_variables(
    classes: &[class::ClassStatement<'_>],
    (annotations, program): (&ImportedNames, &Program),
    variables: &mut BTreeMap<String, typy_diagnostics::Span>,
) {
    for class in classes {
        // A class an assignment through it gives a variable of its own holds it too (ADR-0037).
        for name in program.own_class_variables(&class.name.name) {
            let variable = class::class_value_variable(&class.name.name, &name);
            variables.entry(variable).or_insert(class.name.span);
        }
        for value in class::class_values(
            (&class.name.name, class.type_parameters),
            class.body,
            &annotations.names,
            &annotations.standard,
        ) {
            let name = class::class_value_variable(&class.name.name, &value.name);
            variables.entry(name).or_insert(value.assignment.span());
        }
    }
}

/// Checks the body of a function. A copy of an inherited class method reports only what its
/// own class causes, such as arguments its `__init__` does not take (ADR-0025).
fn check_body(
    program: &mut Program,
    id: FunctionId,
    definition: &Definition<'_>,
    diagnostics: &mut Diagnostics,
) {
    if !definition.type_parameters.is_empty() {
        generic_body::check(program, id, definition, diagnostics);
        return;
    }
    if definition.copy_of.is_none() && definition.type_arguments.is_empty() {
        BodyChecker::check_function(program, id, definition, diagnostics);
        return;
    }
    // A class method inherited through a copy of a generic class reads its type parameters
    // as the copy's arguments (GEN-15), and a property or a special method that takes its
    // type parameters' defaults reads them as those (GEN-16).
    let saved = program.type_arguments.clone();
    program
        .type_arguments
        .extend(definition.type_arguments.iter().cloned());
    let mut found = Diagnostics::new();
    BodyChecker::check_function(program, id, definition, &mut found);
    program.type_arguments = saved;
    for diagnostic in found.iter() {
        if !diagnostics.iter().any(|reported| reported == diagnostic) {
            diagnostics.push(diagnostic.clone());
        }
    }
}

/// Returns the type of the instances of each class: the module's, then those of the modules
/// checked before it.
fn module_instances(
    program: &Program,
    classes: &[class::ClassStatement<'_>],
    class_ids: &BTreeMap<String, ClassId>,
    annotations: &ImportedNames,
    diagnostics: &mut Diagnostics,
) -> BTreeMap<ClassId, crate::types::Type> {
    let mut instances = class_types(
        classes,
        &BaseScope {
            known: program.known_instances(),
            class_ids,
            modules: &annotations.modules,
            names: &annotations.names,
            standard: &annotations.standard,
        },
        diagnostics,
    );
    instances.extend(
        program
            .known_instances()
            .iter()
            .map(|(class, ty)| (*class, ty.clone())),
    );
    instances
}

/// Notes the module's generic classes, whose copies an annotation of the module may ask for;
/// a copy's class ID follows the module's classes (ADR-0028).
fn note_module_generics(
    program: &Program,
    classes: &[class::ClassStatement<'_>],
    first_class: usize,
    (class_ids, instances, annotations): (
        &BTreeMap<String, ClassId>,
        &BTreeMap<ClassId, crate::types::Type>,
        &ImportedNames,
    ),
    diagnostics: &mut Diagnostics,
) {
    {
        let mut copies = program.class_copies.borrow_mut();
        copies.next = copies.next.max(first_class + classes.len());
    }
    generic_class::note_generic_classes(
        classes,
        &annotation::AnnotationScope {
            classes: class_ids,
            instances,
            modules: &annotations.modules,
            module_aliases: &annotations.module_aliases,
            imported_aliases: &annotations.aliases,
            names: &annotations.names,
            standard: &annotations.standard,
            structures: &annotations.structures,
            parameters: &annotation::NO_PARAMETERS,
            copies: &program.class_copies,
            bound: u32::MAX,
        },
        &program.class_copies,
        diagnostics,
    );
}

/// Returns the type of the instances of each class, after noting the module's generic classes,
/// so a base that names a copy of one is read (ADR-0028, ADR-0040).
fn module_class_types(
    program: &Program,
    (classes, first_class): (&[class::ClassStatement<'_>], usize),
    (class_ids, annotations): (&BTreeMap<String, ClassId>, &ImportedNames),
    diagnostics: &mut Diagnostics,
) -> BTreeMap<ClassId, crate::types::Type> {
    let mut instances = module_instances(program, classes, class_ids, annotations, diagnostics);
    let known_scope = (class_ids, &instances, annotations);
    note_module_generics(program, classes, first_class, known_scope, diagnostics);
    derive_module_bases(
        program,
        (classes, class_ids, annotations),
        &mut instances,
        diagnostics,
    );
    instances
}

/// Gives the module's classes whose base is a copy of a generic class, and those derived from
/// them, the types of their instances, once the module's generic classes are noted (ADR-0040).
fn derive_module_bases(
    program: &Program,
    (classes, class_ids, annotations): (
        &[class::ClassStatement<'_>],
        &BTreeMap<String, ClassId>,
        &ImportedNames,
    ),
    instances: &mut BTreeMap<ClassId, crate::types::Type>,
    diagnostics: &mut Diagnostics,
) {
    generic_base::derive_from_copies(
        classes,
        &annotation::AnnotationScope {
            classes: class_ids,
            instances: &BTreeMap::new(),
            modules: &annotations.modules,
            module_aliases: &annotations.module_aliases,
            imported_aliases: &annotations.aliases,
            names: &annotations.names,
            standard: &annotations.standard,
            structures: &annotations.structures,
            parameters: &annotation::NO_PARAMETERS,
            copies: &program.class_copies,
            bound: u32::MAX,
        },
        instances,
        diagnostics,
    );
}

/// Notes in each dataclass's information what its expansion wrote (CLS-05, CST-06).
/// What the readings before the check took out of one module: its overloads (TYP-29), its
/// dataclasses' options (CLS-05), and what `ABC` and `@abstractmethod` mark (CLS-45).
#[derive(Clone, Copy)]
struct Gathered<'module> {
    overloads: &'module overloads::Overloads,
    dataclasses: &'module BTreeMap<String, dataclass::DataclassInfo>,
    abstracts: &'module abstract_class::AbstractMarks,
}

/// Gives a module's classes what the readings before the check found: the options of each
/// dataclass (CLS-05), and the abstract methods of each class (CLS-45).
fn mark_classes(
    program: &Program,
    infos: &mut [ClassInfo],
    classes: &[class::ClassStatement<'_>],
    gathered: Gathered<'_>,
) {
    mark_dataclasses(infos, gathered.dataclasses);
    let copies = program.class_copies.borrow();
    let root_of = |class| copies.copy(class).map(|copy| copy.root);
    let earlier = (program.classes(), &root_of as &dyn Fn(_) -> _);
    abstract_class::mark_abstract(infos, classes, earlier, gathered.abstracts);
}

/// Gives the program the overloads of a module's functions and methods, and those of the
/// functions defined inside its functions, which their checks read (TYP-29, TYP-35).
fn note_overloads(
    program: &mut Program,
    (functions, methods): (overloads::Overloaded, overloads::Overloaded),
    module: &overloads::Overloads,
) {
    program
        .overloads
        .extend(functions.into_iter().chain(methods));
    program.nested_overloads.extend(module.nested.clone());
}

fn mark_dataclasses(
    infos: &mut [ClassInfo],
    dataclasses: &BTreeMap<String, dataclass::DataclassInfo>,
) {
    for info in infos {
        if let Some(dataclass) = dataclasses.get(&info.name) {
            info.frozen = if dataclass.named_tuple {
                Some(class::Frozen::NamedTuple)
            } else {
                dataclass.frozen.then_some(class::Frozen::Dataclass)
            };
            info.generated_init = dataclass.generated_init;
            if info.match_args.is_none() {
                info.match_args = dataclass.match_args.clone().map(Ok);
            }
        }
    }
}

/// Rewrites the statements of a module before it is read: a decorated function binds what its
/// decorators return (FUN-06, ADR-0082), one that warns for its caller takes the place of its
/// call (LIB-38, ADR-0156), and a module that calls `map` or `filter` gets their classes
/// (LIB-23, ADR-0089).
fn rewrite(body: &mut Vec<Stmt>) {
    decorators::expand(body);
    warn_place::expand(body);
    builtin_iterators::expand(body);
}
