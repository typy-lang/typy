# typy-test: LEX-12
# typy-python: 3.14
# typy-expect: accepted
from string.templatelib import Interpolation, Template, convert

parts = Template("Hi ", Interpolation("ada", "name", "r", ">6"), "!", " end")
print(parts.strings, parts.values, repr(parts))
for part in parts:
    if isinstance(part, str):
        print(repr(part))
    else:
        print((part.value, part.expression, part.conversion, part.format_spec))
joined = Template("a", Interpolation(1, "x")) + Template("b", Interpolation(2, "y"))
print(joined.strings, joined.values, list(Template(Interpolation(1, "x"), Interpolation(2, "y"))))
print(convert("a", "r"), convert(3, None), convert("b", "s"))
try:
    Interpolation(1, "x", "q")
except ValueError as error:
    print(error)
try:
    print(parts + 1)
except TypeError as error:
    print(error)
