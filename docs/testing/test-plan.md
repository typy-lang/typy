# TyPy test plan

| Field | Value |
| --- | --- |
| Document | TyPy test plan |
| Version | 1.131 |
| Status | Draft |
| Owner | typy-lang contributors |
| Last updated | 2026-11-30 |

## 1. Purpose

This document says how TyPy is tested: the test levels, how tests are
designed at each level, where they run, when a release may ship, and which
tests cover each requirement. It builds on the approved
[detailed design](../design/detailed-design.md), the
[software requirements specification](../requirements/srs.md), version
1.2, and the decision records ADR-0001 to ADR-0008.

The specification defines correct behaviour, and CPython is the oracle for
it (ADR-0008). A test therefore states which requirement it covers, and an
accepted-program test needs no hand-written expected output: CPython
provides it.

## 2. Test levels

Each test sits at the lowest level that can prove its behaviour.

| Level | What it proves | Where | Runs |
| --- | --- | --- | --- |
| Unit (UT) | One function or type in isolation: parsing a code, normalising a union, a large-integer operation | `#[cfg(test)]` modules in each crate, each in a `tests.rs` beside its module | Every commit |
| Golden | The text of one compiler stage for one input, through `--emit` (CLI-04) | `tests/golden/`, run by `crates/typy-driver/tests/integration/golden.rs` | Every commit |
| Integration (IT) | The compiler, runtime and C toolchain together on one program, compared with CPython; the conformance suite | `tests/conformance/<area>/` through `typy-conformance`, which drives `typy-driver` in process | Every commit |
| End-to-end (E2E) | The `typy` executable as a user runs it: arguments, exit status, files written, and the built program run as a subprocess | `crates/typy-cli/tests/end_to_end/cli.rs` | Every commit |
| Fuzz | No input crashes the compiler (NFR-09) | `fuzz/` | 30 minutes before each release; 60 seconds on demand |
| Benchmark | The numbered budgets of NFR-03 to NFR-05, NFR-13 and NFR-14, and how TyPy compares with other languages | `tests/bench/` | `make bench` in CI from 0.3 for NFR-04, NFR-05 and NFR-14; the run-time suite of NFR-03 before a release, from 1.0; `make bench-compare`, which writes the [benchmark report](benchmark-report.md), on demand from 0.5 |
| Corpus | That code written by others, typed for `mypy --strict`, builds unchanged and runs as CPython runs it, and that the share of it which does never falls (NFR-24) | `tests/corpus/modules.txt`, the list of the modules of two corpora pinned by commit, and `scripts/corpus.py` | `make corpus` before each release, which writes the [corpus report](corpus-report.md); `make corpus-check` in the release workflow |
| Mutation | Tests fail when the code they cover is changed | `make mutants` over the lines a change adds or alters, each mutant against its own crate's tests, in a container limited to 6 GB with no swap, since a mutant can turn a bounded loop into one that allocates until memory runs out. `typy-build`, `typy-driver` and `typy-cli` are left out, since their tests need the runtime archives built beside the compiler; the end-to-end and conformance tests cover them. A whole crate is run with `make mutants-package` when its tests are reviewed | On demand, for a change whose tests deserve a closer look |

## 3. Test design

### 3.1 Unit tests

- Each public function has tests for its normal cases, its boundaries and
  each error it returns. Variations of one behaviour are a table of cases
  in one test.
- Parsers and normalisers have property-based tests with `proptest`:
  `DiagnosticCode::parse` and `Display` round-trip; `LineIndex` agrees with
  a reference that counts code points; union normalisation is idempotent and
  ignores order.
- The runtime's large-integer operations are checked against the
  `num-bigint` crate, as a test-only dependency, on generated values that
  include the inline boundaries -2^62, -2^62 - 1, 2^62 - 1 and 2^62.
- `float_repr` is checked by property: the text it writes parses back to the
  same double, and its digits are the shortest that do. A fixed table of
  values, including `0.1`, `1e16`, `1e-05`, `-0.0`, `inf` and `nan`, holds
  the text CPython writes for each.
- A test name is a sentence about behaviour, such as
  `oversized_source_is_refused_before_reading`.

### 3.2 Golden tests

A golden test is a `.py` input and the expected output of one stage. The
programs are in `tests/golden/programs/`, and the text of each stage but
`obj` is in `tests/golden/<stage>/<program>.txt`. The programs in
`tests/golden/diagnostics/`, each named for the DIA requirement it shows,
sit beside the rendered text of their diagnostics. The expected files
change only through `make bless`, and the diff is reviewed in the same
commit. A test never edits its expected file to pass, and an expected file
without its program fails the run. The golden programs are ASCII, so the
files follow the repository's ASCII rule; Unicode text is tested by the
conformance suite.

### 3.3 Conformance tests

Conformance tests are the main integration level. Each is a Python program
in the format of design section 15: comments give the requirement IDs, the
expectation, and an optional Python floor.

| Kind | Expectation | Passes when |
| --- | --- | --- |
| Accepted | `accepted` | Every oracle version from the floor agrees, and the debug and release builds run alike with them: standard output, exit status and last line of standard error (STD-02, NFR-15) |
| Rejected | `rejected CODE at LINE:COLUMN` | `typy check` reports exactly that code at that position, and nothing else |

Every requirement of areas STD, LEX, TYP, DAT, EXP, SMT, CST, FUN, CLS,
GEN, EXC, MOD, LIB, MEM and FFI has at least one accepted and one rejected
test (NFR-10). Each test is designed with:

- **Equivalence classes and boundaries.** For each operator and type pair,
  one value from each class and every boundary: zero, the inline integer
  limits, negative values, empty strings, the first and last index, and one
  past each.
- **Error paths.** Each exception the runtime raises has a test that lets
  it go uncaught and, from 0.3, one that catches it.
- **The excluded features.** Each item of specification section 6.1 has a
  rejected test.
- **Oracle disagreement.** A test whose oracle versions disagree is reported
  as invalid, not failed (STD-03). The test is then rewritten so the
  versions agree, or kept as a documented record of the difference.

A test file is named after its first requirement and its behaviour, such as
`EXP-03_float_division_by_zero_raises.py`. A test of several modules is a
directory named so, whose `main.py` holds the header and whose other files
are its modules, such as `mod/MOD-02_packages_and_relative_imports/`.

Fourteen requirements have no rejected file, which `NO_REJECTED_FILE` in
`suite.rs` lists. LEX-01 has none because a source that is not UTF-8 would
break the repository's ASCII rule, and LEX-09 because a source over 16 MiB
is too large to commit; unit tests in `typy-source` build those inputs when
they run and check E0102 and E0101. The others have no rule a program can
break: memory management (MEM-01, MEM-02, MEM-03, MEM-04, MEM-09),
recursion (FUN-02), a surrogate escape (LEX-10), the order of evaluation
and of module initialisation (EXP-01, MOD-03), the report of an uncaught
exception (STD-05) and the class and text of an error the C library
reports (EXC-19) describe what an accepted program does, and the warning
of CST-07 accepts the program it warns about. Where a 0.1 program
cannot show the rejection a requirement describes, its rejected test records
what 0.1 does instead, such as a function used as a truth value, E0201
until functions are values in 1.0.

The test `crates/typy-conformance/tests/integration/suite.rs` runs the
suite on every commit and fails when a test does not pass or a 0.1
requirement of the matrix lacks either kind of test (NFR-10). The 0.1
corpus holds 45 accepted and 44 rejected tests and runs in about 20
seconds.

### 3.4 End-to-end tests

E2E tests run the `typy` executable as a subprocess, in a temporary
directory. They cover each command and flag, each exit status of CLI-06,
and the failure of each dependency:

| Condition | Expected |
| --- | --- |
| Missing source file | Exit status 1, with the path |
| Empty source file | Accepted; the program prints nothing and exits 0 |
| Source file of exactly 16 MiB, and of 16 MiB and one byte | Accepted; refused with E0101 |
| Source that is not UTF-8 | E0102 at the first invalid byte |
| Unknown flag or command | Exit status 2 |
| C toolchain missing from `PATH` | E0701, and no output file |
| Linker fails | E0702, and no output file |
| Output directory not writable | Exit status 1, with the path |
| Two builds of the same program at once into different outputs | Both succeed with identical bytes |

Subprocess runs are included in coverage (NFR-11).

### 3.5 Memory and safety

The test `crates/typy-conformance/tests/integration/sanitized.rs` builds every accepted
conformance test once more: its object file is linked with the runtime built
with AddressSanitizer (`-Zsanitizer=address`, pinned nightly) and with GCC's
AddressSanitizer library, and run with leak detection on. The run must show
CPython's results; a sanitizer report ends it with status 86 and fails the
test (NFR-07, NFR-08). Every allocation and free is checked, leaks are
reported at exit, and every memory access the runtime makes is checked.
Generated code is not instrumented; it is checked by the TyIR verifier, and
instrumenting it is planned for 0.2 (OI-16).

`make miri` runs the runtime's unit tests under Miri (ADR-0006), which
reports out-of-bounds, misaligned and dangling accesses and reads of
uninitialised memory. Miri cannot call `pow` or `getrlimit`, so the three
tests that do are skipped under it, as is the 4300-digit conversion, which
takes hours there; the long randomised loops check a sample. The unit tests
do not release the objects they make, so Miri's leak report is off; whole
programs are checked for leaks by the sanitizer run.

### 3.6 Fuzzing

The fuzz target `stages` (`fuzz/fuzz_targets/stages.rs`) feeds generated
input to the source, checking and lowering stages in turn, starting from the
conformance corpus. A crash, a hang over 30 seconds, or an internal error
E9001, which a TyIR verifier failure becomes, is a defect. The build
carries AddressSanitizer and libFuzzer's coverage, so a program that
imports `datetime` takes about 9 seconds to check and lower there, against
0.7 seconds in the release compiler, and one that imports every standard
library module written in typed Python takes about 19 seconds. Each one found
becomes a regression test named for its behaviour. `make fuzz` runs it for
`FUZZ_SECONDS` seconds, 60 by default, with libFuzzer and AddressSanitizer;
the 30-minute run of NFR-09 is `FUZZ_SECONDS=1800 make fuzz`. The front end
of 0.1 is small, and a 60-second run already stops finding new code paths
quickly, so a longer run adds little; the budget grows with the language.

### 3.7 Defects

A defect is reproduced by a failing test before the code is changed, and
the test stays, named for the behaviour it checks.

## 4. Environments

| Environment | Contents | Used by |
| --- | --- | --- |
| Dev container | `typy-lang-dev`: Rust 1.99.1, the cargo tools, LLVM 23.1.6 from the archive `.devcontainer/llvm.lock` pins, musl, Node and markdownlint | UT, golden, E2E, local runs of everything |
| Oracle interpreters | CPython 3.12.16, 3.13.18, 3.14.10 and 3.15.2, exact builds installed with uv 0.13.7 in the dev container, as `python3.12` to `python3.15`, with nothing else installed | Conformance |
| Nightly Rust | One pinned nightly toolchain, for Miri and the sanitizers only | Section 3.5 |
| Diagrams container | PlantUML 1.2026.8, pinned by digest | Documentation gate |
| Documentation tools | Zensical 0.1.1 and its dependencies, pinned with their sha256 in `scripts/docs-requirements.txt`, in a CPython 3.14 environment at `/var/cache/typy/docs` in the dev container, and on the runner of the Pages workflow | Documentation gate, DOC-05 |

Each release adds its platforms to the CI matrix as section 2.3 of the
specification lists them: Linux x86_64 in 0.1, Linux AArch64 in 0.6, macOS
AArch64 in 0.7, Windows x86_64 in 1.0.

From 0.7 every host builds with the LLVM 23.1.6 that TyPy builds from its
sources and pins by its SHA-256 (ADR-0054), and a `macos-15` CI job, on
GitHub's free arm64 macOS runner, runs the unit, integration, end-to-end
and conformance tests natively on macOS against CPython for macOS
(NFR-17); macOS work does not use the dev container (ADR-0055).

From 0.6 the dev container also holds Debian's AArch64 cross toolchain
(`gcc-aarch64-linux-gnu`, `libc6-dev-arm64-cross`), `qemu-user` and Rust's
`aarch64-unknown-linux-gnu` target. A local run builds the conformance
suite for AArch64 and runs each program under `qemu-aarch64`; CI runs the
unit, integration and conformance tests natively on an `ubuntu-24.04-arm`
runner, which is free for a public repository. The arm64 job builds the
dev image for arm64 and leaves out the coverage build, which the runner's
14 GB disk cannot hold beside the image.

## 5. Entry and exit criteria

### 5.1 Entry

| Level | A change enters testing when |
| --- | --- |
| UT, golden | It builds, and `cargo fmt --check` and Clippy pass |
| IT | Its UT and golden tests pass |
| E2E | Its IT tests pass |
| Release candidate | Every level passes on the release's whole platform matrix |

