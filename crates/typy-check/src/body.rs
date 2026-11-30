//! Checks one function body, or the module body: names, types and definite assignment.

mod abstract_call;
mod accessor;
mod added_name;
mod alias_value;
mod any_builtin;
mod any_call;
mod any_collection;
mod any_conversion;
mod any_iterable;
mod any_method;
mod any_operation;
mod any_shape;
mod arity_table;
mod attribute_path;
mod binding;
mod bool_operation;
mod built_in_class;
mod builtin_any;
mod builtin_call;
mod builtin_module;
mod builtin_protocol;
mod builtin_type_any;
mod builtin_unpacking;
mod builtin_value;
mod call;
mod call_expression;
mod callable_adapter;
mod callback;
mod cast_call;
mod cdata;
mod class;
mod class_bridge;
mod class_copy;
mod class_value;
mod class_variable_chain;
mod closure_scope;
mod comparison_bridge;
mod comparison_chain;
mod comprehension;
mod conditional;
mod container_method;
mod copy_locals;
mod copy_view;
mod ctypes_address;
mod delete;
mod dict;
mod dict_call;
mod each_member;
mod enum_call;
mod foreign_call;
mod foreign_value;
mod frozendict;
mod function_value;
mod generator;
mod generator_expression;
mod generic_call;
mod generic_copy;
mod guard_call;
mod hash_call;
mod hidden_function;
mod hidden_syntax;
mod instance_class_method;
mod override_adapter;
mod override_copy;
mod path_narrowing;
mod planned_os;
mod protocol_dispatcher;
mod protocol_members;
mod protocol_method_value;
mod protocol_pairs;
mod protocol_value;
mod special_copy;
mod static_bridge;
mod structure_member;
mod truth_bridge;
pub use comparison_bridge::{COMPARISON_BRIDGES, EQUAL_BRIDGE};
pub use each_member::{member_class, member_test};
pub use frozendict::is_built_in_module;
pub use truth_bridge::TRUTH_BRIDGE;
mod exception;
mod exception_creation;
mod exception_part;
mod exception_unpacking;
mod expression;
mod first_add;
mod fixed_spread;
mod flow;
mod fstring;
mod import;
mod in_place;
mod init_overload;
mod int_call;
mod isinstance;
mod iterable_call;
mod iterator;
mod iterator_class;
mod key_argument;
mod lambda;
mod list;
mod list_call;
mod literal_value;
mod locals;
mod loop_source;
mod map_filter;
mod matching;
mod math_call;
mod math_iterable;
mod method_call;
mod method_unpacking;
mod method_value;
mod module_context;
mod module_unpacking;
mod name;
mod named;
mod named_tuple;
mod nested_function;
mod nested_generic;
mod nested_result;
mod number_call;
mod open_call;
mod open_options;
mod operator;
mod operator_method;
mod os_error;
mod overload_adapter;
mod overload_call;
mod pattern_class;
mod pattern_coverage;
mod pattern_held_class;
mod pattern_mapping;
mod pattern_sequence;
mod percent;
mod place;
mod program;
mod protocol;
mod rebound;
mod round_call;
mod self_call;
mod self_scope;
mod self_value;
mod set;
mod signed_call;
mod slice;
mod slice_object;
mod spread;
mod statement;
mod super_call;
mod sys_call;
mod system_call;
mod type_alias_value;
mod type_object;
mod typed_dict;
mod typing_class;
mod typing_value;
mod union;
mod union_chain;
mod union_loop;
mod unpacked_arguments;
mod unpacking;
mod value_unpacking;
mod version_info;
mod view_operator;
mod yield_from;

