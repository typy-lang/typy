# typy-test: LIB-35
# typy-expect: accepted
# A pattern of bytes matches bytes: groups, sub, split and findall give bytes, \w is ASCII, and
# escape works on both.
import re

found = re.search(rb"(\w+)=(\d+)", b"key=42 \xe9=1")
assert found is not None
print(found, found.group(1), found.groups(), found.span(2))
print(re.findall(rb"\w+", b"h\xe9llo w\xf6rld"), re.sub(rb"o", b"0", b"foo"))
print(re.split(rb"\s+", b"a b\tc"), re.subn(rb"(a)", rb"<\1>", b"banana"))
print(re.findall(rb"(?i)caf\xc9", b"caf\xe9 CAF\xc9"), re.findall(rb"[\x80-\xff]", b"a\xe9\xff"))
print(re.compile(rb"\d", re.L), re.search(rb"(?L)\w", b"\xe9a"))
print(re.escape("a.b*c?d (x) [y] {z} \t#&~-"), re.escape(b"1+1=2 \xff"))
