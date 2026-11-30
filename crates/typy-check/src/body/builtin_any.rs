//! Built-in functions, and methods of built-in types, held as `Any` values (TYP-25, ADR-0129):
//! a hidden function that takes the arguments of a call as a boxed entry takes them, a list
//! and a dict of `str` keys, and so is its own boxed entry. It checks the keywords and counts
//! the arguments, then calls the built-in with them, each converted where the built-in reads
//! it.

use typy_diagnostics::Span;
use typy_source::syntax::{BoolOperator, CompareOperator, Expr, Keyword, Stmt};

use super::BodyChecker;
use super::hidden_function::{HiddenFunction, positional};
use super::hidden_syntax::Write;
use crate::builtin::Builtin;
use crate::typed::{BuiltinValue, FunctionId, TypedExpr, TypedExprKind};
use crate::types::Type;

/// The name of the list of positional arguments the hidden function takes.
const ARGUMENTS: &str = "arguments";
/// The name of the dict of keyword arguments it takes.
const KEYWORDS: &str = "keywords";

/// What a call that does not give a keyword passes for it.
#[derive(Clone, Copy)]
pub(super) enum Missing {
    /// This text.
    Text(&'static str),
    /// This `bool`.
    Bool(bool),
    /// Nothing: the keyword is passed only when the call gives it, and `None` given for it is
    /// no value either, as for `key`.
    Nothing,
    /// Nothing: the keyword is passed only when the call gives it, as `default` of `max`.
    Absent,
}

/// How a built-in held as `Any` takes the arguments of a call.
#[derive(Clone, Copy)]
pub(super) struct Takes {
    /// The fewest positional arguments.
    pub(super) least: usize,
    /// The most, `None` for any number.
    pub(super) most: Option<usize>,
    /// The keywords, each with what a call that does not give it passes.
    pub(super) keywords: &'static [(&'static str, Missing)],
    /// True for `max` and `min`, which take one iterable or several values: the values are
    /// passed as one list.
    pub(super) values: bool,
}

impl Takes {
    /// Returns a built-in of `least` to `most` positional arguments and no keywords.
    pub(super) const fn positional(least: usize, most: usize) -> Self {
        Self {
            least,
            most: Some(most),
            keywords: &[],
            values: false,
        }
    }
}

/// Returns how `builtin` takes a call through `Any`, or `None` for one TyPy holds as a value
/// only where a `Callable` gives its types, such as `enumerate`, which runs only as a loop's
/// source.
const fn takes(builtin: Builtin) -> Option<Takes> {
    Some(match builtin {
        Builtin::Abs
        | Builtin::All
        | Builtin::Any
        | Builtin::Bin
        | Builtin::Callable
        | Builtin::Chr
        | Builtin::Hash
        | Builtin::Hex
        | Builtin::Iter
        | Builtin::Len
        | Builtin::Oct
        | Builtin::Ord
        | Builtin::Repr => Takes::positional(1, 1),
        Builtin::Divmod | Builtin::IsInstance | Builtin::IsSubclass => Takes::positional(2, 2),
        Builtin::Format | Builtin::Next | Builtin::Round | Builtin::Sum | Builtin::Open => {
            Takes::positional(1, 2)
        }
        Builtin::Input => Takes::positional(0, 1),
        Builtin::Pow => Takes::positional(2, 3),
        Builtin::Sorted => Takes {
            least: 1,
            most: Some(1),
            keywords: &[("key", Missing::Nothing), ("reverse", Missing::Bool(false))],
            values: false,
        },
        Builtin::Max | Builtin::Min => Takes {
            least: 1,
            most: None,
            keywords: &[("key", Missing::Nothing), ("default", Missing::Absent)],
            values: true,
        },
        Builtin::Print => Takes {
            least: 0,
            most: None,
            keywords: &[
                ("sep", Missing::Text(" ")),
                ("end", Missing::Text("\n")),
                ("flush", Missing::Bool(false)),
            ],
            values: false,
        },
        _ => return None,
    })
}

