//! `Any` values converted to the declared types where a program reads them (TYP-25, ADR-0125,
//! ADR-0127, ADR-0129).
//!
//! The runtime converts a value to a type a test of its class decides, and to a container of
//! such items. A value of any other type a program declares converts through a hidden
//! function written for the type, which reads the value as CPython would use it:
//!
//! | Declared type | The hidden function returns |
//! | --- | --- |
//! | `list[T]`, `set[T]`, `tuple[T, ...]` | a new container of each item converted to `T` |
//! | `dict[K, V]` | a new dict of each key and value converted |
//! | `tuple[A, B]` | a tuple of the value's items, of as many |
//! | `T \| None` | `None`, or the value converted to `T` |
//! | `Callable[[A], R]` | a function that calls the value, its result converted to `R` |
//!
//! Each raises `TypeError` for a value of another type, as the runtime's conversion does.

use typy_diagnostics::Span;
use typy_source::syntax::{CompareOperator, Expr, Stmt};

use super::BodyChecker;
use super::hidden_function::{HiddenFunction, positional};
use super::hidden_syntax::Write;
use crate::typed::{Argument, FunctionId, Passed, TypedExpr, TypedExprKind};
use crate::types::Type;

/// The name of the value a conversion function takes.
const VALUE: &str = "value";

