# Spike S9 — Windows packaging (P9.3a)

- **Date:** 2026-12-08
- **Machine:** the Windows 11 VM (development-workflow §9). Rust 1.100.1, MSVC Build Tools
  2022. The app was built from `0c81283` (the code of `main`; later commits change only docs and
  tools).
- **Code:** `spikes/s9-package/`:
  - `src/main.rs` is a GUI-subsystem exe with a piped worker child;
  - `akinocas.iss` is the Inno Setup script.
- **Result: passed.** The tool is Inno Setup 7 (owner, 2026-12-08), with a static C runtime
  and the GUI subsystem. Recorded in ADR 0031.

## 1. Choosing the tool

| Candidate | Output | What it needs on the VM | Notes |
|---|---|---|---|
| **Inno Setup 7** | setup `.exe` | One installer (winget `JRSoftware.InnoSetup.7`, 7.1.1) | One plain `.iss` script. Per-user install without admin, Start menu entry, file association, uninstaller. |
| WiX v6/v7 | `.msi` | The .NET SDK, then WiX as a dotnet tool | WiX v7.0.0 came out in April 2026, and v6 has security fixes until 2027-02. It found no word on whether `cargo-wix` 0.3.9 supports v4+. |
| cargo-packager | NSIS `.exe` or `.msi` | `cargo install cargo-packager` | Its config lives in `Cargo.toml`. It downloads NSIS or WiX itself at build time. |

The owner chose Inno Setup. It is installed on the VM at
`%LOCALAPPDATA%\Programs\Inno Setup 7\ISCC.exe`, a per-user install by winget.

## 2. The GUI subsystem and the worker

`#![windows_subsystem = "windows"]` stops the console window that opens with the app today.
The worker is the same exe started with `--engine-worker`, with piped stdin and stdout and an
inherited stderr (`acas-engine/src/process.rs`). With no console there is no stderr to inherit,
so the spike tested that case.

| Request | Result (GUI subsystem, PE subsystem field 2) |
|---|---|
| `hello` | `echo hello` comes back over the pipe, exit 0, 23 ms |
| `panic` (the worker panics after writing to stderr) | EOF on stdout, exit 101, 34 ms: no hang, no dialog |

So the attribute can go into `crates/acas-app/src/main.rs` with no change to the worker.

## 3. The C runtime

A default MSVC build imports `vcruntime140.dll` and the `api-ms-win-crt-*` set. A clean
Windows may not have the VC++ redistributable. With `-C target-feature=+crt-static`:

- the spike exe imports only system DLLs;
- `acas-app` (release) builds in 10 m 45 s on the VM, at 39.2 MB, and imports no
  `vcruntime140.dll`;
- the DLLs it names are system ones (`d3d12`, `dxgi`, `user32`, …), plus `dxcompiler.dll` and
  `vulkan-1.dll`. wgpu loads those two at run time only if they are there.

**Decision (P):** build the release with `+crt-static`, set for the
`x86_64-pc-windows-msvc` target in `.cargo/config.toml` or by the release recipe. It needs no
redistributable in the installer.

## 4. The installer

`ISCC /Q /DSrc=… /DExe=… akinocas.iss` builds `akinocas-0.1.0-spike-setup.exe`, 12.1 MB
(lzma2, solid). A silent per-user install (`/VERYSILENT /CURRENTUSER`):

- puts `akinocas.exe`, `LICENSE.txt` and `licenses\{ui-fonts,math-fonts}\…` in
  `%LOCALAPPDATA%\Programs\AkinoCAS`;
- creates the Start menu shortcut;
- registers the `.acas` association under `HKCU\Software\Classes`:
  - an `AkinoCAS.Session` ProgID with `"…\akinocas.exe" "%1"`;
  - the ProgID listed under `.acas\OpenWithProgids`;
- has an uninstaller that removes the folder, the shortcut, the ProgID and the `.acas` value.

`PrivilegesRequired=lowest` with `PrivilegesRequiredOverridesAllowed=dialog` installs per user
by default and lets the user choose all users.

## 5. What P9.3b must add

- **Open a file given on the command line:**
  - `akinocas.exe file.acas` opens it;
  - today `main.rs` reads its arguments only for `--engine-worker`;
  - without this, the association only starts an empty session.
- **Third-party notices** for the Rust dependencies (MIT, Apache-2.0 and others), generated
  into the package. The tool is to be chosen, `cargo-about` for example. The font licences are
  already in the package.
- The kept parts of `akinocas.iss` go to `packaging/windows/`:
  - the version comes from the workspace;
  - an app icon (none yet; the shortcut uses the exe's default).
- `just package`:
  - it runs the release build and then ISCC;
  - one command per line, so it works in both shells;
  - ISCC's path comes from a variable that defaults to the per-user install.
- The owner's check (P9.3c) on a Windows **without** Build Tools or the VC++ redistributable:
  install, start the app, open a `.acas` file by double-clicking it, then uninstall.
