//! The names, members and parameters a Python after 3.12 adds to the standard library modules
//! TyPy gives in Python, which the program's own modules read only from the Python floor that
//! adds them (LIB-32), as `math` gives its names (LIB-05).

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Keyword};

use super::{BodyChecker, Program};
use crate::check::Definition;
use crate::typed::{ClassId, FunctionId, TypedExpr};
use crate::types::Type;

/// A parameter a Python after 3.12 adds to a function of the standard library.
#[derive(Clone, Debug)]
pub(crate) struct AddedParameter {
    /// The name messages give the function: a class for its constructor.
    function: String,
    /// The parameter's position in the signature, the instance counted.
    position: usize,
    name: String,
    /// The minor version of the Python 3 that adds the parameter.
    minor: u8,
}

impl Program {
    /// Notes the parameters a later Python adds to the functions `definitions` of the standard
    /// library module `module`, the first of which has the position `first`.
    pub(super) fn note_added_parameters(
        &mut self,
        module: &str,
        first: usize,
        definitions: &[Definition<'_>],
    ) {
        for (index, definition) in definitions.iter().enumerate() {
            let qualified = &definition.qualified_name;
            // A class's constructor takes the parameters of its `__init__`.
            let constructor = qualified.strip_suffix(".__init__");
            let added: Vec<AddedParameter> = definition
                .signature
                .parameters
                .iter()
                .enumerate()
                .filter_map(|(position, parameter)| {
                    let name = &parameter.name;
                    let minor = typy_source::name_added_in(module, &format!("{qualified}({name})"))
                        .or_else(|| {
                            let class = constructor?;
                            typy_source::name_added_in(module, &format!("{class}({name})"))
                        })?;
                    Some(AddedParameter {
                        function: constructor.unwrap_or(qualified).to_owned(),
                        position,
                        name: name.clone(),
                        minor,
                    })
                })
                .collect();
            if !added.is_empty() {
                let function = FunctionId(super::program::id(first + index));
                self.added_parameters.insert(function, added);
            }
        }
    }

    /// Returns true when the module being checked is one of the program's own, which reads
    /// the standard library as the Python of its floor has it.
    fn reads_at_floor(&self) -> bool {
        !typy_source::is_embedded_path(&self.path)
    }

    /// Returns true when `module` is a standard library module TyPy gives in Python.
    fn is_library(&self, module: &str) -> bool {
        self.modules
            .iter()
            .any(|checked| checked.name == module && typy_source::is_embedded_path(&checked.path))
    }

    /// Returns the error for `name` of the standard library module `module`, read under a
    /// Python floor below the one that adds it.
    pub(super) fn added_name(&self, module: &str, name: &str, span: Span) -> Option<Diagnostic> {
        if !self.reads_at_floor() || !self.is_library(module) {
            return None;
        }
        let minor = typy_source::name_added_in(module, name).filter(|minor| *minor > self.floor)?;
        let message = format!("module `{module}` has no name `{name}` before Python 3.{minor}");
        Some(self.below_floor(message, minor, span))
    }

    /// Returns the error for the member `name` of an instance of `class`, or of `class`
    /// itself, when the class of the standard library that defines it has it only from a
    /// Python above the floor.
    pub(super) fn added_member(
        &self,
        class: ClassId,
        name: &str,
        span: Span,
    ) -> Option<Diagnostic> {
        if !self.reads_at_floor() {
            return None;
        }
        let mut current = Some(class);
        while let Some(each) = current {
            let info = &self.classes[each.0 as usize];
            let module = &self.class_modules[each.0 as usize];
            let qualified = format!("{}.{name}", info.name);
            if self.is_library(module)
                && let Some(minor) = typy_source::name_added_in(module, &qualified)
            {
                let message = format!(
                    "`{}` has no attribute `{name}` before Python 3.{minor}",
                    info.name
                );
                return (minor > self.floor).then(|| self.below_floor(message, minor, span));
            }
            // The first class that defines the member decides, as an override of a later
            // Python's member, such as `datetime.strptime` of `date.strptime`, is the class's own.
            let own = info.method(name);
            let base = info.base;
            if own.is_some()
                && own != base.and_then(|base| self.classes[base.0 as usize].method(name))
            {
                return None;
            }
            current = base;
        }
        None
    }

    fn below_floor(&self, message: String, minor: u8, span: Span) -> Diagnostic {
        Diagnostic::new(DiagnosticCode::error(425), span, message)
            .with_rule(RuleId::LIB_32)
            .with_help(format!(
                "the program's Python floor is 3.{}; set `python-floor = \"3.{minor}\"` in \
                 typy.toml to use it",
                self.floor
            ))
    }
}

impl BodyChecker<'_> {
    /// Returns the error for a call of `function` that passes a parameter a later Python adds,
    /// under an earlier floor: by keyword, or by position after the first `skip` parameters.
    pub(super) fn added_arguments(
        &mut self,
        function: FunctionId,
        skip: usize,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> Option<TypedExpr> {
        if !self.program.reads_at_floor() {
            return None;
        }
        let floor = self.program.floor;
        // Past a `*` argument, the positions are known only when the program runs.
        let positional = arguments
            .iter()
            .position(|argument| matches!(argument, Expr::Starred { .. }))
            .unwrap_or(arguments.len());
        let (parameter, at) = self
            .program
            .added_parameters
            .get(&function)?
            .iter()
            .filter(|parameter| parameter.minor > floor)
            .find_map(|parameter| {
                let by_keyword = keywords.iter().find_map(|keyword| {
                    keyword
                        .name
                        .as_ref()
                        .filter(|name| name.name == parameter.name)
                        .map(|name| name.span)
                });
                let by_position = parameter
                    .position
                    .checked_sub(skip)
                    .filter(|index| *index < positional)
                    .map(|index| arguments[index].span());
                by_keyword.or(by_position).map(|at| (parameter.clone(), at))
            })?;
        let message = format!(
            "`{}` has no parameter `{}` before Python 3.{}",
            parameter.function, parameter.name, parameter.minor
        );
        let diagnostic = self.program.below_floor(message, parameter.minor, at);
        for argument in arguments {
            self.expression(argument);
        }
        for keyword in keywords {
            self.expression(&keyword.value);
        }
        Some(self.error(diagnostic, span))
    }

    /// Returns the error for the member `name` read or called through `value`, an instance of
    /// a class or the class itself, that a later Python adds to the standard library.
    pub(super) fn added_member_of(
        &self,
        value: &Type,
        name: &str,
        span: Span,
    ) -> Option<Diagnostic> {
        let class = match value {
            Type::TypeObject(Some(of)) => Self::program_class(of),
            other => other.class_id(),
        }?;
        self.program.added_member(class, name, span)
    }
}
