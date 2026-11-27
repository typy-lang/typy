# typy-test: LIB-42
# typy-expect: accepted
import os
import os.path
from os import path, sep

print(os.sep, os.altsep, os.extsep, os.pathsep, os.curdir, os.pardir, os.defpath, os.devnull)
print(repr(os.linesep), sep, os.path.join("a", "b"), path.basename("/x/y"), os.path is path)
