# typy-test: LIB-35
# typy-expect: accepted
# The iterators that end with their shortest input give CPython's values, also for an empty
# input, a key function or a predicate given as a `lambda`, a function or a built-in.
import itertools


def small(value: int) -> bool:
    return value < 5


print(list(itertools.accumulate([1, 2, 3, 4])), list(itertools.accumulate([1, 2], initial=10)))
print(list(itertools.accumulate([3, 1, 4], max)), list(itertools.accumulate([2, 3], lambda a, b: a * b)))
print(list(itertools.accumulate([], initial=5)), list(itertools.accumulate(["a", "b"])))
print(list(itertools.batched("abcdefg", 3)), list(itertools.batched(range(4), 2)))
print(list(itertools.chain([1, 2], (3,))), list(itertools.chain.from_iterable(["ab", "c"])))
print(list(itertools.compress("ABCDEF", [1, 0, 1, 0, 1, 1])), list(itertools.compress("AB", [1])))
print(list(itertools.dropwhile(small, [1, 4, 6, 3])), list(itertools.takewhile(small, [1, 4, 6, 3])))
print(list(itertools.filterfalse(lambda x: x % 2, range(6))), list(itertools.filterfalse(None, [0, 1, 2, 0])))
print(list(itertools.islice("ABCDEFG", 2)), list(itertools.islice("ABCDEFG", 2, 4)))
print(list(itertools.islice("ABCDEFG", 2, None)), list(itertools.islice(range(10), 1, 8, 3)))
source = iter(range(10))
print(list(itertools.islice(source, 2, 4)), next(source))
print(list(itertools.pairwise("ABCD")), list(itertools.pairwise([1])))
print(list(itertools.starmap(divmod, [(7, 2), (9, 4)])), list(itertools.starmap(lambda a: a * 2, [(1,), (2,)])))
a, b = itertools.tee([1, 2, 3])
print(next(a), list(b), list(a), len(itertools.tee("ab", 3)), itertools.tee("x", 0))
print(list(itertools.zip_longest("ABCD", "xy", fillvalue="-")), list(itertools.zip_longest([1, 2], ["a"])))
for left, right in itertools.zip_longest([1, 2, 3], ["a"], fillvalue="?"):
    print(left, right, end=" ")
print()
try:
    itertools.islice("abc", -1)
except ValueError as error:
    print("ValueError", error)
