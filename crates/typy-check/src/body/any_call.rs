//! Calls of `Any` values (TYP-25, ADR-0128): the call runs the boxed entry of the function the
//! value holds, a hidden function written here for each function the program makes a value
//! of, which binds the arguments as CPython binds them and converts each to its parameter's
//! type.
//!
//! The entry of a function `f` reads, in the names only the compiler writes:
//!
//! ```text
//! def <boxed N>(arguments: list[Any], keywords: dict[str, Any]) -> Any:
//!     <slots> = <bind N>(arguments, keywords)
//!     return f(<slots>[0], <slots>[1], *<as T>(<slots>[2]), key=<slots>[3], **<as K>(<slots>[4]))
//! ```
//!
//! where `<bind N>` is the runtime's binding of the call to `f`'s parameters, one object for
//! each, and `<as T>` converts a value to the `tuple[T, ...]` of `*args` or the `dict[str, T]`
//! of `**kwargs` (ADR-0127).

use typy_diagnostics::{Diagnostics, Span};
use typy_source::syntax::{Constant, Expr, Identifier, Keyword, ParameterKind, Stmt};

use super::nested_function::Closure;
use super::{BodyChecker, Program};
use crate::check::Definition;
use crate::typed::{
    CollectionOperation, FunctionId, FunctionSignature, SignatureParameter, TypedConstant,
    TypedExpr, TypedExprKind,
};
use crate::types::Type;

/// The name of the list of positional arguments a boxed entry takes.
const ARGUMENTS: &str = "arguments";
/// The name of the dict of keyword arguments a boxed entry takes.
const KEYWORDS: &str = "keywords";
/// The name of the variable that holds a boxed entry's binding of its arguments.
const SLOTS: &str = "<slots>";

