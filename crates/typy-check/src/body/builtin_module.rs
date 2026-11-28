//! Looks up the names of the built-in modules, `math` and `sys` (ADR-0018), for imports,
//! attributes and calls: a name newer than the program's Python floor is not there, and a
//! name TyPy plans or refuses says so.

use typy_diagnostics::{Diagnostic, DiagnosticCode, RuleId, Span};
use typy_source::syntax::Alias;

use super::Program;
use super::import::Imported;
use crate::math::{MathFunction, MathName, math_name};
use crate::sys::{SysConstant, SysName, SysValue, sys_name};
use crate::typed::{TypedConstant, TypedExpr, TypedExprKind};
use crate::types::Type;

/// The standard library modules TyPy provides as built-in modules.
const BUILTIN_MODULES: [&str; 4] = ["math", "sys", "ctypes", "_typy"];

/// The submodule of `math` from Python 3.15 that gives its functions of integers (LIB-26).
pub(crate) const MATH_INTEGER: &str = "math.integer";

/// The functions `math.integer` gives, each also a function of `math`.
const INTEGER_FUNCTIONS: [&str; 6] = ["comb", "factorial", "gcd", "isqrt", "lcm", "perm"];

/// Returns whether `module` is a built-in module of TyPy; a program reads `math.integer` only
/// where its Python floor gives it, which its imports check.
pub(crate) fn is_builtin_module(module: &str) -> bool {
    BUILTIN_MODULES.contains(&module) || module == MATH_INTEGER
}

/// A function of a built-in module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModuleFunction {
    /// A function of `math`.
    Math(MathFunction),
    /// `sys.exit`.
    Exit,
    /// `sys.getrecursionlimit`.
    GetRecursionLimit,
    /// `sys.setrecursionlimit`.
    SetRecursionLimit,
    /// `ctypes.CDLL` or `ctypes.cdll`, as `CtypesFunction::Library` or `Loader` says, whose
    /// calls declare a library (FFI-01).
    LoadLibrary(crate::ctypes::CtypesFunction),
    /// A scalar class of `ctypes`, which a program calls and a declaration names (FFI-03).
    CtypesType(crate::ctypes::CType),
    /// `ctypes.POINTER`, `ctypes.pointer`, `ctypes.byref` and `ctypes.sizeof` (FFI-03).
    Ctypes(crate::ctypes::CtypesFunction),
    /// A function of `_typy`, which the standard library modules call (LIB-30).
    System(crate::system::SystemFunction),
}

/// A value of a built-in module.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BuiltinValue {
    /// A constant of `math`.
    Float(f64),
    /// A value of `sys`.
    Sys(SysValue),
    /// A constant of `sys`.
    SysConstant(SysConstant),
    /// An exception class a module names, such as `ctypes.ArgumentError`.
    Exception(crate::exception::BuiltinException),
}

impl BuiltinValue {
    /// Returns the value as an expression at `span`.
    pub(crate) fn expression(self, span: Span) -> TypedExpr {
        let (kind, ty) = match self {
            Self::Float(value) => (
                TypedExprKind::Constant(TypedConstant::Float(value)),
                Type::Float,
            ),
            Self::Sys(value) => (
                TypedExprKind::SysValue(value),
                match value {
                    SysValue::Argv => Type::List(Box::new(Type::Str)),
                    SysValue::Stdout | SysValue::Stderr | SysValue::Stdin => Type::TextFile,
                    SysValue::VersionInfo => Type::VersionInfo,
                },
            ),
            Self::SysConstant(SysConstant::Int(digits)) => (
                TypedExprKind::Constant(TypedConstant::Int(digits.to_owned())),
                Type::Int,
            ),
            Self::SysConstant(SysConstant::Str(text)) => (
                TypedExprKind::Constant(TypedConstant::Str(text.to_owned())),
                Type::Str,
            ),
            Self::Exception(class) => {
                let of = crate::types::TypeObjectOf::Exception(
                    crate::exception::ExceptionClass::Builtin(class),
                );
                let ty = crate::types::TypeObjectOf::type_of(Some(of.clone()));
                (TypedExprKind::TypeObject(Box::new(of)), ty)
            }
        };
        TypedExpr { kind, ty, span }
    }
}