pub(crate) use any_shape::shape_of;
pub(crate) use builtin_module::ModuleFunction;
pub(crate) use cast_call::can_test;
pub(crate) use class_copy::{ClassCopies, GenericClass};
pub(crate) use generator::has_yield;
pub(crate) use generic_copy::{Generic, GenericCopy};
pub(crate) use import::Imported;
pub(crate) use module_context::ModuleContext;
pub(crate) use name::frozendict_below_floor;
pub(crate) use place::CALLER_PLACE;
pub(crate) use program::Program;
pub(crate) use rebound::{Binding, Bound, binding_variable, rebound_planned};

use std::collections::{BTreeMap, BTreeSet};

use typy_diagnostics::{Diagnostic, DiagnosticCode, Diagnostics, RuleId, Severity, Span};
use typy_source::syntax::Stmt;

use crate::check::Definition;
use crate::typed::{
    FunctionId, FunctionSignature, SymbolId, SymbolKind, TypedConstant, TypedExpr, TypedExprKind,
    TypedFunction,
};
use crate::types::Type;
use flow::Assigned;
use program::id;

/// How the result of the function being checked is known (TYP-26, ADR-0092).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResultSource {
    /// Its annotation gives it, or there is none to give.
    Annotated,
    /// Its `return` statements are being looked at, and each type they give is noted.
    Inferring,
    /// Its `return` statements gave it, so reaching its end returns the `None` it holds.
    Inferred,
}

impl ResultSource {
    /// Returns how the result of `function` is known.
    fn of(program: &Program, function: FunctionId) -> Self {
        if program
            .inferring
            .as_ref()
            .is_some_and(|(inferred, _)| *inferred == function)
        {
            Self::Inferring
        } else if program.inferred_results.contains(&function) {
            Self::Inferred
        } else {
            Self::Annotated
        }
    }
}

/// Where a value is read, which decides whether a function value needs a `Callable` type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ValueContext {
    /// A declared type, or none, is expected.
    Declared,
    /// `Any` or `object` is expected, which holds any function as an object (ADR-0128).
    Open,
    /// A function value whose parameters keep their names, kinds and defaults is expected,
    /// as where a `P` is solved, so a function is read with its signature (GEN-06).
    Signed,
}

