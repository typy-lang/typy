# typy-test: LIB-35
# typy-expect: accepted
from os import path

print(path.exists("/"), path.exists("/typy/no/such"), path.exists("bad\0path"), path.lexists(b"/"))
print(path.isdir("/tmp"), path.isdir("/dev/null"), path.isfile("/dev/null"), path.islink("/"))
print(path.ismount("/"), path.ismount("/typy/no/such"), path.isjunction("/"), path.getsize("/dev/null"))
print(path.samefile("/", "/."), path.samefile("/tmp", b"/tmp/"), path.exists(999), path.isdir(999))
print(path.realpath("/usr/../usr/./"), path.realpath(b"/"), path.realpath("/typy/no/such"))
print(path.realpath("/typy/no/such", strict=path.ALLOW_MISSING), repr(path.ALLOW_MISSING))
print(path.expandvars("$HOME") == path.expanduser("~"), type(path.getmtime("/")).__name__)
try:
    path.getsize("/typy/no/such/file")
except FileNotFoundError as error:
    print("FileNotFoundError", error, repr(error.filename))
try:
    path.getsize(b"/typy/no/such")
except FileNotFoundError as error:
    print("FileNotFoundError", error, repr(error.filename))
try:
    path.getmtime(999)
except OSError as error:
    print(type(error).__name__, error)
try:
    path.sameopenfile(998, 999)
except OSError as error:
    print(type(error).__name__, error)
try:
    path.realpath("/typy/no/such", strict=True)
except FileNotFoundError as error:
    print("FileNotFoundError", error)
