//! Built-in types and built-in exception classes held as `Any` values and called (TYP-25,
//! ADR-0129). Their type objects are the runtime's own, which hold no boxed constructor, so a
//! call of an `Any` value runs the program's dispatcher: a hidden function that tests the
//! callee against each built-in type the program reads as a value, calls the hidden function
//! that makes a value of that type, and passes any other callee to the runtime.

use typy_diagnostics::{Diagnostics, Span};
use typy_source::syntax::{CompareOperator, Stmt};

use super::builtin_any::Takes;
use super::hidden_function::{HiddenFunction, positional};
use super::hidden_syntax::Write;
use super::{BodyChecker, Program};
use crate::exception::ExceptionClass;
use crate::typed::{BuiltinValue, FunctionId, FunctionSignature};
use crate::types::{Type, TypeObjectOf};

/// The name of the value a dispatcher calls.
const CALLEE: &str = "callee";
/// The name of the list of positional arguments.
const ARGUMENTS: &str = "arguments";
/// The name of the dict of keyword arguments.
const KEYWORDS: &str = "keywords";

/// The built-in types a value of `type(value)` may be, which a program that reads the type of
/// a value may call through `Any`.
const COMMON: [&str; 9] = [
    "int", "float", "str", "bool", "list", "tuple", "set", "dict", "bytes",
];

/// Returns how the built-in type `name` takes a call, or `None` for one written apart, such as
/// `dict`, or for a built-in exception class, which takes any positional arguments.
fn takes(name: &str) -> Option<Takes> {
    Some(match name {
        "int" => Takes::positional(0, 2),
        "float" | "str" | "bool" | "bytes" | "bytearray" | "list" | "tuple" | "set" => {
            Takes::positional(0, 1)
        }
        "range" | "slice" => Takes::positional(1, 3),
        "type" => Takes::positional(1, 1),
        _ => return None,
    })
}

/// Returns the parameters of a dispatcher: the callee, the positional arguments and the
/// keyword arguments, each held as `Any` values.
fn dispatcher_parameters() -> Vec<crate::typed::SignatureParameter> {
    vec![
        positional(CALLEE, Type::Any),
        positional(ARGUMENTS, Type::List(Box::new(Type::Any))),
        positional(
            KEYWORDS,
            Type::Dict(Box::new(Type::Str), Box::new(Type::Any)),
        ),
    ]
}