/// Checks the statements of one body.
pub(crate) struct BodyChecker<'program> {
    /// How the signature of the function being checked spells out a variadic type parameter,
    /// which a call that passes on `*args, **kwargs` reads (GEN-06).
    spread: Option<crate::callable_signature::Spread>,
    /// Each parameter of a copy whose annotation names a protocol, with the protocol, whose
    /// overloads a call of the parameter's methods reads (TYP-35).
    protocol_parameters: BTreeMap<String, crate::typed::ClassId>,
    /// The copy of a generic class the call being checked makes, where the call names the
    /// class and a copy of it is expected (GEN-19); set only until that call takes it.
    expected_copy: Option<crate::typed::ClassId>,
    program: &'program mut Program,
    diagnostics: &'program mut Diagnostics,
    locals: BTreeMap<String, SymbolId>,
    local_order: Vec<SymbolId>,
    /// The variables an assignment expression in the body assigns (EXP-13).
    named_targets: Vec<SymbolId>,
    /// The `Callable` expected of the attribute read at this span, which a method of a
    /// built-in value takes as its type (FUN-08); set only while that read is checked.
    expected_method: Option<(Span, Vec<Type>, Option<Type>)>,
    /// The place a call of `warnings.warn` being bound gives its `_place`, when it is not the
    /// call's own: the place of the call of the function it warns for (LIB-38, ADR-0156).
    call_place: Option<TypedExpr>,
    declared: BTreeMap<SymbolId, Type>,
    types: BTreeMap<SymbolId, Type>,
    /// In a copy of a generic function, the type each variable without an annotation has in
    /// the generic body, which its first assignment expects (ADR-0155).
    copy_types: BTreeMap<SymbolId, Type>,
    assigned: Assigned,
    breaks: Vec<Vec<Assigned>>,
    /// Where this body's diagnostics start among `diagnostics`, which a variable read
    /// before it is assigned is reported once among (TYP-12).
    own_diagnostics: usize,
    returns: Option<Type>,
    /// How the function's result is known (TYP-26).
    result: ResultSource,
    /// The class and instance of the `__init__` being checked.
    initializing: Option<class::Initializing>,
    /// The types `isinstance` tests narrow variables to, which `Fact::Narrowed` names by
    /// position (TYP-07).
    narrowings: Vec<Type>,
    /// The attribute paths tests and assignments narrow, which `Fact::PathNotNone` names by
    /// position (TYP-38).
    paths: attribute_path::Paths,
    /// Statements that follow the statement being checked, such as the one that stores a
    /// lazy import's number in its binding variables (ADR-0036).
    following: Vec<crate::typed::TypedStmt>,
    /// The statements that assign the hidden variables an augmented assignment holds its
    /// target's object and key in, made while it is checked (CLS-20).
    pins: Vec<crate::typed::TypedStmt>,
    /// The variables, or `args` of the exceptions variables hold, an operation is being
    /// checked for each member of, innermost last, each with the member it is checked for now
    /// (TYP-14).
    splitting: Vec<(each_member::Split, Type)>,
    /// The class and instance of the method being checked, which `super()` reads.
    method: Option<class::Initializing>,
    /// The structure class whose method is being checked, with the method's first parameter,
    /// which `super()` reads (FFI-11).
    structure_owner: Option<(std::sync::Arc<crate::ctypes::StructureClass>, SymbolId)>,
    /// `cls` of the class method being checked, which holds its class exactly (ADR-0025).
    class_parameter: Option<SymbolId>,
    /// The `Any` variable an arm of a dispatch found is one class itself, by its type object,
    /// so the arm reads that class's own members (CLS-39).
    exact_class: Option<SymbolId>,
    /// Whether a use of the incomplete instance has been reported, so one cause gives one error.
    reported_incomplete: bool,
    /// How many `except` clauses enclose the statement being checked, in this function.
    handling: usize,
    /// For each `finally` block being checked, how many loops were open where it starts.
    finally_loops: Vec<usize>,
    /// The module variables the function declares `global`, which it assigns (SMT-08).
    global_names: BTreeSet<String>,
    /// The types of the generator function whose body this is, or `None` for any other body
    /// (FUN-07, ADR-0063).
    generator: Option<crate::typed::GeneratorTypes>,
    /// What the `yield` of `target = yield value` gives the assignment being checked (SMT-11).
    received: Option<TypedExpr>,
    /// The variables of the functions around it that a nested function declares `nonlocal`,
    /// each its own variable whose cell is the captured one (SMT-09).
    nonlocal_names: BTreeMap<String, SymbolId>,
    /// The type aliases the body's `type` statements define, which annotations read
    /// (SMT-12).
    /// The alias whose value is being written, whose names are its module's and its own
    /// type parameters (TYP-18).
    alias_rendering: Option<typing_value::AliasRendering>,
    /// The function's `__qualname__`, which a nested function's extends (FUN-04).
    qualified_name: String,
    /// What the body's nested functions capture of its variables, from its source (FUN-04).
    closure_scope: closure_scope::ClosureScope,
    /// What the body reads of the functions around it, when it is a nested function's.
    closure: Option<nested_function::Closure>,
    /// The nested functions the body defines, whose bodies are checked after it.
    pending: Vec<nested_function::Pending>,
    /// The variables a nested `def` binds, with their functions, which a call by name runs
    /// directly.
    nested_functions: BTreeMap<SymbolId, FunctionId>,
    /// Whether a name is read to call the nested function it holds, which a value it is not.
    reading_function: bool,
    /// The variables read or captured through their cells, among them an `except` clause's,
    /// whose name leaves the body's names when the clause ends.
    used_cells: BTreeSet<SymbolId>,
    /// The calls with `*` or `**` that bound their arguments, by their spans (ADR-0073).
    unpacking_calls: Vec<Span>,
    /// What the check knows and learns of the empty collections variables hold (TYP-27).
    first_adds: first_add::FirstAdds,
    /// Whether a name or an attribute is read where `Any` or `object` is expected, which holds
    /// a function value whose type has no `Callable` spelling as an object (ADR-0128).
    value_context: ValueContext,
    /// The operator whose arms on an `Any` value are being checked, where two `int`s raise to
    /// a power the runtime decides the type of (TYP-25).
    any_operator: Option<typy_source::syntax::BinaryOperator>,
}

