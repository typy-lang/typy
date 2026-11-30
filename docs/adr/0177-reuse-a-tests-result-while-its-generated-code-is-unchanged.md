# ADR-0177: Reuse a test's result while its generated code is unchanged

## Status

Accepted

## Date

2026-11-30

## Context

The conformance suite builds each of its 869 accepted programs in debug and
in release mode, links them, runs them and compares the output with
CPython's. That takes about 14 of the 15 minutes `make test` takes on the
development laptop, and every commit that changes the code runs it. Most
commits change the checker, the lowering or the runtime, which every
program goes through, so selecting tests by the files a commit changes
would select nearly all of them. Yet most programs come out of most changes
with the same generated code.

On a sample of 30 tests, both builds took 95 seconds and the LLVM IR before
optimisation, in one mode, 8 seconds.

## Options considered

1. **Key each result by what it follows from.** The program's LLVM IR
   before optimisation in each mode, the target, what CPython showed, and a
   fingerprint of everything that turns IR into a running program: the
   runtime archive, the sources of the code generator, the build and the
   pipeline, the lock file that pins LLVM, and the C compiler. A pass is
   kept under the key; a program whose key passed before is not built.
2. **Select tests by the files a commit changes.** It selects nearly every
   test, since nearly every change touches what every program goes
   through.
3. **Key by the compiler's binary.** Every change to the compiler changes
   it, so nothing is ever reused.

## Decision

Option 1, the `result_cache` module of `typy-conformance`. The build is
deterministic (NFR-06), so the same IR, runtime, later stages and options
give the same executables byte for byte, which show the same result.

- The key is the SHA-256 of the cache's format, the target, the
  fingerprint, what CPython showed, and the unoptimised IR of each mode.
  The fingerprint is found once for a run of the suite.
- Only a pass is kept, as an empty file under
  `$CARGO_TARGET_DIR/result-cache`; a failure is judged again on every run.
- Every program is still checked and lowered on every run, so a change that
  breaks its typing or its lowering is found at once.
- `TYPY_RESULT_CACHE=off` keeps and finds nothing. `make coverage` sets it,
  since coverage counts what the tests run.
- The rejected tests, the sanitizers' pass and the determinism pass build
  as before.

## Consequences

- On a sample of 60 accepted tests, the suite took 109 seconds the first
  time and 20 the second. A commit that changes the code builds only the
  programs whose IR changed.
- A change to the code generator, the build, the pipeline, the runtime, the
  lock file or the C compiler changes the fingerprint, and every program is
  built again.
- A test whose result varies from run to run, which the suite does not
  allow, would hide behind its kept pass until its IR changes.
- CI can restore the cache from the last run on `main`, which the
  redesign of CI takes up.

## Related requirements

NFR-06, NFR-10, NFR-11, ADR-0176.
