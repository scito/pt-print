# 0020 Windows: C runtime linked statically

- Status: accepted
- Date: 2026-12-20
- Requirements: NFR-15, FR-PLT-06, Q-158

## Context

On the owner's Windows PC `pt-print.exe` of the release v0.2.3 ends without any output with `-1073741515` (`0xC0000135`, "DLL not found"). Rust links the C runtime dynamically for the MSVC targets, so the program imports `VCRUNTIME140.dll`. This DLL belongs to the Visual C++ Redistributable, not to Windows. Both ZIPs (x86_64 and ARM64) are affected. CI did not notice it: its Windows runners have Visual Studio and with it the DLL. The MinGW cross build does not import it.

## Options

1. Link the C runtime statically (`-C target-feature=+crt-static`).
2. Document the Visual C++ Redistributable as a requirement: who misses it gets a program that ends without a message.
3. Ship `VCRUNTIME140.dll` in the ZIP: a second file that must stay next to the program, under Microsoft's redistribution terms; does not help `cargo install`.
4. Build the release with MinGW: another toolchain, ARM64 not covered.

## Decision

Option 1, set in `.cargo/config.toml` for all MSVC targets, so that the release workflow, `scripts/build-windows.ps1` and `cargo install --path` in the repository build the same program.

`scripts/check-runtime-deps.sh` also checks the DLL imports of an `.exe` against an allowlist of DLLs that come with Windows. It runs in CI and in the release workflow on x86_64 and ARM64.

## Consequences

- `pt-print.exe` runs on Windows 11 without further installation and is slightly larger. Confirmed by the owner with v0.2.4 on 2026-12-20.
- Security fixes of the C runtime reach users with a new release of `pt-print`, not through Windows Update.
- The environment variable `RUSTFLAGS` replaces the flags of `.cargo/config.toml`. CI sets it (`-D warnings`), so the step that builds the checked program unsets it; the release workflow must not set it.
- `cargo install` from outside the repository (`--git`) does not read the file and links dynamically; machines with the MSVC toolchain usually have the DLL.
