#!/usr/bin/env bash
# Prints, as `key=value` lines, what a change touches, so the gate of a commit and CI check
# what it can affect (ADR-0176). With a revision, the change is the commits from it to HEAD,
# as in a pull request; without one, it is what the working tree changes against HEAD, as in
# a commit. Each key is `true` or `false` but `conformance`, the changed conformance tests,
# separated by spaces, each through the `main.py` of a test of several modules:
#
#   code         the compiler, the runtime, the standard library or the build
#   stdlib       a module of typy-stdlib, whose signatures typeshed's are checked against
#   runtime      the runtime or the code generator, whose size has budgets
#   docs         a document, the site's configuration or a diagram
#   samples      a page whose Python blocks the documentation test compiles (DOC-04)
#   diagrams     a diagram source or the style they share
#   tooling      the Makefile, a script, a hook, CI or the dev container: everything runs
#   light        documents alone, which CI checks without the dev image
#   none         nothing changed
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

engineering='^docs/(adr|architecture|design|development|diagrams|modeling|requirements|research|testing)/'

if [ "$#" -gt 0 ]; then
    mapfile -t changed < <(git diff --name-only "$1" HEAD --)
else
    mapfile -t changed < <(git diff --name-only HEAD --)
fi

code=false stdlib=false runtime=false docs=false samples=false diagrams=false tooling=false
conformance=()
for file in "${changed[@]}"; do
    case "${file}" in
        # `typy explain` embeds the troubleshooting page, so it is part of the compiler.
        docs/diagnostics/troubleshooting.md) code=true docs=true ;;
        docs/diagrams/*) docs=true diagrams=true ;;
        docs/*.md)
            docs=true
            if [[ ! "${file}" =~ ${engineering} ]] && [ -f "${file}" ] \
                && grep -q '^```python' "${file}"; then
                samples=true
            fi
            ;;
        docs/* | mkdocs.yml | scripts/docs-requirements.txt | scripts/check-docs-nav.py) docs=true ;;
        .github/*.md | .github/ISSUE_TEMPLATE/*) docs=true ;;
        crates/typy-stdlib/*) code=true stdlib=true ;;
        crates/typy-runtime/* | crates/typy-codegen/*) code=true runtime=true ;;
        crates/* | fuzz/* | Cargo.toml | Cargo.lock | rust-toolchain*) code=true ;;
        tests/conformance/*)
            directory="$(dirname "${file}")"
            if [ "${directory}" != tests/conformance ] && [ -f "${directory}/main.py" ]; then
                file="${directory}/main.py"
            fi
            if [ -f "${file}" ] && [[ "${file}" == *.py ]]; then
                conformance+=("${file}")
            fi
            ;;
        Makefile | scripts/* | .githooks/* | .github/* | .devcontainer/* | about.*) tooling=true ;;
        */*) ;;
        *.md) docs=true ;;
    esac
done
if [ "${tooling}" = true ]; then
    code=true stdlib=true runtime=true docs=true samples=true diagrams=true
fi
light=true
if [ "${code}" = true ] || [ "${samples}" = true ] || [ "${#conformance[@]}" -gt 0 ]; then
    light=false
fi
# Any other change, such as a benchmark script under tests/ or a file at the root that is not
# Markdown, is not light either.
for file in "${changed[@]}"; do
    case "${file}" in
        docs/* | mkdocs.yml | .github/*.md | .github/ISSUE_TEMPLATE/*) ;;
        scripts/docs-requirements.txt | scripts/check-docs-nav.py) ;;
        */*) light=false ;;
        *.md) ;;
        *) light=false ;;
    esac
done

none=false
if [ "${#changed[@]}" -eq 0 ]; then
    none=true
fi
printf 'none=%s\n' "${none}"
printf 'code=%s\nstdlib=%s\nruntime=%s\ndocs=%s\nsamples=%s\ndiagrams=%s\ntooling=%s\nlight=%s\n' \
    "${code}" "${stdlib}" "${runtime}" "${docs}" "${samples}" "${diagrams}" "${tooling}" "${light}"
printf 'conformance=%s\n' "$(printf '%s\n' "${conformance[@]}" | sort -u | tr '\n' ' ' | sed 's/ $//')"