impl BodyChecker<'_> {
    /// Returns the built-in function `builtin` as an `Any` value, or `None` for one TyPy holds
    /// only as a `Callable` its context types.
    pub(super) fn builtin_any_value(&mut self, builtin: Builtin, span: Span) -> Option<TypedExpr> {
        let takes = takes(builtin)?;
        let name = builtin.name();
        let function = self.any_entry(
            (name, name),
            takes,
            BuiltinValue::Function,
            &|write: Write, arguments, keywords| {
                write.call_with(write.name(name), arguments, keywords)
            },
            span,
        )?;
        Some(Self::converted(
            Self::entry_value(function, span),
            Some(&Type::Any),
        ))
    }

    /// Returns the method `method` of the built-in type `class`, read through the type, as
    /// an `Any` value: a call passes the value it runs on first.
    pub(super) fn builtin_any_method(
        &mut self,
        (class, method): (&str, &str),
        receiver: &Type,
        span: Span,
    ) -> Option<FunctionId> {
        let found = crate::method::Method::of(receiver, method)?;
        let signature = found.signature(receiver);
        let mut least = 1;
        let mut most = Some(1);
        for parameter in &signature.parameters {
            use crate::method::ParameterKind as Kind;
            match parameter.kind {
                Kind::Positional | Kind::Either => {
                    most = most.map(|most| most + 1);
                    if parameter.required {
                        least += 1;
                    }
                }
                Kind::Rest => most = None,
                Kind::Keyword => {}
            }
        }
        let keywords: &'static [(&'static str, Missing)] = if method == "sort" {
            &[("key", Missing::Nothing), ("reverse", Missing::Bool(false))]
        } else {
            &[]
        };
        let takes = Takes {
            least,
            most,
            keywords,
            values: false,
        };
        // A method of a collection runs on the collection the value holds, whatever its
        // items; one of text converts its receiver first.
        let converts = matches!(class, "str" | "bytes" | "bytearray").then(|| {
            let number = self.program.hidden_targets.len();
            self.program.hidden_targets.push(receiver.clone());
            format!("<as {number}>")
        });
        let qualified = format!("{class}.{method}");
        let write_call = move |write: Write, mut arguments: Vec<Expr>, keywords: Vec<Keyword>| {
            let receiver = arguments.remove(0);
            let receiver = match &converts {
                Some(converted) => write.call_name(converted, vec![receiver]),
                None => receiver,
            };
            write.call_with(write.attribute(receiver, method), arguments, keywords)
        };
        self.any_entry(
            (method, &qualified),
            takes,
            BuiltinValue::Method,
            &write_call,
            span,
        )
    }

    /// Returns the hidden function that runs a call of a built-in held as `Any`, named
    /// `name` and shown in messages as `shown`, written the first time the program needs it.
    pub(super) fn any_entry(
        &mut self,
        (name, shown): (&str, &str),
        takes: Takes,
        kind: BuiltinValue,
        call: &dyn Fn(Write, Vec<Expr>, Vec<Keyword>) -> Expr,
        span: Span,
    ) -> Option<FunctionId> {
        let key = format!("any {shown}");
        if let Some(found) = self.program.any_conversions.get(&key) {
            return *found;
        }
        let write = Write { span };
        let statements = entry_body(write, shown, takes, call);
        let hidden = HiddenFunction {
            name,
            parameters: vec![
                positional(ARGUMENTS, Type::List(Box::new(Type::Any))),
                positional(
                    KEYWORDS,
                    Type::Dict(Box::new(Type::Str), Box::new(Type::Any)),
                ),
            ],
            returns: Type::Any,
        };
        // The function takes a call through `Any` as it is: it is its own boxed entry.
        let function = self
            .hidden_function(hidden, &statements, span)
            .ok()
            .inspect(|function| {
                self.program
                    .add_builtin_value(&key, vec![Type::Any; 2], *function, kind);
                self.program.boxed.insert(*function, *function);
            });
        self.program.any_conversions.insert(key, function);
        function
    }

    /// Returns the value of `function`, a hidden function a call through `Any` runs.
    pub(super) fn entry_value(function: FunctionId, span: Span) -> TypedExpr {
        let ty = Type::Callable {
            parameters: vec![
                Type::List(Box::new(Type::Any)),
                Type::Dict(Box::new(Type::Str), Box::new(Type::Any)),
            ],
            returns: Box::new(Type::Any),
        };
        Self::typed(TypedExprKind::FunctionValue(function), ty, span)
    }
}

/// Returns the body of the hidden function of `shown`, a built-in that `takes` arguments as
/// it says, whose `call` writes the call of the built-in with its positional arguments and
/// its keywords.
fn entry_body(
    write: Write,
    shown: &str,
    takes: Takes,
    call: &dyn Fn(Write, Vec<Expr>, Vec<Keyword>) -> Expr,
) -> Vec<Stmt> {
    let count = || write.length(write.name(ARGUMENTS));
    let mut statements = vec![keyword_check(write, shown, takes)];
    if let Some(most) = takes.most {
        for given in takes.least..=most {
            let arguments = (0..given)
                .map(|index| write.item(write.name(ARGUMENTS), index))
                .collect::<Vec<_>>();
            statements.push(write.when(
                write.compare(count(), CompareOperator::Eq, write.int(given)),
                keyword_calls(write, takes, &arguments, call),
            ));
        }
        statements.push(count_refused(write, shown, takes));
    } else {
        if takes.least > 0 {
            statements.push(count_refused(write, shown, takes));
        }
        if takes.values {
            // One argument is the iterable, and several are the values, as a list.
            let one = vec![write.item(write.name(ARGUMENTS), 0)];
            statements.push(write.when(
                write.compare(count(), CompareOperator::Eq, write.int(1)),
                keyword_calls(write, takes, &one, call),
            ));
            let several = vec![write.name(ARGUMENTS)];
            statements.extend(keyword_calls(write, takes, &several, call));
            return statements;
        }
        let arguments = vec![write.starred(write.name(ARGUMENTS))];
        statements.extend(keyword_calls(write, takes, &arguments, call));
    }
    statements
}

