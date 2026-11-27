"""Python part of the warnings subsystem.

A warning names a place: the file, the line, the module and the text of
the line. A TyPy program has no frames for warn() to walk, so the compiler
gives each call of warn() the place of the call, or, with stacklevel=2,
the place of the call of the function that warns (LIB-38, ADR-0156). The
filters, the registry of the warnings each module has shown and the text
written to standard error are CPython's.
"""

import sys
from typing import Any, Literal, overload

import _typy

__all__ = [
    "warn",
    "warn_explicit",
    "showwarning",
    "formatwarning",
    "filterwarnings",
    "simplefilter",
    "resetwarnings",
    "catch_warnings",
]


class _Pattern:
    """A filter's message or module: a regular expression a filter was given, or the text a
    default filter compares whole, as CPython's filters made in C do."""

    def __init__(self, text: str, ignore_case: bool, exact: bool) -> None:
        self.text = text
        self.ignore_case = ignore_case
        self.exact = exact

    def match(self, value: str) -> bool:
        if self.exact:
            return value == self.text
        import re

        if self.ignore_case:
            return re.match(self.text, value, re.IGNORECASE) is not None
        return re.match(self.text, value) is not None

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, _Pattern):
            return False
        return (self.text, self.ignore_case, self.exact) == (
            other.text,
            other.ignore_case,
            other.exact,
        )

    def __hash__(self) -> int:
        return hash((self.text, self.ignore_case, self.exact))

    def __repr__(self) -> str:
        if self.exact:
            return repr(self.text)
        if self.ignore_case:
            return f"re.compile({self.text!r}, re.IGNORECASE)"
        return f"re.compile({self.text!r})"


# Each filter: its action, the message and module it matches, None for any, the category
# and the line, 0 for any.
filters: list[tuple[str, _Pattern | None, type[Warning], _Pattern | None, int]] = [
    ("default", None, DeprecationWarning, _Pattern("__main__", False, True), 0),
    ("ignore", None, DeprecationWarning, None, 0),
    ("ignore", None, PendingDeprecationWarning, None, 0),
    ("ignore", None, ImportWarning, None, 0),
    ("ignore", None, ResourceWarning, None, 0),
]
defaultaction = "default"
onceregistry: dict[tuple[str, type[Warning]], int] = {}

# The warnings each module has shown, by the module's name, and the version of the filters
# each registry was filled under; a change of the filters empties them.
_registries: dict[str, dict[tuple[str, type[Warning], int], int]] = {}
_registry_versions: dict[str, int] = {}
_filters_version = 1

if sys.version_info >= (3, 14):
    _ACTIONS = ("error", "ignore", "always", "all", "default", "module", "once")
else:
    _ACTIONS = ("error", "ignore", "always", "default", "module", "once")


class WarningMessage:
    """A warning, with the place it names."""

    _WARNING_DETAILS = ("message", "category", "filename", "lineno", "file", "line", "source")

    def __init__(
        self,
        message: Warning | str,
        category: type[Warning],
        filename: str,
        lineno: int,
        file: Any = None,
        line: str | None = None,
        source: Any = None,
    ) -> None:
        self.message = message
        self.category = category
        self.filename = filename
        self.lineno = lineno
        self.file = file
        self.line = line
        self.source = source
        self._category_name: str | None = category.__name__ if category else None
        # The text of the line the place names, which CPython reads from the file.
        self._text: str | None = None

    def __str__(self) -> str:
        return (
            f"{{message : {self.message!r}, category : {self._category_name!r}, "
            f"filename : {self.filename!r}, lineno : {self.lineno}, line : {self.line!r}}}"
        )


# The list a catch_warnings(record=True) block records the warnings in, instead of showing
# them.
_log: list[WarningMessage] | None = None


def showwarning(
    message: Warning | str,
    category: type[Warning],
    filename: str,
    lineno: int,
    file: Any = None,
    line: str | None = None,
) -> None:
    """Hook to write a warning to a file; replace if you like."""
    _showwarnmsg_impl(WarningMessage(message, category, filename, lineno, file, line))


def formatwarning(
    message: Warning | str,
    category: type[Warning],
    filename: str,
    lineno: int,
    line: str | None = None,
) -> str:
    """Function to format a warning the standard way."""
    return _formatwarnmsg_impl(WarningMessage(message, category, filename, lineno, None, line))


def _formatwarnmsg_impl(msg: WarningMessage) -> str:
    category = msg.category.__name__
    s = f"{msg.filename}:{msg.lineno}: {category}: {msg.message}\n"
    line = msg.line if msg.line is not None else msg._text
    if line:
        s += f"  {line.strip()}\n"
    return s


