# typy-test: LIB-35
# typy-expect: accepted
# Case-insensitive patterns of str fold as Unicode does, with the letters that share a case;
# \w, \d, \s and \b read Unicode, or ASCII under re.ASCII.
import re

print(re.findall(r"(?i)s", "sS\u017f"), re.findall(r"(?i)k", "kK\u212a"), re.findall(r"(?i)i", "iI\u0131\u0130"))
print(re.findall(r"(?i)[a-z]+", "Stra\u00dfe K\u212aT"), re.findall(r"(?i)\u00b5", "\u00b5\u03bc\u039c"))
print(re.findall(r"(?i)\u03c3", "\u03a3\u03c3\u03c2"), re.findall(r"(?ia)s", "sS\u017f"))
print(re.findall(r"\d", "1\u0661\u00b2"), re.findall(r"\s", " \u2028\x1c\x85\u00a0"))
print(re.findall(r"\w+", "\u00e9t\u00e9 \u4e2d\u6587 x_1"), re.findall(r"\b\w", "\u00e9t\u00e9 a"))
print(re.findall(r"[\u0100-\u017f]+", "\u0101b\u017fc"), re.findall(r"(?i)[\u00e0-\u00ff]", "\u00c0\u00e0"))
print(re.findall(r"(?i)\U00010400", "\U00010400\U00010428"), re.sub(r"(?i)\u00df", "ss", "\u00df\u1e9e"))