impl<'program> BodyChecker<'program> {
    pub(super) fn new(
        program: &'program mut Program,
        diagnostics: &'program mut Diagnostics,
        returns: Option<Type>,
    ) -> Self {
        let own_diagnostics = diagnostics.len();
        Self {
            spread: None,
            expected_copy: None,
            protocol_parameters: BTreeMap::new(),
            program,
            diagnostics,
            locals: BTreeMap::new(),
            local_order: Vec::new(),
            named_targets: Vec::new(),
            expected_method: None,
            call_place: None,
            declared: BTreeMap::new(),
            types: BTreeMap::new(),
            copy_types: BTreeMap::new(),
            assigned: Some(BTreeSet::new()),
            breaks: Vec::new(),
            own_diagnostics,
            returns,
            result: ResultSource::Annotated,
            initializing: None,
            method: None,
            structure_owner: None,
            class_parameter: None,
            exact_class: None,
            narrowings: Vec::new(),
            paths: attribute_path::Paths::default(),
            splitting: Vec::new(),
            following: Vec::new(),
            pins: Vec::new(),
            reported_incomplete: false,
            handling: 0,
            finally_loops: Vec::new(),
            global_names: BTreeSet::new(),
            nonlocal_names: BTreeMap::new(),
            generator: None,
            received: None,
            alias_rendering: None,
            qualified_name: String::new(),
            closure_scope: closure_scope::ClosureScope::default(),
            closure: None,
            pending: Vec::new(),
            nested_functions: BTreeMap::new(),
            reading_function: false,
            used_cells: BTreeSet::new(),
            unpacking_calls: Vec::new(),
            first_adds: first_add::FirstAdds::default(),
            value_context: ValueContext::Declared,
            any_operator: None,
        }
    }

    /// Checks a module-level function and stores it in the program.
    pub(crate) fn check_function(
        program: &mut Program,
        function: FunctionId,
        definition: &Definition<'_>,
        diagnostics: &mut Diagnostics,
    ) {
        Self::check_body_of(program, function, definition, None, diagnostics);
    }

    /// Checks the body of `function`, a nested function's when `closure` says what it
    /// captures, then the bodies of the functions nested in it (FUN-04).
    fn check_body_of(
        program: &mut Program,
        function: FunctionId,
        definition: &Definition<'_>,
        closure: Option<nested_function::Closure>,
        diagnostics: &mut Diagnostics,
    ) {
        // A copy whose types hold a type parameter is checked and never run, and so is
        // each function nested in it, such as a generator expression (ADR-0023).
        let outer = program.generic_pass;
        if outer.is_none() && program.is_opaque_copy(function) {
            program.generic_pass = Some(function);
        }
        let replaced = self_scope::enter(program, definition);
        let overload_errors =
            Self::check_against_overloads(program, function, definition, closure.as_ref());
        let first_adds = Self::look_for_adds(program, function, definition, closure.as_ref());
        let (pending, _) = Self::check_body_with(
            program,
            function,
            definition,
            closure,
            first_adds,
            diagnostics,
        );
        // An error the check against an overload found, and the check of the body did not,
        // is reported with the overload (TYP-29).
        for (error, label) in overload_errors {
            if !diagnostics.iter().any(|reported| *reported == error) {
                diagnostics.push(error.with_label(definition.span, label));
            }
        }
        Self::check_nested(program, pending, diagnostics);
        self_scope::leave(program, replaced);
        program.generic_pass = outer;
    }

