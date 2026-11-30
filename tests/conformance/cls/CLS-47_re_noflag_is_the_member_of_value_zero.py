# typy-test: CLS-47, LIB-35
# typy-expect: accepted
import re

print(re.NOFLAG is re.RegexFlag.NOFLAG, repr(re.NOFLAG), re.RegexFlag(0) is re.NOFLAG)
print(repr(re.I | re.M), re.compile("a", re.NOFLAG).flags)
print(bool(re.NOFLAG), re.NOFLAG | re.I == re.I, repr(re.NOFLAG | re.I))
