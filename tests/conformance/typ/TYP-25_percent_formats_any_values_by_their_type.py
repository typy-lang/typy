# typy-test: TYP-25
# typy-expect: accepted
# `%` formats values held as `Any` by the type each holds, alone, in a tuple or in a dict
# (TYP-25).
from typing import Any

count: Any = 42
ratio: Any = 2.5
name: Any = "x"
print("%d" % count, "%5.1f|%s" % (ratio, name), "%x-%r" % (count, name))
print("%(k)s" % {"k": count}, "%s" % [count, ratio])