/// What a name of a built-in module is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BuiltinName {
    Value(BuiltinValue),
    Function(ModuleFunction),
}

fn error(code: u16, span: Span, message: String, rule: RuleId) -> Box<Diagnostic> {
    Box::new(Diagnostic::new(DiagnosticCode::error(code), span, message).with_rule(rule))
}

impl Program {
    /// Returns what `name` is in the built-in module `module`, or why the program cannot use
    /// it.
    pub(crate) fn builtin_lookup(
        &self,
        module: &str,
        name: &str,
        span: Span,
    ) -> Result<BuiltinName, Box<Diagnostic>> {
        if module == "sys" {
            return self.sys_lookup(name, span);
        }
        if module == "ctypes" {
            return Self::ctypes_lookup(name, span);
        }
        if module == "_typy" {
            return crate::system::SystemFunction::named(name)
                .map(|function| BuiltinName::Function(ModuleFunction::System(function)))
                .ok_or_else(|| {
                    error(
                        425,
                        span,
                        format!("module `_typy` has no name `{name}`"),
                        RuleId::LIB_30,
                    )
                });
        }
        // `math.integer` gives the functions of `math` that take integers (LIB-26, PEP 791).
        if module == MATH_INTEGER && !INTEGER_FUNCTIONS.contains(&name) {
            return Err(error(
                425,
                span,
                format!("module `math.integer` has no name `{name}`"),
                RuleId::LIB_26,
            ));
        }
        match math_name(name) {
            None => Err(error(
                425,
                span,
                format!("module `math` has no name `{name}`"),
                RuleId::LIB_05,
            )),
            Some(MathName::Function(function)) if function.since() > self.floor => Err(Box::new(
                Diagnostic::new(
                    DiagnosticCode::error(425),
                    span,
                    format!(
                        "module `math` has no name `{name}` before Python 3.{}",
                        function.since()
                    ),
                )
                .with_rule(RuleId::LIB_05)
                .with_help(format!(
                    "the program's Python floor is 3.{}; set `python-floor = \"3.{}\"` in \
                         typy.toml to use it",
                    self.floor,
                    function.since()
                )),
            )),
            Some(MathName::Function(function)) => {
                Ok(BuiltinName::Function(ModuleFunction::Math(function)))
            }
            Some(MathName::Constant(value)) => Ok(BuiltinName::Value(BuiltinValue::Float(value))),
        }
    }

    /// Returns what `name` of `ctypes` is: `CDLL` and `cdll` load a library, a scalar class
    /// and `POINTER`, `pointer`, `byref` and `sizeof` work on objects (FFI-03), and the rest
    /// is planned.
    fn ctypes_lookup(name: &str, span: Span) -> Result<BuiltinName, Box<Diagnostic>> {
        if name == "CDLL" {
            let library = crate::ctypes::CtypesFunction::Library;
            return Ok(BuiltinName::Function(ModuleFunction::LoadLibrary(library)));
        }
        if name == "ArgumentError" {
            let class = crate::exception::BuiltinException::ArgumentError;
            return Ok(BuiltinName::Value(BuiltinValue::Exception(class)));
        }
        if name == "cdll" {
            let loader = crate::ctypes::CtypesFunction::Loader;
            return Ok(BuiltinName::Function(ModuleFunction::LoadLibrary(loader)));
        }
        if let Some(ty) = crate::ctypes::CType::from_name(name) {
            return Ok(BuiltinName::Function(ModuleFunction::CtypesType(ty)));
        }
        if let Some(function) = crate::ctypes::CtypesFunction::from_name(name) {
            return Ok(BuiltinName::Function(ModuleFunction::Ctypes(function)));
        }
        // These reach CPython's own C API, which a TyPy program does not have.
        if matches!(
            name,
            "pydll" | "PyDLL" | "pythonapi" | "py_object" | "PYFUNCTYPE"
        ) {
            return Err(error(
                202,
                span,
                format!(
                    "`ctypes.{name}` reaches CPython's C API, which a TyPy program does not \
                     have (FFI-16)"
                ),
                RuleId::FFI_16,
            ));
        }
        let (message, rule) = match name {
            "Structure" => (
                "`ctypes.Structure` other than as the one base of a class at module level is \
                 planned for TyPy 0.13 (FFI-11)"
                    .to_owned(),
                RuleId::FFI_11,
            ),
            "Union" => (
                "`ctypes.Union` is planned for TyPy 0.13 (FFI-11)".to_owned(),
                RuleId::FFI_11,
            ),
            "CFUNCTYPE" => (
                "`ctypes.CFUNCTYPE` is planned for TyPy 0.13 (FFI-06)".to_owned(),
                RuleId::FFI_06,
            ),
            _ => (
                format!("`ctypes.{name}` is planned for TyPy 1.0 (FFI-16)"),
                RuleId::FFI_16,
            ),
        };
        Err(error(201, span, message, rule))
    }