impl BodyChecker<'_> {
    /// Notes the methods a bound method value may run, each of which a call of an `Any` value
    /// holding the value runs with the instance first (ADR-0128).
    pub(super) fn note_valued(&mut self, methods: &[(crate::typed::ClassId, FunctionId)]) {
        self.program
            .valued
            .extend(methods.iter().map(|(_, method)| *method));
    }

    /// Returns `callee(arguments, keywords)` of an `Any` value: the callee, then the positional
    /// arguments, then the keyword arguments, each held as an `Any` value, in source order, as
    /// CPython evaluates them; the runtime runs the boxed entry of the function it holds.
    pub(super) fn any_call(
        &mut self,
        callee: TypedExpr,
        arguments: &[Expr],
        keywords: &[Keyword],
        span: Span,
    ) -> TypedExpr {
        self.program.calls_any_values = true;
        // The call takes what `*` and `**` unpack itself, so the check of unpacking calls lets
        // it stand.
        self.unpacking_calls.push(span);
        let listed = Expr::List {
            elements: arguments.to_vec(),
            span,
        };
        let positional = self.expression_expecting(&listed, Some(&Type::List(Box::new(Type::Any))));
        let (keys, values) = keywords
            .iter()
            .map(|keyword| {
                let key = keyword.name.as_ref().map(|name| Expr::Constant {
                    value: Constant::Str(name.name.clone()),
                    span: name.span,
                });
                (key, keyword.value.clone())
            })
            .unzip();
        let named = Expr::Dict { keys, values, span };
        let open_dict = Type::Dict(Box::new(Type::Str), Box::new(Type::Any));
        let named = self.expression_expecting(&named, Some(&open_dict));
        Self::typed(
            TypedExprKind::AnyCollection {
                operation: CollectionOperation::Call,
                operands: vec![callee, positional, named],
            },
            Type::Any,
            span,
        )
    }

    /// Returns the call of a name only a boxed entry writes, or `None` for any other name:
    /// `<bind N>(arguments, keywords)`, the binding of a call to the parameters of function
    /// `N`, and `<as N>(value)`, the value converted to the type `N` names.
    pub(super) fn hidden_entry_call(
        &mut self,
        name: &str,
        (arguments, keywords): (&[Expr], &[Keyword]),
        span: Span,
    ) -> Option<TypedExpr> {
        if let Some(number) = hidden_number(name, "<bind ")
            && let [given, named] = arguments
        {
            let function = FunctionId(number);
            let given = self.expression_expecting(given, Some(&Type::List(Box::new(Type::Any))));
            let open_dict = Type::Dict(Box::new(Type::Str), Box::new(Type::Any));
            let named = self.expression_expecting(named, Some(&open_dict));
            let defaults = self.defaults_of(function, span);
            return Some(Self::typed(
                TypedExprKind::AnyBind {
                    function,
                    arguments: Box::new(given),
                    keywords: Box::new(named),
                    defaults: Box::new(defaults),
                },
                Type::List(Box::new(Type::Any)),
                span,
            ));
        }
        // A class method's entry passes its own class by the class's number.
        if let Some(number) = hidden_number(name, "<class object ") {
            let class = crate::typed::ClassId(number);
            let of = crate::types::TypeObjectOf::Instance(
                class,
                self.program.classes[number as usize].name.clone(),
            );
            return Some(Self::typed(
                TypedExprKind::TypeObject(Box::new(of.clone())),
                crate::types::TypeObjectOf::type_of(Some(of)),
                span,
            ));
        }
        // A boxed constructor makes an instance of its class by the class's number.
        if let Some(number) = hidden_number(name, "<class ") {
            return Some(self.new_instance(
                crate::typed::ClassId(number),
                arguments,
                keywords,
                span,
            ));
        }
        let number = hidden_number(name, "<as ")?;
        let [value] = arguments else {
            return None;
        };
        let target = self.program.hidden_targets.get(number as usize)?.clone();
        let value = self.expression(value);
        Some(Self::converted(value, Some(&target)))
    }

    /// Returns a list of the defaults of `function`'s parameters, in order, each held as an
    /// `Any` value; a field a dataclass makes with a factory takes `None` there, as no call
    /// through `Any` reaches one yet.
    fn defaults_of(&self, function: FunctionId, span: Span) -> TypedExpr {
        let signature = &self.program.signatures[function.0 as usize];
        let values = signature
            .parameters
            .iter()
            .filter(|parameter| parameter.default.is_some() || parameter.default_call.is_some())
            .map(|parameter| {
                let constant = parameter.default.clone().unwrap_or(TypedConstant::None);
                let ty = constant.ty();
                let value = Self::typed(TypedExprKind::Constant(constant), ty, span);
                Self::converted(value, Some(&Type::Any))
            })
            .collect();
        Self::typed(
            TypedExprKind::List(values),
            Type::List(Box::new(Type::Any)),
            span,
        )
    }

    /// Writes and checks the boxed entry of `function` and returns it, or `None` when the
    /// entry does not check, which leaves calls through `Any` raising `TypeError` for it.
    pub(crate) fn boxed_entry(&mut self, function: FunctionId) -> Option<FunctionId> {
        let typed = self.program.functions.get(function.0 as usize)?.as_ref()?;
        let (name, span) = (typed.name.clone(), typed.span);
        let signature = self.program.signatures[function.0 as usize].clone();
        let entry = self.program.next_function();
        let entry_signature = entry_signature();
        self.program.signatures.push(entry_signature.clone());
        self.program.functions.push(None);
        // A nested function or a `lambda` is called through the function object the entry
        // captures; any other function is called directly by its number.
        let (callee, closure) = if self.program.closures.contains_key(&function) {
            let held = format!("<boxed callee {}>", function.0);
            let ty = Type::Callable {
                parameters: signature
                    .parameters
                    .iter()
                    .map(|parameter| parameter.ty.clone())
                    .collect(),
                returns: Box::new(signature.returns.clone()),
            };
            let closure = Closure::adapting(&held, function, ty);
            self.program.closures.insert(entry, closure.variables());
            (held, Some(closure))
        } else {
            (format!("<function {} {name}>", function.0), None)
        };
        let bound = Expr::Call {
            function: Box::new(Expr::Name {
                id: format!("<bind {}>", function.0),
                span,
            }),
            arguments: vec![
                Expr::Name {
                    id: ARGUMENTS.to_owned(),
                    span,
                },
                Expr::Name {
                    id: KEYWORDS.to_owned(),
                    span,
                },
            ],
            keywords: Vec::new(),
            span,
        };
        // A class method takes its own class, which each class has a copy of (ADR-0025), in
        // place of the class the binding gives for `cls`.
        let class_method = self
            .program
            .classes
            .iter()
            .find(|info| info.class_methods.iter().any(|(_, each)| *each == function))
            .map(|info| info.id);
        let call = match class_method {
            Some(class) => {
                let own = Expr::Call {
                    function: Box::new(Expr::Name {
                        id: format!("<class object {}>", class.0),
                        span,
                    }),
                    arguments: Vec::new(),
                    keywords: Vec::new(),
                    span,
                };
                self.entry_call(&callee, (&signature, 1), vec![own], span)
            }
            None => self.entry_call(&callee, (&signature, 0), Vec::new(), span),
        };
        let statements = [
            Stmt::Assign {
                targets: vec![Expr::Name {
                    id: SLOTS.to_owned(),
                    span,
                }],
                value: bound,
                span,
            },
            Stmt::Return {
                value: Some(call),
                span,
            },
        ];
        let name = format!("<boxed {}>", function.0);
        let shown = self.program.functions[function.0 as usize]
            .as_ref()
            .map_or_else(|| name.clone(), |typed| typed.qualified_name.clone());
        Some(self.checked_entry(entry, (&name, &shown), &statements, closure, span))
    }

    /// Writes and checks the boxed constructor of `class`, whose `__init__` is `init`, and
    /// returns it: it binds the call with a placeholder for `self`, so CPython's counts in its
    /// messages hold, then makes an instance.
    pub(crate) fn boxed_constructor(
        &mut self,
        class: crate::typed::ClassId,
        init: Option<FunctionId>,
    ) -> FunctionId {
        let span = self.program.classes[class.0 as usize].span;
        let entry = self.program.next_function();
        let entry_signature = entry_signature();
        self.program.signatures.push(entry_signature.clone());
        self.program.functions.push(None);
        let Some(init) = init else {
            let statements = self.plain_construction(class, span);
            return self.check_entry(entry, class, &statements, span);
        };
        let signature = self.program.signatures[init.0 as usize].clone();
        let given = Expr::List {
            elements: vec![
                Expr::Constant {
                    value: Constant::None,
                    span,
                },
                Expr::Starred {
                    value: Box::new(Expr::Name {
                        id: ARGUMENTS.to_owned(),
                        span,
                    }),
                    span,
                },
            ],
            span,
        };
        let bound = Expr::Call {
            function: Box::new(Expr::Name {
                id: format!("<bind {}>", init.0),
                span,
            }),
            arguments: vec![
                given,
                Expr::Name {
                    id: KEYWORDS.to_owned(),
                    span,
                },
            ],
            keywords: Vec::new(),
            span,
        };
        let callee = format!("<class {}>", class.0);
        let call = self.entry_call(&callee, (&signature, 1), Vec::new(), span);
        let statements = [
            Stmt::Assign {
                targets: vec![Expr::Name {
                    id: SLOTS.to_owned(),
                    span,
                }],
                value: bound,
                span,
            },
            Stmt::Return {
                value: Some(call),
                span,
            },
        ];
        self.check_entry(entry, class, &statements, span)
    }

    /// Returns the body of the boxed constructor of `class`, which has no `__init__`: an
    /// argument raises CPython's `TypeError`, `C() takes no arguments`, and no argument makes
    /// an instance.
    fn plain_construction(&self, class: crate::typed::ClassId, span: Span) -> Vec<Stmt> {
        let name = |id: &str| Expr::Name {
            id: id.to_owned(),
            span,
        };
        let message = format!(
            "{}() takes no arguments",
            self.program.classes[class.0 as usize].name
        );
        let refused = Expr::Call {
            function: Box::new(name("TypeError")),
            arguments: vec![Expr::Constant {
                value: Constant::Str(message),
                span,
            }],
            keywords: Vec::new(),
            span,
        };
        let raised = || Stmt::Raise {
            exception: Some(refused.clone()),
            cause: None,
            span,
        };
        // `or` takes operands of one type, so each is tested on its own.
        let refuse_when = |given: &str| Stmt::If {
            test: name(given),
            body: vec![raised()],
            orelse: Vec::new(),
            span,
        };
        vec![
            refuse_when(ARGUMENTS),
            refuse_when(KEYWORDS),
            Stmt::Return {
                value: Some(Expr::Call {
                    function: Box::new(name(&format!("<class {}>", class.0))),
                    arguments: Vec::new(),
                    keywords: Vec::new(),
                    span,
                }),
                span,
            },
        ]
    }

    /// Checks `statements` as the body of the boxed constructor `entry` of `class`, and
    /// returns it.
    fn check_entry(
        &mut self,
        entry: FunctionId,
        class: crate::typed::ClassId,
        statements: &[Stmt],
        span: Span,
    ) -> FunctionId {
        let name = format!("<boxed class {}>", class.0);
        let shown = self.program.classes[class.0 as usize].name.clone();
        self.checked_entry(entry, (&name, &shown), statements, None, span)
    }

    /// Checks `statements` as the body of the boxed entry `entry`, named `name`, which calls
    /// `shown`, and returns it. An entry whose body does not check, as one with a parameter no
    /// `Any` value converts to, raises `TypeError` instead, so a call through `Any` never runs
    /// code that cannot work.
    fn checked_entry(
        &mut self,
        entry: FunctionId,
        (name, shown): (&str, &str),
        statements: &[Stmt],
        closure: Option<Closure>,
        span: Span,
    ) -> FunctionId {
        let mut found = Diagnostics::new();
        let definition = entry_definition(name, statements, span);
        Self::check_body_of(
            self.program,
            entry,
            &definition,
            closure.clone(),
            &mut found,
        );
        if found.is_empty() {
            return entry;
        }
        let message = format!(
            "{shown}() has a parameter of a type an Any argument does not convert to in TyPy"
        );
        let refused = [Stmt::Raise {
            exception: Some(Expr::Call {
                function: Box::new(Expr::Name {
                    id: "TypeError".to_owned(),
                    span,
                }),
                arguments: vec![Expr::Constant {
                    value: Constant::Str(message),
                    span,
                }],
                keywords: Vec::new(),
                span,
            }),
            cause: None,
            span,
        }];
        let definition = entry_definition(name, &refused, span);
        let mut ignored = Diagnostics::new();
        Self::check_body_of(self.program, entry, &definition, closure, &mut ignored);
        entry
    }

    /// Returns the call of `callee`, the name the entry reaches the function by, with
    /// `arguments`, then each slot of the binding from `first` on passed as the function's
    /// `signature` takes it.
    fn entry_call(
        &mut self,
        callee: &str,
        (signature, first): (&FunctionSignature, usize),
        mut arguments: Vec<Expr>,
        span: Span,
    ) -> Expr {
        let slot = |index: usize| Expr::Subscript {
            value: Box::new(Expr::Name {
                id: SLOTS.to_owned(),
                span,
            }),
            index: Box::new(Expr::Constant {
                value: Constant::Int(index.to_string()),
                span,
            }),
            span,
        };
        let mut keywords = Vec::new();
        for (index, parameter) in signature.parameters.iter().enumerate().skip(first) {
            match parameter.kind {
                ParameterKind::PositionalOnly | ParameterKind::Normal => {
                    arguments.push(slot(index));
                }
                ParameterKind::KeywordOnly => keywords.push(Keyword {
                    name: Some(Identifier {
                        name: parameter.name.clone(),
                        span,
                    }),
                    value: slot(index),
                    span,
                }),
                ParameterKind::VarPositional => arguments.push(Expr::Starred {
                    value: Box::new(self.converted_slot(slot(index), parameter, span)),
                    span,
                }),
                ParameterKind::VarKeyword => keywords.push(Keyword {
                    name: None,
                    value: self.converted_slot(slot(index), parameter, span),
                    span,
                }),
            }
        }
        Expr::Call {
            function: Box::new(Expr::Name {
                id: callee.to_owned(),
                span,
            }),
            arguments,
            keywords,
            span,
        }
    }

    /// Returns `<as N>(slot)`, the slot of `*args` or `**kwargs` converted to the parameter's
    /// own type, a `tuple[T, ...]` or a `dict[str, T]`.
    fn converted_slot(&mut self, slot: Expr, parameter: &SignatureParameter, span: Span) -> Expr {
        let number = self.program.hidden_targets.len();
        self.program.hidden_targets.push(parameter.ty.clone());
        Expr::Call {
            function: Box::new(Expr::Name {
                id: format!("<as {number}>"),
                span,
            }),
            arguments: vec![slot],
            keywords: Vec::new(),
            span,
        }
    }
}

