#!/usr/bin/env bash
# Runs the gate of a commit: the checks and tests of what the commit changes, without
# coverage (ADR-0176). `scripts/changes.sh` says what the change touches; a change to the
# code runs every test but the conformance suite's three extra passes, changed conformance
# tests run alone, and a page with Python samples runs the documentation test. With no
# change against HEAD, or a change to the tooling, every check of the gate runs.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

while IFS='=' read -r key value; do
    printf -v "${key}" '%s' "${value}"
done < <(scripts/changes.sh)
if [ "${none}" = true ]; then
    code=true stdlib=true runtime=true docs=true samples=true diagrams=true
fi

targets=(sweep fmt-check ascii-check)
if [ "${code}" = true ] || [ "${docs}" = true ] || [ -n "${conformance}" ]; then
    targets+=(traceability)
fi
if [ "${docs}" = true ]; then
    targets+=(docs-lint docs)
fi
if [ "${diagrams}" = true ]; then
    targets+=(diagrams-check)
fi
if [ "${stdlib}" = true ]; then
    targets+=(stdlib-signatures)
fi
if [ "${code}" = true ]; then
    targets+=(tables-check lint)
fi
if [ "${runtime}" = true ]; then
    targets+=(runtime-size)
fi
printf 'gate: %s\n' "${targets[*]}"
make --no-print-directory "${targets[@]}"

if [ "${code}" = true ]; then
    printf 'gate: every test but the conformance suite'"'"'s three extra passes\n'
    exec make --no-print-directory test
fi
if [ -n "${conformance}" ]; then
    printf 'gate: the changed conformance tests: %s\n' "${conformance}"
    make --no-print-directory test ONLY="${conformance}"
fi
if [ "${samples}" = true ]; then
    printf 'gate: the samples of the documentation\n'
    make --no-print-directory test-docs
fi
