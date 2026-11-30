# typy-test: LIB-35
# typy-expect: accepted
# Greedy, lazy and possessive repeats, atomic groups, lookahead and lookbehind, backreferences
# and conditional groups, and a long text the engine walks without running out of stack.
import re
from typing import Any

print(re.findall(r"<.+>", "<a><b>"), re.findall(r"<.+?>", "<a><b>"), re.findall(r"a{2,3}", "aaaaaaa"))
print(re.match(r"a*+a", "aaa"), re.match(r"(?>a+)b", "aab"), re.match(r"(?>a|ab)c", "abc"))
print(re.findall(r"\w+(?=,)", "a, b, c"), re.findall(r"(?<!\$)\b\d+", "$10 20"))
print(re.findall(r"(?<=\$)\d+", "$10 20 $3"), re.search(r"q(?!u)", "quit qat"))
print(re.findall(r"(\w)\1", "aabbcd"), re.search(r"(?P<q>['\"]).*?(?P=q)", "say 'hi' now"))
print(re.findall(r"(<)?\w+(?(1)>|$)", "<a> b <c d"), re.match(r"(a)?(?(1)b|c)", "c"))
print(re.match(r"(a|ab)(c|bcd)(d*)", "abcd"), re.match(r"(a+)+b", "aaab"))


def groups_of(pattern: str, text: str) -> tuple[Any, ...]:
    found = re.match(pattern, text)
    assert found is not None
    return found.groups()


def span_of(pattern: str, text: str, group: int) -> tuple[int, int]:
    found = re.match(pattern, text)
    assert found is not None
    return found.span(group)


print(groups_of(r"((a)|b)+", "ab"), groups_of(r"(a*)*", "b"))
text = "ab" * 100000 + "c"
print(span_of(r"(?:a|b)*c", text, 0), span_of(r"(?:a|b)*?c", text, 0))
print(span_of(r"((a|b))*c", text, 2), len(re.findall(r"ab", text)))
