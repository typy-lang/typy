#!/usr/bin/env python3
"""Fails when a standard library module TyPy gives differs from typeshed's stub of it.

Each module of crates/typy-stdlib/lib is typed Python. This script reads it and the stub
of the module of the same name at the typeshed revision crates/typy-stdlib/typeshed-revision
pins, which scripts/typeshed.sh fetches, and compares their public names and, for each
function, its parameters across the stub's overloads: their names, how each is passed and
whether it may be left out, and its result where the stub writes a plain type. A difference
TyPy keeps on purpose is listed in crates/typy-stdlib/signature-differences.toml with its
reason: a parameter some functions leave out, names the module leaves out, a parameter or
names the module has and the stub has not, marked `added = true`, or a parameter the module
takes by keyword only, marked `keyword_only = true`; any other difference, and a listed one
that no longer exists, fails (ADR-0097, ADR-0119).

The comparison reads the stubs as Python 3.12 has them, and leaves out the names and
parameters crates/typy-stdlib/src/added.rs lists as added by a later Python. Each of those
must be in the stub as the Python that adds it has it, and not as the Python before it has
it (LIB-32).
"""

from __future__ import annotations

import ast
import os
import pathlib
import re
import sys
import tomllib
from dataclasses import dataclass

ROOT = pathlib.Path(__file__).resolve().parent.parent
STDLIB = ROOT / "crates" / "typy-stdlib"
REVISION = (STDLIB / "typeshed-revision").read_text().strip()
STUBS = pathlib.Path(os.environ.get("TYPESHED_CACHE", "/var/cache/typy/typeshed")) / REVISION
FLOOR = (3, 12)

POSITIONAL = "positional"
EITHER = "positional or keyword"
KEYWORD = "keyword"
STAR = "*args"
STARSTAR = "**kwargs"


@dataclass(frozen=True)
class Parameter:
    """One parameter of a function: its name, how it is passed and whether it may be left out."""

    name: str
    kind: str
    optional: bool


@dataclass
class Function:
    """The signatures of one function: the module's one, or each of the stub's overloads."""

    signatures: list[list[Parameter]]
    results: list[str]


def parameters(function: ast.FunctionDef) -> list[Parameter]:
    """Returns the parameters of `function`."""
    arguments = function.args
    found: list[Parameter] = []
    positional = arguments.posonlyargs + arguments.args
    defaults = [None] * (len(positional) - len(arguments.defaults)) + list(arguments.defaults)
    for index, argument in enumerate(positional):
        kind = POSITIONAL if index < len(arguments.posonlyargs) else EITHER
        # typeshed writes a positional-only parameter of an older stub as `__name`.
        if argument.arg.startswith("__") and not argument.arg.endswith("__"):
            kind = POSITIONAL
        found.append(Parameter(argument.arg.lstrip("_") or argument.arg, kind, defaults[index] is not None))
    if arguments.vararg is not None:
        found.append(Parameter(arguments.vararg.arg, STAR, True))
    for argument, default in zip(arguments.kwonlyargs, arguments.kw_defaults, strict=True):
        found.append(Parameter(argument.arg, KEYWORD, default is not None))
    if arguments.kwarg is not None:
        found.append(Parameter(arguments.kwarg.arg, STARSTAR, True))
    return found


def available(test: ast.expr, floor: tuple[int, int] = FLOOR) -> bool:
    """Returns whether a `sys.version_info` test holds at the Python floor `floor`, TyPy's
    lowest, 3.12, unless given, and a `sys.platform` test on the systems TyPy builds for, none
    of which is Windows."""
    if (
        isinstance(test, ast.Compare)
        and isinstance(test.left, ast.Attribute)
        and test.left.attr == "platform"
        and len(test.ops) == 1
        and isinstance(test.comparators[0], ast.Constant)
        and test.comparators[0].value == "win32"
    ):
        return isinstance(test.ops[0], ast.NotEq)
    if (
        isinstance(test, ast.Compare)
        and isinstance(test.left, ast.Attribute)
        and test.left.attr == "version_info"
        and len(test.ops) == 1
        and isinstance(test.comparators[0], ast.Tuple)
    ):
        version = tuple(
            element.value
            for element in test.comparators[0].elts
            if isinstance(element, ast.Constant) and isinstance(element.value, int)
        )
        operator = test.ops[0]
        if isinstance(operator, ast.GtE):
            return floor >= version
        if isinstance(operator, ast.Lt):
            return floor < version
    return True


def imported_stub(
    statement: ast.ImportFrom, stub_dir: pathlib.Path, package: pathlib.Path | None
) -> pathlib.Path | None:
    """Returns the stub an import names: `os.path` as `os/path.pyi`, and `.path` in the
    package `package`, the directory of the stub that imports it."""
    base = package if statement.level else stub_dir
    if base is None or statement.module is None:
        return None
    relative = pathlib.Path(*statement.module.split("."))
    for candidate in (base / relative.with_suffix(".pyi"), base / relative / "__init__.pyi"):
        if candidate.is_file():
            return candidate
    return None


