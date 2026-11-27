# typy-test: LIB-33
# typy-expect: accepted
# An enum member, a compiled pattern, a match and a Fraction are their own copies; a deque, a
# defaultdict, a Counter and an OrderedDict copy their items, and a copy of a Random generator
# has a state of its own.
import copy
import enum
import random
import re
from collections import Counter, OrderedDict, defaultdict, deque
from fractions import Fraction


class Color(enum.Enum):
    RED = 1


class Perm(enum.Flag):
    R = 4
    W = 2


both = Perm.R | Perm.W
print(copy.copy(Color.RED) is Color.RED, copy.deepcopy(Color.RED) is Color.RED)
print(copy.copy(both) is both, copy.deepcopy(Perm.W) is Perm.W, copy.copy(re.I) is re.I)
pattern = re.compile("a+")
found = pattern.match("aa")
assert found is not None
print(copy.copy(pattern) is pattern, copy.deepcopy(pattern) is pattern)
print(copy.copy(found) is found, copy.deepcopy(found) is found)
third = Fraction(1, 3)
print(copy.copy(third) is third, copy.deepcopy(third) is third)
queue = deque([[1], [2]], 5)
queue_copy = copy.copy(queue)
queue_deep = copy.deepcopy(queue)
queue[0].append(9)
queue.append([3])
print(queue, queue_copy, queue_deep)
lists: defaultdict[str, list[int]] = defaultdict(list)
lists["a"].append(1)
lists_copy = copy.deepcopy(lists)
lists_copy["a"].append(2)
lists_copy["b"].append(3)
print(lists, lists_copy)
counts = Counter("abca")
counts_copy = copy.copy(counts)
counts_copy["z"] += 1
print(counts, counts_copy)
ordered = OrderedDict(a=1)
ordered_copy = copy.deepcopy(ordered)
ordered_copy["b"] = 2
print(ordered, ordered_copy, type(ordered_copy).__name__)
generator = random.Random(5)
generator_copy = copy.copy(generator)
generator_deep = copy.deepcopy(generator)
first = generator.random()
print(first == generator_copy.random() == generator_deep.random())
print(generator.random() == generator_copy.random())
