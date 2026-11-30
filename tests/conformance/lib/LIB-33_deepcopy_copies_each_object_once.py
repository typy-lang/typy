# typy-test: LIB-33
# typy-expect: accepted
# A deep copy copies each object it reaches once: objects shared in the original are shared
# in the copy, a structure that holds itself holds its copy, and a tuple of atomic items is
# its own copy.
import copy
from typing import Any

nested = [[1], [2]]
deep = copy.deepcopy(nested)
deep[0].append(9)
print(nested, deep)
shared = [1]
both = [shared, shared]
both_copy = copy.deepcopy(both)
both_copy[0].append(2)
print(both, both_copy)
loop: list[Any] = [1]
loop.append(loop)
loop_copy = copy.deepcopy(loop)
loop_copy.append("end")
print(len(loop), len(loop_copy), len(loop_copy[1]))
table: dict[str, Any] = {"self": None}
table["self"] = table
table_copy = copy.deepcopy(table)
table_copy["new"] = 1
print(sorted(table_copy["self"]), sorted(table))
pair = (1, [2])
pair_copy = copy.deepcopy(pair)
pair_copy[1].append(3)
print(pair, pair_copy)
pairs = [(1, [2]), (3, [4])]
pairs_copy = copy.deepcopy(pairs)
pairs_copy[1][1].append(5)
print(pairs, pairs_copy)
groups = {frozenset_key: [1] for frozenset_key in ("a", "b")}
groups_copy = copy.deepcopy(groups)
groups_copy["a"].append(2)
print(groups, groups_copy)
values: set[tuple[int, str]] = {(1, "a"), (2, "b")}
print(sorted(copy.deepcopy(values)))
held: Any = {"k": [1, [2]]}
held_copy = copy.deepcopy(held)
held_copy["k"][1].append(3)
print(held, held_copy)
# A structure that holds itself is freed once nothing reaches it.
loop.clear()
loop_copy.clear()
table.clear()
table_copy.clear()