# The names of each stub read so far; a stub being read is empty here, so stubs that import
# each other, as `os` and `genericpath` do, end.
STUB_NAMES: dict[tuple[pathlib.Path, tuple[int, int]], dict[str, "Function | str"]] = {}


def stub_names(
    stub: pathlib.Path, stub_dir: pathlib.Path, floor: tuple[int, int] = FLOOR
) -> dict[str, "Function | str"]:
    """Returns the names the stub at `stub` defines and exports at the Python floor `floor`."""
    if (stub, floor) not in STUB_NAMES:
        STUB_NAMES[stub, floor] = {}
        found: dict[str, Function | str] = {}
        collect(ast.parse(stub.read_text()).body, found, stub_dir, stub.parent, floor)
        STUB_NAMES[stub, floor] = found
    return STUB_NAMES[stub, floor]


def collect(
    statements: list[ast.stmt],
    module: dict[str, Function | str],
    stub_dir: pathlib.Path | None,
    package: pathlib.Path | None = None,
    floor: tuple[int, int] = FLOOR,
) -> None:
    """Adds the public names `statements` define to `module`, following `from X import *` and
    the names a stub imports `as` themselves, which it exports."""
    for statement in statements:
        if isinstance(statement, ast.If):
            chosen = statement.body if available(statement.test, floor) else statement.orelse
            collect(chosen, module, stub_dir, package, floor)
        elif isinstance(statement, ast.FunctionDef):
            entry = module.get(statement.name)
            function = entry if isinstance(entry, Function) else Function([], [])
            function.signatures.append(parameters(statement))
            function.results.append(ast.unparse(statement.returns) if statement.returns else "None")
            module[statement.name] = function
        elif isinstance(statement, ast.ClassDef):
            module[statement.name] = "class"
        elif isinstance(statement, ast.Assign) and len(statement.targets) == 1:
            target = statement.targets[0]
            if isinstance(target, ast.Name):
                value = statement.value
                if isinstance(value, ast.Name) and isinstance(module.get(value.id), Function):
                    module[target.id] = module[value.id]
                elif not (isinstance(value, ast.Call) and ast.unparse(value.func) in {"TypeVar", "ParamSpec"}):
                    module[target.id] = "value"
        elif isinstance(statement, ast.AnnAssign) and isinstance(statement.target, ast.Name):
            module[statement.target.id] = "value"
        elif isinstance(statement, ast.ImportFrom) and stub_dir is not None:
            other = imported_stub(statement, stub_dir, package)
            if other is None:
                continue
            found = stub_names(other, stub_dir, floor)
            if any(alias.name == "*" for alias in statement.names):
                module.update(found)
                continue
            # `from genericpath import exists as exists` re-exports the name, as typeshed
            # writes it.
            for alias in statement.names:
                if alias.asname == alias.name and alias.name in found:
                    module[alias.name] = found[alias.name]


def reexported(tree: ast.Module) -> dict[str, Function | str]:
    """Returns the names a module imports from a private module of the standard library and
    lists in `__all__`, which it gives as its own, as `re` gives `error`."""
    listed: set[str] = set()
    for statement in tree.body:
        if (
            isinstance(statement, ast.Assign)
            and any(isinstance(target, ast.Name) and target.id == "__all__" for target in statement.targets)
            and isinstance(statement.value, ast.List)
        ):
            listed.update(
                element.value
                for element in statement.value.elts
                if isinstance(element, ast.Constant) and isinstance(element.value, str)
            )
    found: dict[str, Function | str] = {}
    for statement in tree.body:
        if isinstance(statement, ast.ImportFrom) and (statement.module or "").startswith("_"):
            for alias in statement.names:
                name = alias.asname or alias.name
                if name in listed:
                    found[name] = "value"
    return found


def public(module: dict[str, Function | str]) -> dict[str, Function | str]:
    """Returns the names of `module` a program may use: those without a leading underscore."""
    return {name: entry for name, entry in module.items() if not name.startswith("_")}


BUILT_IN_TYPES = {"None", "bool", "int", "float", "str", "bytes", "list", "dict", "set", "tuple", "frozenset"}


def plain(result: str) -> bool:
    """Returns whether a stub's result names built-in types only, and so no type variable or
    protocol of typeshed, which the module's own annotations write otherwise."""
    names = {node.id for node in ast.walk(ast.parse(result, mode="eval")) if isinstance(node, ast.Name)}
    return names <= BUILT_IN_TYPES


ADDITION = re.compile(r'\("([\w.]+)", "([^"]+)", (\d+)\)')


