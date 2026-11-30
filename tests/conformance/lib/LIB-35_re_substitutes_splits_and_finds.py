# typy-test: LIB-35
# typy-expect: accepted
# sub and subn with templates and functions, split with groups, findall with none, one and
# several groups, finditer, and empty matches between characters.
import re


def doubled(found: re.Match[str]) -> str:
    return str(int(found.group()) * 2)


print(re.sub(r"(\w+)@(\w+)", r"\2 at \1", "joe@host, ann@lab"))
print(re.sub(r"(?P<word>\w+)", r"<\g<word>|\g<0>|\g<1>>", "a bc"))
print(re.sub(r"\d+", doubled, "a1 b22 c333"), re.subn("a", "b", "banana", count=2))
print(re.sub(r"x", r"\n\t\\", "axb"), re.sub("", "-", "abc"), re.sub("x*", "-", "abxd"))
print(re.sub(r"(a)|b", r"[\1]", "ab"), re.sub("b", lambda found: found.group().upper(), "abc"))
print(re.split(r"\s*,\s*", "a , b,c ,d"), re.split(r"(,)", "a,b,c", maxsplit=1))
print(re.split(r"(a)|(b)", "xaybz"), re.split("x*", "axbc"), re.split(r"\b", "a b"))
print(re.findall(r"\d+", "a1b22c333"), re.findall(r"(\w)=(\d)", "a=1 b=2"), re.findall(r"(a)b?", "aab"))
print([found.span() for found in re.finditer(r"\w+", "one two  three")])
print([found.group(1) for found in re.finditer(r"(\d)(x)?", "1x23")])
compiled = re.compile(r"o")
print(compiled.findall("foo boo", 2), compiled.sub("0", "foo"), compiled.subn("0", "foo"))
match = re.search(r"(?P<first>\w+) (?P<last>\w+)", "Ada Lovelace")
assert match is not None
print(match.expand(r"\g<last>, \g<first> (\2)"))
