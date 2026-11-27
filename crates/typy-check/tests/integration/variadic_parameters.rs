//! Tests of type variable tuples and parameter specifications through the public API
//! (GEN-06, ADR-0131): the forms each takes, what is refused, and calls through a function
//! value that keeps its signature.

use crate::common::{app, messages};

/// Returns the code and the message of the first diagnostic of `source`.
fn first(source: &str) -> (String, String) {
    let found = messages(source);
    let (code, message, _) = found.first().cloned().unwrap_or_default();
    (code, message)
}

const LOGGED: &str = "\
from collections.abc import Callable


def logged[**P, R](function: Callable[P, R]) -> Callable[P, R]:
    def inner(*args: P.args, **kwargs: P.kwargs) -> R:
        return function(*args, **kwargs)

    return inner


@logged
def greet(name: str, *, punctuation: str = '!') -> str:
    return name + punctuation
";

#[test]
fn gen_06_variadic_type_parameters_are_refused_out_of_their_places() {
    let cases = [
        (
            "def f[**P](value: P) -> None:\n    pass\n",
            "the parameter specification `P` names the parameters",
        ),
        (
            "def f[**P](*args: P.args, **kwargs: P.kwargs) -> None:\n    held: P.args = args\n",
            "`.args` of a parameter specification types `*args` and `**kwargs` only",
        ),
        (
            "from typing import Concatenate\ndef f[**P](value: Concatenate[int, P]) -> None:\n    pass\n",
            "`Concatenate` lists the parameters of a `Callable`",
        ),
        (
            "from collections.abc import Callable\nfrom typing import Concatenate\n\
             def f(value: Callable[Concatenate[int, str], int]) -> None:\n    pass\n",
            "`Concatenate` ends with a parameter specification",
        ),
        (
            "def f[*Ts](value: tuple[*int]) -> None:\n    pass\n",
            "`*` in an annotation unpacks a type variable tuple",
        ),
        (
            "def f[*Ts](*args: *Ts) -> dict[str, *Ts]:\n    return {}\n",
            "`*Ts` stands among the items of a tuple",
        ),
        (
            "def f[*Ts](*args: *Ts) -> dict[str, *int]:\n    return {}\n",
            "`*` in an annotation unpacks a type variable tuple",
        ),
        (
            "def f[**P](*args: P.kwargs, **kwargs: P.kwargs) -> None:\n    pass\n",
            "`.kwargs` of a parameter specification types `*args` and `**kwargs` only",
        ),
        (
            "from collections.abc import Callable\nfrom typing import Concatenate\n\
             def f[**P](value: Callable[Concatenate[()], int]) -> None:\n    pass\n",
            "`Concatenate` ends with a parameter specification",
        ),
        (
            "from collections.abc import Callable\nfrom typing import Concatenate\n\
             def f(value: Callable[Concatenate[int], int]) -> None:\n    pass\n",
            "`Concatenate` ends with a parameter specification",
        ),
        (
            "from collections.abc import Callable\n\
             def f(value: Callable[list[int], int]) -> None:\n    pass\n",
            "a `Callable` annotation names its parameter types and its result",
        ),
    ];
    for (source, wanted) in cases {
        let (code, message) = first(source);
        assert_eq!(code, "E0408", "{source}");
        assert!(message.starts_with(wanted), "{source}: {message}");
    }
}

#[test]
fn gen_06_a_specification_call_passes_the_types_before_args() {
    let source = "\
from collections.abc import Callable
from typing import Concatenate


def first[**P](function: Callable[Concatenate[int, P], int], *args: P.args, **kwargs: P.kwargs) -> int:
    return function(*args, **kwargs)
";
    let (code, message) = first(source);
    assert_eq!(code, "E0404");
    assert!(
        message.contains("takes 1 argument before `*args`, and 0 are given"),
        "{message}"
    );
    let two = source
        .replace("Concatenate[int, P]", "Concatenate[int, str, P]")
        .replace("function(*args", "function(1, *args");
    let (_, message) = first(&two);
    assert!(
        message.contains("takes 2 arguments before `*args`, and 1 is given"),
        "{message}"
    );
    // A call that unpacks other values than `P.args` and `P.kwargs` is no such call.
    let other = "\
from collections.abc import Callable


def run[**P](function: Callable[P, int], *args: P.args, **kwargs: P.kwargs) -> int:
    values = [1]
    return function(*values)
";
    assert_ne!(first(other).0, "");
    let without_kwargs = other.replace("function(*values)", "function(*args)");
    assert_ne!(first(&without_kwargs).0, "");
    // In a copy, a call that unpacks other values passes them as they are.
    let printed = format!(
        "{LOGGED}\n\
         def shout[**P, R](function: Callable[P, R]) -> Callable[P, R]:\n\
        \x20   def inner(*args: P.args, **kwargs: P.kwargs) -> R:\n\
        \x20       print(*['a', 'b'])\n\
        \x20       return function(*args, **kwargs)\n\
        \x20   return inner\n\
         print(shout(greet)('x'))\n"
    );
    assert_eq!(app(&printed), Vec::<String>::new());
}

#[test]
fn gen_06_a_function_given_for_concatenate_has_the_parameters_before_p() {
    let source = "\
from collections.abc import Callable
from typing import Concatenate


def prefixed[**P](function: Callable[Concatenate[str, int, P], str]) -> Callable[P, str]:
    def inner(*args: P.args, **kwargs: P.kwargs) -> str:
        return function('>', 1, *args, **kwargs)

    return inner


def short(text: str) -> str:
    return text


print(prefixed(short)())
";
    assert_eq!(first(source).0, "E0404");
}

