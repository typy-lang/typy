# typy-test: LIB-35
# typy-expect: accepted
# Modules of the standard library a program imports together compile together, with the
# entries a call through `Any` reaches for each of their classes.
import itertools
import re

print(list(itertools.chain("ab", "c")), re.sub(r"\d", "#", "a1b2"))