def additions() -> list[tuple[str, str, int]]:
    """Returns the names and parameters crates/typy-stdlib/src/added.rs lists as added by a
    Python after 3.12, with the module and the minor version of each."""
    text = (STDLIB / "src" / "added.rs").read_text()
    return [(module, name, int(minor)) for module, name, minor in ADDITION.findall(text)]


def stub_of(parts: tuple[str, ...]) -> pathlib.Path:
    """Returns typeshed's stub of the module whose dotted name has the parts `parts`."""
    stub_path = STUBS / "stdlib" / pathlib.Path(*parts).with_suffix(".pyi")
    if not stub_path.is_file():
        stub_path = STUBS / "stdlib" / pathlib.Path(*parts) / "__init__.pyi"
    return stub_path


def class_members(
    statements: list[ast.stmt], name: str, floor: tuple[int, int]
) -> dict[str, list[list[Parameter]]] | None:
    """Returns the members of the class `name` that `statements` define at the Python floor
    `floor`, with the signatures of each method, or `None` when they define no such class."""
    for statement in statements:
        if isinstance(statement, ast.If):
            chosen = statement.body if available(statement.test, floor) else statement.orelse
            found = class_members(chosen, name, floor)
            if found is not None:
                return found
        elif isinstance(statement, ast.ClassDef) and statement.name == name:
            members: dict[str, list[list[Parameter]]] = {}
            collect_members(statement.body, members, floor)
            return members
    return None


def collect_members(
    statements: list[ast.stmt], members: dict[str, list[list[Parameter]]], floor: tuple[int, int]
) -> None:
    """Adds the methods and the variables of a class body to `members`."""
    for statement in statements:
        if isinstance(statement, ast.If):
            chosen = statement.body if available(statement.test, floor) else statement.orelse
            collect_members(chosen, members, floor)
        elif isinstance(statement, ast.FunctionDef):
            members.setdefault(statement.name, []).append(parameters(statement))
        elif isinstance(statement, ast.AnnAssign) and isinstance(statement.target, ast.Name):
            members.setdefault(statement.target.id, [])
        elif isinstance(statement, ast.Assign):
            for target in statement.targets:
                if isinstance(target, ast.Name):
                    members.setdefault(target.id, [])


def has_addition(stub_path: pathlib.Path, name: str, floor: tuple[int, int]) -> bool:
    """Returns whether the stub at `stub_path` has the addition `name`, written as added.rs
    writes it, at the Python floor `floor`: a name, `function(parameter)`, `Class.member`,
    `Class.method(parameter)`, or `Class(parameter)` of the class's constructor."""
    path, _, rest = name.partition("(")
    parameter = rest.removesuffix(")") or None
    first, _, member = path.partition(".")
    names = stub_names(stub_path, STUBS / "stdlib", floor)
    entry = names.get(first)
    if not member and parameter is None:
        return entry is not None
    if not member and entry != "class":
        return isinstance(entry, Function) and any(
            each.name == parameter for signature in entry.signatures for each in signature
        )
    members = class_members(ast.parse(stub_path.read_text()).body, first, floor) or {}
    wanted = [member] if member else ["__init__", "__new__"]
    if parameter is None:
        return any(each in members for each in wanted)
    return any(
        each.name == parameter
        for method in wanted
        for signature in members.get(method, [])
        for each in signature
    )


def addition_problems() -> list[str]:
    """Returns each addition of added.rs that typeshed's stubs do not give as added by the
    Python it names."""
    problems = []
    for module_name, name, minor in additions():
        stub_path = stub_of(tuple(module_name.split(".")))
        if not has_addition(stub_path, name, (3, minor)):
            problems.append(f"added.rs: {module_name}.{name} is not in the stub of Python 3.{minor}")
        if has_addition(stub_path, name, (3, minor - 1)):
            problems.append(f"added.rs: {module_name}.{name} is in the stub of Python 3.{minor - 1}")
    return problems


def without_additions(module_name: str, own: dict[str, Function | str]) -> dict[str, Function | str]:
    """Returns the module's names and functions without the names and parameters a Python
    after 3.12 adds, which the stubs of 3.12 have not; members of classes are not compared."""
    kept = dict(own)
    for each_module, name, _ in additions():
        path, _, rest = name.partition("(")
        if each_module != module_name or "." in path:
            continue
        entry = kept.get(path)
        if not rest:
            kept.pop(path, None)
        elif isinstance(entry, Function):
            parameter = rest.removesuffix(")")
            signature = [each for each in entry.signatures[0] if each.name != parameter]
            kept[path] = Function([signature, *entry.signatures[1:]], entry.results)
    return kept


