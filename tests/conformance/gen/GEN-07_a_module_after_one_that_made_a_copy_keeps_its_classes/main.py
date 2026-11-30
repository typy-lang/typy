# typy-test: GEN-07
# typy-expect: accepted
# The classes of a module checked after one whose first look at its body made a copy of a
# generic class, such as for a module variable's annotation, keep their own module, so
# datetime's class variables are its own.
import boxes
import datetime

print(datetime.date.min, datetime.timedelta.max, boxes.last, boxes.Box("x").value)