impl BodyChecker<'_> {
    /// Notes the built-in type or built-in exception class `of`, read as a value, which a call
    /// of an `Any` value may call.
    pub(super) fn note_type_value(&mut self, of: &TypeObjectOf) {
        let name = match of {
            TypeObjectOf::Exception(ExceptionClass::Builtin(builtin)) => builtin.name(),
            TypeObjectOf::Int
            | TypeObjectOf::Float
            | TypeObjectOf::Bool
            | TypeObjectOf::Str
            | TypeObjectOf::Bytes
            | TypeObjectOf::Bytearray
            | TypeObjectOf::List
            | TypeObjectOf::Tuple
            | TypeObjectOf::Set
            | TypeObjectOf::Dict
            | TypeObjectOf::Type
            | TypeObjectOf::Range
            | TypeObjectOf::Slice => of.name(),
            _ => return,
        };
        self.note_type_named(name);
    }

    /// Returns the type object a class name or a built-in type name gives as a value, noted
    /// as a value a call of an `Any` value may call.
    pub(super) fn noted_type_object(
        &mut self,
        name: &str,
        span: Span,
    ) -> Option<crate::typed::TypedExpr> {
        let of = self.type_object_of(name)?;
        self.note_type_value(&of);
        Some(Self::type_object_value(of, span))
    }

    /// Notes the built-in types `type(value)` may give, which the program may call.
    pub(super) fn note_dynamic_types(&mut self) {
        for name in COMMON {
            self.note_type_named(name);
        }
    }

    fn note_type_named(&mut self, name: &str) {
        if !self.program.valued_types.iter().any(|each| each == name) {
            self.program.valued_types.push(name.to_owned());
        }
    }

    /// Returns the dispatcher of calls of `Any` values, whose body the end of the check writes.
    pub(super) fn call_dispatcher(&mut self, span: Span) -> FunctionId {
        if let Some((function, _)) = self.program.call_dispatcher {
            return function;
        }
        let function = self.program.next_function();
        self.program.signatures.push(FunctionSignature {
            parameters: dispatcher_parameters(),
            returns: Type::Any,
        });
        self.program.functions.push(None);
        self.program.call_dispatcher = Some((function, span));
        function
    }

    /// Writes the body of the dispatcher `function`: a test of the callee against each
    /// built-in type the program reads as a value, then the runtime's call of any other.
    fn write_dispatcher(&mut self, function: FunctionId, span: Span) {
        let write = Write { span };
        let mut statements = Vec::new();
        let entries: Vec<(String, FunctionId)> = self
            .program
            .valued_types
            .clone()
            .into_iter()
            .filter_map(|name| self.type_entry(&name, span).map(|entry| (name, entry)))
            .collect();
        for (name, entry) in entries {
            let made = write.call_name(
                &format!("<function {} {name}>", entry.0),
                vec![write.name(ARGUMENTS), write.name(KEYWORDS)],
            );
            statements.push(write.when(
                write.compare(write.name(CALLEE), CompareOperator::Is, write.name(&name)),
                vec![write.returns(made)],
            ));
        }
        statements.push(write.returns(write.call_name(
            "<call>",
            vec![
                write.name(CALLEE),
                write.name(ARGUMENTS),
                write.name(KEYWORDS),
            ],
        )));
        let hidden = HiddenFunction {
            name: "<call any>",
            parameters: dispatcher_parameters(),
            returns: Type::Any,
        };
        // The body calls only what checks, so it has no error of its own.
        let _ = self.hidden_function_at(function, hidden, &statements, span);
    }

    /// Returns the hidden function that makes a value of the built-in type or exception class
    /// `name` from a call through `Any`.
    fn type_entry(&mut self, name: &str, span: Span) -> Option<FunctionId> {
        if name == "dict" {
            return self.dict_entry(span);
        }
        let takes = takes(name).unwrap_or(Takes {
            least: 0,
            most: None,
            keywords: &[],
            values: false,
        });
        let called = name.to_owned();
        let call = move |write: Write, arguments, keywords| {
            write.call_with(write.name(&called), arguments, keywords)
        };
        self.any_entry((name, name), takes, BuiltinValue::Type, &call, span)
    }

    /// Returns the hidden function that makes a dict from a call through `Any`: of the keyword
    /// arguments, or of one mapping or iterable of pairs and then the keyword arguments. The
    /// dispatcher, written once, makes it once.
    fn dict_entry(&mut self, span: Span) -> Option<FunctionId> {
        let write = Write { span };
        let count = || write.length(write.name(ARGUMENTS));
        let made = || write.name("made");
        let statements: Vec<Stmt> = vec![
            write.when(
                write.compare(count(), CompareOperator::Eq, write.int(0)),
                vec![write.returns(write.call_name("dict", vec![write.name(KEYWORDS)]))],
            ),
            write.when(
                write.compare(count(), CompareOperator::Gt, write.int(1)),
                vec![write.raise_type_error(write.add(
                    write.text("dict expected at most 1 argument, got "),
                    write.call_name("str", vec![count()]),
                ))],
            ),
            write.assign(
                "made",
                write.call_name("dict", vec![write.item(write.name(ARGUMENTS), 0)]),
            ),
            write.each(
                "name",
                write.name(KEYWORDS),
                vec![write.store(
                    write.subscript(made(), write.name("name")),
                    write.subscript(write.name(KEYWORDS), write.name("name")),
                )],
            ),
            write.returns(made()),
        ];
        let hidden = HiddenFunction {
            name: "dict",
            parameters: vec![
                positional(ARGUMENTS, Type::List(Box::new(Type::Any))),
                positional(
                    KEYWORDS,
                    Type::Dict(Box::new(Type::Str), Box::new(Type::Any)),
                ),
            ],
            returns: Type::Any,
        };
        self.hidden_function(hidden, &statements, span).ok()
    }
}

impl Program {
    /// Writes the body of the dispatcher of calls of `Any` values, once every module is
    /// checked and so every built-in type the program reads as a value is known.
    pub(crate) fn write_call_dispatcher(&mut self, diagnostics: &mut Diagnostics) {
        let Some((function, span)) = self.call_dispatcher else {
            return;
        };
        BodyChecker::new(self, diagnostics, None).write_dispatcher(function, span);
    }
}