    /// Checks the body of `function` knowing `first_adds` of its empty collections, and
    /// returns the nested functions it defines, whose bodies are checked next, with what the
    /// check learnt of its empty collections (TYP-27).
    fn check_body_with(
        program: &mut Program,
        function: FunctionId,
        definition: &Definition<'_>,
        closure: Option<nested_function::Closure>,
        first_adds: first_add::FirstAdds,
        diagnostics: &mut Diagnostics,
    ) -> (Vec<nested_function::Pending>, first_add::FirstAdds) {
        // A result inferred after the definition was made is the program's (TYP-26).
        let mut signature = definition.signature.clone();
        if program.inferred_results.contains(&function) {
            signature.returns = program.result_of(function);
        }
        let returns = signature.returns.clone();
        let mut checker = BodyChecker::new(program, diagnostics, Some(returns.clone()));
        checker.result = ResultSource::of(checker.program, function);
        checker.first_adds = first_adds;
        let parameters = checker.bind_parameters(definition);
        checker.class_parameter = checker.class_method_parameter(definition, parameters.first());
        // A method of a structure class is a module function of a hidden name (FFI-11).
        if let Some((id, _)) = crate::ctypes::StructureClass::member_of(&definition.name)
            && let Some(owner) = checker.program.foreign.structures.get(id as usize)
            && let Some(first) = parameters.first()
        {
            checker.structure_owner = Some((std::sync::Arc::clone(owner), *first));
        }
        if let (Some(class), true, Some(instance)) = (
            definition.class,
            definition.takes_instance,
            parameters.first(),
        ) {
            checker.method = Some(class::Initializing {
                class,
                instance: *instance,
            });
        }
        if let (Some(class), "__init__", Some(instance)) = (
            definition.class,
            definition.name.as_str(),
            parameters.first(),
        ) {
            checker.initializing = Some(class::Initializing {
                class,
                instance: *instance,
            });
            // An attribute with a default holds it before `__init__` runs (ADR-0024).
            let defaults = checker.defaults(class);
            if let Some(facts) = &mut checker.assigned {
                facts.extend(defaults.into_iter().map(flow::Fact::Attribute));
            }
        }
        // A protocol's method whose body is `...` only says what a class that satisfies the
        // protocol has, so it is never run or checked (GEN-04); one with a body of its own is
        // the method a class derived from the protocol inherits (GEN-17).
        let protocol = definition
            .class
            .is_some_and(|class| checker.program.is_protocol(class))
            && crate::check::is_trivial_body(definition.body);
        checker.spread = program_spread(&checker, function);
        checker.protocol_parameters = checker.program.protocol_parameters(function);
        let spread_body = spread_prologue(checker.spread.clone(), definition);
        let checked_body: &[Stmt] = if protocol {
            &[]
        } else {
            spread_body.as_deref().unwrap_or(definition.body)
        };
        checker.enter_closure(definition, checked_body, closure);
        checker.declare_globals(checked_body);
        let saved = checker.import_names_of(checked_body);
        let statements: Vec<&Stmt> = checked_body.iter().collect();
        checker.collect_locals(&statements);
        checker.declare_copy_locals(definition.span);
        let mut body = checker.statements(&statements);
        checker.note_generic_locals(definition.span);
        checker.finish_first_adds();
        checker.restore_names(saved);
        checker.check_instance_complete(definition.span);
        if !protocol {
            checker.check_end(definition, &returns);
            body.extend(checker.abstract_end(definition, &returns));
        }
        let generator = checker.generator.take();
        let named_targets = std::mem::take(&mut checker.named_targets);
        checker.settle_closures();
        let pending = std::mem::take(&mut checker.pending);
        let cells = checker.cell_variables();
        let first_adds = std::mem::take(&mut checker.first_adds);
        let locals = checker.finish_locals();
        // A generic function is checked, never run: its copies run in its place, so it keeps
        // no body (ADR-0023). A protocol's method only says what a class that satisfies the
        // protocol has (GEN-04).
        let generic = program.generic(function).is_some()
            || program.is_opaque_copy(function)
            || program.generic_pass.is_some()
            || protocol;
        program.functions[function.0 as usize] = Some(TypedFunction {
            id: function,
            name: definition.name.clone(),
            qualified_name: definition.qualified_name.clone(),
            module: program.module.clone(),
            signature,
            parameters,
            locals: if generic { Vec::new() } else { locals },
            body: if generic { Vec::new() } else { body },
            span: definition.span,
            generic,
            named_targets,
            generator,
        });
        if !cells.is_empty() {
            program.cells.insert(function, cells);
        }
        (pending, first_adds)
    }

