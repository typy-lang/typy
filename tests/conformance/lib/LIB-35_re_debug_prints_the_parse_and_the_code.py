# typy-test: LIB-35
# typy-expect: accepted
# re.DEBUG prints the parsed pattern and the code the engine runs, as CPython does.
import re

re.compile(r"(?P<word>[a-z]+)\s*=\s*(\d{1,3})?$", re.DEBUG)
re.compile(r"(?i)ab|c(?=d)(?<!e)x*?", re.DEBUG)
re.compile(rb"(a)(?(1)b|c)[^\x00-\x1f]+", re.DEBUG)
