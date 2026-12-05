# AkinoCAS task runner. Run `just` to list recipes.

set shell := ["bash", "-euo", "pipefail", "-c"]
# Windows: plain PowerShell (no Git bash), so the normal PATH and MSVC setup apply
set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-NonInteractive", "-Command"]

# Recipes must run in both shells: keep each line a single command, no shell-specific syntax.

# List recipes
default:
    @just --list

# Build the whole workspace
build:
    cargo build --workspace

# Type-check everything, including tests
check:
    cargo check --workspace --all-targets --all-features

# Run tests: all, or one crate (`just test acas-expr`)
test crate="":
    cargo test --all-features {{ if crate == "" { "--workspace" } else { "-p " + crate } }}

# Run only the slow tests (marked #[ignore]): runaway jobs through the worker (P4.21)
test-slow:
    cargo test --all-features --workspace -- --ignored

# Run one integration test file of a crate (`just test-file acas-symplex simplify`)
test-file crate file:
    cargo test --all-features -p {{ crate }} --test {{ file }}

# Format all code
fmt:
    cargo fmt --all

# Check formatting without changing files
fmt-check:
    cargo fmt --all -- --check

# Clippy with warnings as errors
lint:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

# License, advisory and ban checks (needs cargo-deny: `cargo install cargo-deny --locked`)
deny:
    cargo deny check

# Review insta snapshots (needs cargo-insta: `cargo install cargo-insta --locked`)
snap:
    cargo insta review

# Run the app
run:
    cargo run -p acas-app

# Everything CI runs
ci: fmt-check lint test deny

# Build API docs
doc:
    cargo doc --workspace --no-deps

# Run a spike under spikes/<name> (release build, so timings mean something); extra args go to it
spike name *args:
    cargo run --release --manifest-path spikes/{{ name }}/Cargo.toml -- {{ args }}

# Run a spike's tests (`just spike-test s5-egui-keys`)
spike-test name:
    cargo test --manifest-path spikes/{{ name }}/Cargo.toml

# Build a spike without running it; extra args go to cargo (`just spike-build s3-render --release --timings`)
spike-build name *args:
    cargo build --manifest-path spikes/{{ name }}/Cargo.toml {{ args }}

# Clippy on a spike, warnings as errors
spike-lint name:
    cargo clippy --manifest-path spikes/{{ name }}/Cargo.toml --all-targets -- -D warnings

# Type-check a spike for Windows from Linux (needs `rustup target add x86_64-pc-windows-msvc`)
spike-check-win name:
    cargo check --manifest-path spikes/{{ name }}/Cargo.toml --target x86_64-pc-windows-msvc

# Remove a spike's build output
spike-clean name:
    cargo clean --manifest-path spikes/{{ name }}/Cargo.toml

# Run Derive 3.14 headless on an .MTH file and print its algebra window (`just derive -k "s enter" -s shot.png in.mth`)
[linux]
[positional-arguments]
derive *args:
    tools/derive/derive.sh "$@"

# Remove build output
clean:
    cargo clean