#[test]
fn gen_06_a_copy_reads_callable_of_p_with_its_signature() {
    let source = format!(
        "{LOGGED}\n\
         def kept[**P, R](function: Callable[P, R]) -> Callable[P, R]:\n\
        \x20   held: Callable[P, R] = function\n\
        \x20   return held\n\
         print(kept(greet)('z', punctuation='.'))\n"
    );
    assert_eq!(app(&source), Vec::<String>::new());
}

#[test]
fn gen_06_unpacking_into_a_type_variable_tuple_needs_a_fixed_length() {
    let source = "\
def pack[*Ts](*args: *Ts) -> tuple[*Ts]:
    return args


pair = (1, 'a')
print(pack(*pair), pack(0, *pair))
items = [1, 2]
print(pack(*items))
";
    let found = messages(source);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].1.contains("gives its type parameter `Ts`"),
        "{found:?}"
    );
}

#[test]
fn gen_06_a_value_that_keeps_its_signature_binds_by_names() {
    let accepted = format!("{LOGGED}\nprint(greet('a', punctuation='?'), greet(name='b'))\n");
    assert_eq!(app(&accepted), Vec::<String>::new());
    let unpacked = format!("{LOGGED}\nnames = ['a']\nprint(greet(*names))\n");
    let (code, message) = first(&unpacked);
    assert_eq!(code, "E0201");
    assert!(
        message.contains("planned for TyPy 1.0 (EXP-21)"),
        "{message}"
    );
    let wrong = format!("{LOGGED}\nprint(greet('a', '?'))\n");
    assert_eq!(first(&wrong).0, "E0404");
    let typed = format!("{LOGGED}\nnumber: int = greet\n");
    let (code, message) = first(&typed);
    assert_eq!(code, "E0402");
    assert!(
        message.contains("def (name: str, *, punctuation: str = ...) -> str"),
        "{message}"
    );
}

#[test]
fn gen_06_a_class_over_a_type_variable_tuple_is_named_with_its_types() {
    let source = "\
class Record[*Ts]:
    def __init__(self, *values: *Ts) -> None:
        self.values = values


def first_of[*Ts](record: Record[int, *Ts]) -> Record[int, *Ts]:
    return record


record: Record[int, str] = Record(1, 'two')
empty: Record[()] = Record()
print(first_of(record).values, empty.values)
";
    assert_eq!(app(source), Vec::<String>::new());
    let one = "\
class Record[*Ts]:
    def __init__(self, *values: *Ts) -> None:
        self.values = values


single: Record[int] = Record(1)
print(single.values)
";
    assert_eq!(app(one), Vec::<String>::new());
    // The fixed parameters still need their arguments.
    let missing = "\
class Tagged[T, *Ts]:
    def __init__(self, tag: T) -> None:
        self.tag = tag


held: Tagged[()] = Tagged(1)
";
    assert_eq!(first(missing).0, "E0408");
}

#[test]
fn gen_06_a_class_argument_left_out_takes_its_default() {
    let source = "\
class Pair[A, B = int]:
    def __init__(self, first: A, second: B) -> None:
        self.first = first
        self.second = second


held: Pair[str] = Pair('a', 1)
print(held.second)
";
    assert_eq!(
        crate::common::messages_at(source, typy_source::PythonFloor::V3_13),
        Vec::new()
    );
}

#[test]
fn gen_06_other_unpacking_in_a_parameter_specification_body_is_as_written() {
    // A `Callable[P, R]` called with other values unpacked is no call that passes `P` on.
    let other = "\
from collections.abc import Callable


def run[**P](function: Callable[P, int], *args: P.args, **kwargs: P.kwargs) -> int:
    values = [1]
    options: dict[str, int] = {}
    return function(*values, **options)
";
    assert_ne!(first(other).0, "");
    // In a copy, a call that unpacks other values keeps them.
    let printed = format!(
        "{LOGGED}\n\
         def shout[**P, R](function: Callable[P, R]) -> Callable[P, R]:\n\
        \x20   def inner(*args: P.args, **kwargs: P.kwargs) -> R:\n\
        \x20       extra: dict[str, str] = {{'sep': '-'}}\n\
        \x20       print(*['a', 'b'], **extra)\n\
        \x20       return function(*args, **kwargs)\n\
        \x20   return inner\n\
         print(shout(greet)('x'))\n"
    );
    assert_eq!(app(&printed), Vec::<String>::new());
}

#[test]
fn gen_06_forwarding_values_that_do_not_hold_the_function_s_own_specification_is_planned() {
    let cases = [
        // `**` of a dict of the function's own.
        "from collections.abc import Callable\n\n\n\
         def call[**P](function: Callable[P, int], *args: P.args, **kwargs: P.kwargs) -> int:\n    \
         other: dict[str, int] = {}\n    return function(*args, **other)\n",
        // `*args` of another specification.
        "from collections.abc import Callable\n\n\n\
         def call[**P, **Q](function: Callable[P, int], other: Callable[Q, int], \
         *args: Q.args, **kwargs: Q.kwargs) -> int:\n    return function(*args, **kwargs)\n",
    ];
    for source in cases {
        assert_eq!(
            first(source),
            (
                "E0201".to_owned(),
                "`**` in a call of a function value, which binds by the names of the function \
                 it holds, is planned for TyPy 1.0 (EXP-21)"
                    .to_owned()
            ),
            "{source}"
        );
    }
}
