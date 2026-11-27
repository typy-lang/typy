# typy-test: LIB-35
# typy-expect: accepted
# The flags given and inline, their combinations, and how RegexFlag and Pattern show them.
import re

print(re.findall("ab", "AB ab Ab", re.I), re.findall("^a.", "ab\nac\na\n", re.M))
print(re.findall("a.b", "a\nb", re.S), re.findall("a.b", "a\nb"))
print(re.findall(r"""\d +  # digits
                    [a-z]""", "12a 3b", re.X))
print(re.findall(r"\w+", "na\u00efve caf\u00e9", re.A), re.findall(r"\w+", "na\u00efve caf\u00e9"))
print(re.findall("(?i)x(?-i:y)", "XY Xy"), re.findall("(?s:.)(?m:^b)", "\nb"))
print(re.search("(?x) a b # comment", "ab"), re.search("(?a)\\w", "\u00e9a"))
print(re.I, re.M, re.I | re.M, repr(re.S | re.X), re.NOFLAG, re.RegexFlag(0), re.I | 1024)
print(int(re.I | re.M), re.I == 2, re.A.value, re.U.name, re.RegexFlag.DOTALL)
print(re.compile("a", re.I | re.M), re.compile(b"a", re.I), re.compile("a", re.A))
print(re.compile("a").flags, re.compile(b"a").flags, re.compile("(?i)a").flags)
for flags in (re.L, re.A | re.U):
    try:
        re.compile("a", flags)
    except ValueError as error:
        print("ValueError", error)
try:
    re.compile(b"a", re.U)
except ValueError as error:
    print("ValueError", error)
try:
    re.compile(re.compile("a"), re.I)
except ValueError as error:
    print("ValueError", error)
