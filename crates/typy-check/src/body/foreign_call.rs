//! Checks what a program does with `ctypes`: the library a declaration loads, and each call
//! of a function its `argtypes` and `restype` declare, with the arguments `ctypes` converts
//! and the objects it passes by reference (FFI-01 to FFI-03, ADR-0047, ADR-0048).

use std::collections::BTreeMap;

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::{Expr, Identifier, Keyword};

use super::BodyChecker;
use crate::check::ctypes_declarations::{DeclaredFunction, ModuleDeclarations};
use crate::ctypes::{CData, CType, ForeignFunction, ForeignLibrary};
use crate::typed::CDataExpr;
use crate::typed::{TypedExpr, TypedExprKind};
use crate::types::Type;

/// The `ctypes` declarations of every module, and the libraries and functions the checked
/// program uses.
#[derive(Clone, Debug, Default)]
pub(crate) struct Foreign {
    /// The declarations of each module, by its name.
    declarations: BTreeMap<String, ModuleDeclarations>,
    /// The libraries, indexed by `Type::ForeignLibrary`.
    pub(crate) libraries: Vec<ForeignLibrary>,
    /// The module and the variable each library is declared and bound in.
    sites: Vec<(String, String)>,
    /// The functions, indexed by `TypedExprKind::ForeignCall`.
    pub(crate) functions: Vec<ForeignFunction>,
    /// The callbacks, indexed by `CDataExpr::Callback` (FFI-06).
    pub(crate) callbacks: Vec<crate::ctypes::ForeignCallback>,
    /// The module and the call of each callback, which a body checked again finds.
    callback_sites: Vec<(String, Span)>,
    /// The `ctypes.Structure` subclasses, by their number (ADR-0049).
    structures: Vec<std::sync::Arc<crate::ctypes::StructureClass>>,
}

impl Foreign {
    /// Sets the declarations each module makes, and the program's structures.
    pub(crate) fn set_declarations(
        &mut self,
        declarations: BTreeMap<String, ModuleDeclarations>,
        structures: Vec<std::sync::Arc<crate::ctypes::StructureClass>>,
    ) {
        self.declarations = declarations;
        self.structures = structures;
    }

    /// Returns the `ctypes` class a module-level assignment of `module` binds to `name`.
    pub(crate) fn alias(&self, module: &str, name: &str) -> Option<CData> {
        self.declarations.get(module)?.aliases.get(name).cloned()
    }

    /// Returns the program's structure and union classes, by their numbers.
    pub(crate) fn structures(&self) -> &[std::sync::Arc<crate::ctypes::StructureClass>] {
        &self.structures
    }

    /// Returns the structure class a hidden name a structure class statement became stands
    /// for.
    pub(crate) fn structure_named(&self, name: &str) -> Option<CData> {
        let id = crate::check::ctypes_declarations::hidden_id(name)?;
        let class = self.structures.get(id as usize)?;
        Some(CData::Structure(std::sync::Arc::clone(class)))
    }

    /// Returns the index of the library that the call at `call` in `module` declares,
    /// registering it the first time.
    fn library(&mut self, module: &str, call: Span) -> Option<u32> {
        let declared = self.declarations.get(module)?.library_at(call)?.clone();
        let site = (module.to_owned(), declared.variable.clone());
        let index = self
            .sites
            .iter()
            .position(|each| *each == site)
            .unwrap_or_else(|| {
                self.libraries.push(ForeignLibrary {
                    name: declared.name,
                });
                self.sites.push(site);
                self.sites.len() - 1
            });
        u32::try_from(index).ok()
    }

    /// Returns the library a hidden name of a hidden function reads, when it is one.
    pub(crate) fn library_read(&self, name: &str) -> Option<u32> {
        library_named(name).filter(|library| (*library as usize) < self.libraries.len())
    }

    /// Returns the index of the library a module binds to `variable`, registering it the first
    /// time.
    fn library_of(&mut self, module: &str, variable: &str) -> Option<u32> {
        let call = self
            .declarations
            .get(module)?
            .libraries
            .iter()
            .find(|library| library.variable == variable)?
            .call;
        self.library(module, call)
    }

    /// Returns the module and the variable library `library` is declared and bound in.
    pub(crate) fn site(&self, library: u32) -> Option<&(String, String)> {
        self.sites.get(library as usize)
    }

