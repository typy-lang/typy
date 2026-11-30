# ADR-0175: Check each commit by what it changes

## Status

Superseded by ADR-0176

## Date

2026-11-30

## Context

The pre-commit hook ran `make check`: every static check, then every test
built with coverage on the nightly toolchain, but the conformance suite's
sanitizer, other-architecture and determinism passes. The pre-push hook
ran `make check-full`, which adds those three passes. On the development
laptop, with the dev container held to 6 CPUs so the machine stays usable,
a commit took 30 to 35 minutes and a push about 60, whatever the commit
changed: a page of the documentation or one conformance test paid as much
as a change to the checker.

Most of the time goes to the suite, which builds each of its 869 accepted
programs in debug and in release and compares each with CPython, and to the
coverage build, a second build of the whole compiler whose instrumented
binaries run slower. The suite grows with every release on the way to 1.0.

## Options considered

1. **Check each commit by what it changes.** A commit runs the checks that
   read its files: a change to the code runs Clippy, the table checks and
   every test on the plain debug build; a change to the documentation runs
   the Markdown lint, the site build and the documentation's samples; a
   change to conformance tests judges those tests alone. Coverage and the
   whole suite run before a push, and the three extra passes in CI.
2. **Keep one gate for every commit,** on a faster machine or with fewer
   tests. A faster machine is a cost; fewer tests lose checks.
3. **Select tests by the crates a change touches.** Nearly every change
   touches the checker, the lowering or the runtime, which every program
   goes through, so it selects nearly everything.

## Decision

Option 1.

- `make check`, the pre-commit hook, runs `scripts/gate.sh`. It reads the
  files that differ from `HEAD` and runs: always the sweep, `fmt-check` and
  the ASCII check; the traceability check for a change to the code, the
  documents or the tests; `docs-lint` and `docs` for a document, and
  `diagrams-check` for a diagram; `stdlib-signatures` for a module of
  `typy-stdlib`; the table checks and Clippy for the code, and
  `runtime-size` for the runtime and the code generator. Then a change to
  the code runs `make test-quick`, every test but the three extra passes,
  without coverage; otherwise changed conformance tests run alone through
  `TYPY_CONFORMANCE_ONLY` (`make test-conformance`), and a changed document
  runs `make test-samples`. A change to the Makefile, a script, a hook, CI
  or the dev container, or no change at all, runs every check of the gate.
- `make check-push`, the pre-push hook, runs what `make check` ran before:
  every static check, and every test with line and branch coverage but the
  three extra passes, failing below 96 percent (NFR-11).
- `make check-full` is unchanged, and CI runs it on every pull request,
  with the AArch64 and macOS jobs.

## Consequences

- A commit of documents takes about 2 minutes, a commit of conformance
  tests a few, and a commit of code the time of its tests without the
  coverage build.
- Every test still runs on every change to the code; coverage below 96
  percent is found at the push, before any CI minutes, rather than at the
  commit, so a push may need a commit of tests first.
- The sanitizer, other-architecture and determinism passes run in CI only,
  where AArch64 runs natively. A developer runs `make check-full` before a
  push that changes what they check, such as the build of the runtime or
  the code generator's output.
- A test's result cache, a standard library built once (CLI-17) and the
  suite split across CI jobs can shorten the gates further.

## Related requirements

NFR-10, NFR-11, NFR-06, NFR-07, NFR-08, NFR-16, DOC-04, ADR-0006.
