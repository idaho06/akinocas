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

# Run only the slow tests (marked #[ignore]): runaway jobs through the worker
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

# Run the tests and accept every changed insta snapshot (review the diff before committing)
snap-accept:
    cargo insta test --workspace --all-features --accept

# Run the app
run:
    cargo run -p acas-app

# Smoke the MCP server: a scripted stdio session against the built server binary
mcp-smoke:
    cargo test --all-features -p acas-mcp --test mcp -- --nocapture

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

# ------------------------------------------------------------------- release

# The workspace version, from Cargo (`akinocas 0.1.0` → `0.1.0`)
app_version := replace_regex(`cargo pkgid -p acas-app`, '^.*[#@]', '')

# Inno Setup 7's compiler; winget installs it per user (`winget install JRSoftware.InnoSetup.7`)
iscc := env_var_or_default("ISCC", env_var_or_default("LOCALAPPDATA", "") + '\Programs\Inno Setup 7\ISCC.exe')

# Regenerate the icon's .ico and the window icon from packaging/icon/akinocas.svg (needs ImageMagick)
icon:
    magick -background none packaging/icon/akinocas.svg -define icon:auto-resize=256,64,48,32,24,16 packaging/windows/akinocas.ico
    magick -background none packaging/icon/akinocas.svg -resize 64x64 -depth 8 rgba:crates/acas-app/assets/icon/akinocas-64.rgba

# Third-party notices of the shipped crates (needs cargo-about: `cargo install cargo-about --locked --features cli`)
notices:
    cargo about generate -c packaging/about.toml -m crates/acas-app/Cargo.toml packaging/about.hbs -o target/THIRD-PARTY-NOTICES.html

# Release build of the app (on Windows with a static C runtime, .cargo/config.toml)
release:
    cargo build --release -p acas-app

# The Windows installer, target/package/akinocas-<version>-setup.exe (Windows; needs Inno Setup 7 and cargo-about)
[windows]
package: release notices
    & "{{iscc}}" /Q "/DAppVersion={{app_version}}" "/DSrc={{justfile_directory()}}" packaging/windows/akinocas.iss

# Remove build output
clean:
    cargo clean