### 5.2 Exit, for a release

A release ships when all of these hold:

1. Every M requirement of the release, and every earlier one, has its
   accepted and rejected tests, and they pass on every platform of the
   release.
2. Every S or C requirement of the release passes, or the specification
   moves it to a later release, saying so.
3. Line and branch coverage is at least 96 percent (NFR-11).
4. `make check-full` passes, and the sanitizer and Miri runs report
   nothing (NFR-07, NFR-08).
5. Fuzzing has run 30 minutes with no new crash (NFR-09).
6. Every numbered non-functional requirement whose release has been reached
   is within its budget.
7. No defect remains open that breaks a requirement of the release.

## 6. Test data

- Test programs are committed as Python source. No binary file is
  committed.
- Large inputs, such as the 16 MiB source file and the 10,000-line
  project, are generated when the tests start, from a seed committed with
  the test.
- The corpus is not committed: `scripts/corpus.py` fetches its two
  sources at their pinned commits into the cache volume, and only the list
  of the modules chosen from them, `tests/corpus/modules.txt`, is in the
  repository.
- The benchmark programs and their C versions are committed as source. The
  build-time projects are written by `tests/bench/build_time.py` when it
  starts: a 10,000-line project in one file and in 200 modules, and 50 and
  200 modules whose check times it compares. Each figure is the best of three
  runs, and memory is the peak resident size of each build.

## 7. Risks

| Risk | Effect | Mitigation |
| --- | --- | --- |
| The oracle versions disagree, through Unicode databases or exception messages | Tests become invalid | Reported as invalid, not failed; each one reviewed and documented |
| Running four oracle versions and two build modes per test makes CI slow | Slow feedback | Oracle results are cached by the hash of the test file and the oracle image digest |
| Benchmarks vary with machine load | False failures | Budgets are checked on a dedicated runner, as the median of five runs |
| Miri and the sanitizers need a nightly toolchain | Nightly breakage | One nightly date is pinned and moved on purpose |
| Fuzzing finds many defects early | Release delay | Each defect gets a test first; fuzz findings are triaged before each release |

## 8. Traceability matrix

Each requirement, the release that first meets it, its test level, and
where its tests live. Constraints that a test can check are included.
`scripts/check-traceability.sh` fails the quality gate when a requirement
of the specification is missing here, or when any document cites an ID
that the specification does not define.