    /// Returns what the declarations of library `library` declare of `function`.
    pub(crate) fn declared(&self, library: u32, function: &str) -> Option<&DeclaredFunction> {
        let (module, variable) = self.site(library)?;
        self.declarations.get(module)?.function(variable, function)
    }

    /// Returns, for each library the program declares, its module, its variable and what its
    /// declarations declare of `function`.
    fn every_declaration<'a>(
        &'a self,
        function: &'a str,
    ) -> impl Iterator<Item = (&'a str, &'a str, Option<&'a DeclaredFunction>)> {
        self.declarations
            .iter()
            .flat_map(move |(module, declarations)| {
                declarations.libraries.iter().map(move |library| {
                    (
                        module.as_str(),
                        library.variable.as_str(),
                        declarations.function(&library.variable, function),
                    )
                })
            })
    }

    /// Returns the index of `function` of `library`, registering it the first time.
    fn function(
        &mut self,
        library: u32,
        name: &str,
        parameters: &[CData],
        result: Option<CData>,
    ) -> u32 {
        let index = self
            .functions
            .iter()
            .position(|each| !each.indirect && each.library == library && each.name == name)
            .unwrap_or_else(|| {
                self.functions.push(ForeignFunction {
                    library,
                    name: name.to_owned(),
                    parameters: parameters.to_vec(),
                    result,
                    indirect: false,
                });
                self.functions.len() - 1
            });
        u32::try_from(index).unwrap_or(u32::MAX)
    }

    /// Returns the index of the callback the call at `span` of `module` makes, when a check
    /// of the body made it before.
    pub(crate) fn callback_at(&self, module: &str, span: Span) -> Option<u32> {
        let index = self
            .callback_sites
            .iter()
            .position(|(each, at)| each == module && *at == span)?;
        u32::try_from(index).ok()
    }

    /// Forgets the callbacks whose hidden functions are `first` or later, which a look at a
    /// body made and gives back: they are the last ones kept, so the others keep their
    /// indexes.
    pub(crate) fn forget_callbacks_from(&mut self, first: crate::typed::FunctionId) {
        let kept = self
            .callbacks
            .iter()
            .take_while(|callback| callback.function < first)
            .count();
        self.callbacks.truncate(kept);
        self.callback_sites.truncate(kept);
    }

    /// Keeps `callback`, which the call at `span` of `module` makes, and returns its index
    /// (FFI-06).
    pub(crate) fn add_callback(
        &mut self,
        callback: crate::ctypes::ForeignCallback,
        (module, span): (&str, Span),
    ) -> u32 {
        self.callbacks.push(callback);
        self.callback_sites.push((module.to_owned(), span));
        u32::try_from(self.callbacks.len() - 1).unwrap_or(u32::MAX)
    }

    /// Returns the index of the call through a function pointer of `prototype`, registering it
    /// the first time (FFI-06).
    pub(crate) fn indirect_function(&mut self, prototype: &crate::ctypes::Prototype) -> u32 {
        let index = self
            .functions
            .iter()
            .position(|each| {
                each.indirect
                    && each.parameters == prototype.parameters
                    && each.result == prototype.result
            })
            .unwrap_or_else(|| {
                self.functions.push(ForeignFunction {
                    library: 0,
                    name: "CFunctionType".to_owned(),
                    parameters: prototype.parameters.clone(),
                    result: prototype.result.clone(),
                    indirect: true,
                });
                self.functions.len() - 1
            });
        u32::try_from(index).unwrap_or(u32::MAX)
    }
}

/// Returns the name no program can write by which a hidden function the compiler writes reads
/// library `library`, whichever module declares it (FFI-09).
pub(super) fn hidden_library(library: u32) -> String {
    format!("<library {library}>")
}

/// Returns the library a hidden name of `hidden_library` reads.
fn library_named(name: &str) -> Option<u32> {
    name.strip_prefix("<library ")?
        .strip_suffix('>')?
        .parse()
        .ok()
}

fn refused(span: Span, message: String, rule: RuleId, help: &str) -> Diagnostic {
    Diagnostic::new(DiagnosticCode::error(430), span, message)
        .with_rule(rule)
        .with_help(help.to_owned())
}

/// What a call through a library value calls: the library it is registered under, the name
/// messages give it, its `argtypes` and its `restype`.
pub(super) type Resolved = (u32, String, Vec<CData>, Option<CData>);