def _showwarnmsg_impl(msg: WarningMessage) -> None:
    file: Any = msg.file
    text = _formatwarnmsg_impl(msg)
    try:
        # The standard streams are written as files; any other object through its write().
        if file is None or file is sys.stderr:
            sys.stderr.write(text)
        elif file is sys.stdout:
            sys.stdout.write(text)
        else:
            file.write(text)
    except OSError:
        # the file (probably stderr) is invalid - this warning gets lost.
        pass


def _showwarnmsg(msg: WarningMessage) -> None:
    """Hook to write a warning to a file; replace if you like."""
    log = _log
    if log is not None:
        log.append(msg)
        return
    _showwarnmsg_impl(msg)


def _check_action(action: str) -> None:
    if action in _ACTIONS:
        return
    if sys.version_info >= (3, 13):
        raise ValueError(f"invalid action: {action!r}")
    raise AssertionError(f"invalid action: {action!r}")


def _check_lineno(lineno: int) -> None:
    if lineno >= 0:
        return
    if sys.version_info >= (3, 13):
        raise ValueError("lineno must be an int >= 0")
    raise AssertionError("lineno must be an int >= 0")


def filterwarnings(
    action: str,
    message: str = "",
    category: type[Warning] | None = None,
    module: str = "",
    lineno: int = 0,
    append: bool = False,
) -> None:
    """Insert an entry into the list of warnings filters (at the front).

    'action' -- one of "error", "ignore", "always", "default", "module",
                or "once"
    'message' -- a regex that the warning message must match
    'category' -- a class that the warning must be a subclass of
    'module' -- a regex that the module name must match
    'lineno' -- an integer line number, 0 matches all warnings
    'append' -- if true, append to the list of filters
    """
    _check_action(action)
    _check_lineno(lineno)
    message_pattern = _Pattern(message, True, False) if message else None
    module_pattern = _Pattern(module, False, False) if module else None
    filtered: type[Warning] = Warning
    if category is not None:
        filtered = category
    _add_filter((action, message_pattern, filtered, module_pattern, lineno), append)


def simplefilter(
    action: str,
    category: type[Warning] | None = None,
    lineno: int = 0,
    append: bool = False,
) -> None:
    """Insert a simple entry into the list of warnings filters (at the front).

    A simple filter matches all modules and messages.
    'action' -- one of "error", "ignore", "always", "default", "module",
                or "once"
    'category' -- a class that the warning must be a subclass of
    'lineno' -- an integer line number, 0 matches all warnings
    'append' -- if true, append to the list of filters
    """
    _check_action(action)
    _check_lineno(lineno)
    filtered: type[Warning] = Warning
    if category is not None:
        filtered = category
    _add_filter((action, None, filtered, None, lineno), append)


def _add_filter(
    item: tuple[str, _Pattern | None, type[Warning], _Pattern | None, int], append: bool
) -> None:
    # Remove possible duplicate filters, so new one will be placed
    # in correct place. If append=True and duplicate exists, do nothing.
    if not append:
        if item in filters:
            filters.remove(item)
        filters.insert(0, item)
    elif item not in filters:
        filters.append(item)
    _filters_mutated()


def resetwarnings() -> None:
    """Clear the list of warning filters, so that no filters are active."""
    filters.clear()
    _filters_mutated()


def _filters_mutated() -> None:
    global _filters_version
    _filters_version += 1


def _place_of(place: str) -> tuple[str, int, str, str]:
    """Returns the file, the line, the module and the line's text of a place."""
    filename, lineno, module, text = place.split("\0")
    return filename, int(lineno), module, text


def warn(
    message: str | Warning,
    category: type[Warning] | None = None,
    stacklevel: int = 1,
    source: Any = None,
    *,
    skip_file_prefixes: tuple[str, ...] | None = None,
    _place: str = _typy.caller_place(),
) -> None:
    """Issue a warning, or maybe ignore it or raise an exception."""
    # Check if message is already a Warning object
    kind: type[Warning] = UserWarning
    if isinstance(message, Warning):
        kind = type(message)
    elif category is not None:
        kind = category
    filename, lineno, module, text = _place_of(_place)
    _warn_at(message, kind, (filename, lineno, module), text, source)


def warn_explicit(
    message: str | Warning,
    category: type[Warning],
    filename: str,
    lineno: int,
    module: str | None = None,
    registry: dict[Any, int] | None = None,
    module_globals: dict[str, Any] | None = None,
    source: Any = None,
) -> None:
    """Issue a warning at a place the caller names."""
    if module is None:
        module = filename or "<unknown>"
        if module[-3:].lower() == ".py":
            module = module[:-3]  # XXX What about leading pathname?
    kind = type(message) if isinstance(message, Warning) else category
    _warn_at(message, kind, (filename, lineno, module), None, source)


