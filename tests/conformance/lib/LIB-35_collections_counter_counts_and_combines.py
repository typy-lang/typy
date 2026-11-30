# typy-test: LIB-35
# typy-expect: accepted
from collections import Counter
from typing import Any

words = "the cat and the hat and the bat".split()
counts = Counter(words)
print(counts, counts["the"], counts["dog"], len(counts), counts.total())
print(counts.most_common(2), sorted(counts.elements())[:4], counts.most_common(0))
counts.update(["cat", "dog"])
counts.update(Counter({"the": 2}))
counts.update({"hat": 3})
counts.subtract({"and": 1})
print(counts, counts == Counter(counts), counts != Counter[str]())
del counts["missing"]
del counts["bat"]
letters = Counter("aab")
print(letters + Counter("bc"), letters - Counter("a"), letters | Counter("bbb"))
print(letters & Counter("ab"), +Counter({"x": 2, "y": -1}), -Counter({"x": 2, "y": -1}))
grown = Counter("ab")
grown += Counter("b")
grown -= Counter("a")
grown |= Counter("ccc")
grown &= Counter("bcc")
print(grown, Counter("ab") <= Counter("abc"), Counter("abc") < Counter("ab"))
print(Counter(a=1, b=2), Counter(a=0) == Counter[str](), Counter("aab") == {"a": 2, "b": 1})
copied = counts.copy()
print(type(copied).__name__, copied == counts, Counter[str](), dict(counts) == dict(copied))
dynamic: Any = counts
print(dynamic["the"], dynamic["nothing"], dynamic.most_common(1), isinstance(dynamic, dict))
