# typy-test: LIB-35
# typy-expect: accepted
# `groupby` groups runs of equal keys, each group read until the next one starts, and the
# combinatoric iterators give their tuples in CPython's order, typed by how many items each
# holds.
import itertools

for key, group in itertools.groupby("AAAABBBCCDAABBB"):
    print(key, list(group), end="; ")
print()
print([(k, len(list(g))) for k, g in itertools.groupby([1, 2, 3, 10, 11], key=lambda x: x // 10)])
groups = itertools.groupby("aabb")
first_key, first_group = next(groups)
second_key, second_group = next(groups)
print(first_key, list(first_group), second_key, list(second_group))
print(list(itertools.product("ab", range(2))), list(itertools.product([0, 1], repeat=2)))
print(list(itertools.product("ab", [])))
print(list(itertools.permutations("ABC", 2)), list(itertools.permutations(range(3))))
print(list(itertools.combinations("ABCD", 2)), list(itertools.combinations("AB", 3)))
print(list(itertools.combinations_with_replacement("ABC", 2)))
for number, letter in itertools.product([1, 2], "ab"):
    print(number + 1, letter.upper(), end=" ")
print()
for p, q in itertools.combinations([3, 4, 5], 2):
    print(p * q, end=" ")
print()
print(type(itertools.product([1])).__name__, type(itertools.groupby("a")).__name__)
try:
    itertools.permutations("ab", -1)
except ValueError as error:
    print("ValueError", error)