/// Returns the test that refuses a keyword the built-in does not take, as CPython does.
fn keyword_check(write: Write, shown: &str, takes: Takes) -> Stmt {
    if takes.keywords.is_empty() {
        return write.when(
            write.name(KEYWORDS),
            vec![
                write
                    .raise_type_error(write.text(&format!("{shown}() takes no keyword arguments"))),
            ],
        );
    }
    let key = || write.name("key");
    let others = takes
        .keywords
        .iter()
        .map(|(name, _)| write.compare(key(), CompareOperator::NotEq, write.text(name)))
        .collect();
    let message = write.add(
        write.add(
            write.text(&format!("{shown}() got an unexpected keyword argument '")),
            key(),
        ),
        write.text("'"),
    );
    write.each(
        "key",
        write.name(KEYWORDS),
        vec![write.when(
            Expr::BoolOp {
                operator: BoolOperator::And,
                values: others,
                span: write.span,
            },
            vec![write.raise_type_error(message)],
        )],
    )
}

/// Returns the statements that call the built-in with `arguments` and each keyword: one the
/// call may leave out is passed only when given, so each choice of them has its own call.
fn keyword_calls(
    write: Write,
    takes: Takes,
    arguments: &[Expr],
    call: &dyn Fn(Write, Vec<Expr>, Vec<Keyword>) -> Expr,
) -> Vec<Stmt> {
    let mut passed: Vec<Keyword> = Vec::new();
    let mut optional = Vec::new();
    for (name, missing) in takes.keywords {
        let given = || {
            write.call(
                write.attribute(write.name(KEYWORDS), "get"),
                vec![write.text(name)],
            )
        };
        match missing {
            Missing::Absent => optional.push((
                *name,
                write.compare(write.text(name), CompareOperator::In, write.name(KEYWORDS)),
                given(),
            )),
            Missing::Text(text) => passed.push(write.keyword(
                Some(name),
                write.call(
                    write.attribute(write.name(KEYWORDS), "get"),
                    vec![write.text(name), write.text(text)],
                ),
            )),
            Missing::Bool(value) => passed.push(write.keyword(
                Some(name),
                write.call(
                    write.attribute(write.name(KEYWORDS), "get"),
                    vec![
                        write.text(name),
                        Expr::Constant {
                            value: typy_source::syntax::Constant::Bool(*value),
                            span: write.span,
                        },
                    ],
                ),
            )),
            Missing::Nothing => optional.push((
                *name,
                write.compare(given(), CompareOperator::IsNot, write.none()),
                given(),
            )),
        }
    }
    choices(write, arguments, &passed, &optional, call)
}

/// Returns the calls for each choice of the `optional` keywords, each with the test that the
/// call gives it and its value.
fn choices(
    write: Write,
    arguments: &[Expr],
    passed: &[Keyword],
    optional: &[(&str, Expr, Expr)],
    call: &dyn Fn(Write, Vec<Expr>, Vec<Keyword>) -> Expr,
) -> Vec<Stmt> {
    let Some(((name, test, given), rest)) = optional.split_first() else {
        return vec![write.returns(call(write, arguments.to_vec(), passed.to_vec()))];
    };
    let mut with = passed.to_vec();
    with.push(write.keyword(Some(name), given.clone()));
    let mut statements =
        vec![write.when(test.clone(), choices(write, arguments, &with, rest, call))];
    statements.extend(choices(write, arguments, passed, rest, call));
    statements
}

/// Returns the `raise` of the `TypeError` for a call of the wrong number of positional
/// arguments, as CPython words it for a built-in.
fn count_refused(write: Write, shown: &str, takes: Takes) -> Stmt {
    let count = || write.length(write.name(ARGUMENTS));
    let given = || write.call_name("str", vec![count()]);
    let plural = |number: usize| if number == 1 { "argument" } else { "arguments" };
    let worded =
        |text: String| write.add(write.add(write.text(&text), given()), write.text(" given)"));
    let too_few = worded(format!(
        "{shown}() takes at least {} {} (",
        takes.least,
        plural(takes.least)
    ));
    match takes.most {
        Some(most) if most == takes.least => {
            let exactly = if most == 1 {
                "exactly one argument".to_owned()
            } else {
                format!("exactly {most} arguments")
            };
            write.raise_type_error(worded(format!("{shown}() takes {exactly} (")))
        }
        Some(most) => Stmt::If {
            test: write.compare(count(), CompareOperator::Lt, write.int(takes.least)),
            body: vec![write.raise_type_error(too_few)],
            orelse: vec![write.raise_type_error(worded(format!(
                "{shown}() takes at most {most} {} (",
                plural(most)
            )))],
            span: write.span,
        },
        None => write.when(
            write.compare(count(), CompareOperator::Lt, write.int(takes.least)),
            vec![write.raise_type_error(too_few)],
        ),
    }
}