    fn sys_lookup(&self, name: &str, span: Span) -> Result<BuiltinName, Box<Diagnostic>> {
        match sys_name(name) {
            Some(SysName::Platform) => Ok(BuiltinName::Value(BuiltinValue::SysConstant(
                SysConstant::Str(self.platform.sys_platform()),
            ))),
            Some(SysName::Value(value)) => Ok(BuiltinName::Value(BuiltinValue::Sys(value))),
            Some(SysName::Exit) => Ok(BuiltinName::Function(ModuleFunction::Exit)),
            Some(SysName::Constant(constant)) => {
                Ok(BuiltinName::Value(BuiltinValue::SysConstant(constant)))
            }
            Some(SysName::GetRecursionLimit) => {
                Ok(BuiltinName::Function(ModuleFunction::GetRecursionLimit))
            }
            Some(SysName::SetRecursionLimit) => {
                Ok(BuiltinName::Function(ModuleFunction::SetRecursionLimit))
            }
            Some(SysName::LazySwitch) => Err(Box::new(
                Diagnostic::new(
                    DiagnosticCode::error(202),
                    span,
                    format!(
                        "`sys.{name}` changes how imports behave from outside the module that \
                         imports, which TyPy does not compile (MOD-09)"
                    ),
                )
                .with_rule(RuleId::MOD_09)
                .with_help("make an import lazy in its own module, with `lazy import` or `__lazy_modules__`"),
            )),
            Some(SysName::Unprovided) => Err(error(
                202,
                span,
                format!("TyPy does not provide `sys.{name}`"),
                RuleId::LIB_04,
            )),
            None => Err(error(
                425,
                span,
                format!("module `sys` has no name `{name}`"),
                RuleId::LIB_04,
            )),
        }
    }

    /// Returns whether the program's Python floor gives `math.integer`, from 3.15 (LIB-26).
    pub(crate) fn has_math_integer(&self) -> bool {
        self.floor >= 15
    }

    /// Returns what `from module import name` binds for a built-in module.
    pub(crate) fn builtin_from(
        &self,
        module: &str,
        alias: &Alias,
    ) -> Result<Imported, Box<Diagnostic>> {
        if module == "math" && alias.name.name == "integer" && self.has_math_integer() {
            return Ok(Imported::Module(math_integer()));
        }
        Ok(
            match self.builtin_lookup(module, &alias.name.name, alias.name.span)? {
                BuiltinName::Value(value) => Imported::ModuleValue(value),
                BuiltinName::Function(function) => Imported::ModuleFunction(function),
            },
        )
    }
}

/// Returns the name of `math.integer` as a module name.
pub(crate) fn math_integer() -> typy_source::ModuleName {
    typy_source::ModuleName::new(MATH_INTEGER).unwrap_or_else(|_| typy_source::ModuleName::main())
}
