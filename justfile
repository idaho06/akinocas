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

# Run the Wester problems through the MCP server and print the outcome counts
wester:
    cargo test --release --all-features -p acas-app --test wester -- --ignored --nocapture

# The same in a window that stays on each problem for some seconds; close it to end
wester-window $WESTER_WINDOW="3":
    cargo test --release --all-features -p acas-app --test wester -- --ignored --nocapture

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

# Everything to run before tagging a release; then `just appimage` on Linux and `just package-signed` on Windows
release-check: ci doc release

# Build API docs
doc:
    cargo doc --workspace --no-deps

# ------------------------------------------------------------------- release

# The workspace version, from Cargo (`akinocas 1.0.0` → `1.0.0`)
app_version := replace_regex(`cargo pkgid -p acas-app`, '^.*[#@]', '')

# Inno Setup 7's compiler; winget installs it per user (`winget install JRSoftware.InnoSetup.7`)
iscc := env_var_or_default("ISCC", env_var_or_default("LOCALAPPDATA", "") + '\Programs\Inno Setup 7\ISCC.exe')

# Regenerate the icon's .ico, the AppImage icon and the window icon from packaging/icon/akinocas.svg (needs ImageMagick)
icon:
    magick -background none packaging/icon/akinocas.svg -define icon:auto-resize=256,64,48,32,24,16 packaging/windows/akinocas.ico
    magick -background none packaging/icon/akinocas.svg -resize 64x64 -depth 8 rgba:crates/acas-app/assets/icon/akinocas-64.rgba
    magick -background none packaging/icon/akinocas.svg -resize 256x256 -depth 8 packaging/linux/akinocas.png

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

# The same installer, signed (Windows; also needs the Windows SDK's signtool and ACAS_SIGN_THUMBPRINT)
[windows]
package-signed: sign-check release notices
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File packaging/windows/sign.ps1 -Version "{{app_version}}" -Iscc "{{iscc}}"

# Fail early when the signing certificate or signtool is missing
[windows]
sign-check:
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File packaging/windows/sign.ps1 -CheckOnly

# The Linux AppImage, target/package/akinocas-<version>-x86_64.AppImage (Linux; needs Docker and cargo-about; builds on Debian 11 so it runs on older distributions)
[linux]
appimage: notices
    docker run --rm -v "{{justfile_directory()}}:/src" -v akinocas-cargo:/usr/local/cargo/registry -v akinocas-rustup:/usr/local/rustup -e VERSION={{app_version}} -e HOST_UID=$(id -u) -e HOST_GID=$(id -g) -w /src rust:1-bullseye packaging/linux/appimage.sh

# The MCP bundle and server.json in target/package (Linux; needs both platforms' release binaries, Node (npx) and cargo-about)
[linux]
mcpb: notices
    VERSION={{app_version}} packaging/mcpb/build.sh

# Remove build output
clean:
    cargo clean
