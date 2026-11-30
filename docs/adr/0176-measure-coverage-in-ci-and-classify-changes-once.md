# ADR-0176: Measure coverage in CI and classify changes once

## Status

Accepted

## Date

2026-11-30

## Context

ADR-0175 split the gates: a commit runs the checks and tests of what it
changes, without coverage, and a push runs every check and every test with
coverage, about 35 minutes on the development laptop. CI then runs the
whole gate again on the pull request, coverage included. Two scripts
decided what a change touches: `scripts/ci-changes.sh` for CI's light run
of documents and `scripts/gate.sh` for the commit, with different rules;
the troubleshooting page that `typy explain` embeds, for one, was a
document to one and part of the compiler to the other. The Makefile held
three coverage targets, four table checks and seven test targets, several
of them variants of one task.

## Options considered

1. **Coverage in CI only.** A push runs every check and every test without
   coverage; CI measures coverage on every pull request and blocks the
   merge below 96 percent.
2. **Coverage before every push too.** A drop is found before CI, at the
   cost of about 25 minutes on every push.

## Decision

Option 1, chosen by the project on 2026-11-30. With it:

- `scripts/changes.sh [REVISION]` says what a change touches, as
  `key=value` lines: `code`, `stdlib`, `runtime`, `docs`, `samples`,
  `diagrams`, `tooling`, `light`, `none` and the changed `conformance`
  tests. The commit gate reads it for the working tree against `HEAD`, CI
  for the commits of a pull request. It replaces `scripts/ci-changes.sh`.
- `make check`, the pre-commit hook, runs `scripts/gate.sh` on it, as
  ADR-0175 describes.
- `make check-push`, the pre-push hook, runs every static check and
  `make test`: every test but the conformance suite's sanitizer,
  other-architecture and determinism passes, without coverage.
- `make check-full`, which CI runs, is every static check and
  `make coverage`: every test with line and branch coverage.
- The Makefile folds its variants: `make coverage` with `SCOPE=quick`
  replaces `coverage`, `coverage-branches` and `coverage-quick`;
  `make tables-check` replaces the four table checks; `make test` with
  `ONLY="FILES"` replaces `test-quick` and `test-conformance`, and
  `make test-docs` replaces `test-samples`. `make test-all` runs every
  test without coverage, which the AArch64 and macOS jobs of CI run.

## Consequences

- A push takes about 15 minutes in place of about 35.
- A drop in coverage is found by CI before the merge, never on `main`; a
  developer runs `make coverage` to see it first.
- One rule decides what a change touches, so a commit and CI never
  disagree on it.
- The Makefile has 47 targets in place of 57.
- This record supersedes ADR-0175.

## Related requirements

NFR-10, NFR-11, DOC-04, ADR-0175.
