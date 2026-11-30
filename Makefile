# Every task runs inside the containers defined in .devcontainer/compose.yaml:
# the dev service for checks and builds, the diagrams service for PlantUML.
# The host needs only Docker, Compose, Make and Git. On a Mac, which builds
# for macOS natively (ADR-0055), `make EXEC= TARGET` runs a task on the host
# and starts no container.

COMPOSE := USER_UID=$(shell id -u) USER_GID=$(shell id -g) \
	docker compose -f .devcontainer/compose.yaml
# CARGO_PROFILE_DEV_DEBUG and NEXTEST_PROFILE pass through when set, so a
# debugging session can build with full debug information and a CI job can
# choose nextest's `ci` profile, which runs every test; TYPY_CONFORMANCE_ONLY
# names the conformance tests the gate of a commit judges alone (ADR-0176), and
# TYPY_CACHE_DIR the directory CI keeps the conformance caches in (ADR-0178).
EXEC := $(COMPOSE) exec -T -e CARGO_PROFILE_DEV_DEBUG -e NEXTEST_PROFILE -e TYPY_CONFORMANCE_ONLY \
	-e TYPY_CACHE_DIR dev
DIAGRAMS := $(filter-out docs/diagrams/style.puml,$(wildcard docs/diagrams/*.puml))
MARKDOWN := "**/*.md" "\#.tmp/**" "\#target/**" "\#dist/**" "\#site/**"


.PHONY: dev image shell runtime fmt fmt-check lint type test test-int test-e2e test-docs test-all coverage sweep docs docs-lint ascii-check traceability \
	build dist bless typeshed stdlib-signatures bench-peers bench-compare bench-agreement corpus corpus-select corpus-check miri fuzz runtime-size diagrams diagrams-check unicode-tables format-cases stdlib-names errno-texts tables-check mutants mutants-package bench check check-static check-push check-full hooks clean

dev: ## Start the dev service, building its image the first time
ifneq ($(EXEC),)
	@$(COMPOSE) up -d --quiet-pull dev 2>/dev/null
endif

image: ## Rebuild the dev image after a change to .devcontainer
	$(COMPOSE) build dev

shell: dev ## Open a shell in the dev service
	$(COMPOSE) exec dev bash

runtime: dev ## Build the runtime archive for each target and stage it where <target>/*/typy finds it
	@$(EXEC) scripts/build-runtime.sh

# The conformance, determinism and documentation tests run <target>/debug/typy as a
# program, so every test target builds it first.
build: runtime ## Build the typy compiler, <target>/debug/typy, with its runtime archive staged
	@$(EXEC) cargo build -p typy-cli --locked

fmt: dev ## Format the Rust code
	@$(EXEC) cargo fmt --all

fmt-check: dev ## Fail when the Rust code is not formatted
	@$(EXEC) cargo fmt --all --check

lint: dev ## Run Clippy on every crate and test, with warnings as errors
	@$(EXEC) cargo clippy --workspace --all-targets --locked -- -D warnings

type: dev ## Type check every crate and test
	@$(EXEC) cargo check --workspace --all-targets --locked

# The conformance suite's sanitizer, other-architecture and determinism passes, which only
# `make test-all`, `make coverage` and CI run.
PASSES := test(/^sanitized::/) | test(/^other_architecture::/) | test(/^determinism::/)

test: build ## Run every test but the conformance suite's three extra passes, without coverage; ONLY="FILES" judges those conformance tests alone
ifeq ($(ONLY),)
	@$(EXEC) cargo nextest run --workspace --locked -E 'not ($(PASSES))'
else
	@TYPY_CONFORMANCE_ONLY="$(ONLY)" $(EXEC) cargo nextest run -p typy-conformance \
		--test integration --locked -E 'test(/^suite::/)'
endif

test-int: build ## Run the integration tests: the conformance suite, its sanitizer run, golden files and the pipeline
	@$(EXEC) cargo nextest run -p typy-conformance -p typy-driver --locked

test-e2e: runtime ## Run the end-to-end tests of the typy executable
	@$(EXEC) cargo nextest run -p typy-cli --test end_to_end --locked

test-docs: build ## Check every Python sample of the user documentation against the compiler (DOC-04)
	@$(EXEC) cargo nextest run -p typy-conformance --test integration --locked -E 'test(/^documentation::/)'

test-all: build ## Run every test, the conformance suite's three extra passes included, without coverage; SCOPE=passes runs the three passes alone
	@$(EXEC) cargo nextest run --workspace --locked $(if $(filter passes,$(SCOPE)),-E '$(PASSES)')
coverage: build ## Measure line and branch coverage with nightly over every test, and fail below 96 percent of either (NFR-11); SCOPE=quick leaves out the three extra passes
	@$(EXEC) scripts/coverage-branches.sh $(if $(filter quick,$(SCOPE)),--quick)

sweep: dev ## Delete the build outputs Cargo keeps but no build uses: older copies of each crate and test program, and caches, untouched for 12 hours
	@$(EXEC) python3.15 scripts/sweep.py

docs-lint: dev ## Lint every Markdown file with markdownlint-cli2
	@$(EXEC) markdownlint-cli2 $(MARKDOWN)

docs: dev ## Build the documentation site into site/ with Zensical in strict mode, installing it the first time (DOC-05)
	@$(EXEC) scripts/build-docs.sh

ascii-check: dev ## Fail on non-ASCII text in sources, documents and scripts
	@$(EXEC) scripts/check-ascii.sh

traceability: dev ## Fail on requirements without tests, IDs that are not defined, and messages that plan a requirement for another release than the SRS
	@$(EXEC) scripts/check-traceability.sh
	@$(EXEC) python3.15 scripts/check-planned-releases.py

typeshed: dev ## Fetch the standard library stubs of the typeshed revision crates/typy-stdlib/typeshed-revision pins, about 3 MB, once
	@$(EXEC) scripts/typeshed.sh

stdlib-signatures: typeshed ## Fail when a standard library module TyPy gives differs from typeshed's stub of it beyond the differences crates/typy-stdlib/signature-differences.toml lists (ADR-0097)
	@$(EXEC) python3.15 scripts/check-stdlib-signatures.py

diagrams: ## Render every PlantUML source to the SVG next to it
	@$(COMPOSE) run --rm --quiet-pull diagrams -tsvg -nometadata -failfast2 $(DIAGRAMS)

diagrams-check: diagrams dev ## Fail when an SVG in the index differs from its source
	@$(EXEC) scripts/check-diagrams.sh

dist: dev ## Build the release archive of the compiler in dist/, and run a program with it unpacked
	@$(EXEC) scripts/package-release.sh

bless: dev ## Rewrite the golden files from the current compiler; review the diff before committing
	@$(EXEC) env TYPY_BLESS=1 cargo test -p typy-driver --test integration --locked golden::

miri: dev ## Run the runtime's unit tests under Miri with the pinned nightly toolchain (ADR-0006)
	@$(EXEC) scripts/miri.sh

# `docker compose exec` passes no variable of the host's environment, so the
# fuzzing time is handed to the container by name.
FUZZ_SECONDS ?= 60

fuzz: dev ## Fuzz the source, checking and lowering stages for FUZZ_SECONDS seconds, 60 by default (NFR-09)
	@$(COMPOSE) exec -T -e FUZZ_SECONDS=$(FUZZ_SECONDS) dev scripts/fuzz.sh

MUTANTS_BASE ?= HEAD
MUTANTS_PACKAGE ?= typy-diagnostics

bench-peers: dev ## Download and install the languages bench-compare measures that the image lacks, about 0.5 GB, once
	@$(COMPOSE) exec -T -u root dev chown dev:dev /var/cache/typy/bench
	@$(EXEC) scripts/bench-peers.sh

# One job at a time unless asked; the report names the jobs at once and the mode.
BENCH_LANES ?= 1

bench-compare: runtime ## Compare TyPy with the languages of make bench-peers on tests/bench/programs, about two hours, and write the results into docs/testing/benchmark-report.md; BENCH_WORKLOADS names a subset, BENCH_LANES=N times the peers in rounds of N at once, one to a physical core, a quicker check (NFR-28)
	@$(EXEC) cargo build --release -p typy-cli --locked
	@$(EXEC) python3.15 tests/bench/compare.py --lanes $(BENCH_LANES) $(BENCH_WORKLOADS)
	@$(EXEC) python3.15 tests/bench/report.py

bench-agreement: dev ## Check that the last runs of bench-compare in rounds and one job at a time agree on every ratio against C within 3 percent (NFR-28)
	@$(EXEC) python3.15 tests/bench/agreement.py

mutants: ## Mutation-test the Rust lines changed since MUTANTS_BASE, by default the uncommitted work, in a container limited to 6 GB; the report goes to .tmp/mutants/diff/
	@scripts/mutants.sh diff $(MUTANTS_BASE)

mutants-package: ## Mutation-test every mutant of MUTANTS_PACKAGE; hours for a large crate
	@scripts/mutants.sh package $(MUTANTS_PACKAGE)

corpus-select: dev ## Choose the corpus of typed Python of NFR-24 with the mypy of make bench-peers, fetching it the first time, about 19 MB, and write tests/corpus/modules.txt; run when a pin changes
	@$(EXEC) python3.15 scripts/corpus.py --select

corpus: runtime ## Build and run the modules of tests/corpus/modules.txt as CPython runs them (NFR-24), and write the shares into the corpus report
	@$(EXEC) cargo build --release -p typy-cli --locked
	@$(EXEC) python3.15 scripts/corpus.py --write

corpus-check: runtime ## Fail when the share of the corpus TyPy builds and runs as CPython does falls below the corpus report's (NFR-24)
	@$(EXEC) cargo build --release -p typy-cli --locked
	@$(EXEC) python3.15 scripts/corpus.py --check

bench: runtime ## Time the release-built compiler on generated 10,000-line projects against the budgets of NFR-04, NFR-05 and NFR-14
	@$(EXEC) cargo build --release -p typy-cli --locked
	@$(EXEC) python3.15 tests/bench/build_time.py

runtime-size: build ## Fail when the runtime a hello world links is over the size budgets of NFR-02
	@$(EXEC) python3.15 scripts/check-runtime-size.py

unicode-tables: dev ## Write the runtime's Unicode tables from CPython 3.15's unicodedata (OI-15)
	@$(EXEC) python3.15 scripts/generate-unicode-tables.py

format-cases: dev ## Write the runtime's table of format() results from CPython 3.12 to 3.15 (LEX-07)
	@$(EXEC) python3.15 scripts/generate-format-cases.py

stdlib-names: dev ## Write the loader's tables of CPython 3.12 to 3.15's standard library modules and where each is read (LIB-08, MOD-18)
	@$(EXEC) python3.15 scripts/generate-stdlib-names.py

errno-texts: dev ## Write the runtime's table of glibc's error texts, which OSError shows (ADR-0019)
	@$(EXEC) python3.15 scripts/generate-errno-texts.py

tables-check: dev ## Fail when a committed table differs from what CPython or glibc gives: the Unicode tables, the format() results, the standard library names and the error texts
	@$(EXEC) python3.15 scripts/generate-unicode-tables.py --check
	@$(EXEC) python3.15 scripts/generate-format-cases.py --check
	@$(EXEC) python3.15 scripts/generate-stdlib-names.py --check
	@$(EXEC) python3.15 scripts/generate-errno-texts.py --check

# The quickest checks run first, so a formatting, text or document mistake stops the gate in
# seconds; Clippy and the build follow, and the tests with coverage, the longest step, run last.
STATIC_CHECKS = sweep fmt-check ascii-check docs-lint traceability stdlib-signatures docs tables-check diagrams-check lint runtime-size

check: ## Run the gate of a commit: the checks and tests of the files it changes, without coverage (ADR-0176)
	@scripts/gate.sh

check-static: $(STATIC_CHECKS) ## Run every static check: the formatting, the lints, the documents, the tables, the diagrams and the runtime's size; CI's first job runs it
check-push: check-static test ## Run the gate of a push: every check, and every test but the conformance suite's three extra passes, without coverage (ADR-0176)
check-full: check-static coverage ## Run the whole quality gate on one machine: every check, and every test with line and branch coverage (NFR-11); CI runs its parts side by side (ADR-0178)

hooks: ## Use the hooks in .githooks for this clone
	git config core.hooksPath .githooks

clean: ## Stop the containers and remove scratch previews, release archives and the documentation site
	$(COMPOSE) down
	rm -rf .tmp/preview dist site .cache
