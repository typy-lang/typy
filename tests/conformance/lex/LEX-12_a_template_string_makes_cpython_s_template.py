# typy-test: LEX-12
# typy-python: 3.14
# typy-expect: accepted
name = "ada"
width = 6
greeting = t"Hi {name!r:>{width}} and {width + 1=}!"
print(type(greeting).__name__, greeting.strings, greeting.values)
for part in greeting:
    if isinstance(part, str):
        print(repr(part))
    else:
        print((part.value, part.expression, part.conversion, part.format_spec))
print(greeting.interpolations[0])
joined = t"a{1}" + t"b{2}"
print(joined.strings, joined.values, repr(t"x"))
try:
    print(t"a" + 3)
except TypeError as error:
    print(error)
print(list(t"{name}{width}"), t"".strings)
x = 5
for item in t"{ x }|{x = :>4}|{x=!s}|{x!a}|{x:{x}}" t" tail {name}":
    if isinstance(item, str):
        print(repr(item))
    else:
        print((item.expression, item.conversion, item.format_spec))
