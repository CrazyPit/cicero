# Every check this project has. CI runs the same recipes, so a green `just check` is a green CI.

set shell := ["bash", "-euo", "pipefail", "-c"]

# rustup's cargo must come first: a cargo from Homebrew ignores rust-toolchain.toml.
export PATH := env("HOME") + "/.cargo/bin:" + env("PATH")

# What test code may do and production code may not.
test_allowances := "-A clippy::unwrap_used -A clippy::expect_used -A clippy::panic -A clippy::indexing_slicing \
  -A clippy::arithmetic_side_effects -A clippy::unwrap_in_result -A clippy::missing_panics_doc \
  -A clippy::panic_in_result_fn -A clippy::string_slice -A clippy::get_unwrap -A clippy::too_many_lines \
  -A clippy::use_debug -A clippy::print_stderr -A clippy::print_stdout"

# List the recipes.
default:
    @just --list --unsorted

# Everything a change must pass.
check: fmt-check lint typos arch machete deny docs test window

# Once per machine: the tools at the versions CI uses, and the git hooks.
setup:
    cargo install --locked cargo-nextest@0.9.152
    cargo install --locked cargo-deny@0.22.2
    cargo install --locked cargo-machete@0.10.1
    cargo install --locked cargo-llvm-cov@0.9.2
    cargo install --locked cargo-mutants@27.1.0
    cargo install --locked typos-cli@1.53.0
    cargo install --locked taplo-cli@0.10.0
    cargo install --locked tauri-cli@2.13.0
    npm ci --no-audit --no-fund
    git config core.hooksPath .githooks
    @command -v gitleaks >/dev/null || echo "install gitleaks 8.30.1 too: the pre-commit hook needs it"

# Format all code.
fmt:
    cargo fmt --all
    taplo fmt
    npx --no-install biome check --write .

# Fail if something is not formatted.
fmt-check:
    cargo fmt --all --check
    taplo fmt --check

# Clippy: production code with every rule, then tests with the test allowances.
lint:
    cargo clippy --workspace --lib --bins --locked
    cargo clippy --workspace --all-targets --locked -- {{ test_allowances }}

# What Clippy cannot see: the arrows between modules, headers, file length, links, dependency comments.
arch:
    cargo xtask check

# The window: style, mistakes, and the tests of its logic. It needs node 22 or newer.
window:
    npx --no-install biome ci --error-on-warnings .
    node --test 'tests/window/*.test.js'

# Secrets in the working tree.
secrets:
    gitleaks dir --redact --no-banner .

# Spelling.
typos:
    typos

# Unused dependencies.
machete:
    cargo machete

# Vulnerable, abandoned, unlicensed or unexpected dependencies.
deny:
    cargo deny --locked check --hide-inclusion-graph

# Documentation builds and its links work.
docs:
    cargo doc --workspace --no-deps --locked --document-private-items

# All tests; `just test cancel` runs those with "cancel" in the name.
test *filter:
    cargo nextest run --workspace --locked {{ filter }}

# Line coverage; fails under the floor.
coverage:
    cargo llvm-cov nextest --workspace --locked --fail-under-lines 60

# Breaks the code in small ways and checks that a test notices. Slow.
mutants:
    CARGO_BUILD_WARNINGS=warn cargo mutants --package cicero --test-tool nextest

# Asks the real agent of the bundled settings one question. It spends a little of your plan.
live instruction source="":
    cargo run --quiet --locked --example ask -- "{{ instruction }}" "{{ source }}"

# Makes the pictures of the README again: the posters, the recording and the screenshots. It needs Google
# Chrome and ffmpeg.
demo:
    python3 docs/demo/posters.py
    node docs/demo/record.js

# Starts Cicero from the sources.
run:
    cargo run --locked

# The application and its disk image, in target/release/bundle.
bundle:
    cargo tauri build --ci -- --locked

# Builds the disk image, installs Cicero from it, and starts it now and at every login.
install: bundle
    version=$(cargo pkgid | sed 's/.*[#@]//'); \
      scripts/install "target/release/bundle/dmg/Cicero_${version}_$(uname -m | sed s/arm64/aarch64/ | sed s/x86_64/x64/).dmg"

# Fix what can be fixed without thinking.
fix:
    cargo clippy --workspace --all-targets --fix --allow-dirty -- {{ test_allowances }}
    just fmt