    /// Checks the body of `function` once for each of its overloads, as a look: the
    /// parameters the overload names have its types and the result is the overload's.
    /// Returns each error the looks found, once, with the overload it was checked against
    /// (TYP-29, ADR-0112). Code another overload's types rule out is not checked (TYP-34).
    fn check_against_overloads(
        program: &mut Program,
        function: FunctionId,
        definition: &Definition<'_>,
        closure: Option<&nested_function::Closure>,
    ) -> Vec<(typy_diagnostics::Diagnostic, String)> {
        let mut errors = Vec::new();
        let Some(overloads) = program.overloads.get(&function).cloned() else {
            return errors;
        };
        let implementation = definition.signature.clone();
        let checked = program.functions[function.0 as usize].take();
        let cells = program.cells.remove(&function);
        for (position, overload) in overloads.iter().enumerate() {
            let Ok(view) = crate::check::overload_fit::fit(overload, &implementation) else {
                continue;
            };
            let mut looked = definition.clone();
            looked.signature = crate::check::overload_fit::body_signature(&view, &implementation);
            let snapshot = program.snapshot(program.module_first_class());
            let returned = program
                .inferring
                .as_mut()
                .map(|(_, types)| std::mem::take(types));
            let looking = std::mem::replace(&mut program.overload_look, true);
            let first_adds = Self::look_for_adds(program, function, &looked, closure);
            let mut found = Diagnostics::new();
            Self::check_body_with(
                program,
                function,
                &looked,
                closure.cloned(),
                first_adds,
                &mut found,
            );
            program.overload_look = looking;
            if let (Some((_, types)), Some(returned)) = (program.inferring.as_mut(), returned) {
                *types = returned;
            }
            program.undo(snapshot);
            program.forget_function(function);
            program.cells.remove(&function);
            let label = format!(
                "checked as overload {}, returning {}",
                position + 1,
                overload.returns
            );
            for error in found
                .iter()
                .filter(|diagnostic| diagnostic.severity() == Severity::Error)
            {
                if !errors.iter().any(|(known, _)| known == error) {
                    errors.push((error.clone(), label.clone()));
                }
            }
        }
        program.functions[function.0 as usize] = checked;
        if let Some(cells) = cells {
            program.cells.insert(function, cells);
        }
        errors
    }

    /// Binds the parameters of `definition` as variables of the body, assigned and of their
    /// declared types, and returns them in order.
    fn bind_parameters(&mut self, definition: &Definition<'_>) -> Vec<SymbolId> {
        let mut parameters = Vec::new();
        // A copy spells out `*args: *Ts` and `P.args` as parameters the source does not
        // name, which take the place of `*args` (GEN-06).
        for parameter in &definition.signature.parameters {
            let (name, span) = definition
                .parameters
                .iter()
                .find(|(name, _)| *name == parameter.name)
                .map_or((&parameter.name, definition.span), |(name, span)| {
                    (name, *span)
                });
            let symbol =
                self.program
                    .add_symbol(name, SymbolKind::Parameter, parameter.ty.clone(), span);
            self.locals.insert(name.clone(), symbol);
            // A parameter of an abstract collection holds the built-in collection given, and
            // takes another as its declared type says (LIB-20).
            if parameter.ty.has_abstract() || parameter.ty.has_literal() || parameter.ty.has_self()
            {
                self.declared.insert(symbol, parameter.ty.clone());
            }
            self.types.insert(symbol, parameter.ty.value_type());
            self.assigned
                .get_or_insert_with(BTreeSet::new)
                .insert(flow::Fact::Assigned(symbol));
            parameters.push(symbol);
        }
        parameters
    }