impl Program {
    /// Writes the boxed entry of each function the program makes a value of, when it calls an
    /// `Any` value, each checked in its own module (ADR-0128).
    pub(crate) fn write_boxed_entries(&mut self, diagnostics: &mut Diagnostics) {
        if !self.calls_any_values {
            return;
        }
        let valued: Vec<FunctionId> = self.valued.iter().copied().collect();
        for function in valued {
            let module = self
                .functions
                .get(function.0 as usize)
                .and_then(Option::as_ref)
                .map(|typed| typed.module.clone());
            let Some(module) = module else {
                continue;
            };
            let Some(context) = self.context_of(&module) else {
                continue;
            };
            let current = self.swap_module_context(context);
            let entry = BodyChecker::new(self, diagnostics, None).boxed_entry(function);
            self.swap_module_context(current);
            if let Some(entry) = entry {
                self.boxed.insert(function, entry);
            }
        }
        for class in self.constructible_classes() {
            let init = self.method(class, "__init__");
            let module = self.class_modules.get(class.0 as usize).cloned();
            let Some(context) = module.and_then(|module| self.context_of(&module)) else {
                continue;
            };
            let current = self.swap_module_context(context);
            let entry = BodyChecker::new(self, diagnostics, None).boxed_constructor(class, init);
            self.swap_module_context(current);
            self.boxed_classes.insert(class, entry);
        }
    }