| Requirement | Release | Level | Tests |
| --- | --- | --- | --- |
| STD-01 | 0.1 | IT | `tests/conformance/std/STD-01_*.py` |
| STD-02 | 0.1 | IT | `tests/conformance/std/STD-02_*.py` |
| STD-03 | 0.1 | IT | `tests/conformance/std/STD-03_*.py` |
| STD-04 | 0.1 | IT | `tests/conformance/std/STD-04_*.py` |
| STD-05 | 0.3 | IT | `tests/conformance/std/STD-05_*.py` |
| STD-06 | 0.1 | IT | `tests/conformance/std/STD-06_*.py` |
| STD-07 | 0.1 | IT | `tests/conformance/std/STD-07_*.py` |
| STD-08 | 0.11 | IT | The conformance suite run on each oracle version, and `typy-check` tests of the Python floors `python-floor` takes; checked against the release plan when a CPython version is released or reaches its end of life |
| CLI-01 | 0.1 | E2E | `crates/typy-cli/tests/end_to_end/cli.rs`, tests named for CLI-01 |
| CLI-02 | 0.1 | E2E | `crates/typy-cli/tests/end_to_end/cli.rs`, tests named for CLI-02 |
| CLI-03 | 0.1 | E2E | `crates/typy-cli/tests/end_to_end/cli.rs`, tests named for CLI-03 |
| CLI-04 | 0.1 | E2E, golden | `crates/typy-cli/tests/end_to_end/cli.rs`, tests named for CLI-04; stage golden files in `tests/golden/` |
| CLI-05 | 0.1 | E2E | `crates/typy-cli/tests/end_to_end/cli.rs`, tests named for CLI-05 |
| CLI-06 | 0.1 | E2E | `crates/typy-cli/tests/end_to_end/cli.rs`, tests named for CLI-06 |
| CLI-07 | 0.3 | E2E | `crates/typy-cli/tests/end_to_end/cli.rs`, tests named for CLI-07 |
| CLI-08 | 0.6 | UT, E2E | `crates/typy-codegen/src/target/tests.rs` for the supported triples, the host and the triples each host builds for; `crates/typy-cli/tests/end_to_end/cli.rs` for `--target` on `build` and `check`, an unsupported triple, another system's triple and an AArch64 executable built on an x86_64 host and run under `qemu-aarch64` |
| CLI-14 | 0.6 | UT, E2E | `crates/typy-build/src/toolchain/tests.rs` for the tools of each target on each host; `crates/typy-build/src/linker/tests.rs` and `library_link.rs` for the tools they run; `crates/typy-source/src/settings_file/target/tests.rs` for the `typy.toml` table of a target; `crates/typy-build/src/toolchain/tests.rs` for the triples it shares with the code generator; `crates/typy-cli/tests/end_to_end/cli.rs` for E0701 naming a missing cross tool |
| CLI-15 | 0.7 | UT, E2E | `crates/typy-codegen/src/target/tests.rs` for `aarch64-apple-darwin`, its LLVM triple and CPU; `crates/typy-codegen/tests/codegen.rs` for a deterministic Mach-O object of every test program; the `macos-15` CI job runs every unit, integration and end-to-end test natively on macOS, and builds and runs a program from the macOS release archive |
| CLI-16 | 0.7 | UT, E2E | `crates/typy-build/src/library_layout/tests.rs` for the macOS names, install name and versions; `crates/typy-build/src/mach_o/tests.rs` for the arguments of Apple's linker and the exports list; `crates/typy-cli/tests/end_to_end/library.rs` on the `macos-15` job, linking a C host with each library |
| CLI-17 | 1.0 | IT | a `typy-driver` test that builds two programs that import `math`, in two projects, and finds that the second build compiles no module of the standard library |
| CLI-18 | 1.0 | UT, E2E | a Windows CI job that runs every unit, integration and conformance test with `x86_64-pc-windows-msvc`, and a test of the arguments of the MSVC linker |
| CLI-19 | 1.0 | E2E | the conformance programs that need no file or process, built for `wasm32-wasip2` and run under a WASI runtime, each with CPython's output |
| CLI-20 | 0.12 | UT, E2E | `crates/typy-codegen/src/optimization/tests.rs`, `crates/typy-build/src/mode/tests.rs` and `crates/typy-cli/src/arguments/tests.rs` for each level; `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-20 |
| CLI-21 | 0.12 | UT, E2E | `crates/typy-cli/src/command/generation/tests.rs` for `native` and named processors; `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-21 |
| CLI-22 | 0.12 | E2E | `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-22 |
| CLI-23 | 0.12 | UT, E2E | `crates/typy-build/src/toolchain/tests.rs` for the command as a shell reads it; `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-23 |
| CLI-24 | 0.12 | E2E | `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-24 |
| CLI-25 | 0.12 | UT, E2E | `crates/typy-cli/src/command/print/tests.rs`; `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-25 |
| CLI-26 | 0.12 | UT, E2E | `crates/typy-diagnostics/src/render/tests.rs` for the coloured form; `crates/typy-cli/src/output/tests.rs` for `auto` and `NO_COLOR`; `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-26 |
| CLI-27 | 0.12 | UT, E2E | `crates/typy-diagnostics/src/warning_levels/tests.rs` and `warning_selector/tests.rs` for the order and the codes; `crates/typy-cli/src/arguments/tests.rs` for options before and after the command; `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-27 |
| CLI-28 | 0.12 | UT, IT, E2E | `crates/typy-source/src/main_source/tests.rs`, `crates/typy-build/src/request/tests.rs` and `crates/typy-cli/src/cache/tests.rs` for roots, names and keys; `crates/typy-source/tests/loader.rs` for loading code, a module and a package; `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-28 |
| CLI-29 | 0.12 | UT, IT, E2E | `crates/typy-build/src/emit_stage/tests.rs` and `request/tests.rs` for names, order and paths; `crates/typy-codegen/tests/codegen.rs` and `crates/typy-driver/tests/integration/pipeline.rs`, tests named for CLI-29; `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-29 |
| CLI-30 | 0.12 | UT, E2E | `crates/typy-cli/src/arguments/tests.rs` for each key and two values of one setting; `crates/typy-cli/src/tests.rs` for `-C help`; `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-30 |
| CLI-31 | 0.13 | UT, E2E | `crates/typy-codegen/src/inline_runtime/tests.rs` for the symbols that become internal, `crates/typy-build/src/runtime_archive/tests.rs` for the bitcode beside the archive, `crates/typy-cli/src/arguments/tests.rs` and `cache/tests.rs` for the option and the cache key; `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-31, that build the benchmark programs with and without it and compare their output with CPython's; `crates/typy-cli/tests/end_to_end/library.rs` for a static and a shared library |
| CLI-32 | 0.12 | UT, E2E | `crates/typy-cli/src/command/external/tests.rs`; `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-32 |
| CLI-33 | 0.12 | E2E | `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-33 |
| CLI-34 | 0.13 | UT, IT, E2E | `crates/typy-codegen/src/dwarf/tests.rs` for where a function is placed, `crates/typy-build/src/request/tests.rs` for when the link strips, `crates/typy-cli/src/arguments/tests.rs` and `cache/tests.rs` for `-g`, the levels and the cache key; `crates/typy-codegen/tests/codegen.rs`, tests named for CLI-34, for the compile unit, subprograms, lines, variables and their types at each level and target; `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-34, that read the line table of a built program with `llvm-objdump` and look for a variable's name in its debug information |
| CLI-35 | 0.13 | UT, E2E | `crates/typy-build/src/sanitizer/tests.rs`, `runtime_archive/tests.rs`, `linker/tests.rs` and `request/tests.rs` for the archive and the link; `crates/typy-cli/src/arguments/tests.rs`, `command/generation/tests.rs` and `cache/tests.rs` for the flag, the builds it is refused for and the cache key; `crates/typy-cli/tests/end_to_end/command_line.rs`, tests named for CLI-35, that run a program with a leak and one with a double free through the C library, read each report and its Python line, and check the wrong usages |
| CLI-36 | 0.14 | E2E | `crates/typy-cli/tests/end_to_end/cli.rs`, tests named for CLI-36, that read the line table of a built program |
| CLI-37 | 1.0 | E2E | `crates/typy-cli/tests/end_to_end/cli.rs`, a test that builds with a profile and compares the output with CPython's |
| CLI-09 | 0.5 | UT, E2E | `crates/typy-build/src/request/tests.rs` and `library_kind/tests.rs` for the output's name; `crates/typy-cli/tests/end_to_end/library.rs`, tests named for CLI-09: a static library in a C program, its only global symbols, a shared library from CPython through `ctypes`, two libraries in one program with a call from another thread, and a file name that is not a module name |
| CLI-13 | 0.5 | UT, E2E | `crates/typy-source/src/version/tests.rs` for the release of a version; `crates/typy-source/src/settings_file/tests.rs` for `version`; `crates/typy-check/tests/integration/exports.rs` for `__version__` and E0429; `crates/typy-build/src/library_layout/tests.rs` for each layout; `crates/typy-cli/tests/end_to_end/library.rs`, tests named for CLI-13: a shared library's soname and links, a new release that moves them, a static library's link, `-o`, and two versions that differ |
| CLI-10 | 0.3 | E2E | `crates/typy-cli/tests/end_to_end/cli.rs`, tests named for CLI-10 |
| CLI-11 | 0.1 | E2E | `crates/typy-cli/tests/end_to_end/cli.rs`, tests named for CLI-11 |
| CLI-12 | 0.3 | E2E | `crates/typy-cli/tests/end_to_end/cli.rs`, tests named for CLI-12 |
| CLI-38 | 1.0 | IT, E2E | `typy-cli` tests of the protocol's messages over standard input and output: diagnostics, hover, completion and definition |
| CLI-39 | 1.0 | E2E | `crates/typy-cli/tests/end_to_end/command_line.rs`, a test on macOS that runs a program with a double free through the C library and reads the report |
| CLI-40 | 1.0 | IT, E2E | ShellCheck over `install.sh`; a test that runs it in a clean container against a local HTTPS server serving a release archive: it installs and `typy --version` runs, a wrong checksum or a cut-off download installs nothing, `TYPY_VERSION` installs that version beside the other, and an unsupported machine is refused |
| CLI-41 | 1.0 | E2E | The release workflow installs the new release back from <https://packages.typy-lang.org> in clean containers, through `install.sh`, `apt` and `dnf`, checks each signature and runs `typy --version`, and follows <https://typy-lang.org/install.sh> to the same file |
| LEX-01 | 0.1 | IT | `tests/conformance/lex/LEX-01_*.py` |
| LEX-02 | 0.1 | IT | `tests/conformance/lex/LEX-02_*.py` |
| LEX-03 | 0.1 | IT | `tests/conformance/lex/LEX-03_*.py` |
| LEX-04 | 0.1 | IT | `tests/conformance/lex/LEX-04_*.py` |
| LEX-05 | 0.1 | IT | `tests/conformance/lex/LEX-05_*.py` |
| LEX-06 | 0.2 | IT | `tests/conformance/lex/LEX-06_*.py` |
| LEX-07 | 0.2 | IT | `tests/conformance/lex/LEX-07_*.py` |
| LEX-08 | 0.1 | IT | `tests/conformance/lex/LEX-08_*.py` |
| LEX-09 | 0.1 | IT | `tests/conformance/lex/LEX-09_*.py` |
| LEX-10 | 0.5 | IT | `tests/conformance/lex/LEX-10_*.py` |
| LEX-11 | 0.3 | UT, IT, E2E | `crates/typy-source/src/parse/tests.rs` for each limit just inside and just past it; `crates/typy-tyir/src/verify/tests.rs` for a function of 100000 blocks; `crates/typy-cli/tests/end_to_end/nesting.rs` for a program as deep as CPython compiles and each refusal; `tests/conformance/lex/LEX-11_*.py` |
| LEX-12 | 0.13 | UT, IT | `crates/typy-source/src/parse/tests.rs` for a template string made the call of its `Template`, with the hidden import, and refused below the floor 3.14; `crates/typy-check/src/subset/tests.rs` for its acceptance at 3.14; `tests/conformance/lex/LEX-12_*.py` for `strings`, `interpolations`, `values`, iteration, `+`, `{x=}`, nested specifications, `string.templatelib`'s classes and `convert`, and E0103 and E0206 below 3.14 |
| LEX-13 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/lex/LEX-13_*.py` comparing complex arithmetic, `repr` and `cmath` with CPython once given |
| TYP-01 | 0.1 | IT | `tests/conformance/typ/TYP-01_*.py` |
| TYP-02 | 0.1 | IT | `tests/conformance/typ/TYP-02_*.py` |
| TYP-03 | 0.1 | IT | `tests/conformance/typ/TYP-03_*.py` |
| TYP-04 | 0.1 | IT | `tests/conformance/typ/TYP-04_*.py` |
| TYP-05 | 0.2 | IT | `tests/conformance/typ/TYP-05_*.py` |
| TYP-06 | 0.2 | IT | `tests/conformance/typ/TYP-06_*.py` |
| TYP-07 | 0.4 | IT | `tests/conformance/typ/TYP-07_*.py` |
| TYP-08 | 0.4 | IT | `tests/conformance/typ/TYP-08_*.py` |
| TYP-09 | 0.1 | IT | `tests/conformance/typ/TYP-09_*.py` |
| TYP-10 | 0.1 | IT | `tests/conformance/typ/TYP-10_*.py` |
| TYP-11 | 0.1 | IT | `tests/conformance/typ/TYP-11_*.py` |
| TYP-12 | 0.1 | IT | `tests/conformance/typ/TYP-12_*.py` |
| TYP-13 | 0.2 | IT | `tests/conformance/typ/TYP-13_*.py` |
| TYP-14 | 0.4 | IT | `tests/conformance/typ/TYP-14_*.py`, among them a default other than `None` of an optional union |
| TYP-15 | 0.3 | IT | `tests/conformance/typ/TYP-15_*.py` |
| TYP-16 | 0.5 | IT | `tests/conformance/typ/TYP-16_*.py` |
| TYP-17 | 0.5 | IT | `tests/conformance/typ/TYP-17_*.py` |
| TYP-18 | 0.11 | UT, IT | `typy-check` tests of each kind of typing value, its equality and identity, and each written form refused below the floor that writes it alike; `tests/conformance/typ/TYP-18_*.py`, with `# typy-python: 3.14` and `3.15` for the forms only those oracles write alike |
| TYP-19 | 1.0 | IT | `tests/conformance/typ/TYP-19_*.py` |
| TYP-20 | 0.9 | UT, IT | `typy-check` tests of the classes that fit `Iterator[T]` and `Iterable[T]`, and of those that do not; `tests/conformance/typ/TYP-20_*.py`, one function given each kind of iterator, also in the sanitizer run |
| TYP-21 | 0.9 | UT, IT | `typy-check` tests of `Generator` in `isinstance` and a class pattern, and of an `Iterable[T]` read as an `Iterator[T]` after a test; `tests/conformance/typ/TYP-21_*.py` |
| TYP-22 | 1.0 | UT, IT | `typy-check` tests of each refusal while it is planned; `tests/conformance/typ/TYP-22_*.py` |
| TYP-23 | 0.11 | UT, IT | `typy-check` tests of each operation an `object` takes and refuses before narrowing, and of narrowing by `isinstance`, a class pattern and `type(x) is C`; runtime tests of boxing and unboxing each type held by value; `tests/conformance/typ/TYP-23_*.py` for `__eq__(self, other: object)`, `list[object]` and `dict[str, object]` |
| TYP-24 | 0.11 | UT, IT | `typy-check` tests of the types a cast decides and refuses; `tests/conformance/typ/TYP-24_*.py` for a right cast and a wrong one that raises `TypeError` |
| TYP-25 | 0.13 | UT, IT | `crates/typy-check/tests/integration/any_values.rs` for the values `Any` takes and the types it converts to, a type parameter each copy converts it to, a generator expression of `Any` items, and `and` and `or` with an `Any` operand; runtime tests of each error an operation on `Any` values raises; `crates/typy-driver/tests/integration/any_values.rs` for a conversion of a value of another type and an argument the value's type does not take, which raise `TypeError`; `tests/conformance/typ/TYP-25_*.py` for each operation and each error CPython raises |
| TYP-26 | 0.12 | IT | `crates/typy-check/tests/integration/result_inference.rs` for a result inferred from one `return`, from several, and from none, and each case that keeps the annotation; `tests/conformance/typ/TYP-26_*.py` |
| TYP-27 | 0.12 | UT, IT | `crates/typy-check/src/body/first_add/tests.rs` for the scan of a body's assignments; `crates/typy-check/tests/integration/first_add.rs` for each statement that adds to an empty list, dict or set, a read before it, a value without a type, and no such statement; `tests/conformance/typ/TYP-27_*.py` |
| TYP-28 | 0.12 | UT, IT | `crates/typy-check/src/literal_type/tests.rs` for literal values, their text and which values a literal type takes; `crates/typy-check/tests/integration/literal_types.rs` for each literal kind, a constant, variable, attribute and result that pass, values that are E0431, annotations that are E0408, and narrowing by `==`, `in` and `match`; `tests/conformance/typ/TYP-28_*.py` |
| TYP-29 | 0.12 | UT, IT | `crates/typy-check/tests/integration/overloads.rs` for a call that matches each signature, one that matches none, a body that breaks a signature, overloads their implementation does not fit, positional-only overload parameters taken by place or by `*args`, keyword-only and variadic overload parameters, a call of a class checked against its `__init__` overloads, overloads without an implementation, and `overload` as a value and a type; `tests/conformance/typ/TYP-29_*.py`; `tests/conformance/typ/TYP-25_an_any_value_two_overloads_take_runs_the_implementation.py` for an `Any` value more than one overload takes |
| TYP-30 | 0.12 | UT, IT | `crates/typy-check/src/self_type/tests.rs` for reading `Self` as a class; `crates/typy-check/tests/integration/self_type.rs` for `Self` through a base and a derived class, as a parameter, an optional result and a class method's, and an instance of the own class refused, E0433; `tests/conformance/typ/TYP-30_*.py` |
| TYP-31 | 0.12 | UT, IT | `crates/typy-check/src/guard_type/tests.rs` for the guard's text and value; `crates/typy-check/tests/integration/guards.rs` for narrowing after a `TypeGuard` and a `TypeIs` call, `TypeIs`'s narrowing in the `else` branch, and guards written elsewhere, E0408; `crates/typy-runtime/src/not_implemented/tests.rs` for the `TypeError`; `tests/conformance/typ/TYP-31_*.py` |
| TYP-32 | 0.13 | IT | `tests/conformance/typ/TYP-32_*` for values made by keyword and by display, keys read, written, deleted and given by `get`, `pop`, `setdefault` and `copy`, `total`, `Required`, `NotRequired` and `ReadOnly`, a class derived from one of another module, and each refusal: an unknown key, `isinstance`, a required key deleted and a `ReadOnly` key assigned |
| TYP-33 | 0.13 | IT | `crates/typy-check/tests/integration/result_inference.rs` for the nested functions that keep the annotation, each with its reason, and an error in a nested body reported once; `tests/conformance/typ/TYP-33_*.py` |
| TYP-34 | 0.12 | IT | `crates/typy-check/tests/integration/unreachable_code.rs` for statements after `return`, `raise`, `break` and `continue`, branches `isinstance`, also of a class not related to the value's, `assert`, `True` and an `is None` test the types decide rule out, patterns that never match, W0402, and code that can run still checked, also under `is None` of an optional value or a type parameter; `tests/conformance/typ/TYP-34_*.py` |
| TYP-35 | 0.13 | IT | `crates/typy-check/tests/integration/overloads.rs` for each form accepted, a generic implementation run as a copy with each overload's parameter types, an `__init__` overload whose `self` names the copy its calls make, a constructor overload solved with the class's type parameters, and an overload with another decorator refused; `tests/conformance/typ/TYP-35_*.py` comparing each form with CPython |
| TYP-36 | 0.13 | UT, IT | `crates/typy-check/src/self_type/tests.rs` for reading `Self` through a receiver; `crates/typy-check/tests/integration/self_type.rs` for each form accepted, E0435 outside a class, E0433 for an instance of the own class, and `Self` inside another type read as the declaring class; `crates/typy-driver/tests/integration/self_values.rs` for the `TypeError` of a base instance read as a derived class's `Self` and of a protocol value of another class; `tests/conformance/typ/TYP-36_*.py` |
| TYP-37 | 0.13 | UT, IT | `crates/typy-check/src/guard_type/tests.rs` for the parameter that never holds a container as the same object; `crates/typy-runtime/src/any_container/convert/tests.rs` for the container test; `crates/typy-check/tests/integration/guards.rs` for a method's guard and a container's accepted, and E0202 for a protocol, a copy of a generic class and such a parameter; `tests/conformance/typ/TYP-37_*.py` |
| TYP-38 | 0.13 | IT | `crates/typy-check/tests/integration/attribute_narrowing.rs` for each narrowing of an attribute, each assignment that ends one, and `or`; `tests/conformance/typ/TYP-38_*.py` comparing narrowed reads, reads a call reset and `or` with CPython; the corpus run |
| TYP-39 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned, with its help naming the whole-string form and CPython's `TypeError` below 3.14; `tests/conformance/typ/TYP-39_*.py` for a class named by a string inside `list[...]`, `dict[...]` and a union once given |
| TYP-40 | 2.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/typ/TYP-40_*.py` running modules without annotations alike once given |
| TYP-41 | 1.0 | IT | `tests/conformance/typ/TYP-41_*` for each refusal while it is planned; the same programs compared with CPython once given |
| DAT-01 | 0.1 | IT | `tests/conformance/dat/DAT-01_*.py` |
| DAT-02 | 0.1 | IT | `tests/conformance/dat/DAT-02_*.py` |
| DAT-03 | 0.1 | IT | `tests/conformance/dat/DAT-03_*.py` |
| DAT-04 | 0.1 | IT | `tests/conformance/dat/DAT-04_*.py` |
| DAT-05 | 0.1 | IT | `tests/conformance/dat/DAT-05_*.py` |
| DAT-06 | 0.2 | IT | `tests/conformance/dat/DAT-06_*.py` |
| DAT-07 | 0.2 | IT | `tests/conformance/dat/DAT-07_*.py` |
| DAT-08 | 0.2 | IT | `tests/conformance/dat/DAT-08_*.py` |
| DAT-09 | 0.2 | IT | `tests/conformance/dat/DAT-09_*.py` |
| DAT-10 | 0.2 | IT | `tests/conformance/dat/DAT-10_*.py` |
| DAT-11 | 0.2 | IT | `tests/conformance/dat/DAT-11_*.py` |
| DAT-12 | 0.2 | IT | `tests/conformance/dat/DAT-12_*.py` |
| DAT-13 | 0.3 | IT | `tests/conformance/dat/DAT-13_*.py` |
| DAT-14 | 0.2 | IT | `tests/conformance/dat/DAT-14_*.py` |
| DAT-15 | 0.2 | IT | `tests/conformance/dat/DAT-15_*.py` |
| DAT-16 | 0.3 | IT | `tests/conformance/dat/DAT-16_*.py` |
| DAT-17 | 0.3 | IT | `tests/conformance/dat/DAT-17_*.py` |
| DAT-18 | 0.12 | UT, IT | `typy-check` tests of each refused change and of the floor 3.15; `tests/conformance/dat/DAT-18_*.py` for its methods, `\|`, hashing and text |
| DAT-19 | 0.11 | UT, IT | `typy-check` tests of the result type of each operator, `abs`, `round` and `sum` with bool operands and of `~` of a bool; runtime tests of `typy_rt_list_sum_bool`; `tests/conformance/dat/DAT-19_*.py` |
| EXP-01 | 0.1 | IT | `tests/conformance/exp/EXP-01_*.py` |
| EXP-02 | 0.1 | IT | `tests/conformance/exp/EXP-02_*.py` |
| EXP-03 | 0.1 | IT | `tests/conformance/exp/EXP-03_*.py` |
| EXP-04 | 0.1 | IT | `tests/conformance/exp/EXP-04_*.py` |
| EXP-05 | 0.1 | IT | `tests/conformance/exp/EXP-05_*.py` |
| EXP-06 | 0.1 | IT | `tests/conformance/exp/EXP-06_*.py` |
| EXP-07 | 0.2 | IT | `tests/conformance/exp/EXP-07_*.py` |
| EXP-08 | 0.1 | IT | `tests/conformance/exp/EXP-08_*.py` |
| EXP-09 | 0.1 | IT | `tests/conformance/exp/EXP-09_*.py`, for operands of one type, operands of other types refused where the result is a value, and tested for their truth in a condition, under `not`, in `while`, `assert`, a comprehension's `if` and a conditional's test |
| EXP-10 | 0.1 | IT | `tests/conformance/exp/EXP-10_*.py` |
| EXP-11 | 0.1 | IT | `tests/conformance/exp/EXP-11_*.py` |
| EXP-12 | 0.2 | IT | `tests/conformance/exp/EXP-12_*.py` |
| EXP-13 | 0.5 | IT | `tests/conformance/exp/EXP-13_*.py` |
| EXP-14 | 0.8 | UT, IT | `typy-check` tests of what a `lambda` captures, a comprehension's variable and the variable it is assigned to included, of each context that gives its types and of the refusals; `tests/conformance/exp/EXP-14_*.py`, late binding in a loop and in a comprehension run twice included, also in the sanitizer run |
| EXP-15 | 0.9 | IT | `tests/conformance/exp/EXP-15_*.py`, the first iterable evaluated at once and the rest lazily, also in the sanitizer run |
| EXP-16 | 0.1 | IT | `tests/conformance/exp/EXP-16_*.py` |
| EXP-17 | 0.9 | UT, IT | `typy-source` tests of a starred item; `typy-check` tests of the element types of `*args` and `**kwargs`, of the arguments each takes and refuses, and of each unpacking; runtime tests of `unpack` and of `call_check`, `call_merge` and `call_name` against CPython 3.15's messages; `typy-check` tests of each argument a call unpacks and of each it refuses; `typy-driver` tests that lower each form, pack `*args` and `**kwargs` and bind a call that unpacks; `tests/conformance/exp/EXP-17_*.py`, among them the order in which a call evaluates its arguments; `tests/conformance/exp/EXP-17_unpacked_values_widen_to_a_union_of_star_args.py` comparing values unpacked into a union `*args`, and `os.path.join(*parts)`, with CPython |
| EXP-18 | 1.0 | IT | `tests/conformance/exp/EXP-18_*.py` |
| EXP-19 | 0.10 | UT, IT | `typy-check` tests of unpacking written out in full in each kind of callee, and of a dict display that names a key twice; `tests/conformance/exp/EXP-19_*.py` for built-ins, `print`, function values and exception classes |
| EXP-20 | 1.0 | UT | `typy-check` subset test of the refusal while it is planned; a conformance program of each kind of default |
| EXP-21 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/exp/EXP-21_*.py` |
| EXP-22 | 0.11 | UT, IT | Runtime tests of exceptions made from a list, of `print`'s keyword check and of `zip` of a list; `typy-check` tests of each form a built-in, a method and a module function takes with `*`, of `max(*xs)` by item type and of the refusals; `tests/conformance/exp/EXP-22_*.py` for built-ins, methods, module functions, `print(**options)`, function values, protocol methods and exception classes |
| EXP-23 | 0.12 | UT, IT | `typy-check` tests of each comprehension kind with unpacking and of the floor 3.15; `tests/conformance/exp/EXP-23_*.py` |
| EXP-24 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/exp/EXP-24_*.py` |
| EXP-25 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/exp/EXP-25_*.py` for `@` and `@=` of a class's methods once given |
| EXP-26 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/exp/EXP-26_*.py` for `...` stored, compared and written once given |
| EXP-27 | 0.14 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/exp/EXP-27_*.py` for exponents of each sign, held in variables and computed |
| SMT-01 | 0.1 | IT | `tests/conformance/smt/SMT-01_*.py` |
| SMT-02 | 0.2 | IT | `tests/conformance/smt/SMT-02_*.py`, a list, a `str`, a range, a dict and generators unpacked with CPython 3.15's messages |
| SMT-03 | 0.1 | IT | `tests/conformance/smt/SMT-03_*.py` |
| SMT-04 | 0.3 | IT | `tests/conformance/smt/SMT-04_*.py` |
| SMT-05 | 0.3 | IT | `tests/conformance/smt/SMT-05_*.py` |
| SMT-06 | 0.3 | IT | `tests/conformance/smt/SMT-06_*.py` |
| SMT-07 | 0.3 | IT | `tests/conformance/smt/SMT-07_*.py` |
| SMT-08 | 0.3 | IT | `tests/conformance/smt/SMT-08_*.py` |
| SMT-09 | 0.8 | UT, IT | `typy-check` tests of CPython's rules for `nonlocal`, of the cell it shares, through a function between included, and of the narrowing a call may undo; `tests/conformance/smt/SMT-09_*.py`, also in the sanitizer run |
| SMT-10 | 0.4 | IT | `tests/conformance/smt/SMT-10_*.py` |
| SMT-11 | 0.9 | UT, IT | `typy-check` tests of each statement form of `yield` and `yield from`, of the `S \| None` an assigned `yield` receives, of the items, send type and result of `yield from`, and of the forms planned for 1.0; runtime tests of each way the delegation resumes its iterator; `typy-tyir` verifier tests that no value lives across a yield; `tests/conformance/smt/SMT-11_*.py`, also in the sanitizer run |
| SMT-12 | 0.5 | IT | `tests/conformance/smt/SMT-12_*.py` |
| SMT-13 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/smt/SMT-13_*.py` once given |
| SMT-14 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/smt/SMT-14_*.py` for a JSON value alias once given |
| SMT-15 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/smt/SMT-15_*.py` for a name read after `del` |
| CST-01 | 0.1 | IT | `tests/conformance/cst/CST-01_*.py` |
| CST-02 | 0.1 | IT | `tests/conformance/cst/CST-02_*.py` |
| CST-03 | 0.2 | IT | `tests/conformance/cst/CST-03_*.py` |
| CST-04 | 0.3 | IT | `tests/conformance/cst/CST-04_*.py` |
| CST-05 | 0.3 | IT | `tests/conformance/cst/CST-05_*.py` |
| CST-06 | 0.5 | IT | `tests/conformance/cst/CST-06_*.py` |
| CST-07 | 0.5 | IT | `tests/conformance/cst/CST-07_*.py` for complete matches; `crates/typy-check/tests/integration/matching.rs` for W0401 |
| CST-08 | 0.3 | IT | `tests/conformance/cst/CST-08_*.py` |
| CST-09 | 0.3 | IT | `tests/conformance/cst/CST-09_*.py` |
| CST-10 | 0.3 | IT | `tests/conformance/cst/CST-10_*.py` |
| CST-11 | 1.0 | IT | `tests/conformance/cst/CST-11_*.py` |
| FUN-01 | 0.1 | IT | `tests/conformance/fun/FUN-01_*.py` |
| FUN-02 | 0.1 | IT | `tests/conformance/fun/FUN-02_*.py` |
| FUN-03 | 0.8 | UT, IT | `typy-check` tests of binding arguments to keyword-only and positional-only parameters; `tests/conformance/fun/FUN-03_*.py` |
| FUN-04 | 0.8 | UT, IT | `typy-check` and `typy-lower` tests of each variable's capture, by value or in a cell, of recursion and of mutual recursion; `tests/conformance/fun/FUN-04_*.py`, also in the sanitizer run, which shows each closure, cell and shared environment freed (NFR-07, NFR-08) |
| FUN-05 | 0.8 | UT, IT | `typy-codegen` tests of a function object, its descriptor and a call through a value; `tests/conformance/fun/FUN-05_*.py` for identity, equality, hashing and `repr`, bound methods and `key`, also in the sanitizer run |
| FUN-06 | 0.10 | UT, IT | `typy-check` tests of the order of evaluation, the type of the bound name, a keyword argument through it, and a method or class decorator refused as planned; `tests/conformance/fun/FUN-06_*.py` for wrappers, factories, registries, generic decorators, a result that is no function, recursion through the wrapper and a decorator that raises |
| FUN-07 | 0.9 | UT, IT | `typy-check` tests that a generator of each annotation yields and returns its types, and that `send`, `throw` and `close` are only for `Generator`; runtime tests of `send`, `throw` and `close` in each state and of the exception a step hands back to its caller; `tests/conformance/fun/FUN-07_*.py`, CPython's errors of a running, finished or just started generator and the context of an exception raised while one is suspended inside an `except` clause included, also in the sanitizer run |
| FUN-08 | 0.10 | UT, IT | `typy-check` tests of each built-in against `Callable` types it fits and does not fit, and of a value with nothing expected; `typy-codegen` test of the identity key in a descriptor; `tests/conformance/fun/FUN-08_*.py` for keys, stored values, bound and unbound methods of built-in types, and their identity, equality, hash and `repr` |
| FUN-09 | 0.10 | UT, IT | `typy-check` tests of each kind of method value; `tests/conformance/fun/FUN-09_*.py` for class methods through a class and an instance, static methods a subclass defines again, protocol methods and overrides held otherwise, with their identity, equality, hash and `repr` |
| FUN-10 | 0.10 | UT, IT | `typy-check` tests of substitution through `Callable` and `Generator`, and that the passes with opaque types make no code; `tests/conformance/fun/FUN-10_*.py` for nested functions, `lambda` and generator expressions in generic functions and functions with protocol parameters, and their qualified names |
| FUN-11 | 0.9 | UT, IT, E2E | Runtime tests of closing in each state, of the queue of freed generators and of one that yields again; `tests/conformance/fun/FUN-11_*.py`, with `break`, a temporary, a container, an instance, `with`, nested generators, a variable an exception keeps, a module variable at the end, `close()` and a generator that yields again, in CPython's order, also in the sanitizer run; `crates/typy-cli/tests/end_to_end/generators.rs` for what standard error shows of an exception while one closes |
| FUN-12 | 1.0 | IT | `tests/conformance/fun/FUN-12_*.py` |
| FUN-13 | 0.10 | UT, IT | `typy-check` tests of the fit of each kind of parameter list to a `Callable`; `tests/conformance/fun/FUN-13_*.py` for defaults, `*args` and `**kwargs` of functions of a module, with the identity of the original |
| FUN-14 | 0.10 | UT, IT | `typy-check` tests of each built-in type against `Callable` types it fits and does not fit; `tests/conformance/fun/FUN-14_*.py` for `map`, `sorted` and `max` with types as keys, and their `repr`, and a type whose call gives another result than the `Callable` |
| FUN-15 | 0.14 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/fun/FUN-15_*.py` |
| FUN-16 | 0.14 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/fun/FUN-16_*.py` |
| FUN-17 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned, including a property read through its class; `tests/conformance/fun/FUN-17_*.py` |
| FUN-18 | 0.11 | UT, IT | `typy-check` tests of a generic function of a group and of reads as a value, also inside another nested function; `tests/conformance/fun/FUN-18_*.py` for nested generic functions with bounds, constraints, generators, recursion and groups, inside ordinary and generic functions, their copies and the qualified names of what they nest |
| FUN-19 | 0.11 | UT, IT | `typy-check` tests of each kind of function that fits a `Callable` through an adapter and of each refusal (`callable_adapters.rs`); runtime test that adapters of one nested function are one function to `is`, `==` and `hash`; `tests/conformance/fun/FUN-19_*.py` for closures, bound methods through an instance, a class and a protocol value, class and static methods, overrides and `lambda`s with defaults and `*values`, with the identity and `repr` of the original |
| FUN-20 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/fun/FUN-20_*.py` for functions bound in each branch of an `if` and in a `try` once given |
| FUN-21 | 1.1 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/fun/FUN-21_*.py` comparing coroutines, tasks and asynchronous iteration with CPython once given |
| CLS-01 | 0.2 | IT | `tests/conformance/cls/CLS-01_*.py` |
| CLS-02 | 0.2 | IT | `tests/conformance/cls/CLS-02_*.py` |
| CLS-03 | 0.3 | IT | `tests/conformance/cls/CLS-03_*.py` |
| CLS-04 | 0.4 | IT | `tests/conformance/cls/CLS-04_*`, among them a class method override refused for a parameter its base's does not accept, a tuple of instances held as a base's and a list refused |
| CLS-05 | 0.4 | IT | `tests/conformance/cls/CLS-05_*.py` |
| CLS-06 | 0.4 | IT | `tests/conformance/cls/CLS-06_*.py`; `crates/typy-check/tests/integration/checker.rs`, tests named for methods called through their class |
| CLS-07 | 0.4 | IT | `tests/conformance/cls/CLS-07_*.py` |
| CLS-08 | 0.2 | IT | `tests/conformance/cls/CLS-08_*.py` |
| CLS-09 | 0.4 | IT | `tests/conformance/cls/CLS-09_*.py` |
| CLS-10 | 0.2 | UT, IT | `typy-runtime` type object unit tests; `tests/conformance/cls/CLS-10_*.py` |
| CLS-11 | 0.4 | IT | `tests/conformance/cls/CLS-11_*.py` |
| CLS-12 | 0.2 | UT, IT | `typy-runtime` type object unit tests; `tests/conformance/cls/CLS-12_*.py` |
| CLS-13 | 0.3 | IT | `tests/conformance/cls/CLS-13_*.py` |
| CLS-14 | 0.3 | IT | `tests/conformance/cls/CLS-14_*.py` |
| CLS-15 | 0.5 | IT | `tests/conformance/cls/CLS-15_*.py` |
| CLS-16 | 0.5 | IT | `tests/conformance/cls/CLS-16_*.py` |
| CLS-17 | 0.5 | IT | `tests/conformance/cls/CLS-17_*.py` |
| CLS-20 | 0.5 | IT | `tests/conformance/cls/CLS-20_*.py` |
| CLS-21 | 0.5 | IT | `tests/conformance/cls/CLS-21_*.py` |
| CLS-22 | 0.5 | IT | `tests/conformance/cls/CLS-22_*.py` |
| CLS-23 | 0.5 | IT | `tests/conformance/cls/CLS-23_*.py` |
| CLS-24 | 0.5 | IT | `tests/conformance/cls/CLS-24_*.py` |
| CLS-25 | 0.5 | IT | `tests/conformance/cls/CLS-25_*.py` |
| CLS-26 | 0.5 | IT | `tests/conformance/cls/CLS-26_*.py` |
| CLS-27 | 0.10 | UT, IT | `typy-check` tests of each error of a class statement with CPython's text, a field assignment and `_replace` with an unknown name; runtime tests of hash, equality and order between a named tuple and a plain tuple; `tests/conformance/cls/CLS-27_*.py` for construction, defaults, members, patterns, generic named tuples and subclasses |
| CLS-28 | 0.14 | IT | `tests/conformance/cls/CLS-28_*.py` |
| CLS-29 | 0.14 | IT | `tests/conformance/cls/CLS-29_*.py` |
| CLS-30 | 0.14 | IT | `tests/conformance/cls/CLS-30_*.py` |
| CLS-31 | 0.14 | IT | `tests/conformance/cls/CLS-31_*.py` |
| CLS-32 | 0.14 | IT | `tests/conformance/cls/CLS-32_*.py` |
| CLS-33 | 0.14 | IT | `tests/conformance/cls/CLS-33_*.py` |
| CLS-34 | 0.14 | IT | `tests/conformance/cls/CLS-34_*.py` |
| CLS-35 | 0.14 | IT | `tests/conformance/cls/CLS-35_*.py` |
| CLS-36 | 0.14 | IT | `tests/conformance/cls/CLS-36_*.py` |
| CLS-37 | 0.14 | IT | `tests/conformance/cls/CLS-37_*.py` |
| CLS-18 | 0.10 | UT, IT | `typy-check` tests of `type[C]` assignment, narrowing on each branch, and a call through a `type[C]` refused as planned; `tests/conformance/cls/CLS-18_*.py` for classes in variables, `type(x)`, tuples of classes at run time, unions written in the call and class patterns |
| CLS-19 | 0.10 | UT, IT | Runtime test of `derives_from` on two type objects; `typy-check` tests of the constant answers and of the floor of `issubclass(list[int], list)`; `tests/conformance/cls/CLS-19_*.py` |
| CLS-38 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/cls/CLS-38_*.py` |
| CLS-39 | 0.14 | UT, IT | `typy-check` tests of the refusals while they are planned, including `type(c)()`; `tests/conformance/cls/CLS-39_*.py` |
| CLS-40 | 0.14 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/cls/CLS-40_*.py` |
| CLS-41 | 1.0 | UT, IT | `typy-check` tests of the refusals while they are planned; `tests/conformance/cls/CLS-41_*.py` |
| CLS-42 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/cls/CLS-42_*.py` |
| CLS-43 | 0.14 | UT, IT | `typy-check` tests of the refusals while they are planned; `tests/conformance/cls/CLS-43_*.py` |
| CLS-44 | 0.12 | UT, IT | `crates/typy-check/tests/integration/enum_classes.rs` for the members and methods of each enum kind, `auto()`, enum classes of other modules and what CPython refuses when the class statement runs; `tests/conformance/cls/CLS-44_*.py` for members, iteration, lookup, comparison, hashing, `match` and the `Flag` operators, with CPython's errors |
| CLS-45 | 0.12 | UT, IT | `crates/typy-check/src/check/abstract_class/tests.rs` for what the reading of `abc` takes out and marks; `crates/typy-check/tests/integration/abstract_classes.rs` for the forms accepted, an abstract class named in a call, abstract methods through other modules and copies of generic classes, a direct call of an empty abstract method, a misplaced `@abstractmethod` and the names of `abc` refused; `tests/conformance/cls/CLS-45_*.py` for overrides, the `TypeError` of `cls()` on an abstract class, and the refusals |
| CLS-46 | 0.14 | IT | `tests/conformance/cls/CLS-46_*.py` |
| CLS-47 | 0.13 | UT, IT | `crates/typy-check/tests/integration/enum_classes.rs` for the members of several targets, tuples, annotations and `auto(value)`, flag members of several bits and of `0`, `str` and `int` mixins, `@unique`, `_missing_` and classes derived from an enum class without members, and what CPython raises for an enum body; `tests/conformance/cls/CLS-47_*.py` |
| CLS-64 | 1.0 | IT | `crates/typy-check/tests/integration/enum_classes.rs` for each form refused while it is planned; `tests/conformance/cls/CLS-64_*.py` |
| CLS-65 | 1.0 | IT | `tests/conformance/cls/CLS-65_*.py`, a refusal while it is planned, then each method called where CPython calls it |
| CLS-48 | 0.13 | IT | `crates/typy-check/tests/integration/built_in_bases.rs` for a class derived from `dict` and from `list`, a generic one and one derived from it, and a dict narrowed to a class derived from it; `tests/conformance/cls/CLS-48_*.py` comparing dict and list classes with CPython, through a reference of the built-in's type and through `Any` |
| CLS-49 | 0.13 | IT | `crates/typy-check/tests/integration/built_in_bases.rs` for a method of the built-in defined again, an instance of its class refused where the built-in or a mapping is declared and held as an iterable, and the methods that read or write the items refused; `tests/conformance/cls/CLS-49_*.py` comparing dict and list classes that define the built-in's methods and operators again with CPython |
| CLS-50 | 0.13 | IT | `crates/typy-check/tests/integration/built_in_bases.rs` for the signatures refused; `tests/conformance/cls/CLS-50_*.py` comparing `float`, `int`, `round`, `math.floor`, `math.ceil`, `math.trunc`, `divmod` and formatting of instances, typed and through `Any`, with CPython |
| CLS-51 | 0.13 | IT | `tests/conformance/cls/CLS-51_*.py` comparing a class variable assigned after its class, read through the class, an instance, a subclass and a function before and after the assignment, with CPython, and a read at module level before it refused |
| CLS-52 | 0.13 | UT, IT | `check/overriding/tests.rs` for the fit of an override with more parameters; `tests/conformance/cls/CLS-52_*.py` comparing calls through the base, bound methods and direct calls of such an override with CPython, also of a class method called through an instance of the base, and an extra parameter without a default refused |
| CLS-53 | 0.13 | UT, IT | `typy-check` test of the signature of `__fspath__`; `tests/conformance/cls/CLS-53_*.py` comparing `os.fspath`, `os.path` and `open` given path objects of `str` and of `bytes`, and a parameter declared `os.PathLike[str]`, with CPython |
| CLS-54 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/cls/CLS-54_*.py` once given |
| CLS-55 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/cls/CLS-55_*.py` for classes made by each call of a function once given |
| CLS-56 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/cls/CLS-56_*.py` comparing when `__del__` runs, also in a cycle, once given |
| CLS-57 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/cls/CLS-57_*.py` for each special method once given |
| CLS-58 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/cls/CLS-58_*.py` once given |
| CLS-59 | 2.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/cls/CLS-59_*.py` comparing method resolution orders and `super()` with CPython once given |
| CLS-60 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/cls/CLS-60_*.py` for data and non-data descriptors once given |
| CLS-61 | 2.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/cls/CLS-61_*.py` once given |
| CLS-62 | 2.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/cls/CLS-62_*.py` once given |
| CLS-63 | 2.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/cls/CLS-63_*.py` once given |
| GEN-01 | 0.4 | IT | `tests/conformance/gen/GEN-01_*.py`; `crates/typy-check/tests/integration/generics.rs` |
| GEN-02 | 0.4 | IT | `tests/conformance/gen/GEN-02_*.py` |
| GEN-03 | 0.4 | IT | `tests/conformance/gen/GEN-03_*.py`, among them a generator expression in a copy that is only checked |
| GEN-04 | 0.4 | IT | `tests/conformance/gen/GEN-04_*.py` |
| GEN-05 | 0.4 | IT | `tests/conformance/gen/GEN-05_*.py` |
| GEN-06 | 0.13 | UT, IT | `crates/typy-check/src/generic/tests.rs` for solving `*Ts` and `P` and for defaults; `tests/conformance/gen/GEN-06_*.py` comparing type variable tuples, parameter specifications and defaults, from the floor 3.13, with CPython, and refusing `Ts` written alone and a function with `*args` given for `P` |
| GEN-07 | 0.5 | IT | `tests/conformance/gen/GEN-07_*`; `crates/typy-check/tests/integration/generics.rs` |
| GEN-08 | 0.5 | IT | `tests/conformance/gen/GEN-08_*`; `crates/typy-check/tests/integration/generics.rs` |
| GEN-09 | 0.5 | IT | `tests/conformance/gen/GEN-09_*.py`; `crates/typy-check/tests/integration/generics.rs` |
| GEN-10 | 0.5 | IT | `tests/conformance/gen/GEN-10_*`; `crates/typy-check/tests/integration/protocols.rs` |
| GEN-11 | 0.13 | IT | `tests/conformance/gen/GEN-11_*.py` comparing shared defaults with CPython and refusing a list default; `crates/typy-check/tests/integration/generics.rs`, tests named for GEN-11, for a default of another type and a `ClassVar` |
| GEN-12 | 0.13 | IT | `tests/conformance/gen/GEN-12_*.py` comparing generic exception classes raised, caught, narrowed and derived from with CPython, and refusing a raise whose arguments give no type parameter; `crates/typy-check/tests/integration/generics.rs` |
| GEN-13 | 0.13 | IT | `tests/conformance/gen/GEN-13_*.py` comparing generic protocols as parameters, values and list items with CPython, and refusing a class without the protocol's member; `crates/typy-check/tests/integration/protocols.rs` |
| GEN-14 | 0.13 | IT | `tests/conformance/gen/GEN-14_*.py` comparing `isinstance` and class patterns with generic classes, values of `object` and of a class derived from a copy, and generic dataclass comparisons with CPython, and refusing a value of another type assigned to an attribute through the narrowed value |
| GEN-15 | 0.13 | IT | `tests/conformance/gen/GEN-15_*.py` comparing inherited class methods and dataclass fields through a copy with CPython, and refusing an argument of another type than the copy's |
| GEN-16 | 0.13 | IT | `tests/conformance/gen/GEN-16_*.py` comparing overrides fitted to each copy, class methods through instances, special methods copied per call and properties that take their defaults with CPython, and refusing a property type parameter without a default and an override that does not take a copy's types; `GEN-09_a_special_method_of_a_generic_class_takes_type_parameters.py`; `crates/typy-check/tests/integration/generics.rs` and `class_signatures.rs` |
| GEN-17 | 0.13 | IT | `tests/conformance/gen/GEN-17_*.py` comparing protocols that name themselves, assignments through protocol values, properties, static and class methods and class variables of a protocol, classes derived from a protocol and built-in values held as protocols with CPython, and refusing a derived class that leaves an empty member out and a built-in value without a member; `crates/typy-check/tests/integration/protocols.rs`; a generic function of `S \| PathLike[S]` called with a `str`, a path object and a parameter declared `os.PathLike[str]` |
| GEN-18 | 0.12 | UT, IT | `crates/typy-check/tests/integration/generics.rs` for comparisons of a type parameter accepted and a copy of types that do not compare refused; `tests/conformance/gen/GEN-18_*.py` |
| GEN-19 | 0.13 | IT | `tests/conformance/gen/GEN-19_*` for a call that makes the declared copy, also of another module's class and inside a display, a built-in type such as `list` as the factory the copy takes, and an argument the declared copy does not take refused |
| GEN-20 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/gen/GEN-20_*.py` for `len(args)` and `kwargs` read in a wrapper once given |
| GEN-21 | 0.14 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/gen/GEN-21_*.py` for generic functions and classes written with `TypeVar` and `Generic` |
| EXC-01 | 0.3 | IT | `tests/conformance/exc/EXC-01_*.py` |
| EXC-02 | 0.3 | IT | `tests/conformance/exc/EXC-02_*.py` |
| EXC-03 | 0.3 | Golden | `tests/golden/llvm-ir/`, where each call that may raise is followed by one compare of the exception against null and a branch |
| EXC-04 | 0.3 | IT | `tests/conformance/exc/EXC-04_*.py` |
| EXC-05 | 0.5 | E2E | `crates/typy-cli/tests/end_to_end/library.rs`, tests named for EXC-05: an exception, an `int` result outside `int64_t` and a `SystemExit` that leave an export |
| EXC-06 | 0.3 | IT | `tests/conformance/exc/EXC-06_*.py` |
| EXC-07 | 0.3 | IT | `tests/conformance/exc/EXC-07_*.py` |
| EXC-08 | 0.3 | IT | `tests/conformance/exc/EXC-08_*.py` |
| EXC-09 | 0.3 | IT | `tests/conformance/exc/EXC-09_*.py` |
| EXC-10 | 0.3 | IT | `tests/conformance/exc/EXC-10_*.py` |
| EXC-11 | 0.4 | IT | `tests/conformance/exc/EXC-11_*.py` |
| EXC-12 | 0.3 | IT | `tests/conformance/exc/EXC-12_*.py` |
| EXC-13 | 0.4 | IT | `tests/conformance/exc/EXC-13_*.py` |
| EXC-14 | 0.4 | IT | `tests/conformance/exc/EXC-14_*.py` |
| EXC-15 | 0.5 | IT | `tests/conformance/exc/EXC-15_*.py` |
| EXC-16 | 0.5 | IT | `tests/conformance/exc/EXC-16_*.py` |
| EXC-17 | 1.0 | IT | `tests/conformance/exc/EXC-17_*.py` |
| EXC-18 | 1.0 | IT | `tests/conformance/exc/EXC-18_*.py` |
| EXC-19 | 0.7 | UT, IT | `crates/typy-runtime/src/text_file/os_error/tests.rs` for each system's numbers; `tests/conformance/exc/EXC-19_*.py` on Linux and on the `macos-15` job, against CPython on each |
| EXC-20 | 1.0 | IT | `tests/conformance/exc/EXC-20_*`: `==` of an exception class that defines `__eq__`, refused while it is planned |
| EXC-21 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/exc/EXC-21_*.py` comparing matching, splitting and the report of a group with CPython once given |
| MOD-01 | 0.3 | IT, E2E | `tests/conformance/mod/MOD-01_*`; module paths in `crates/typy-cli/tests/end_to_end/cli.rs`, tests named for MOD-01 |
| MOD-02 | 0.3 | IT | `tests/conformance/mod/MOD-02_*.py` |
| MOD-03 | 0.3 | IT | `tests/conformance/mod/MOD-03_*.py` |
| MOD-04 | 0.3 | IT | `tests/conformance/mod/MOD-04_*.py` |
| MOD-05 | 0.3 | IT | `tests/conformance/mod/MOD-05_*.py` |
| MOD-06 | 0.3 | IT | `crates/typy-check/tests/integration/lazy_imports.rs`; `crates/typy-check/src/subset/tests.rs`, tests named for lazy imports; `tests/conformance/mod/MOD-06_*`, at floor 3.15 |
| MOD-07 | 0.3 | IT | `crates/typy-check/tests/integration/lazy_imports.rs` and `crates/typy-driver/tests/integration/lazy_imports.rs`, whose expected output is CPython 3.15's: CPython 3.12 to 3.14 ignore `__lazy_modules__`, so a conformance test of it is invalid below floor 3.15 (ADR-0008) |
| MOD-08 | 0.3 | IT | `crates/typy-driver/tests/integration/lazy_imports.rs`; `tests/conformance/mod/MOD-08_*`, at floor 3.15 |
| MOD-09 | 0.3 | IT | `crates/typy-check/tests/integration/sys.rs` for each switch, as an attribute and in `from sys import`; `tests/conformance/mod/MOD-09_*.py` |
| MOD-10 | 0.3 | IT | `tests/conformance/mod/MOD-10_*.py` |
| MOD-11 | 0.4 | IT | `tests/conformance/mod/MOD-11_*` |
| MOD-12 | 0.5 | IT | `tests/conformance/mod/MOD-12_*` |
| MOD-13 | 0.5 | IT | `tests/conformance/mod/MOD-13_*` |
| MOD-14 | 1.0 | IT | `tests/conformance/mod/MOD-14_*` |
| MOD-15 | 1.0 | IT | `tests/conformance/mod/MOD-15_*` |
| MOD-16 | 1.0 | E2E | an end-to-end test that builds a TyPy module as a shared library and a program that links it and the shared runtime, and one that links a library the previous 1.x release built |
| MOD-17 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/mod/MOD-17_*.py` with and without `__all__` once given |
| MOD-18 | 0.13 | IT | `crates/typy-source/tests/loader.rs` for a preloaded, a build-dependent and a Python-written standard module name in the program; `tests/conformance/mod/MOD-18_*` for each, run against every oracle version |
| MOD-19 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/mod/MOD-19_*.py` reading a module through a class variable and `PurePath.parser` once given |
| LIB-01 | 0.1 | IT | `tests/conformance/lib/LIB-01_*.py` |
| LIB-02 | 0.2 | IT | `tests/conformance/lib/LIB-02_*.py` |
| LIB-03 | 0.2 | IT | `tests/conformance/lib/LIB-03_*.py` |
| LIB-04 | 0.3 | UT, IT, E2E | `crates/typy-runtime/src/sys/tests.rs` for decoding the arguments and each exit status; `crates/typy-runtime/src/text_file/tests.rs` for chunked reading, newline translation, decode and encode errors, buffered writing, each `OSError` and files on disk; `crates/typy-check/src/open/tests.rs` for each mode and encoding name; `crates/typy-check/tests/integration/sys.rs` and `tests/open.rs` for each refusal; `crates/typy-cli/tests/end_to_end/sys.rs` for real arguments, piped standard input and the exit status, and `tests/files.rs` for what a program leaves on disk when it ends; `tests/conformance/lib/LIB-04_*.py` |
| LIB-05 | 0.3 | UT, IT | `crates/typy-runtime/src/math/tests.rs` and `tests/more.rs`, tables of CPython 3.15's results bit for bit; `crates/typy-check/tests/integration/math.rs` for each refusal and the floor of each name; `tests/conformance/lib/LIB-05_*.py` |
| LIB-06 | 0.4 | IT | `tests/conformance/lib/LIB-06_*.py` |
| LIB-07 | 1.0 | IT | `tests/conformance/lib/LIB-07_*.py` |
| LIB-08 | 0.3 | IT | `tests/conformance/lib/LIB-08_*.py` |
| LIB-09 | 0.1 | IT | `tests/conformance/lib/LIB-09_*.py` |
| LIB-10 | 0.3 | UT, IT | `crates/typy-runtime/src/format/percent/tests.rs`, a table of CPython 3.12's results; `crates/typy-check/tests/integration/percent.rs` for each refusal message; `tests/conformance/lib/LIB-10_*.py` |
| LIB-11 | 0.4 | IT | `tests/conformance/lib/LIB-11_*.py` |
| LIB-12 | 0.4 | IT | `tests/conformance/lib/LIB-12_*.py` |
| LIB-15 | 0.5 | IT | `tests/conformance/lib/LIB-15_*.py` |
| LIB-16 | 0.5 | IT | `tests/conformance/lib/LIB-16_*.py` |
| LIB-17 | 0.5 | IT | `tests/conformance/lib/LIB-17_*.py` |
| LIB-18 | 1.0 | IT | `tests/conformance/lib/LIB-18_*.py` |
| LIB-19 | 1.0 | IT | `tests/conformance/lib/LIB-19_*.py` |
| LIB-20 | 0.10 | UT, IT | `typy-check` tests of each abstract collection's members, `range` included, its operations, slices, covariance of instance items and the names planned for later; `tests/conformance/lib/LIB-20_*.py` |
| LIB-21 | 1.0 | IT | `tests/conformance/lib/LIB-21_*.py` |
| LIB-22 | 0.7 | UT, IT | `crates/typy-source/src/settings/tests.rs` for `sys.platform` of each operating system; `crates/typy-driver/tests/integration/pipeline.rs` for the platform each target gives; `tests/conformance/lib/LIB-22_*.py` on Linux and on the `macos-15` job |
| LIB-23 | 0.10 | UT, IT | Conformance tests of `map` and `filter` objects that step on after the function raises, and of `strict=` from floor 3.14; `typy-check` tests of their types, of each refused call with CPython's text, `strict=` below floor 3.14 and `callable`; `tests/conformance/lib/LIB-23_*.py` |
| LIB-24 | 0.14 | UT, IT | `typy-check` tests of the refusals while they are planned; `tests/conformance/lib/LIB-24_*.py` |
| LIB-25 | 1.0 | UT, IT | `typy-check` tests of the refusals while they are planned; `tests/conformance/lib/LIB-25_*.py` |
| LIB-26 | 0.12 | UT, IT | `typy-check` tests of the floor 3.15; `tests/conformance/lib/LIB-26_*.py` for each function |
| LIB-27 | 0.12 | UT, IT | The typeshed comparison test of each module's signatures; `tests/conformance/lib/LIB-27_*.py` comparing each module with CPython's |
| LIB-30 | 0.13 | UT, IT | `crates/typy-runtime/src/system/tests.rs` for the clocks, the calendar, the system's random bytes and SHA-512; the typeshed comparison test; `tests/conformance/lib/LIB-30_*.py` comparing `time`, `random` and `statistics` with CPython's, and refusing `_typy` in a program |
| LIB-31 | 0.13 | UT, IT | The typeshed comparison test; `tests/conformance/lib/LIB-31_*.py`: a sweep of data a seeded generator makes through each function, their edge cases and errors, the `DeprecationWarning` of a `crc` out of range at the floor 3.15, and a `str` to encode refused |
| LIB-32 | 0.13 | UT, IT | `typy-stdlib` test that each addition names a definition of its module; `scripts/check-stdlib-signatures.py`, which checks each addition against typeshed's stubs of the Python before it and of its own; `typy-source` tests of the embedded path and the lookup; `tests/conformance/lib/LIB-32_*.py`: a function, an import, a method, and a parameter by keyword and by position refused under the floor 3.12, an override that is the class's own, and each addition at the floor that adds it |
| LIB-33 | 0.13 | UT, IT | `typy-runtime` tests of the copier, also under Miri: shallow and deep copies of strings, lists, tuples held by value and as objects, dicts, sets, instances and iterators, cycles through a list and an instance, shared objects, the memo, a class's copy slots and a refused dict view; `tests/conformance/lib/LIB-33_*.py` comparing with CPython copies of containers, values held by value and as `Any`, instances, named tuples, dataclasses, generic classes, bound methods, slices, derived containers and exceptions, a class's own `__copy__` and `__deepcopy__` with the memo, enum members and the standard library's classes, iterators at their position and exhausted, `ctypes` values, the memo across calls, a structure nested past the stack's limit, and each object CPython refuses, each under the AddressSanitizer run too, and a `__copy__` of another type refused |
| LIB-34 | 0.12 | UT, IT | `typy-runtime` tests of the class hash slot; `tests/conformance/lib/LIB-34_*.py` comparing hashes CPython defines, and the refusal of a value without a hash |
| LIB-35 | 0.13 | UT, IT | `typy-check` test of the refusal of each module while it is planned; the typeshed comparison test and `tests/conformance/lib/LIB-35_*.py` comparing each module with CPython's once given, `itertools` first: its endless, terminating, grouping and combinatoric iterators, and a call no overload takes; `collections`: `deque` at both ends and bounded, `Counter`'s counts and operators, `defaultdict` and `OrderedDict`; `fractions`: arithmetic with ints and floats, conversions, hashing, parsing and formatting, and `divmod` of a float refused; `datetime`: dates and timedeltas, times and time zones with a `tzinfo` of the program, datetimes parsed, formatted and subtracted, and a number taken from a datetime refused; `os.path`: the functions of paths of `str` and of `bytes`, the file system and the environment, against CPython 3.15, with the `typy-runtime` tests of `_typy`'s `stat`, `fstat`, `getcwd`, `readlink`, `strerror`, `getenv` and `home`, and `scripts/check-stdlib-signatures.py` for `os` and `os.path`; `pathlib`: pure paths split, joined and renamed, and files read, written, listed, walked, renamed and removed in a directory of the run's own, against CPython, with the `typy-runtime` tests of `_typy`'s `listdir`, `mkdir`, `rmdir`, `unlink`, `rename` and `touch`; `re`: searches, matches, groups and their attributes, `sub`, `split`, `findall` and `finditer`, the flags given and inline and how `RegexFlag` and `Pattern` show them, patterns of `bytes`, `re.error` with its position, backtracking, lookaround, backreferences and conditional groups over a text of 200,001 characters, Unicode case folding and classes, and `re.DEBUG`, each under the AddressSanitizer run too, and `re.template`, which Python 3.13 removed, refused; `strptime`: `time.strptime` and `datetime.strptime` with the directives, weeks and ISO weeks, offsets and zones, and CPython's errors; `pathlib`'s `glob`, `rglob` and `match` over a tree of the run's own, with `**`, sets, a trailing slash and `case_sensitive`; `string.Template` subclasses with their own delimiter, identifier patterns, flags and pattern |
| LIB-36 | 0.14 | UT, IT | `typy-check` test of the refusal while it is planned; the typeshed comparison test and `tests/conformance/lib/LIB-36_*.py` comparing each module with CPython's once given |
| LIB-37 | 0.13 | UT, IT | `typy-check` tests of each method's signature; `tests/conformance/lib/LIB-37_*.py` comparing results and errors with CPython's |
| LIB-38 | 0.13 | IT | `tests/conformance/lib/LIB-38_*` for the categories, `warn` with `stacklevel` 1 and 2 in one module and across two, at module level, the filters' actions, `catch_warnings(record=True)` and `formatwarning`, comparing standard output and the last line of standard error with CPython's |
| LIB-39 | 0.13 | UT, IT | `crates/typy-runtime/src/bytes/tests.rs` for the one byte of an `int`; `tests/conformance/lib/LIB-39_*.py` comparing results and errors with CPython's |
| LIB-40 | 0.13 | UT, IT | `crates/typy-runtime/src/range/object/tests.rs` for `index` and `count`; `tests/conformance/lib/LIB-40_*.py` comparing results and errors with CPython's |
| LIB-41 | 0.14 | UT, IT | `typy-check` test of the refusal of each name while it is planned, and the typeshed comparison test, which lists them; `tests/conformance/lib/LIB-41_*.py` comparing each class with CPython's once given |
| LIB-42 | 0.13 | IT | `typy-check` test of the refusal of a name of `os` imported and read as an attribute; `tests/conformance/lib/LIB-42_*.py` comparing `os.sep` and the other separators with CPython |
| LIB-43 | 0.14 | UT, IT | `scripts/check-stdlib-signatures.py` for the names `pathlib` gives once given; `tests/conformance/lib/LIB-43_*.py` comparing the Windows paths and the methods with CPython |
| LIB-44 | 0.14 | IT | `tests/conformance/lib/LIB-44_*.py` comparing `\N{name}` in patterns and `unicodedata.lookup` and `name` with CPython 3.15 once given |
| LIB-28 | 0.12 | UT, IT | `crates/typy-runtime/src/int/arithmetic/tests.rs` for `pow` with a modulus; `crates/typy-runtime/src/bytearray/tests.rs` for the bytearray; `crates/typy-check/tests/integration/call_arguments.rs`, tests named for LIB-28; `tests/conformance/lib/LIB-28_*.py` |
| LIB-29 | 0.12 | UT, IT | `crates/typy-source/src/parse/tests.rs` for the features, the placement and the errors; `tests/conformance/lib/LIB-29_*.py` |
| LIB-13 | 0.4 | IT | `tests/conformance/lib/LIB-13_*.py` |
| LIB-14 | 0.4 | IT | `tests/conformance/lib/LIB-14_*.py` |
| LIB-45 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/lib/LIB-45_*.py` once given |
| LIB-46 | 1.1 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/lib/LIB-46_*.py` and the thread sanitizer runs of the runtime once given |
| LIB-47 | 2.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/lib/LIB-47_*.py` once given |
| LIB-48 | 2.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/lib/LIB-48_*.py` once given |
| LIB-49 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/lib/LIB-49_*.py` comparing the report of a test run with CPython once given |
| LIB-50 | 1.0 | IT | `tests/conformance/lib/LIB-50_*` for each refusal while it is planned; the same programs compared with CPython once given |
| LIB-51 | 1.0 | UT, IT | the typeshed comparison of each addition, as for LIB-32; `tests/conformance/lib/LIB-51_*.py` for the refusal while it is planned, then at the floor 3.15, and for `warnings.deprecated` and `copy.replace` at 3.13 |
| LIB-52 | 1.0 | UT, IT | `typy-check` test of the refusal while it is planned; `tests/conformance/lib/LIB-52_*.py` for codecs and handlers held in variables, in `encode`, `decode` and `open`, and an unknown one |
| MEM-01 | 0.1 | UT, IT | `typy-runtime` unit tests, `crates/typy-runtime/src/refcount/deferred/tests.rs` for a chain of a million lists; `tests/conformance/mem/MEM-01_*.py` under sanitizers, among them chains of 300000 instances, lists, dicts and tuples |
| MEM-02 | 0.2 | UT, IT | `typy-runtime` list unit tests; `tests/conformance/dat/DAT-07_*.py`, which name MEM-02, also under the sanitizers |
| MEM-03 | 0.5 | UT, IT | `crates/typy-tyir/src/escape/tests.rs` for each way an instance escapes; `crates/typy-runtime/src/instance/tests.rs` for a frame block made, reused and released; `crates/typy-lower/tests/integration/frames.rs` for the instances programs hold in frames; `crates/typy-codegen/tests/codegen.rs` for the block and the release before each return; `tests/conformance/mem/MEM-03_*.py` under sanitizers |
| MEM-04 | 0.2 | UT, IT | `typy-lower` lowering tests of the counting; `tests/conformance/mem/MEM-04_*.py` under sanitizers |
| MEM-05 | 1.0 | UT, IT | `typy-runtime` unit tests; `tests/conformance/mem/MEM-05_*.py` under sanitizers |
| MEM-06 | 1.0 | UT, IT | `typy-runtime` unit tests; `tests/conformance/mem/MEM-06_*.py` under sanitizers |
| MEM-07 | 1.0 | UT, IT | `typy-runtime` unit tests; `tests/conformance/mem/MEM-07_*.py` under sanitizers |
| MEM-08 | 0.5 | UT, IT, E2E | `crates/typy-source/src/settings_file/allocator/tests.rs` for each wrong `[allocator]` table; `crates/typy-codegen/tests/codegen.rs` for the hooks; `crates/typy-build/src/linker/tests.rs` for the library's place among the arguments; `crates/typy-cli/tests/end_to_end/allocator.rs` for a program built with a counting allocator, one that has no memory, and a library the linker cannot find |
| MEM-10 | 1.0 | UT, IT | `crates/typy-tyir/src/escape/tests.rs`; `tests/conformance/mem/MEM-10_*.py` under sanitizers |
| MEM-11 | 0.8 | UT, IT | `typy-codegen` tests of the order of each layout and of every descriptor's offsets against LLVM's; the conformance programs, whose output shows the declared order |
| MEM-12 | 1.0 | UT, IT | Runtime tests of counting in the owning thread and in another, and of freeing when both counts reach zero; the conformance programs on one thread |
| MEM-09 | 0.3 | UT, IT | `crates/typy-lower/tests/integration/moves.rs` for each store that moves and each read that must not; `crates/typy-runtime/src/moved_tests.rs` for the counts of each moved store; `tests/conformance/mem/MEM-09_*.py` under sanitizers |
| FFI-01 | 0.5 | UT, IT | `crates/typy-check/src/check/ctypes_declarations/tests.rs` for each way of naming `ctypes` and loading a library; `tests/conformance/ffi/FFI-01_*.py` against CPython 3.12 to 3.15 |
| FFI-02 | 0.5 | UT, IT | `crates/typy-check/src/check/ctypes_declarations/tests.rs` for each E0430 of a declaration; `tests/conformance/ffi/FFI-02_*.py` for calls declared in time, too early, without a `restype`, and with an argument of the wrong type |
| FFI-03 | 0.5 | UT, IT | `crates/typy-check/src/ctypes/tests.rs` and `ctypes/structure/tests.rs` for the types, their classes, names, sizes, structure layouts and conversions; `crates/typy-check/src/check/ctypes_declarations/tests.rs` for `POINTER`, names bound to a type and structure classes of this module and of others; `crates/typy-check/tests/integration/ctypes.rs` for each E0404, E0402, E0412 and E0401 of an object and each argument a pointer takes; `crates/typy-tyir/src/library/tests.rs` and `crates/typy-lower/tests/integration/foreign.rs` for the class table, pointer parameters and structures by value; `crates/typy-codegen/src/structure_abi/tests.rs` for the register class of each eight bytes of a structure and the registers left; `crates/typy-runtime/src/foreign/tests.rs` for the runtime's conversions and `ctypes.ArgumentError`; `crates/typy-runtime/src/cdata/tests.rs` for scalars, pointers that keep their target, null pointers, checked array indexes and the `bytes` an object keeps for its memory; `tests/conformance/ffi/FFI-03_*.py` for every scalar type's wrap-around, widening, rounding and null, and for objects passed by reference, pointers, arrays and structures, against CPython 3.12 to 3.15, also under the sanitizers; `crates/typy-cli/tests/end_to_end/structures.rs` for structures passed by value in each register class and in memory, against CPython through a C library the test builds |
| FFI-04 | 0.5 | UT, E2E | `crates/typy-source/src/settings_file/libraries/tests.rs` and `crates/typy-source/src/settings/tests.rs` for `library-paths` and `[libraries]`; `crates/typy-build/src/library_argument/tests.rs` for the linker's argument of each library on each target; `crates/typy-cli/tests/end_to_end/library.rs`, tests named for FFI-04: a program that imports a TyPy library's binding, linked dynamically and statically, and a library the linker cannot find |
| FFI-05 | 0.5 | UT, IT, E2E | `crates/typy-check/tests/integration/exports.rs` for each name `__all__` lists and each E0429; `crates/typy-tyir/tests/integration/library.rs` for the verifier and the text form; `crates/typy-codegen/tests/codegen.rs` and `src/header/tests.rs` for the wrappers and the header; `crates/typy-runtime/src/int/fixed/tests.rs` for the conversions; `crates/typy-cli/tests/end_to_end/library.rs`, tests named for FFI-05, also comparing the refused names with what the runtime archive calls |
| FFI-08 | 0.5 | UT, E2E | `crates/typy-codegen/src/binding/tests.rs` for the binding and the stub; `crates/typy-cli/tests/end_to_end/library.rs`, tests named for FFI-08 and FFI-04: CPython and a TyPy program call a library through its binding, and CPython 3.12 to 3.15 parse the binding and the stub |
| FFI-09 | 0.13 | UT, IT | `crates/typy-check/tests/integration/ctypes.rs` for library values stored, passed and called through, C functions held as values, and each E0430, E0404, E0203 and E0201 of a call or read through a library value; `crates/typy-lower/tests/integration/foreign.rs` for the library's object and the hidden function of a C function; `crates/typy-runtime/src/cdata/library/tests.rs` for how a library and a C function are written, typed, hashed and copied; `tests/conformance/ffi/FFI-09_*.py` against CPython 3.12 to 3.15 |
| FFI-10 | 0.13 | UT, IT | `crates/typy-check/src/ctypes/tests.rs` for the character types and string parameters; `crates/typy-check/src/check/ctypes_declarations/tests.rs` and `length/tests.rs` for nested classes and lengths of `Final` names in declarations; `crates/typy-check/tests/integration/ctypes.rs` for each E0404 and E0402 of `cast`, `addressof`, `byref`, `create_string_buffer`, `contents` and array lengths; `crates/typy-runtime/src/cdata/made/tests.rs`, `address/tests.rs`, `slice/tests.rs` and `text/tests.rs` for classes made while running, the registered classes, checked writes, slices of arrays and pointers, and the character values, under Miri too; `tests/conformance/ffi/FFI-10_*.py` against CPython 3.12 to 3.15, or 3.14 and 3.15 for the messages 3.14 changed |
| FFI-11 | 0.13 | UT, IT | `crates/typy-check/src/ctypes/structure/layout/tests.rs` for each layout against the offsets, bits, sizes and alignments CPython 3.15 gives the same declarations, GCC's and Microsoft's, unions, bases, `_pack_` and `_align_`, and each layout CPython refuses; `crates/typy-check/src/check/ctypes_declarations/tests.rs` for each E0430 and E0201 of a structure class body; `crates/typy-check/tests/integration/ctypes.rs` for reads, writes and calls a structure's members refuse; `crates/typy-runtime/src/cdata/bits/tests.rs` and `address/tests.rs` for bit fields and objects of derived structures written where their base is, under Miri too; `tests/conformance/ffi/FFI-11_*.py` against CPython, from 3.14 for bit fields and the `_pack_` warning, which 3.14 changed |
| FFI-12 | 0.6 | UT, E2E | `crates/typy-codegen/src/structure_abi/tests.rs` for each target's classification against clang 19's lowering of the same C structures; `crates/typy-cli/tests/end_to_end/structures.rs` run for each target, under `qemu-aarch64` for AArch64, against CPython on x86_64 |
| FFI-13 | 0.7 | UT, E2E | `crates/typy-codegen/src/foreign/stack_argument/tests.rs` for the registers arguments take and each type's width and attribute on the stack; `crates/typy-codegen/tests/codegen.rs` for the arguments of one call on each target; `crates/typy-cli/tests/end_to_end/structures.rs` calling C functions with more narrow arguments than registers, on each architecture and on the `macos-15` job; the FFI-03 conformance test of integer types, whose C functions are wider than their declarations |
| FFI-14 | 0.7 | UT, IT | `crates/typy-check/src/check/ctypes_declarations/tests.rs` for a library without a name; `tests/conformance/ffi/FFI-14_*.py` on Linux and on the `macos-15` job, and the tests of FFI-02 and FFI-03, which call the C and maths libraries through `CDLL(None)` |
| FFI-15 | 0.10 | UT, E2E | `crates/typy-runtime/src/stack/tests.rs`: the limit recorded on a thread made with a 256 KiB stack lies inside it, and a second call finds it kept; `crates/typy-cli/tests/end_to_end/library.rs`: a C host that calls a recursive export on such a thread gets `RecursionError`, not a segmentation fault |
| FFI-16 | 1.0 | IT | `crates/typy-check/tests/integration/ctypes.rs` and `ctypes_declarations.rs` for the E0201 of a name planned for 1.0 and the E0202 of a name that reaches CPython's C API; `tests/conformance/ffi/FFI-16_*.py` |
| FFI-06 | 0.13 | UT, IT | `crates/typy-check/tests/integration/ctypes.rs` for callbacks, calls through function pointers and each E0404 and E0201 of `CFUNCTYPE`, a callback and a call; `crates/typy-lower/tests/integration/foreign.rs` for the callback table and the indirect call; `crates/typy-runtime/src/cdata/callback/tests.rs` for function pointer objects and the null address, under Miri too; `tests/conformance/ffi/FFI-06_*.py` against CPython 3.12 to 3.15: `qsort` with a callback, the conversions of each result and parameter type, and an exception a callback raises |
| FFI-07 | 0.13 | UT, E2E | `crates/typy-bind/src/lexer/tests.rs`, `parser/tests.rs`, `constant/tests.rs`, `emit/tests.rs` and `python/tests.rs` for line markers, declarations, constant expressions and the module written, with each declaration left out and why; `crates/typy-bind/src/tests.rs` for headers preprocessed by `cc` with includes and defines, and each `BindError`; `crates/typy-cli/src/command/bind/tests.rs` for W0701 at its line and each error's code; `crates/typy-cli/tests/end_to_end/bind.rs`, tests named for FFI-07: a library's header bound and called alike by CPython and the TyPy program, standard output, a denied warning and each error |
| DIA-01 | 0.1 | UT, IT | `typy-diagnostics` unit tests; `tests/golden/diagnostics/DIA-01_*` |
| DIA-02 | 0.1 | UT, IT | `typy-diagnostics` unit tests; `tests/golden/diagnostics/DIA-02_*` |
| DIA-03 | 0.1 | UT, IT | `typy-diagnostics` unit tests; `tests/golden/diagnostics/DIA-03_*` |
| DIA-04 | 0.1 | UT, IT | `typy-diagnostics` unit tests; `tests/golden/diagnostics/DIA-04_*` |
| DIA-05 | 0.3 | UT, E2E | `crates/typy-diagnostics/src/render_json/tests.rs` unit and property tests; `crates/typy-cli/tests/end_to_end/cli.rs`, tests named for DIA-05 |
| DIA-06 | 0.1 | UT | `typy-diagnostics` unit tests of the code registry |
| DIA-07 | 0.3 | E2E | `crates/typy-cli/tests/end_to_end/cli.rs`, tests named for DIA-07 |
| DIA-08 | 0.3 | UT | `crates/typy-source/src/parse/tests.rs` for W0101; `crates/typy-check/src/subset/tests.rs` for W0301 |
| DOC-01 | 0.2 | Static | `make docs-lint`; review against the release |
| DOC-02 | 0.2 | Static, IT | `make docs-lint`; every rule ID on the pages is checked to exist by `make traceability`; samples by DOC-04 |
| DOC-03 | 0.2 | IT | `crates/typy-conformance/tests/integration/documentation.rs` lists every active code of the registry and fails when `docs/diagnostics/troubleshooting.md` has no section for one |
| DOC-04 | 0.2 | IT | `crates/typy-conformance/tests/integration/documentation.rs` extracts every `python` sample from the user documentation, every page under `docs/` outside the engineering documents' directories, with the outcome its `typy-expect` comment states, and judges it as a conformance test: a rejected sample by its code and place, an accepted one by running it and comparing with CPython |
| DOC-05 | 0.6 | Static, IT | `make docs`, which `make check` runs for a change to the documents: `scripts/build-docs.sh` builds the site with Zensical in strict mode, which fails on a link to a page or an anchor that does not exist; then `scripts/check-docs-nav.py` fails on a page under `docs/` that the `nav` of `mkdocs.yml` leaves out and on a `nav` entry with no page; `.github/workflows/pages.yml` publishes the build of each release |
| DOC-06 | 1.0 | E2E | The release workflow fetches every page address of the documentation's navigation at <https://typy-lang.org> and checks that each redirects to the same page at <https://docs.typy-lang.org>, and that the landing page links to both sites |
| NFR-01 | 0.1 | IT | `crates/typy-driver/tests/integration/size.rs`: hello world, `--release-small`, linked statically with musl, run, and under 100 KB (75 KB in 0.1, 17 KB stripped) |
| NFR-02 | 0.1 | Static | `make runtime-size`, `scripts/check-runtime-size.py`: a hello world built with `--release-small` and linked for each target with a link map; the runtime sections linked are under 48 KB, and under 32 KB less the large-integer sections (10.3 KB and 10.3 KB in 0.2, ADR-0009) |
| NFR-03 | 1.0 | Benchmark | `tests/bench/` suite against its C versions, geometric mean within 1.5 times |
| NFR-04 | 1.0 | Benchmark | `tests/bench/build_time.py`: debug build of a 10,000-line project, in one file and in 200 modules, under 2 s; checking 200 modules at most 6 times as long as 50 |
| NFR-05 | 1.0 | Benchmark | `tests/bench/build_time.py`: release build of both 10,000-line projects under 20 s |
| NFR-06 | 0.1 | E2E | `crates/typy-conformance/tests/integration/determinism.rs`, run by `make check-full`: every accepted conformance program built twice, in debug and in release mode, and the executables compared byte for byte |
| NFR-07 | 0.1 | IT | `tests/sanitized.rs`, run by `make check-full`: the conformance suite with the runtime under AddressSanitizer; `make miri`; `make fuzz` |
| NFR-08 | 0.1 | IT | `tests/sanitized.rs`, run by `make check-full`: the conformance suite under LeakSanitizer |
| NFR-09 | 0.1 | Fuzz | `make fuzz`, target `stages` over parsing, checking and lowering; 30 minutes with zero crashes before a release |
| NFR-10 | 0.1 | IT | Coverage report of `typy-conformance`: an accepted and a rejected test per requirement |
| NFR-11 | 0.10 | CI gate | `make coverage-branches`, run by `make check-full`, and `make coverage-quick`, run by `make check-push` before every push without the conformance suite's sanitizer, other-architecture and determinism runs: `cargo llvm-cov` with the pinned nightly over the compiler and runtime crates, with subprocesses, at least 96 percent of lines and of branches (97.6 and 95.1 in 0.1, 97.9 and 97.2 when the gate rose to 96) |
| NFR-12 | 0.2 | UT | `typy-runtime` layout test: `size_of::<ObjectHeader>() == 8` |
| NFR-13 | 0.2 | UT | `typy-runtime` list test: a million `int` values appended one at a time; the list and its buffer take at most 8.5 MB |
| NFR-14 | 1.0 | Benchmark | `tests/bench/build_time.py`: peak memory of each build within 1 GB |
| NFR-15 | 0.1 | IT | Conformance suite: debug and release runs compared |
| NFR-16 | 0.6 | IT | `crates/typy-conformance/tests/integration/other_architecture.rs`, run by `make check-full`: every accepted conformance test built for the other architecture, in debug and release mode, and run under its user-mode emulator, `qemu-aarch64` on an x86_64 host and `qemu-x86_64` on an arm64 host, each run compared with CPython's output, except a test marked `typy-output: architecture-dependent`, whose output CPython itself gives otherwise on each architecture; on the arm64 CI runner the suite's own test runs the AArch64 builds natively against CPython on AArch64, which checks those too |
| NFR-17 | 0.7 | IT | The conformance suite on the `macos-15` CI job, each accepted test compared with CPython 3.12 to 3.15 for macOS from python-build-standalone; a test whose header says `# typy-system: linux` or `macos`, because it names a library only that system has, runs on that system alone, which `crates/typy-conformance/tests/integration/verdicts.rs` checks |
| NFR-18 | 0.8 | UT | `typy-codegen` layout test of instances that mix every kind of attribute |
| NFR-19 | 0.8 | UT, IT | `typy-check` tests that reject a function, a `lambda` or a method where its parameter or result types do not fit the expected `Callable`; the sanitizer run of every conformance test of FUN-04, FUN-05, SMT-09 and EXP-14 |
| NFR-20 | 0.9 | UT | `typy-codegen` test of a generator object's layout; a runtime test that counts the allocations of a loop over a generator |
| NFR-21 | 0.11 | Benchmark | `make bench-compare` over `tests/bench/programs`, run weekly: the median of each program against CPython 3.15's |
| NFR-22 | 0.12 | Benchmark | `tests/bench/` suite against its C versions, geometric mean within 5 times |
| NFR-23 | 0.15 | Benchmark | `tests/bench/` suite against its C versions, geometric mean within 3 times |
| NFR-24 | 0.11 | Corpus | the modules of `tests/corpus/modules.txt`, chosen by `make corpus-select` from two corpora pinned by commit for passing `mypy --strict` and running alike under CPython 3.15, built and run against CPython by `make corpus`, which refuses a share below the corpus report's, and by `make corpus-check` in the release workflow |
| NFR-25 | 0.10 | Release check | `scripts/check-sbom.py`, run by `make dist` on each host: fails when the archive's `sbom.cdx.json` misses a file of the archive or lists it with another SHA-256, misses a crate `cargo tree` gives for the compiler or the runtime, or misses LLVM or the Rust standard library |
| NFR-26 | 0.10 | Release check | the publish job of `release.yml` attests each archive with `actions/attest-build-provenance` and runs `gh attestation verify` on each before it creates the release, and again on the x86-64 archive it downloads back |
| NFR-27 | 1.0 | Benchmark | The benchmark suite built with biased and with plain counts, compared on one thread against the 2% budget |
| NFR-28 | 1.0 | Benchmark | A validation run of `make bench-compare` one job at a time and with `BENCH_LANES=3` on a machine with a fixed clock, then `make bench-agreement`, which `tests/bench/agreement.py` runs; the run of 2026-11-29 on the development laptop is in section 4.7 of the benchmark report (OI-58) |
| NFR-29 | 1.0 | Corpus | a corpus of untyped modules from widely used pure-Python packages, pinned by commit, built and run against CPython in the release workflow, its share reported |
| NFR-30 | 1.0 | Release report | the share of the standard library weighted by the imports of the NFR-29 corpus, computed in the release workflow |
| NFR-31 | 2.0 | Release report | the language tests of CPython's `Lib/test` the test plan lists by 2.0, run in the release workflow |
| C-01 | 0.1 | CI gate | Workspace builds with the pinned Rust toolchain only |
| C-02 | 0.1 | CI gate | `scripts/check-pins.sh`: `ruff_python_parser` pinned with `=` in `Cargo.toml` |
| C-03 | 0.1 | UT | `typy-codegen` test: the linked LLVM major version is 23 |
| C-04 | 0.1 | CI gate | `cargo deny check licenses` |
| C-05 | 0.1 | E2E | E2E tests run in a container with no network |
