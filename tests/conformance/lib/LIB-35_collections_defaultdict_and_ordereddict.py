# typy-test: LIB-35
# typy-expect: accepted
from collections import OrderedDict, defaultdict

words = "the cat and the hat and the bat".split()
groups: defaultdict[str, list[int]] = defaultdict(list)
for index, word in enumerate(words):
    groups[word].append(index)
tally: defaultdict[str, int] = defaultdict(int)
for word in words:
    tally[word] += 1
print(groups, tally, groups.default_factory, len(groups))
plain: defaultdict[str, int] = defaultdict()
try:
    plain["x"]
except KeyError as error:
    print("KeyError", error)
merged = tally | {"zebra": 9}
print(type(merged).__name__, merged["zebra"], merged["none"], tally.copy() == tally)
named: defaultdict[str, float] = defaultdict(float, {"a": 1.5}, b=2.5)
print(named["a"], named["b"], named["c"], sorted(named))

ordered: OrderedDict[str, int] = OrderedDict()
for word in words:
    ordered[word] = len(word)
print(ordered, list(ordered), ordered.keys(), ordered.values(), ordered.items())
ordered.move_to_end("the")
ordered.move_to_end("hat", last=False)
print(ordered, ordered.popitem(), ordered.popitem(last=False), ordered)
print(ordered == OrderedDict(ordered), OrderedDict(a=1, b=2) == OrderedDict(b=2, a=1))
print(OrderedDict(a=1, b=2) == {"b": 2, "a": 1}, OrderedDict[str, int](), ordered | {"q": 1})
print(OrderedDict({"x": 1}, y=2), OrderedDict([("p", 1)], q=2))
print("cat" in ordered.keys(), 3 in ordered.values(), ("and", 3) in ordered.items())
try:
    OrderedDict[str, int]().popitem()
except KeyError as error:
    print("KeyError", error)