impl BodyChecker<'_> {
    /// Returns the library the call at `span` declares, when it is a module's declaration of
    /// one: its value is the library's immortal object (FFI-09).
    pub(super) fn foreign_library(&mut self, span: Span) -> Option<TypedExpr> {
        let module = self.program.module.clone();
        let library = self.program.foreign.library(&module, span)?;
        Some(Self::typed(
            TypedExprKind::ForeignLibrary(library),
            Type::ForeignLibrary(Some(library)),
            span,
        ))
    }

    /// Checks `receiver.function(arguments)` on a library value: a call of the C function its
    /// declarations describe, after the library value when that is no variable (FFI-02,
    /// FFI-09). A value of `ctypes.CDLL` may hold any library, so it calls a function that
    /// every library of the program declares alike (ADR-0164).
    pub(super) fn foreign_call(
        &mut self,
        receiver: TypedExpr,
        function: &Identifier,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> TypedExpr {
        let typed_arguments: Vec<TypedExpr> = arguments
            .iter()
            .map(|argument| self.foreign_argument(argument))
            .collect();
        let Type::ForeignLibrary(library) = receiver.ty else {
            unreachable!("only a library value reaches a foreign call")
        };
        let resolved = match library {
            Some(library) => self.declared_call(library, &function.name, span),
            None => self.call_through_any_library(&function.name, span),
        };
        let (library, name, parameters, result) = match resolved {
            Ok(resolved) => resolved,
            Err(refused) => return self.error(*refused, span),
        };
        if let Some(keyword) = keywords.first() {
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(404),
                    keyword.span,
                    format!("`{name}` is a C function, which takes positional arguments only"),
                )
                .with_rule(RuleId::FFI_02),
                span,
            );
        }
        if typed_arguments.len() != parameters.len() {
            let wanted = parameters.len();
            let given = typed_arguments.len();
            return self.error(
                Diagnostic::new(
                    DiagnosticCode::error(404),
                    span,
                    format!(
                        "`{name}` takes {wanted} argument{}, as its `argtypes` declare, and \
                         {given} {} given",
                        if wanted == 1 { "" } else { "s" },
                        if given == 1 { "was" } else { "were" },
                    ),
                )
                .with_rule(RuleId::FFI_02),
                span,
            );
        }
        self.foreign_arguments(&name, &typed_arguments, &parameters);
        let ty = result.as_ref().map_or(Type::NoneType, CData::result_type);
        let index = self
            .program
            .foreign
            .function(library, &function.name, &parameters, result);
        let call = Self::typed(
            TypedExprKind::ForeignCall {
                function: index,
                arguments: typed_arguments,
            },
            ty,
            span,
        );
        Self::after_receiver(receiver, call)
    }

    /// Returns `value` after `receiver` is evaluated for its effects, unless it is a variable
    /// or a library itself, which have none.
    pub(super) fn after_receiver(receiver: TypedExpr, value: TypedExpr) -> TypedExpr {
        if matches!(
            receiver.kind,
            TypedExprKind::Local(_)
                | TypedExprKind::ModuleVariable(_)
                | TypedExprKind::ForeignLibrary(_)
        ) {
            return value;
        }
        let (ty, span) = (value.ty.clone(), value.span);
        Self::typed(
            TypedExprKind::Sequence {
                first: Box::new(receiver),
                then: Box::new(value),
            },
            ty,
            span,
        )
    }

    /// Returns what library `library` declares of `function`, called at `span`, or the error
    /// for a function it does not declare whole, or one called at module level before its
    /// module declares it.
    pub(super) fn declared_call(
        &self,
        library: u32,
        function: &str,
        span: Span,
    ) -> Result<Resolved, Box<Diagnostic>> {
        let (module, variable) = self
            .program
            .foreign
            .site(library)
            .cloned()
            .unwrap_or_default();
        let name = format!("{variable}.{function}");
        let declared = self.program.foreign.declared(library, function).cloned();
        let Some((parameters, result, declared_at)) = declared.and_then(|declared| {
            Some((
                declared.parameters?,
                declared.result?.c_type(),
                declared.declared,
            ))
        }) else {
            return Err(Box::new(refused(
                span,
                format!("`{name}` is called without both its `argtypes` and its `restype`"),
                RuleId::FFI_02,
                "assign `argtypes` and `restype` at module level before the first call",
            )));
        };
        if module == self.program.module && !self.in_function() && span.start() < declared_at {
            return Err(Box::new(refused(
                span,
                format!("`{name}` is called before its `argtypes` and `restype` are assigned"),
                RuleId::FFI_02,
                "move the call after the assignments",
            )));
        }
        Ok((library, name, parameters, result))
    }

    /// Returns what every library of the program declares of `function`, which a call through
    /// `ctypes.CDLL` makes whichever library the value holds, or the error when one library
    /// does not declare it whole or two declare it differently.
    fn call_through_any_library(
        &mut self,
        function: &str,
        span: Span,
    ) -> Result<Resolved, Box<Diagnostic>> {
        let mut found: Option<(String, String, Vec<CData>, Option<CData>)> = None;
        for (module, variable, declared) in self.program.foreign.every_declaration(function) {
            let whole = declared.and_then(|declared| {
                Some((
                    declared.parameters.clone()?,
                    declared.result.clone()?.c_type(),
                ))
            });
            let Some((parameters, result)) = whole else {
                return Err(Box::new(refused(
                    span,
                    format!(
                        "`{function}` is called through a `ctypes.CDLL` value, and the library \
                         `{variable}` of module `{module}` does not declare both its `argtypes` \
                         and its `restype`"
                    ),
                    RuleId::FFI_02,
                    "declare the function on every library of the program, or call it through \
                     the library's own variable",
                )));
            };
            match &found {
                Some((_, _, own, own_result)) if *own != parameters || *own_result != result => {
                    return Err(Box::new(
                        Diagnostic::new(
                            DiagnosticCode::error(201),
                            span,
                            format!(
                                "`{function}` called through a `ctypes.CDLL` value that libraries \
                                 declare differently is planned for TyPy 1.0 (FFI-16)"
                            ),
                        )
                        .with_rule(RuleId::FFI_16)
                        .with_help("call it through the library's own variable"),
                    ));
                }
                Some(_) => {}
                None => {
                    found = Some((module.to_owned(), variable.to_owned(), parameters, result));
                }
            }
        }
        let Some((module, variable, parameters, result)) = found else {
            return Err(Box::new(refused(
                span,
                format!(
                    "`{function}` is called through a `ctypes.CDLL` value, and no library of the \
                     program declares it"
                ),
                RuleId::FFI_02,
                "declare a library with `ctypes.CDLL` at module level, and the function's \
                 `argtypes` and `restype`",
            )));
        };
        let library = self
            .program
            .foreign
            .library_of(&module, &variable)
            .unwrap_or_default();
        Ok((library, function.to_owned(), parameters, result))
    }

    /// Reports each argument of `name` whose type its `ctypes` type does not take; a
    /// `c_bool` argument takes any value with a truth.
    pub(super) fn foreign_arguments(
        &mut self,
        name: &str,
        arguments: &[TypedExpr],
        parameters: &[CData],
    ) {
        for (position, (argument, parameter)) in arguments.iter().zip(parameters).enumerate() {
            if argument.ty.has_error() {
                continue;
            }
            // `byref` of an object, written in the call or held as a value, passes the
            // object's address (FFI-10).
            let (ty, by_reference) = match &argument.ty {
                Type::CtypesReference(class) => (Type::CData(class.as_ref().clone()), true),
                other => (
                    other.clone(),
                    matches!(argument.kind, TypedExprKind::CData(CDataExpr::Reference(_))),
                ),
            };
            if *parameter == CData::Scalar(CType::Bool) && !by_reference {
                self.check_truth(argument);
                continue;
            }
            if !parameter.accepts(&ty, by_reference) {
                let given = if by_reference {
                    format!("`byref` of {}", ty.with_article())
                } else {
                    ty.with_article()
                };
                self.diagnostics.push(
                    Diagnostic::new(
                        DiagnosticCode::error(404),
                        argument.span,
                        format!(
                            "argument {} of `{name}` is {given}, where its `argtypes` take {}",
                            position + 1,
                            parameter.argument_types()
                        ),
                    )
                    .with_rule(RuleId::FFI_03),
                );
            }
        }
    }

    /// Returns the error for a call of `ctypes.CDLL` or `ctypes.cdll.LoadLibrary` that is not
    /// a module's declaration of a library.
    pub(super) fn misplaced_library(&mut self, arguments: &[Expr], span: Span) -> TypedExpr {
        for argument in arguments {
            self.expression(argument);
        }
        self.error(
            refused(
                span,
                "a library is declared at module level and bound to a name, as \
                 `library = ctypes.CDLL(\"name\")`"
                    .to_owned(),
                RuleId::FFI_01,
                "load the library once, at module level, and call its functions through the name",
            ),
            span,
        )
    }
}
