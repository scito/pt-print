# 0015 Windows VERSIONINFO, icon and manifest with `winresource`

- Status: accepted
- Date: 2026-12-05
- Requirements: NFR-PLT-02, NFR-03, NFR-11, FR-PLT-06

## Context

`pt-print.exe` carries no metadata: Explorer (Properties → Details), the SmartScreen dialog, the Task Manager and inventory tools show no product name, description or version. Windows reads these from the VERSIONINFO resource of the executable. The resource is written as a `.rc` file and compiled by a resource compiler (`rc.exe` of the Windows SDK, GNU `windres` or `llvm-rc`) into an object that the linker includes; Cargo does this in a build script.

Review of the candidates on 2026-12-05 (crates.io and GitHub API):

| Crate | Version | License | Stars | Downloads | Releases in 24 months | Last release | Last push | Dependencies |
|---|---|---|---|---|---|---|---|---|
| `winresource` | 0.1.34 | MIT | 127 | 10.6 M | 12 | 2026-10-12 | 2026-10-12 | `version_check` (`toml` optional) |
| `embed-resource` | 3.0.12 | MIT | 212 | 64.0 M | 12 | 2026-10-06 | 2026-11-21 | `cc`, `memchr`, `rustc_version`, `toml`, `vswhom`, `winreg` |
| `winres` | 0.1.12 | MIT | – | 17.2 M | 0 | 2021-09-28 | – | – |

Both `winresource` and `embed-resource` meet NFR-11. `winres` is unmaintained (`winresource` is its maintained fork).

## Options

1. `winresource`: writes the `.rc` file itself from `Cargo.toml` (numeric FILEVERSION/PRODUCTVERSION from `package.version`) and from strings set in `build.rs`; finds `rc.exe` in the Windows SDK (also on ARM64 hosts), uses `x86_64-w64-mingw32-windres` for the MinGW cross build on Linux and `llvm-rc` for MSVC cross builds.
2. `embed-resource`: compiles a hand-written `.rc` file; more widely used, but six dependencies and a `.rc` file to maintain.
3. Own build script that writes the `.rc` file and calls the resource compiler: rejected (NFR-11 "library before own code"; finding `rc.exe` in the SDK is the hard part).

## Decision

Option 1. `winresource` 0.1 without default features (no `toml`: the values are set in code, not in `[package.metadata]`), as build dependency of `pt-print` only (the architecture test allows it nowhere else). `crates/pt-print/build.rs` compiles the resource only when `CARGO_CFG_TARGET_OS` is `windows`:

| Field | Value |
|---|---|
| FILEVERSION, PRODUCTVERSION (numeric) | `major.minor.patch.0` from `Cargo.toml` |
| `FileVersion` | `Cargo.toml` version, e.g. `0.2.0` |
| `ProductVersion` | `git describe`, the same text as `--version` (NFR-03), e.g. `v0.2.0` |
| `ProductName`, `InternalName` | `pt-print` |
| `FileDescription` | `pt-print – print labels on Brother P-Touch printers` |
| `OriginalFilename` | `pt-print.exe` |
| `LegalCopyright` | `The pt-print contributors, GPL-3.0-only` |

Icon and application manifest (decided by the owner on 2026-12-05):

- Icon `packaging/windows/pt-print.ico` (16–256 px): a long, curved label tape showing "pt-print" in Roboto Bold and a cut mark (up to 32 px only "pt", without cut mark); drawn by `packaging/windows/make_icon.py` (Pillow), so it can be changed and regenerated. Shown by Explorer, the taskbar and the Windows Terminal tab.
- Manifest `packaging/windows/pt-print.manifest`: `asInvoker` (never elevated; also prevents the UAC installer heuristics), `supportedOS` Windows 10/11, `activeCodePage` UTF-8 and `longPathAware`. `pt-print` itself only calls the `W` functions (`CreateFileW`, `SetupDi…W`; Rust's standard library is UTF-16 throughout), so UTF-8 as ANSI code page only affects `A` calls of libraries, where it avoids lossy conversion of non-ASCII paths. Long paths additionally need `LongPathsEnabled` in Windows. The console code page is not changed.

`winresource` writes all three into one `.rc` file.

## Consequences

- A Windows build needs a resource compiler: the Windows SDK with MSVC (GitHub runners have it), `windres` from `mingw64-binutils` for the MinGW cross build (comes with `mingw64-gcc`). Without one the build stops with an error instead of producing an executable without metadata.
- Linux and macOS builds compile `winresource` (small, one dependency) but do not use it.
- The release workflow and the Windows CI check the fields with PowerShell (`(Get-Item pt-print.exe).VersionInfo`).
- The manifest is untested on a device (like USB and Bluetooth on Windows, Q-76); `docs/device-tests.md` lists a check with a path containing non-ASCII characters.
- `version_check` 0.9.5 (transitive, last release 2024-07-25) is a build-time-only dependency; it is watched at the dependency reviews.