    /// Reports a function that can reach its end without returning the value its annotation
    /// names; for a generator, the `R` of `Generator[Y, S, R]` (FUN-07).
    fn check_end(&mut self, definition: &Definition<'_>, returns: &Type) {
        // A function whose result is inferred returns `None` when it can reach its end.
        if self.result == ResultSource::Inferring && self.assigned.is_some() {
            self.returned(Type::NoneType);
        }
        let returns = match &self.generator {
            Some(types) => types.returns.clone(),
            None => returns.clone(),
        };
        // An abstract method whose body gives no value runs only where its result holds
        // `None`, which it returns at its end; no call runs it where it does not (CLS-45).
        if self.assigned.is_none()
            || self.result == ResultSource::Inferred
            || returns == Type::NoneType
            || returns == Type::Error
            || self.is_empty_abstract(definition)
        {
            return;
        }
        self.diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::error(405),
                definition.span,
                format!(
                    "`{}` can reach its end without returning {}",
                    definition.name,
                    returns.with_article()
                ),
            )
            .with_rule(RuleId::TYP_01),
        );
    }

    /// Returns the variables of the body that live in a cell: those its nested functions
    /// capture so, and those it read or captured through one, such as an `except` clause's.
    fn cell_variables(&mut self) -> BTreeSet<SymbolId> {
        let mut cells: BTreeSet<SymbolId> = self
            .closure_scope
            .cells
            .iter()
            .filter_map(|name| self.cell_symbol(name))
            .collect();
        cells.extend(std::mem::take(&mut self.used_cells));
        cells.extend(self.nonlocal_names.values().copied());
        cells
    }

    /// Notes the function's `__qualname__`, what its nested functions capture, and, for a
    /// nested function, what it captures itself (FUN-04) and the variables it declares
    /// `nonlocal` (SMT-09); and whether it is a generator function, with its types (FUN-07).
    fn enter_closure(
        &mut self,
        definition: &Definition<'_>,
        body: &[Stmt],
        closure: Option<nested_function::Closure>,
    ) {
        self.qualified_name.clone_from(&definition.qualified_name);
        let enclosing = closure
            .as_ref()
            .map(nested_function::Closure::names)
            .unwrap_or_default();
        let names: Vec<&str> = definition
            .parameters
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        self.closure_scope = closure_scope::ClosureScope::of(&names, body, &enclosing);
        self.closure = closure;
        self.declare_nonlocals(body);
        self.generator = self.generator_types(definition, body);
    }

    /// Checks the module body and stores it in the program as its entry function.
    pub(crate) fn check_module(
        program: &mut Program,
        statements: &[&Stmt],
        diagnostics: &mut Diagnostics,
    ) -> FunctionId {
        let mut checker = BodyChecker::new(program, diagnostics, None);
        checker.closure_scope = closure_scope::ClosureScope::of_module(statements);
        checker.collect_locals(statements);
        let first = statements.first().map(|statement| statement.span());
        let mut body = first.map_or_else(Vec::new, |span| checker.program.rebound_starts(span));
        body.extend(checker.statements(statements));
        let named_targets = std::mem::take(&mut checker.named_targets);
        let cells = checker.cell_variables();
        let locals = checker.finish_locals();
        // A lazy import adds the function that runs it, so the body's ID comes after those.
        let entry = FunctionId(id(program.functions.len()));
        if !cells.is_empty() {
            program.cells.insert(entry, cells);
        }
        let span = statements.first().map_or_else(
            || Span::empty(typy_diagnostics::FileId(0), typy_diagnostics::TextOffset(0)),
            |first| first.span(),
        );
        // The module body takes an ID as a function does, so it has a signature too.
        program.signatures.push(FunctionSignature {
            parameters: Vec::new(),
            returns: Type::NoneType,
        });
        program.functions.push(Some(TypedFunction {
            id: entry,
            name: "<module>".to_owned(),
            qualified_name: "<module>".to_owned(),
            module: program.module.clone(),
            signature: FunctionSignature {
                parameters: Vec::new(),
                returns: Type::NoneType,
            },
            parameters: Vec::new(),
            locals,
            body,
            span,
            generic: false,
            named_targets,
            generator: None,
        }));
        entry
    }

    /// Reports an `__init__` that can end, here, without assigning every attribute.
    pub(super) fn check_instance_complete(&mut self, span: Span) {
        if let Some(initializing) = self.initializing
            && !self.instance_is_complete(initializing)
        {
            self.incomplete_instance(initializing, span, true);
        }
    }

    pub(super) fn in_function(&self) -> bool {
        self.returns.is_some()
    }

    pub(super) fn error(&mut self, diagnostic: Diagnostic, span: Span) -> TypedExpr {
        self.diagnostics.push(diagnostic);
        TypedExpr {
            kind: TypedExprKind::Constant(TypedConstant::None),
            ty: Type::Error,
            span,
        }
    }

    /// Returns `cls` of a class method, the first of `first`, which holds its class exactly
    /// (ADR-0025); `None` for any other function.
    fn class_method_parameter(
        &self,
        definition: &Definition<'_>,
        first: Option<&SymbolId>,
    ) -> Option<SymbolId> {
        let class = definition.class?;
        let static_method = self.program.classes[class.0 as usize]
            .static_methods
            .contains(&definition.name);
        (!definition.takes_instance && !static_method)
            .then_some(first.copied())
            .flatten()
    }

    pub(super) fn typed(kind: TypedExprKind, ty: Type, span: Span) -> TypedExpr {
        // A value of a declared abstract collection is the built-in collection it holds
        // (LIB-20, ADR-0086), a value of a literal type a value of its base type (TYP-28,
        // ADR-0110), and a value of `Self` an instance of the method's class (TYP-30).
        let ty = if ty.has_abstract()
            || ty.has_literal()
            || ty.has_self()
            || matches!(ty, Type::Guard(_))
        {
            ty.value_type()
        } else {
            ty
        };
        TypedExpr { kind, ty, span }
    }
}

/// Returns how the signature of `function` spells out a variadic type parameter, if it does.
fn program_spread(
    checker: &BodyChecker<'_>,
    function: FunctionId,
) -> Option<crate::callable_signature::Spread> {
    checker.program.spreads.get(&function).cloned()
}

/// Returns the body of a copy whose `*args: *Ts` is spelled out as parameters, after an
/// assignment of the tuple of them to `args`, so the body reads `args` as the source writes
/// it (GEN-06, ADR-0131); `None` for any other body.
fn spread_prologue(
    spread: Option<crate::callable_signature::Spread>,
    definition: &Definition<'_>,
) -> Option<Vec<Stmt>> {
    let Some(crate::callable_signature::Spread::Tuple { name, parameters }) = spread else {
        return None;
    };
    let span = definition.span;
    let tuple = typy_source::syntax::Expr::Tuple {
        elements: parameters
            .into_iter()
            .map(|id| typy_source::syntax::Expr::Name { id, span })
            .collect(),
        span,
    };
    let assignment = Stmt::Assign {
        targets: vec![typy_source::syntax::Expr::Name { id: name, span }],
        value: tuple,
        span,
    };
    let mut body = vec![assignment];
    body.extend(definition.body.iter().cloned());
    Some(body)
}
