# typy-test: LIB-35
# typy-expect: accepted
# Path.glob and Path.rglob walk a tree for a shell pattern, with `**`, sets, a trailing slash
# and case-insensitive matching; PurePath.match matches a pattern from the right.
import random
from pathlib import Path, PurePath

base = Path("/tmp") / f"typy-glob-{random.randrange(10**12)}"
for directory in ["src/pkg", "src/pkg/sub", "docs", ".hidden", "build/x"]:
    (base / directory).mkdir(parents=True)
for name in ["src/main.py", "src/pkg/__init__.py", "src/pkg/sub/deep.py", "src/pkg/data.TXT",
             "docs/index.md", "docs/Guide.MD", ".hidden/secret.py", "README.md", "a1.txt",
             "b2.txt", "c[1].txt", "build/x/out.o"]:
    (base / name).write_text(name)


def shown(paths: list[Path]) -> list[str]:
    return sorted(str(path.relative_to(base)) for path in paths)


for pattern in ["*.md", "*.txt", "[ab]?.txt", "[!a]*.txt", "src/*.py", "src/**/*.py", "**/*.py",
                "**/", "*/", "src/pkg/*", "*/*/*.py", "docs/*.md", "nothing/*", "c[[]1].txt",
                ".hidden/*", "src/pkg/../main.py"]:
    print(pattern, shown(list(base.glob(pattern))))
print("rglob", shown(list(base.rglob("*.py"))), shown(list(base.rglob("pkg"))))
print("case", shown(list(base.glob("docs/*.md", case_sensitive=False))),
      shown(list(base.rglob("*.txt", case_sensitive=False))))
for path, pattern in [("a/b.py", "*.py"), ("a/b.py", "b.py"), ("/a/b.py", "/*.py"),
                      ("/a/b.py", "/a/*.py"), ("a/b.py", "a/*/b.py"), ("A/B.PY", "*.py"),
                      ("a/b.txt", "[ab]/*"), ("src/x.py", "src/**")]:
    print(path, pattern, PurePath(path).match(pattern),
          PurePath(path).match(pattern, case_sensitive=False))
try:
    PurePath("a").match("")
except ValueError as error:
    print("ValueError", error)
for entry in sorted(base.rglob("*"), reverse=True):
    if entry.is_dir():
        entry.rmdir()
    else:
        entry.unlink()
base.rmdir()
print(base.exists())
