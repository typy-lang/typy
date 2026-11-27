# typy-test: LIB-35
# typy-expect: accepted
# A pattern that does not compile raises re.error with its message, the pattern, and the
# position, line and column of the problem; a bad template or group raises as CPython does.
import re

for bad in ["(", ")", "[a", "a**", "*", "(?P<1a>x)", r"\1", "(a)\\2", r"(?<=a+)b",
            "a{3,2}", r"\x1", r"[z-a]", "(?z)", "(?i", "(?a)(?u)", "(?#x", "a\n(b",
            "(?P<a>x)(?P<a>y)", "(?(2)a|b)", r"[\d-z]", r"\q", r"\400", "(?P<a"]:
    try:
        re.compile(bad)
        print("compiled", bad)
    except re.error as error:
        print(repr(bad), "|", error.msg, "|", error.pos, error.lineno, error.colno, "|", error)
    except ValueError as error:
        print(repr(bad), "| ValueError", error)
try:
    re.compile(b"(?u)a")
except re.error as error:
    print(error.msg, error.pattern, error.pos)
for template in [r"\3", r"\g<x>", r"\g<", r"\q", r"\g<1a>"]:
    try:
        print(re.sub("(a)", template, "a"))
    except re.error as error:
        print(repr(template), "|", error)
    except IndexError as error:
        print(repr(template), "| IndexError", error)
