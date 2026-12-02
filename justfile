# AkinoCAS task runner. Run `just` to list recipes.

set shell := ["bash", "-euo", "pipefail", "-c"]

# List recipes
default:
    @just --list

# Build the whole workspace
build:
    cargo build --workspace

# Type-check everything, including tests
check:
    cargo check --workspace --all-targets

# Run tests: all, or one crate (`just test acas-expr`)
test crate="":
    cargo test {{ if crate == "" { "--workspace" } else { "-p " + crate } }}

# Format all code
fmt:
    cargo fmt --all

# Check formatting without changing files
fmt-check:
    cargo fmt --all -- --check

# Clippy with warnings as errors
lint:
    cargo clippy --workspace --all-targets -- -D warnings

# License, advisory and ban checks (needs cargo-deny and deny.toml)
deny:
    @if ! command -v cargo-deny >/dev/null; then echo "cargo-deny missing: cargo install cargo-deny"; exit 1; fi
    @if [ ! -f deny.toml ]; then echo "deny.toml missing: skipping cargo deny"; exit 0; fi; cargo deny check

# Review insta snapshots (needs cargo-insta)
snap:
    @if ! command -v cargo-insta >/dev/null; then echo "cargo-insta missing: cargo install cargo-insta"; exit 1; fi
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

# Remove build output
clean:
    cargo clean
