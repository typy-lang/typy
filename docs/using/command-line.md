# Command line

The `typy` command checks, builds and runs a program from its main file.

## What TyPy accepts

| Command | What it does | Rule |
| --- | --- | --- |
| `typy check FILE` | Reports every diagnostic without generating code | CLI-03 |
| `typy build FILE` | Writes a native executable beside the file, or at `-o PATH` | CLI-01 |
| `typy run FILE [-- ARGS]` | Builds the program and runs it with `ARGS` | CLI-02 |
| `typy run -c CODE`, `typy run -m MODULE` | Builds and runs code, or a module of the project in the current directory, as `python -c` and `python -m` run them; see [Running code and modules](#running-code-and-modules) | CLI-28 |
| `typy explain CODE` | Prints what a diagnostic code means, a program that gives it and the corrected program | CLI-10 |
| `typy bind HEADER...` | Writes a Python module of `ctypes` declarations for the functions, types and constants of C headers; see [Converting a C header](../extending/c-interop.md#converting-a-c-header) | FFI-07 |
| `typy print WHAT` | Writes what `typy` would use: `targets`, `target-cpus`, `host`, `paths`, `settings` or `version`; see [Asking typy what it uses](#asking-typy-what-it-uses) | CLI-25 |
| `typy NAME [ARGS]` | Runs the program `typy-NAME` found on `PATH`, for a NAME that is not a command of `typy`; see [Commands of other tools](#commands-of-other-tools) | CLI-32 |
| `typy build --lib KIND FILE` | Writes a `static` or `shared` C library of the functions the module's `__all__` lists, and its C header; see [C interoperability](../extending/c-interop.md) | CLI-09 |
| `typy build --target TRIPLE FILE` | Builds for another target the host builds for, with that target's C toolchain: on Linux `x86_64-unknown-linux-gnu`, `x86_64-unknown-linux-musl` or `aarch64-unknown-linux-gnu`, and on macOS `aarch64-apple-darwin`; `typy check` takes `--target` too | CLI-08, CLI-14 |
| `typy build --emit=STAGE FILE` | Writes one stage as text: `ast`, `typed-ast`, `tyir`, `tyir-mem`, `llvm-ir-unoptimised`, `llvm-ir` or `asm`, or as bytes: `llvm-bc` or `obj` | CLI-04, CLI-29 |
| `typy build --emit=STAGE,STAGE FILE` | Writes several stages, each beside the output; see [Writing the stages of a build](#writing-the-stages-of-a-build) | CLI-29 |
| `--release`, `--release-small` | Optimise for speed or for size, without debug information; the default is a debug build, which keeps it | CLI-05 |
| `-O0`, `-O1`, `-O2`, `-O3`, `-Os`, `-Oz` | The optimisation level of `build` and `run`; `--release` is `-O2` and `--release-small` is `-Oz`, and `-Os` and `-Oz` link the runtime built for size | CLI-20 |
| `--target-cpu NAME` | Generates code for the processor NAME, or `native` for this machine; without it a build runs on every machine of its target | CLI-21 |
| `-C KEY=VALUE` | A code generation option: `opt-level`, `target-cpu`, `target-feature`, `inline-runtime` or `debuginfo`; `typy -C help` lists them | CLI-30 |
| `-C inline-runtime=yes` | Links the runtime into the program as LLVM bitcode, so the optimiser inlines it; see [Inlining the runtime](#inlining-the-runtime) | CLI-31 |
| `-g`, `-C debuginfo=LEVEL` | Writes DWARF debug information whose lines are the program's Python lines: `-g` or `2` with the variables, `1` the lines only, `0` none, the default; see [Debugging a program](#debugging-a-program) | CLI-34 |
| `--sanitize address` | Links the runtime built with AddressSanitizer, which reports invalid memory use and leaks, for this machine's Linux target; see [Checking memory use](#checking-memory-use) | CLI-35 |
| `--deny-warnings` | Fails with status 1 when there are warnings, each reported as an error; the same as `-D warnings` given first | DIA-07 |
| `-W CODE`, `-A CODE`, `-D CODE` | Reports the warning CODE as a warning, not at all, or as an error that fails the command; `warnings` names every warning; see [Choosing which warnings to report](#choosing-which-warnings-to-report) | CLI-27 |
| `--color WHEN` | Colours diagnostics written as text: `auto`, the default, on a terminal when `NO_COLOR` is not set, `always` or `never` | CLI-26 |
| `--error-format=json` | Writes diagnostics as one JSON object per line | DIA-05 |
| `--python-floor VERSION` | Sets the Python floor for this command, over `typy.toml` | CLI-07, CLI-12 |
| `--timings` | Writes how long each stage took to standard error: `load`, `check`, `lower`, `generate`, `link` and the `total` | CLI-22 |
| `-v`, `--verbose` | Writes each command `typy` runs to standard error before it runs it, as a shell would read it: the C linker with its arguments, and for `typy run` the program | CLI-23 |
| `--save-temps` | Keeps a build's object file beside its output, named after it up to its first dot: `app.o` for `app`, `libtools.o` for `libtools.so.1` | CLI-24 |

The exit status of `typy` is 0 on success, 1 when the program has errors,
2 on wrong command usage and 101 on an internal compiler error (CLI-06).
`typy` reads no environment variable that changes its output, except
`TYPY_HOME`, and `NO_COLOR`, which only takes the colour from diagnostics
on a terminal (CLI-11). A program reads its arguments through `sys.argv`,
which comes with imports in 0.3.

## Running code and modules

`typy run -c` builds and runs code given on the command line, and
`typy run -m` a module of the project in the current directory, as
`python -c` and `python -m` run them:

```sh
typy run -c "import tools; print(tools.version())"
typy run -m tools.report -- --verbose
typy run -m tools
```

The current directory is the project's root, so the code and the module
import the project's modules, and its `typy.toml` applies. Diagnostics of
code name it `<string>`, as CPython does, and the program reads `-c` as
`sys.argv[0]`. `-m` runs the packages that hold the module first, so
`tools/__init__.py` runs before `tools/report.py`, and its relative imports
start from its package. A package runs its `__main__.py`. The program reads
the full path of the module's file as `sys.argv[0]`. A module that is not
there is E0206. FILE, `-c` and `-m` exclude one another.

## Asking typy what it uses

`typy print` writes one fact a line, as `typy.toml` writes its settings, so
a person or a script can read it:

```sh
typy print targets
typy print target-cpus --target aarch64-unknown-linux-gnu
typy print paths
typy print settings app.py --python-floor 3.15
typy print version
```

`targets` lists every supported target, marks the host, and says which
need another host to build. `target-cpus` lists a target's processors: its
baseline first, which every build uses unless it asks for another,
`native` for the machine `typy` runs on, and every processor LLVM knows.
`paths` names the compiler, the runtime archives it links for a target,
for debug and `--release` builds and for `--release-small`, and its cache.
`settings` writes the settings a command would use for the project of a
main file, `typy.toml` and the command line together, and refuses a
`typy.toml` that `typy check` refuses. `version` names the versions of
`typy`, its runtime and LLVM, and the Python floors.

## Optimising for a level and a processor

A build optimises at the level `-O` gives, from `-O0`, the debug build's,
to `-O3`, or for small code with `-Os` and the smallest with `-Oz`:

```sh
typy build app.py -O3
typy build app.py -Oz
typy build app.py -O3 --target-cpu native
typy build app.py -O2 -C target-feature=+avx2
```

Without `--target-cpu`, a build targets the baseline processor of its
target, so it runs on every machine of that target and two builds of one
program are the same bytes. `--target-cpu native` builds for the processor
of the machine you build on and its features, which may not run on another
machine; it is refused when you build for another target.
`--target-cpu NAME` names one of the processors `typy print target-cpus`
lists, and any other name is refused. `-C target-feature` turns features on
with `+` or off with `-` beside the processor's own.

A flag and its `-C` key are one setting: `-O3` and `-C opt-level=3` say the
same, and `-O3` with `-C opt-level=1` is refused, as are two different
processors. `typy run` keeps one build in its cache for each level,
processor and set of features.

## Inlining the runtime

A build links TyPy's runtime from an archive compiled ahead of time, so
each call into it, such as a dict lookup or a `len()`, stays a call.
`-C inline-runtime=yes` links the runtime into the program as LLVM bitcode
instead, and the optimiser inlines the runtime functions the program calls:

```sh
typy build app.py -O2 -C inline-runtime=yes
```

The program prints the same output and only its speed changes. The
benchmark programs ran 1.10 times as fast as the geometric mean, from 0.89
to 1.57 times depending on the program. Each build optimises the runtime
again, so it takes about three seconds longer for a small program and
about twice as long for a large one. The option is off by default; use it
with `-O2` or `-O3` for a build you run often, and keep it off while you
develop. `typy run` keeps one build in its cache for each choice.

## Debugging a program

`-g` writes debug information, so a debugger such as gdb or lldb stops at
a line of your program and shows its variables:

```sh
typy build app.py -g
gdb ./app
```

In gdb, `break app.py:7` stops at line 7 and `break scale` at the
function `scale`. `info locals` lists the function's variables, `print
count` shows one, and `bt` shows each frame with its Python line, such as
`scale () at app.py:7`. An `int` variable shows its number when it is
between `-2**62` and `2**62 - 1`, and a variable of a class is a pointer
to an object of that class.

`-C debuginfo=1` writes the lines without the variables, for a smaller
file. A release build leaves out debug information unless you give `-g`:
`typy build app.py --release -g` debugs the optimised program, where a
breakpoint may move to a nearby line and a variable may be optimised out.
On macOS the debug information is in `app.dSYM` beside `app`. The
information names the project's directory, so a build with `-g` differs
from one made in another directory, while a build without it does not.

## Checking memory use

TyPy code cannot use memory wrongly, but the C code it calls through
`ctypes` can. `--sanitize address` builds the program with a runtime
built with AddressSanitizer, which stops the program at a double free or
a use after free and reports the memory it leaks when it ends:

```sh
typy run --sanitize address -g app.py
```

A report goes to standard error and the program exits with status 1. With
`-g`, each frame of the report names its Python line, such as
`forget app.py:11`. LeakSanitizer finds a leak by looking for its address
in memory when the program ends, so a block whose address the program
still holds then is not reported. An out-of-bounds access inside a C
library is found only when that library is built with
`-fsanitize=address` too.

The option builds for this machine on Linux with the GNU C library. It is
refused for another target, a library and `-C inline-runtime=yes`. A
sanitized program runs several times slower, so keep it for testing.

## Seeing what a build does

`--timings` and `-v` show where a build spends its time and what it runs:

```sh
typy build app.py --timings -v --save-temps
```

`-v` writes the linker's command as `typy` runs it, which names the
temporary object file it links; `--save-temps` keeps that object as
`app.o` beside `app`, and the command links it the same way. A `typy run`
that takes its build from the cache runs no build, so it writes the
timings of loading and checking only, and keeps no object file.

## Choosing which warnings to report

`-W`, `-A` and `-D` set the level of one warning code, or of every warning
with `warnings`, before or after the command:

```sh
typy check app.py -A W0301
typy build app.py -D warnings -A W0401
typy -D W0101 run app.py
```

`-A` stops a warning from being reported. `-D` reports it as an error, such
as `error[W0101]`, so the command exits with status 1 and generates no
code. `-W` reports it as a warning again. The options apply in the order
you give them, those before the command first, so the last one that names
a code decides: `-D warnings -A W0401` allows W0401 and denies every other
warning, while `-A W0401 -D warnings` denies them all. `--deny-warnings`
counts as a `-D warnings` given before every other option. A code that is
not a warning's, such as `E0402`, is wrong usage, exit status 2. `typy run`
keeps one build in its cache for each set of levels.

`--color always` colours diagnostics written as text, as `rustc` does, also
when standard error goes to a file or a pipe; `--color never` leaves them
plain. The default, `auto`, colours them on a terminal unless the
`NO_COLOR` environment variable is set to a value. JSON diagnostics are
never coloured.

## Writing the stages of a build

`--emit` writes what a stage of the compiler made instead of an
executable. One stage goes to standard output, or to the file `-o` names:

```sh
typy build app.py --emit=tyir
typy build app.py -O2 --emit=asm -o app.s
```

Several stages, separated by commas or given in several `--emit` options,
go each to a file beside the output, named after it up to its first dot,
as `rustc --emit` names its files:

```sh
typy build app.py -O2 --emit=llvm-ir-unoptimised,llvm-ir,asm
typy build app.py --emit=llvm-bc,obj -o out/prog
```

The first command writes `app.unoptimised.ll`, `app.ll` and `app.s`, and
the second `out/prog.bc` and `out/prog.o`. The other stages take their
names as extensions: `app.ast`, `app.typed-ast`, `app.tyir` and
`app.tyir-mem`. `llvm-ir-unoptimised` is the LLVM IR before the
optimisation pipeline runs, and `llvm-ir` the IR after it, so the two show
what the optimiser did. `llvm-bc` is the optimised IR as LLVM bitcode,
which LLVM's tools read. The program is checked and compiled once for all
the stages, and the stages written together are the same bytes as each
written alone.

## Commands of other tools

`typy` is the compiler: `check`, `build`, `run`, `explain` and `print`.
Any other command runs a program of its own, as `git` and `cargo` run
theirs: `typy fmt --check` runs `typy-fmt --check`, the first program named
`typy-fmt` on `PATH` that may run. Its output, its input and its exit status
are the program's own, and `TYPY` names the `typy` that ran it, so the tool
builds with the same compiler. A command that is not a word, or that no
program on `PATH` answers, is wrong usage, exit status 2. Running a
command this way trusts the programs on your `PATH`, as running `git` or
`cargo` commands does (ADR-0105).

## Building for another target

`typy build` builds for the machine it runs on unless `--target` names
another target. A Linux machine builds for every Linux target, and a Mac
for macOS alone, since linking for macOS needs Apple's tools, which run
only on a Mac; see [Using TyPy on macOS](macos.md). Another triple is a
usage error that lists the host's targets. On an x86_64 Linux machine,
this builds `app` for 64-bit Arm Linux:

```console
typy build app.py --target aarch64-unknown-linux-gnu
```

TyPy generates the code itself and links it with the C toolchain of the
target. For the host's own architecture that is `cc`, `ar` and `objcopy`,
and `musl-gcc` for `x86_64-unknown-linux-musl`. For the other architecture
it is the toolchain named after the target's GNU triple, such as
`aarch64-linux-gnu-gcc`, which Debian and Ubuntu package with the target's
C library:

```console
sudo apt install gcc-aarch64-linux-gnu libc6-dev-arm64-cross
```

A missing tool is E0701, which names the program TyPy looked for and the
target. A table `[target."TRIPLE"]` in `typy.toml` names other tools for a
target, each by its name, which is looked up on `PATH`, or its absolute
path:

```toml
[target."aarch64-unknown-linux-gnu"]
linker = "/opt/cross/bin/aarch64-linux-gnu-gcc"
ar = "/opt/cross/bin/aarch64-linux-gnu-ar"
objcopy = "/opt/cross/bin/aarch64-linux-gnu-objcopy"
```

The program runs on the target's machines, or on this one under an emulator
such as `qemu-aarch64` from the `qemu-user` package:

```console
qemu-aarch64 -L /usr/aarch64-linux-gnu ./app
```

`typy run` builds for the host only, since a program for another
architecture does not run on it. `typy check --target` checks for the
target: `sys.platform` is the name of its operating system, and the C
types have the same sizes on every target.

## Project settings in typy.toml

A file `typy.toml` beside the main file holds the project's settings.
TyPy reads it once, when a command starts, and a flag on the command line
wins over the same setting in the file (CLI-07). Without the file, the
defaults apply.

| Setting | Value | Default | Rule |
| --- | --- | --- | --- |
| `python-floor` | The oldest CPython version the program supports: `"3.12"`, `"3.13"`, `"3.14"` or `"3.15"`, written as a string | `"3.12"` | CLI-12 |
| `module-paths` | Directories under the project root, named relative to it, where imports look for modules after the main file's directory, in order, as CPython looks in `PYTHONPATH` | `[]` | MOD-01 |
| `library-paths` | Directories under the project root where the linker looks for C libraries first, as `-L`; see [C interoperability](../extending/c-interop.md#linking-a-library) | `[]` | FFI-04 |
| `[libraries."NAME"]` | `link = "static"` or `"dynamic"` for the C library a `ctypes` declaration names `NAME` | dynamic | FFI-04 |
| `version` | The version of a library whose module has no `__version__`, such as `"5.0"`, whose release names its files; see [C interoperability](../extending/c-interop.md#naming-a-library-by-its-version) | none | CLI-13 |
| `[allocator]` | The C functions the program allocates its memory with, and their library; see [Memory](../reference/memory.md#choosing-the-allocator) | `malloc`, `realloc` and `free` | MEM-08 |
| `[target."TRIPLE"]` | The C tools that build for a target, in place of those TyPy runs: `linker`, the C compiler driver, `ar` and `objcopy`, each a program's name or absolute path; see [Building for another target](#building-for-another-target) | the host's `cc`, `ar` and `objcopy`, or those named after the target's GNU triple | CLI-14 |

The floor decides which syntax the program may use and which CPython
versions it promises to match (ADR-0008); `lazy import` needs `"3.15"`.
A project that keeps shared modules in `lib/` and uses lazy imports
writes:

```toml
python-floor = "3.15"
module-paths = ["lib"]
```

and CPython runs it the same way with `PYTHONPATH=lib`. A setting TyPy
does not know, a value of the wrong type, a module path outside the
project, a wrong `[allocator]` table, and a file that is not valid TOML are
E0107: TyPy names the line and exits with status 2 before it reads any
module.

## Example

Save the program as `squares.py`, then run `typy run squares.py`:

<!-- typy-expect: accepted -->
```python
for number in range(1, 6):
    print(number, number ** 2)
```

`typy check` exits with status 1 and reports the problem when a program
is refused:

<!-- typy-expect: rejected E0205 at 1:7 -->
```python
print(undefined_name)
```
