# typy-test: LIB-35
# typy-expect: accepted
from pathlib import Path, PosixPath, PurePath, PurePosixPath

p = PurePath("/srv/data", "reports/2024.final.csv")
print(repr(p), str(p), p.parts, p.drive, repr(p.root), p.anchor, p.name, p.stem, p.suffix)
print(p.suffixes, repr(p.parent), [str(x) for x in p.parents], p.with_name("x.txt"))
print(p.with_stem("y"), p.with_suffix(".gz"), p.with_suffix(""), p.relative_to("/srv"))
print(p.is_relative_to("/srv"), p.is_relative_to("/etc"), p.is_absolute(), PurePath("a/b").is_absolute())
print(PurePath("a") / "b" / "c", "x" / PurePath("y"), PurePath("a").joinpath("b", "/c"), PurePath())
print(repr(PurePath("")), PurePath("a/b") == PurePath("a//b/."), PurePath("a") != PurePath("b"))
print(hash(PurePath("a")) == hash(PurePath("a")), sorted([PurePath("b"), PurePath("a/c")]))
print(PurePath("/a/b").relative_to("/a/c", walk_up=True), repr(PurePosixPath("q")))
print(repr(Path("/tmp")), repr(PosixPath("z")), Path("/tmp") / "x", Path("a").parent, Path("/").parent)
parts = ["srv", "data"]
print(Path("/", *parts), PurePath(*parts), Path("a").with_name("b").exists(), Path("/").name)
for bad in ["", "a/b", "."]:
    try:
        p.with_name(bad)
    except ValueError as error:
        print("ValueError", error)
try:
    PurePath("/a").relative_to("/b")
except ValueError as error:
    print("ValueError", error)
try:
    PurePath("a").with_suffix("gz")
except ValueError as error:
    print("ValueError", error)
try:
    PurePath("/").with_name("x")
except ValueError as error:
    print("ValueError", error)