    /// Returns the classes a call of an `Any` value may make an instance of: those of plain
    /// instances, which no factory of a dataclass field fills yet; an exception class, an
    /// enum, a protocol, an abstract class and a generic one are called otherwise.
    fn constructible_classes(&self) -> Vec<crate::typed::ClassId> {
        self.classes
            .iter()
            .map(|info| info.id)
            .filter(|class| {
                let info = &self.classes[class.0 as usize];
                info.exception.is_none()
                    && !self.is_protocol(*class)
                    && !self.is_opaque_class(*class)
                    && self.abstract_methods(*class).is_empty()
                    && self
                        .enum_method(*class, crate::class_type::ENUM_LOOKUP)
                        .is_none()
                    && matches!(self.instance_type(*class), Type::Instance(_))
                    && self.method(*class, "__init__").is_none_or(|init| {
                        self.signatures[init.0 as usize]
                            .parameters
                            .iter()
                            .all(|parameter| parameter.default_call.is_none())
                    })
            })
            .collect()
    }
}

/// Returns the definition of a boxed entry named `name`, of the entry signature, whose body is
/// `statements`.
fn entry_definition<'body>(name: &str, statements: &'body [Stmt], span: Span) -> Definition<'body> {
    Definition {
        name: name.to_owned(),
        qualified_name: name.to_owned(),
        class: None,
        takes_instance: false,
        copy_of: None,
        home: None,
        signature: entry_signature(),
        type_parameters: Vec::new(),
        parameters: vec![(ARGUMENTS.to_owned(), span), (KEYWORDS.to_owned(), span)],
        body: statements,
        span,
    }
}

/// Returns the signature of a boxed entry: a list of positional arguments and a dict of
/// keyword arguments, each held as `Any` values, and an `Any` result.
fn entry_signature() -> FunctionSignature {
    let parameter = |name: &str, ty: Type| SignatureParameter {
        name: name.to_owned(),
        ty,
        default: None,
        default_call: None,
        kind: ParameterKind::Normal,
    };
    FunctionSignature {
        parameters: vec![
            parameter(ARGUMENTS, Type::List(Box::new(Type::Any))),
            parameter(
                KEYWORDS,
                Type::Dict(Box::new(Type::Str), Box::new(Type::Any)),
            ),
        ],
        returns: Type::Any,
    }
}

/// Returns `N` of a hidden name `prefix N>`.
fn hidden_number(name: &str, prefix: &str) -> Option<u32> {
    name.strip_prefix(prefix)?.strip_suffix('>')?.parse().ok()
}
