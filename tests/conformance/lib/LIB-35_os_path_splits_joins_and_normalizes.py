# typy-test: LIB-35
# typy-expect: accepted
from os import path

print(path.join("/srv", "data", "x.csv"), path.join("a", "/b", "c/"), path.join(b"/a", b"b"))
print(path.split("/a/b/"), path.split(b"x"), path.splitext("a/.b.tar.gz"), path.splitext(b"..x"))
print(path.basename("/q/r.txt"), path.dirname("/a//b/c"), path.dirname("//x"), path.dirname(b"///x"))
print(path.normpath("/a/./b/../../c//d/"), path.normpath(b"x/../../y"), path.normpath(""))
print(path.normpath("//a/b"), path.splitroot("//a/b"), path.splitroot("///a"), path.splitroot(b"rel"))
print(path.splitdrive("/x/y"), path.isabs("/a"), path.isabs(b"a"), path.normcase("Q"))
print(path.commonpath(["/usr/lib", "/usr/local/lib"]), path.commonpath([b"a/b", b"a/c"]))
print(path.relpath("/a/b/c", "/a/x"), path.relpath("/a", "/a"), path.relpath(b"/x/y", b"/x"))
print(path.abspath("/a/../b"), path.expandvars("$TYPY_UNSET_X ${TYPY_UNSET_Y} $$ $1x ${"))
print(path.expanduser("~typy_no_such_user/x"), path.expanduser("plain"), path.devnull)
print(path.sep, path.pathsep, path.curdir, path.pardir, path.extsep, path.altsep, path.defpath)
try:
    path.relpath("")
except ValueError as error:
    print("ValueError", error)
try:
    path.relpath(b"")
except ValueError as error:
    print("ValueError", error)
try:
    path.commonpath(["/a", "b"])
except ValueError as error:
    print("ValueError", error)