def _warn_at(
    message: str | Warning,
    category: type[Warning],
    place: tuple[str, int, str],
    text: str | None,
    source: Any,
) -> None:
    filename, lineno, module = place
    registry = _registry(module)
    if isinstance(message, Warning):
        warning = message
        message_text = str(message)
    else:
        message_text = message
        warning = _typy.warning(category, message)
    key = (message_text, category, lineno)
    # Quick test for common case
    if registry.get(key):
        return
    # Search the filters
    action = defaultaction
    matched: tuple[str, _Pattern | None, type[Warning], _Pattern | None, int] | None = None
    for item in filters:
        found, message_pattern, filtered, module_pattern, filtered_line = item
        if (
            (message_pattern is None or message_pattern.match(message_text))
            and issubclass(category, filtered)
            and (module_pattern is None or module_pattern.match(module))
            and (filtered_line == 0 or lineno == filtered_line)
        ):
            action = found
            matched = item
            break
    # Early exit actions
    if action == "ignore":
        return
    if action == "error":
        raise warning
    if action == "once":
        registry[key] = 1
        oncekey = (message_text, category)
        if onceregistry.get(oncekey):
            return
        onceregistry[oncekey] = 1
    elif action in ("always", "all"):
        pass
    elif action == "module":
        registry[key] = 1
        altkey = (message_text, category, 0)
        if registry.get(altkey):
            return
        registry[altkey] = 1
    elif action == "default":
        registry[key] = 1
    else:
        # Unrecognized actions are errors
        raise RuntimeError(f"Unrecognized action ({action!r}) in warnings.filters:\n {matched}")
    # Print message and context
    msg = WarningMessage(warning, category, filename, lineno, None, None, source)
    msg._text = text
    _showwarnmsg(msg)


def _registry(module: str) -> dict[tuple[str, type[Warning], int], int]:
    """Returns the registry of a module, emptied when the filters changed since it was last
    read."""
    registry = _registries.setdefault(module, {})
    if _registry_versions.get(module, 0) != _filters_version:
        registry.clear()
        _registry_versions[module] = _filters_version
    return registry


class catch_warnings[T]:
    """A context manager that copies and restores the warnings filter upon
    exiting the context.

    The 'record' argument specifies whether warnings should be captured by a
    custom implementation of warnings.showwarning() and be appended to a list
    returned by the context manager. Otherwise None is returned by the context
    manager. The objects appended to the list are arguments whose attributes
    mirror the arguments to showwarning().

    If the 'action' argument is not None, the remaining arguments are passed
    to warnings.simplefilter() as if it were called immediately on entering the
    context.
    """

    @overload
    def __init__(
        self: "catch_warnings[None]",
        *,
        record: Literal[False] = False,
        module: None = None,
        action: str | None = None,
        category: type[Warning] | None = None,
        lineno: int = 0,
        append: bool = False,
    ) -> None: ...
    @overload
    def __init__(
        self: "catch_warnings[list[WarningMessage]]",
        *,
        record: Literal[True],
        module: None = None,
        action: str | None = None,
        category: type[Warning] | None = None,
        lineno: int = 0,
        append: bool = False,
    ) -> None: ...
    def __init__(
        self,
        *,
        record: bool = False,
        module: None = None,
        action: str | None = None,
        category: type[Warning] | None = None,
        lineno: int = 0,
        append: bool = False,
    ) -> None:
        self._record = record
        self._entered = False
        self._filter = (action, category, lineno, append)
        self._filters: list[tuple[str, _Pattern | None, type[Warning], _Pattern | None, int]] = []
        self._outer: list[WarningMessage] | None = None

    def __repr__(self) -> str:
        args: list[str] = []
        if self._record:
            args.append("record=True")
        return f"catch_warnings({', '.join(args)})"

    def __enter__(self) -> T:
        global _log
        if self._entered:
            raise RuntimeError(f"Cannot enter {self!r} twice")
        self._entered = True
        self._filters = filters[:]
        _filters_mutated()
        action, category, lineno, append = self._filter
        if action is not None:
            simplefilter(action, category, lineno, append)
        self._outer = _log
        entered: Any = None
        if self._record:
            log: list[WarningMessage] = []
            _log = log
            entered = log
        return entered

    def __exit__(self, exc_type, exc_value, traceback) -> None:
        global _log
        if not self._entered:
            raise RuntimeError(f"Cannot exit {self!r} without entering first")
        filters[:] = self._filters
        _filters_mutated()
        if self._record:
            _log = self._outer
