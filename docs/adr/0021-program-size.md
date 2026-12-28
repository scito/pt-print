# 0021 Program size: release profile for size, embedded fonts compressed

- Status: accepted
- Date: 2026-12-28
- Requirements: NFR-15, FR-PLT-03, NFR-11, Q-189

## Context

The release program for Linux x86_64 had 9.80 MB: Cargo's default release profile, with symbols, and eight font files (Roboto and Roboto Mono, 1.98 MB) embedded as they are. The fonts are only needed if they are not installed, and then usually only one or two of them.

Measured on Linux x86_64 with fonts not compressed:

| Release profile | Size |
|---|---|
| default | 9.80 MB |
| `strip` | 8.36 MB |
| and `lto`, `codegen-units = 1` | 7.34 MB |
| and `panic = "abort"` | 7.10 MB |
| and `opt-level = "s"` | 6.29 MB |
| `opt-level = "z"` instead of `"s"` | 6.08 MB, slower |

## Options

For the fonts:

1. Leave them uncompressed.
2. `flate2`: pure Rust, already in the build through `png`.
3. A stronger compression (zstd, brotli, xz): a new dependency, which adds code of its own to the program.
4. Compressed files in the repository instead of a build script: a second copy of the files in `tests/fonts` that can get out of step.

## Decision

- The profile with `strip`, `lto`, `codegen-units = 1`, `panic = "abort"` and `opt-level = "s"`, in the `Cargo.toml` of the workspace, so for all platforms.
- Option 2: `crates/pt-print-render/build.rs` compresses the files of `tests/fonts` with `flate2` into `OUT_DIR`. `src/embedded.rs` includes them, chooses the face by family, weight and slant, and decompresses only this one. A test compares the choice and the bytes with those of the installed files.

## Consequences

- Linux x86_64: 5.50 MB instead of 9.80 MB. Windows x86_64 (MinGW): 5.07 MB. Windows (MSVC) and macOS use the same profile, but were not measured.
- Two short labels, one regular and one bold, had the same PNG with the old and the new program. A run takes about as long as before (75 instead of 73 ms with an embedded font).
- A release build takes longer because of LTO, and a crash of the release program has no function names in its backtrace. Development builds are not affected.
- `panic = "abort"` skips destructors after a panic. No code relies on them: the operating system closes the handles, and `catch_unwind` is not used.
- The RPM is built with the flags of Fedora, which replace `opt-level` and `strip` (`rpmbuild` strips the program itself). With these flags the program has 6.23 MB.
