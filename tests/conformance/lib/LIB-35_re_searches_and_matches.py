# typy-test: LIB-35
# typy-expect: accepted
# search, match and fullmatch with positions, numbered and named groups, and the attributes
# and reprs of Pattern and Match.
import re

pattern = re.compile(r"(?P<key>\w+)=(?P<value>\d+)?(;)?")
found = pattern.search("set x=10; y=;", 2)
assert found is not None
print(found, found.group(), found.group(1), found.group("value"), found[3], found[0])
print(found.group(1, "value", 0), found.groups(), found.groups("-"), found.groupdict())
print(found.span(), found.span("value"), found.start(2), found.end(), found.regs)
print(found.lastindex, found.lastgroup, found.pos, found.endpos, found.string, found.re is pattern)
print(pattern, pattern.pattern, pattern.flags, pattern.groups, dict(pattern.groupindex))
other = pattern.search("set x=10; y=;", 9)
assert other is not None
print(other.groups(), other.groupdict("none"), other.span(2), other.start("value"))
print(pattern.match("x=1"), pattern.match("  x=1"), pattern.match("  x=1", 2))
print(pattern.fullmatch("x=1;"), pattern.fullmatch("x=1; "), pattern.search("x=1", 0, 2))
print(re.search(r"\d+", "abc"), re.match("a", "ba"), re.fullmatch(r"a|ab", "ab"))
print(re.compile("x" * 210), re.search("b+", "a" + "b" * 80))
try:
    found.group(4)
except IndexError as error:
    print("IndexError", error)
try:
    found.span("missing")
except IndexError as error:
    print("IndexError", error)