def compare(name: str, own: Function, stub: Function, allowed: set[str]) -> list[str]:
    """Returns the differences of the function `name` from its stub, but for the parameters
    `allowed` lists."""
    problems: list[str] = []
    mine = {parameter.name: parameter for parameter in own.signatures[0]}
    theirs: dict[str, set[str]] = {}
    optional: dict[str, bool] = {}
    for signature in stub.signatures:
        for parameter in signature:
            theirs.setdefault(parameter.name, set()).add(parameter.kind)
            optional[parameter.name] = optional.get(parameter.name, False) or parameter.optional
    for parameter_name, kinds in theirs.items():
        if parameter_name in allowed:
            continue
        parameter = mine.get(parameter_name)
        if parameter is None:
            problems.append(f"{name}: no parameter `{parameter_name}`")
            continue
        if parameter.kind not in kinds and not (parameter.kind == EITHER and kinds <= {EITHER, KEYWORD}):
            problems.append(f"{name}: `{parameter_name}` is passed {parameter.kind}, not {' or '.join(sorted(kinds))}")
        if parameter.optional != optional[parameter_name]:
            problems.append(f"{name}: `{parameter_name}` may{'' if parameter.optional else ' not'} be left out")
    for parameter_name in mine:
        if parameter_name not in theirs and parameter_name not in allowed:
            problems.append(f"{name}: a parameter `{parameter_name}` the stub has not")
    results = set(stub.results)
    if len(results) == 1 and plain(next(iter(results))) and own.results[0] not in results:
        problems.append(f"{name}: gives {own.results[0]}, not {next(iter(results))}")
    return problems


def main() -> int:
    if not (STUBS / "stdlib").is_dir():
        print(f"typeshed {REVISION} is not in {STUBS}; run `make typeshed`", file=sys.stderr)
        return 1
    differences = tomllib.loads((STDLIB / "signature-differences.toml").read_text()).get("difference", [])
    used: set[int] = set()
    problems: list[str] = []
    for source in sorted((STDLIB / "lib").rglob("*.py")):
        # A package's `__init__.py` is the package; another file of it is a module inside it.
        parts = source.relative_to(STDLIB / "lib").with_suffix("").parts
        if parts[-1] == "__init__":
            parts = parts[:-1]
        module_name = ".".join(parts)
        # A private module writes a built-in, such as `frozendict`, whose stub is a class of
        # `builtins`; classes are compared by name only, so it has nothing to compare.
        if module_name.startswith("_"):
            continue
        stub_path = stub_of(parts)
        own: dict[str, Function | str] = {}
        tree = ast.parse(source.read_text())
        collect(tree.body, own, None)
        own.update(reexported(tree))
        stub: dict[str, Function | str] = {}
        collect(ast.parse(stub_path.read_text()).body, stub, STUBS / "stdlib", stub_path.parent)
        own, stub = without_additions(module_name, public(own)), public(stub)
        listed = [
            (index, difference)
            for index, difference in enumerate(differences)
            if difference["module"] == module_name and "parameter" not in difference
        ]
        left_out = {
            name: index
            for index, difference in listed
            if not difference.get("added")
            for name in difference["names"]
        }
        added = {name: index for index, difference in listed if difference.get("added") for name in difference["names"]}
        # `"*"` leaves out every name of the stub the module does not give.
        for name, entry in stub.items():
            if name not in own and "*" in left_out:
                used.add(left_out["*"])
            elif name not in own and name in left_out:
                used.add(left_out[name])
            elif name not in own:
                problems.append(f"{module_name}: no name `{name}`")
            elif isinstance(entry, Function) and isinstance(own[name], Function):
                allowed: set[str] = set()
                own_kinds = {parameter.name: parameter.kind for parameter in own[name].signatures[0]}  # type: ignore[union-attr]
                for index, difference in enumerate(differences):
                    if (
                        difference["module"] == module_name
                        and "parameter" in difference
                        and name in difference["names"]
                    ):
                        allowed.add(difference["parameter"])
                        # A listed parameter the module now has, no longer adds or no longer
                        # takes by keyword only is a difference no longer kept.
                        kind = own_kinds.get(difference["parameter"])
                        if difference.get("keyword_only"):
                            kept = kind == KEYWORD
                        else:
                            kept = (kind is not None) == bool(difference.get("added"))
                        if kept:
                            used.add(index)
                found = compare(name, own[name], entry, allowed)  # type: ignore[arg-type]
                problems.extend(f"{module_name}.{problem}" for problem in found)
        for name in own:
            if name not in stub and name in added:
                used.add(added[name])
            elif name not in stub:
                problems.append(f"{module_name}: a name `{name}` the stub has not")
    problems.extend(addition_problems())
    for index, difference in enumerate(differences):
        if index not in used:
            problems.append(f"signature-differences.toml lists a difference that no longer exists: {difference}")
    for problem in problems:
        print(problem, file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
