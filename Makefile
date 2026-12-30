NAME       := e

# Builds use Forge when it is on PATH (the buildlib forge tool installs it),
# and plain cargo otherwise.
CARGO ?= $(if $(shell command -v forge 2>/dev/null),forge,cargo)
HOST       := $(shell rustc -vV | awk '/^host:/ {print $$2}')
TARGET     ?= $(subst -unknown-linux-gnu,-unknown-linux-musl,$(HOST))
TARGET_ENV := $(shell printf '%s' "$(TARGET)" | tr '[:lower:]-' '[:upper:]_')
ifeq (,$(findstring -linux-musl,$(TARGET)))
export CARGO_TARGET_$(TARGET_ENV)_LINKER := clang
endif

.PHONY: build test lint coverage bench bench-all bench-check bench-list release install
.PHONY: record gifs

build:
	$(CARGO) build

test:
	python3 tests/bench_driver.py
ifeq ($(CI_TEST_MODE),hosted)
	$(CARGO) test --locked
else
	$(CARGO) test --quiet
endif

lint:
	CARGO_BUILD_WARNINGS=deny $(CARGO) check --workspace --all-targets

coverage:
	cargo llvm-cov --locked --branch --html --output-dir .work/coverage

bench:
	python3 scripts/bench.py run $(BENCH_ARGS)

bench-check:
	python3 scripts/bench.py check $(BENCH_ARGS)

bench-list:
	python3 scripts/bench.py list

bench-all:
	cargo bench --bench bench

# Builds and tests a release. On Linux both link the pinned Crabc libc.
release:
	bootstrap/buildlib-tasks tasks/build.xsh $(TARGET)

install: release
	cp target/$(TARGET)/dist/$(NAME) ~/.local/bin/$(NAME)
	@if test "$$(uname -s)" = Darwin; then \
		codesign -fs - ~/.local/bin/$(NAME); \
	fi

# Record e2e tests as asciicast .cast files (single-threaded for clean capture)
record:
	rm -rf tests/e2e/recordings/*.cast tests/e2e/recordings/*.gif
	E2E_RECORD=1 $(CARGO) test --test e2e -- --test-threads=1

# Convert recorded .cast files to animated GIFs (requires: cargo install --git https://github.com/asciinema/agg)
gifs:
	@for f in tests/e2e/recordings/*.cast; do \
	  agg "$$f" "$${f%.cast}.gif" 2>/dev/null; \
	done
	@echo "$$(ls tests/e2e/recordings/*.gif | wc -l | tr -d ' ') GIFs written to tests/e2e/recordings/"

.PHONY: clean
clean:
	@if test -L ./target || { test -e ./target && ! test -d ./target; }; then \
	  printf '%s\n' 'make clean: ./target must be a local build directory' >&2; exit 1; \
	fi
	rm -rf -- ./target
