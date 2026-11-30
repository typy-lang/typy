"""Support for template string literals (t-strings)."""

# The results and messages are CPython 3.15's (ADR-0029). A template string `t"..."` makes a
# `Template` from these classes, from the Python floor 3.14 (LEX-12); CPython writes the two
# classes in C, `Objects/templateobject.c` and `Objects/interpolationobject.c`.

from collections.abc import Iterator


class Interpolation:
    """One field of a template string: its value, the text of its expression, its conversion
    and its format specification."""

    def __init__(
        self,
        value: object,
        expression: str = "",
        conversion: str | None = None,
        format_spec: str = "",
    ) -> None:
        if conversion is not None and conversion not in ("s", "r", "a"):
            raise ValueError("Interpolation() argument 'conversion' must be one of 's', 'a' or 'r'")
        self.value = value
        self.expression = expression
        self.conversion = conversion
        self.format_spec = format_spec

    def __repr__(self) -> str:
        return (
            f"Interpolation({self.value!r}, {self.expression!r}, {self.conversion!r}, "
            f"{self.format_spec!r})"
        )


class Template:
    """The strings of a template string, with the interpolations between them."""

    def __init__(self, *args: str | Interpolation) -> None:
        strings: list[str] = []
        interpolations: list[Interpolation] = []
        # Strings that follow one another are joined, and two interpolations have an empty
        # string between them, so there is always one string more than interpolations.
        after_string = False
        for arg in args:
            if isinstance(arg, str):
                if after_string:
                    strings[-1] = strings[-1] + arg
                else:
                    strings.append(arg)
                after_string = True
            else:
                if not after_string:
                    strings.append("")
                interpolations.append(arg)
                after_string = False
        if not after_string:
            strings.append("")
        self.strings = tuple(strings)
        self.interpolations = tuple(interpolations)

    @property
    def values(self) -> tuple[object, ...]:
        return tuple(interpolation.value for interpolation in self.interpolations)

    def __iter__(self) -> Iterator[str | Interpolation]:
        for index, interpolation in enumerate(self.interpolations):
            if self.strings[index]:
                yield self.strings[index]
            yield interpolation
        if self.strings[-1]:
            yield self.strings[-1]

    def __add__(self, other: object) -> "Template":
        if not isinstance(other, Template):
            raise TypeError(
                'can only concatenate string.templatelib.Template (not "'
                + type(other).__name__
                + '") to string.templatelib.Template'
            )
        parts: list[str | Interpolation] = []
        for index, interpolation in enumerate(self.interpolations):
            parts.append(self.strings[index])
            parts.append(interpolation)
        parts.append(self.strings[-1])
        for index, interpolation in enumerate(other.interpolations):
            parts.append(other.strings[index])
            parts.append(interpolation)
        parts.append(other.strings[-1])
        return Template(*parts)

    def __repr__(self) -> str:
        return f"Template(strings={self.strings!r}, interpolations={self.interpolations!r})"


def convert(obj: object, /, conversion: str | None) -> object:
    """Convert *obj* using formatted string literal semantics."""
    if conversion is None:
        return obj
    if conversion == "r":
        return repr(obj)
    if conversion == "s":
        return str(obj)
    if conversion == "a":
        return f"{obj!a}"
    raise ValueError(f"invalid conversion specifier: {conversion}")