impl BodyChecker<'_> {
    /// Returns the `Any` value `value` converted to `target` when the program runs, which
    /// raises `TypeError` for a value of another type; a value of a type no `Any` value
    /// converts to stays `Any`, for the caller to report.
    pub(super) fn converted_from_any(&mut self, value: TypedExpr, target: &Type) -> TypedExpr {
        let converted = Self::converted(value, Some(target));
        if converted.ty != Type::Any || target.is_open() {
            return converted;
        }
        // A generic body is checked and never compiled, so an `Any` value where a type
        // parameter is declared is that type there, and each copy converts it to its own
        // (ADR-0142).
        if target.has_parameter() {
            return TypedExpr {
                ty: target.clone(),
                ..converted
            };
        }
        // A type that holds an error was reported where it is written.
        if target.has_error() {
            return TypedExpr {
                ty: Type::Error,
                ..converted
            };
        }
        let Some(function) = self.conversion_function(target, converted.span) else {
            return converted;
        };
        Self::called(function, converted, target.clone())
    }

    /// Returns the `Any` value `value` as the affixes of `startswith` or `endswith` of a
    /// `text`, a `str` or `bytes`: one affix, which CPython takes as it takes a tuple of it,
    /// or a tuple of them.
    pub(super) fn any_affixes(&mut self, value: TypedExpr, text: &Type) -> TypedExpr {
        let span = value.span;
        let target = Type::TupleOf(Box::new(text.clone()));
        let key = format!("affixes {text:?}");
        let function = if let Some(found) = self.program.any_conversions.get(&key) {
            *found
        } else {
            let write = Write { span };
            let class = if *text == Type::Bytes { "bytes" } else { "str" };
            let statements = [
                write.when(
                    write.is_instance(write.name(VALUE), class),
                    vec![write.returns(write.tuple(vec![write.name(VALUE)]))],
                ),
                write.returns(self.written_as(write, write.name(VALUE), &target)),
            ];
            let hidden = HiddenFunction {
                name: "<affixes>",
                parameters: vec![positional(VALUE, Type::Any)],
                returns: target.clone(),
            };
            let function = self.hidden_function(hidden, &statements, span).ok();
            self.program.any_conversions.insert(key, function);
            function
        };
        // The body of the affixes checks, so the function is always there.
        function.map_or(value.clone(), |function| {
            Self::called(function, value, target)
        })
    }

    /// Returns the call of the hidden function `function` with `value`, of type `ty`.
    fn called(function: FunctionId, value: TypedExpr, ty: Type) -> TypedExpr {
        let span = value.span;
        Self::typed(
            TypedExprKind::Call {
                function,
                arguments: vec![Argument {
                    parameter: 0,
                    passed: Passed::Position,
                    value,
                }],
                dispatch: false,
            },
            ty,
            span,
        )
    }

    /// Returns the hidden function that converts an `Any` value to `target`, written the first
    /// time the program needs it; `None` for a type no `Any` value converts to.
    fn conversion_function(&mut self, target: &Type, span: Span) -> Option<FunctionId> {
        let key = format!("{target:?}");
        if let Some(found) = self.program.any_conversions.get(&key) {
            return *found;
        }
        // While the body is checked, the type has no conversion: a body that needs it again,
        // as `type[C] | None` does when `type[C]` has none, reads its value as `Any` and is
        // refused, where it would write the same function without end.
        self.program.any_conversions.insert(key.clone(), None);
        let write = Write { span };
        let statements = self.conversion_body(write, target)?;
        let hidden = HiddenFunction {
            name: "<from any>",
            parameters: vec![positional(VALUE, Type::Any)],
            returns: target.clone(),
        };
        let function = self.hidden_function(hidden, &statements, span).ok();
        self.program.any_conversions.insert(key, function);
        function
    }

    /// Returns the body of the conversion of `value` to `target`, or `None` for a type no
    /// `Any` value converts to.
    fn conversion_body(&mut self, write: Write, target: &Type) -> Option<Vec<Stmt>> {
        let value = || write.name(VALUE);
        let each = || write.name("item");
        let statements = match target {
            Type::Optional(inner) => vec![
                write.when(
                    write.compare(value(), CompareOperator::Is, write.none()),
                    vec![write.returns(write.none())],
                ),
                write.returns(self.written_as(write, value(), inner)),
            ],
            Type::List(item) | Type::Set(item) => {
                let kind = if matches!(target, Type::Set(_)) {
                    "set"
                } else {
                    "list"
                };
                let element = self.written_as(write, each(), item);
                let made = write.comprehension(element, each(), value(), kind == "set");
                vec![holds(write, kind, target, None), write.returns(made)]
            }
            Type::TupleOf(item) => {
                let element = self.written_as(write, each(), item);
                let made = write.comprehension(element, each(), value(), false);
                vec![
                    holds(write, "tuple", target, None),
                    write.returns(write.call_name("tuple", vec![made])),
                ]
            }
            Type::Dict(key, entry) => {
                let pair = write.tuple(vec![write.name("key"), write.name("entry")]);
                let made = write.dict_comprehension(
                    (
                        self.written_as(write, write.name("key"), key),
                        self.written_as(write, write.name("entry"), entry),
                    ),
                    pair,
                    write.call(write.attribute(value(), "items"), Vec::new()),
                );
                vec![holds(write, "dict", target, None), write.returns(made)]
            }
            Type::Tuple(items) => {
                let made = items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| self.written_as(write, write.item(value(), index), item))
                    .collect();
                vec![
                    holds(write, "tuple", target, Some(items.len())),
                    write.returns(write.tuple(made)),
                ]
            }
            Type::Callable {
                parameters,
                returns,
            } => {
                let names: Vec<String> = (0..parameters.len())
                    .map(|index| format!("argument{index}"))
                    .collect();
                let call = write.call(value(), names.iter().map(|name| write.name(name)).collect());
                let result = self.written_as(write, call, returns);
                vec![write.returns(write.lambda(&names, result))]
            }
            _ => return None,
        };
        Some(statements)
    }
}

/// Returns the test that `value` holds a container of the built-in type `kind`, of `length`
/// items when given, which raises the `TypeError` the runtime's conversion raises otherwise:
/// `Any holds str, not list[int | str]`.
fn holds(write: Write, kind: &str, target: &Type, length: Option<usize>) -> Stmt {
    let value = || write.name(VALUE);
    let class = write.attribute(write.call_name("type", vec![value()]), "__name__");
    let other_kind = write.compare(class.clone(), CompareOperator::NotEq, write.text(kind));
    let message = write.add(
        write.add(write.text("Any holds "), class),
        write.text(&format!(", not {target}")),
    );
    let refused = vec![write.raise_type_error(message)];
    let Some(length) = length else {
        return write.when(other_kind, refused);
    };
    // `or` takes operands of one type, both `bool` here.
    let other_length = write.compare(
        write.length(value()),
        CompareOperator::NotEq,
        write.int(length),
    );
    write.when(
        Expr::BoolOp {
            operator: typy_source::syntax::BoolOperator::Or,
            values: vec![other_kind, other_length],
            span: write.span,
        },
        refused,
    )
}
