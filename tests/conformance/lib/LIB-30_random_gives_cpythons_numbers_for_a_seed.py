# typy-test: LIB-30
# typy-expect: accepted
# `random` is CPython's Mersenne Twister, seeded as CPython seeds it from an `int`, a
# `float`, a `str` or `bytes`, and each distribution is CPython's algorithm, so a seed gives
# CPython's numbers.
import random

random.seed(42)
print(random.random(), random.random(), random.getrandbits(70), random.randint(1, 100))
print(random.randrange(10), random.randrange(3, 30, 4), random.choice("abcdef"), random.choice([1, 2, 3]))
items = list(range(10))
random.shuffle(items)
print(items, random.sample(range(100), 5), random.sample(["a", "b", "c"], 2))
print(random.choices(["x", "y", "z"], k=4), random.choices([1, 2, 3], weights=[10, 1, 1], k=5))
print(random.choices("abc", cum_weights=[1.0, 1.5, 3.0], k=4))
print(random.uniform(1, 5), random.triangular(), random.normalvariate(), random.gauss(2, 3))
print(random.expovariate(), random.lognormvariate(0, 1), random.vonmisesvariate(1, 2))
print(random.gammavariate(2.5, 1), random.gammavariate(0.5, 2), random.betavariate(2, 3))
print(random.paretovariate(3), random.weibullvariate(1, 2), random.binomialvariate(20, 0.3))
print(random.binomialvariate(1000, 0.4), random.randbytes(5), random.sample(range(1000), 30)[:3])
random.seed("hello")
print(random.random())
random.seed(b"bytes")
print(random.random())
random.seed(3.75)
print(random.random())
for seed in [-7, 2**100]:
    random.seed(seed)
    print(random.random())
state = random.getstate()
first = random.random()
random.setstate(state)
print(random.random() == first)
generator = random.Random(123)
print(generator.random(), generator.randint(0, 9), generator.getrandbits(1), generator.getrandbits(0))
system = random.SystemRandom()
print(0.0 <= system.random() < 1.0, 1 <= system.randint(1, 6) <= 6, len(system.randbytes(4)))
empty: list[int] = []
try:
    random.randrange(0)
except ValueError as error:
    print("ValueError", error)
try:
    random.choice(empty)
except IndexError as error:
    print("IndexError", error)
try:
    random.sample([1, 2], 3)
except ValueError as error:
    print("ValueError", error)
