# Dependencies

Review of the dependencies according to NFR-11 and NFR-15 of the specification. It covers the crates proposed in NFR-04 and, where one fails, alternatives.

Review date: **2026-12-04** (Q-22). Sources: crates.io API (version, license, downloads, releases), GitHub API (stars, archived, last push), RustSec Advisory Database.

## Criteria (NFR-11, as of the review date)

| Criterion | Threshold on the review date |
|---|---|
| Last commit ≤ 6 months | from 2026-06-04 |
| Last release ≤ 12 months | from 2025-12-04 |
| At least 2 releases in 24 months | from 2024-12-04 |
| Adoption | ≥ 100 stars or ≥ 100,000 downloads |
| Security | no open RustSec advisory, including transitive dependencies |
| MSRV | ≤ Rust version of Fedora 45: **1.100.0** |

Not checked automatically: whether issues/PRs are handled, quality of documentation, tests and CI, and the full tree of transitive dependencies. `cargo deny` checks these points in CI once the workspace exists (M1).

## Result

Legend: ✓ met, ✗ not met, ⚠ met, but narrowly or with a caveat.

| Crate | Purpose | Version | License | Stars | Downloads | Last release | Releases 24 mo. | Last push | MSRV | Result |
|---|---|---|---|---|---|---|---|---|---|---|
| `clap` | CLI parsing | 4.6.10 | MIT OR Apache-2.0 | 16,990 | 1.42 bn | 2026-11-24 | 50 | 2026-12-01 | 1.85 | ✓ |
| `clap_mangen` | Man page | 0.3.4 | MIT OR Apache-2.0 | 16,990 | 21.0 M | 2026-11-16 | 14 | 2026-12-01 | 1.85 | ✓ |
| `clap_complete` | Shell completion (FR-EXT-12; review 2026-12-29) | 4.6.12 | MIT OR Apache-2.0 | 17,084 (`clap-rs/clap`) | 166 M | 2026-11-16 | 40 | 2026-12-27 | 1.85 | ✓; the feature `unstable-dynamic` has no stability promise, so the version is fixed, ADR 0025. New transitive crate: `is_executable` 1.0.6 (MIT OR Apache-2.0, 47.3 M downloads, 2 releases in 24 months, last 2026-06-15) |
| `rusb` | USB | 0.9.4 | MIT | 500 | 10.7 M | 2024-04-27 | 0 | 2025-12-29 | – | ✗ release, releases, commit |
| `nusb` | USB (alternative) | 0.2.9 | Apache-2.0 OR MIT | 552 | 2.6 M | 2026-10-24 | 14 | 2026-11-15 | 1.85 | ✓ |
| `bluer` | Bluetooth RFCOMM | 0.17.4 | BSD-2-Clause | 455 | 4.1 M | 2025-06-06 | 1 | 2026-08-17 | 1.75 | ✗ release, releases |
| `tokio` | Async runtime for `bluer` (M5) | 1.54.1 | MIT | 33,923 | 1.29 bn | 2026-10-21 | 40 | 2026-12-04 | 1.85 | ✓ |
| `shlex` | Split `lp` options | 2.0.1 | MIT OR Apache-2.0 | 161 | 1.21 bn | 2026-05-17 | 2 | 2026-06-12 | 1.46 | ⚠ commit borderline (exceeds the threshold from 2026-12-12) |
| `opener` | Open preview | 0.9.0 | MIT OR Apache-2.0 | 75 | 47.7 M | 2026-09-29 | 7 | 2026-11-01 | 1.77 | ✓ |
| `tempfile` | Temporary files | 3.27.0 | MIT OR Apache-2.0 | 1,479 | 1.08 bn | 2026-03-11 | 15 | 2026-12-04 | 1.63 | ✓ |
| `image` | Read/write PNG, scale, dither (FR-EXT-11) | 0.25.10 | MIT OR Apache-2.0 | 5,929 | 278 M | 2026-03-10 | 4 | 2026-11-11 | 1.88 | ✓ |
| `fontconfig` | Find fonts (Linux only) | 0.11.0 | MIT | 26 | 0.54 M | 2026-06-17 | 5 | 2026-11-26 | 1.77 | ✓ (adoption via downloads) |
| `font-kit` | Find fonts | 0.14.3 | MIT OR Apache-2.0 | 847 | 19.1 M | 2025-05-26 | 1 | 2026-11-01 | 1.77 | ✗ release, releases |
| `fontdb` | Find fonts | 0.24.0 | MIT | 182 | 53.2 M | 2026-07-29 | 1 | 2026-07-29 | 1.71 | ✗ releases; no fontconfig patterns |
| `ab_glyph` | Render glyphs | 0.2.32 | Apache-2.0 | 455 | 59.3 M | 2025-09-28 | 3 | 2026-11-23 | – | ✗ release; depends on `ttf-parser` |
| `fontdue` | Render glyphs | 0.9.5 | MIT OR Apache-2.0 OR Zlib | 1,723 | 16.5 M | 2026-10-19 | 3 | 2026-10-19 | – | ✗ depends on `ttf-parser` |
| `swash` | Render glyphs (alternative) | 0.2.11 | Apache-2.0 OR MIT | 887 | 25.6 M | 2026-12-14 | 12 | 2026-11-13 | – | ✓ (uses `skrifa`, see below) |
| `skrifa` | Outlines and hinting of glyphs (M9.10, FR-TXT-06; review 2026-12-12, version 0.50 2026-12-19) | 0.50.0 | MIT OR Apache-2.0 | 863 (`googlefonts/fontations`) | 78.6 M | 2026-11-10 | 43 | 2026-12-12 | 1.85 | ✓; kept at the version `swash` uses (0.50 with `swash` 0.2.11; no second `skrifa` in the build), ADR 0017 |
| `flate2` | Embedded fonts, compressed at build time (M13.2, FR-PLT-03; review 2026-12-28) | 1.1.11 (1.2.0 is out since 2026-12-27) | MIT OR Apache-2.0 | 1,142 (`rust-lang/flate2-rs`) | 1,036 M | 2026-12-27 | 12 or more | 2026-12-27 | 1.67 | ✓; pure Rust with `miniz_oxide`, already in the build through `png`, ADR 0021 |
| `unicode-bidi` | Order of text from right to left (FR-EXT-18; review 2026-12-30) | 0.3.18 | MIT OR Apache-2.0 | 87 (`servo/unicode-bidi`) | 676 M | 2024-12-16 | 0 | 2026-09-15 | 1.47 | ⚠ release too old; exception, ADR 0026 |
| `cosmic-text` | Text layout and shaping | 0.19.0 | MIT OR Apache-2.0 | 2,200 | 14.3 M | 2026-04-22 | 15 | 2026-10-27 | 1.89 | ⚠ met, but many transitive dependencies |
| `comrak` | Markdown | 1.3.0 | BSD-2-Clause | 1,761 | 11.4 M | 2026-12-03 | 37 | 2026-12-04 | 1.89 | ✓ criteria met, but not used: own parser (Q-48) |
| `toml` | Configuration file | 1.2.3 | MIT OR Apache-2.0 | 1,094 | 1.24 bn | 2026-11-25 | 38 | 2026-12-01 | 1.85 | ✓ |
| `serde` | Deserialization | 1.0.229 | MIT OR Apache-2.0 | 11,107 | 1.84 bn | 2026-07-18 | 14 | 2026-11-24 | 1.56 | ✓ |
| `etcetera` | Configuration directory | 0.11.0 | MIT OR Apache-2.0 | 155 | 156 M | 2025-10-28 | 3 | 2026-11-14 | 1.87 | ✓ |
| `directories` | Configuration directory | 6.0.0 | MIT OR Apache-2.0 | 836 | 87.4 M | 2025-01-12 | 1 | 2025-01-12 | – | ✗ repository archived |
| `thiserror` | Error types | 2.0.21 | MIT OR Apache-2.0 | 5,711 | 2.02 bn | 2026-09-23 | 17 | 2026-11-23 | 1.77 | ✓ |
| `bitflags` | Device flags (NFR-05) | 2.13.2 | MIT OR Apache-2.0 | 1,276 | 2.45 bn | 2026-09-10 | 14 | 2026-10-17 | 1.56 | ✓ |
| `serde_json` | Architecture test reads `cargo metadata` (NFR-12, test only) | 1.0.154 | MIT OR Apache-2.0 | 5,758 | 1.75 bn | 2026-10-11 | 21 | 2026-11-16 | 1.71 | ✓ |
| `anyhow` | Errors in the binary | 1.0.105 | MIT OR Apache-2.0 | 6,806 | 1.26 bn | 2026-11-23 | 11 | 2026-11-23 | 1.68 | ✓ (RUSTSEC-2026-0190 fixed from 1.0.103) |
| `log` | Logging | 0.4.35 | MIT OR Apache-2.0 | 2,567 | 1.66 bn | 2026-10-30 | 11 | 2026-11-30 | 1.71 | ✓ |
| `env_logger` | Log output | 0.11.12 | MIT OR Apache-2.0 | 1,064 | 655 M | 2026-11-20 | 7 | 2026-12-01 | 1.85 | ✓ |
| `tracing` | Logging (alternative to `log`) | 0.1.44 | MIT | 7,103 | 1.14 bn | 2025-12-18 | 2 | 2026-11-12 | 1.65 | ⚠ release borderline (exceeds the threshold from 2026-12-18) |
| `vergen` | Version from Git | 10.1.0 | MIT OR Apache-2.0 | 478 | 61.6 M | 2026-11-25 | 17 | 2026-11-29 | 1.96 | ✓ |
| `assert_cmd` | CLI tests | 2.2.2 | MIT OR Apache-2.0 | 563 | 104 M | 2026-05-11 | 8 | 2026-12-01 | 1.85 | ✓ |
| `predicates` | CLI tests | 3.1.4 | MIT OR Apache-2.0 | 213 | 271 M | 2026-02-11 | 2 | 2026-12-01 | 1.74 | ✓ |
| `insta` | Snapshots | 1.49.0 | Apache-2.0 | 2,997 | 142 M | 2026-10-03 | 21 | 2026-11-28 | 1.66 | ✓ |
| `proptest` | Property tests | 1.12.0 | MIT OR Apache-2.0 | 2,310 | 272 M | 2026-10-10 | 7 | 2026-10-10 | 1.88 | ✓ |
| `serialport` | Serial port (chapter 18) | 4.10.1 | MPL-2.0 | 764 | 22.6 M | 2026-09-08 | 5 | 2026-11-23 | 1.59 | ✓ (chapter 18; rejected at M7 for duplicate crates, ADR 0012; used since 2026-12-04, ADR 0014) |

All licenses are OSI-approved and compatible with GPL-3.0. All crates come from crates.io.

### Advisories

| Crate | Advisory | Status |
|---|---|---|
| `ttf-parser` (transitive via `ab_glyph`/`owned_ttf_parser` and `fontdue`) | RUSTSEC-2026-0192 "unmaintained" | open, no patched version |
| `anyhow` | RUSTSEC-2026-0190 (unsound) | fixed from 1.0.103 |
| `rusb` | RUSTSEC-2020-0098 (unsound) | fixed from 0.7.0 |
| `comrak` | RUSTSEC-2021-0026, RUSTSEC-2021-0063 | fixed in old versions |
| `image` | RUSTSEC-2019-0014, RUSTSEC-2020-0073 | fixed in old versions |
| `shlex` | RUSTSEC-2024-0006 | fixed from 1.3.0 |
| `tracing` | RUSTSEC-2023-0078 | fixed from 0.1.40 |
| `directories` | RUSTSEC-2020-0054 | withdrawn |

## Failed crates and decisions (Q-46)

The decisions are recorded in ADRs.

| Crate | Problem | Decision |
|---|---|---|
| `rusb` | No release since 2024-04, last commit 2025-12 | **Decided**: replaced by **`nusb`** (pure Rust without libusb, actively maintained). To verify in the ADR: detaching the kernel driver, bulk transfers with timeout, enumeration by VID/PID (FR-USB-01). |
| `bluer` | Last release 2025-06, only 1 release in 24 months; commits and issues continue | **Decided**: exception via ADR (official binding of the BlueZ project, no equivalent alternative for RFCOMM without `unsafe` or own D-Bus code). Re-check at every milestone. Re-checked at M5 (2026-12-04): still 0.17.4, last push 2026-08-17, no advisory; exception stays. |
| `ab_glyph`, `fontdue` | Depend on `ttf-parser`, which is reported as unmaintained | **Decided**: replaced by **`swash`** (uses `skrifa` from Google fontations). Rendering without antialiasing by applying a threshold to the grayscale mask; verify in the ADR with a golden image. |
| `font-kit`, `fontdb` | Too few releases | **Decided**: replaced by **`fontique`**, see below |
| `directories` | Repository archived | **Decided**: **`etcetera`** |

## Platform-independent font lookup (re-evaluation 2026-12-04)

Goal: the same syntax for `--font` on Linux, Windows and macOS (chapter 18). The program parses styles such as `:bold` itself (FR-TXT-03); the library only has to list the families of the system fonts and return the matching face for a family, weight and slant.

| Crate | Platforms | Version | License | Stars | Downloads | Last release | Releases 24 mo. | MSRV | NFR-11 | Remark |
|---|---|---|---|---|---|---|---|---|---|---|
| **`fontique`** (linebender/parley) | Linux (fontconfig), Windows (DirectWrite), macOS (Core Text), Android | 0.14.0 | Apache-2.0 OR MIT | 854 | 8.5 M | 2026-12-02 | 13 | 1.96 | ✓ | Uses the system font lookup, so the same fonts as other programs. Query by family and attributes (weight, slant, width) following CSS rules. Parser `read-fonts` from Google fontations. On Linux fontconfig optionally via `dlopen`. |
| `fontdb` | Linux (reads fontconfig configuration files itself), Windows, macOS: fixed directories | 0.24.0 | MIT | 182 | 53.2 M | 2026-07-29 | 1 | 1.71 | ✗ releases | Pure Rust. Query by family, weight, slant, width. Finds only fonts in known directories, without fontconfig aliases and rules. Only with an ADR exception. |
| `font-kit` | Linux (fontconfig), Windows, macOS | 0.14.3 | MIT OR Apache-2.0 | 847 | 19.1 M | 2025-05-26 | 1 | 1.77 | ✗ release, releases | Many C dependencies (FreeType, fontconfig). Rejected. |
| `fontconfig` (yeslogic) | Linux/Unix only | 0.11.0 | MIT | 26 | 0.54 M | 2026-06-17 | 5 | 1.77 | ✓ | Not platform-independent. Rejected. |
| `font-enumeration` | Linux, Windows, macOS | 0.9.0 | MIT OR Apache-2.0 | – | 0.08 M | 2024-07-26 | 0 | – | ✗ | Rejected. |

**Decided: `fontique`** (Q-46). It is the only crate that meets the criteria and uses the system font lookup on all three platforms.

For the ADR:
- Implement family matching ignoring spaces and case (FR-TXT-03) on top of `fontique`'s own list of family names.
- Duplicate version of `read-fonts`: resolved on 2026-12-19. `swash` 0.2.10 required `skrifa` ≤ 0.44 and thus an older `read-fonts` than `fontique` 0.14 (^0.47), allowed by an exception in `deny.toml`. `swash` 0.2.11 uses `skrifa` 0.50 with `read-fonts` 0.47, so the exception is removed.
- MSRV 1.96 is below the Rust version of Fedora 45 (1.100).

## Runtime dependencies (NFR-15)

Native libraries and programs the chosen crates bring in on Linux. Based on the crates' documentation and feature sets; to be verified with `cargo tree` and `readelf -d` once the workspace exists (M1).

| Crate | Native dependency | Handling |
|---|---|---|
| `bluer` | With feature `rfcomm` only: none (RFCOMM sockets via `libc`; the D-Bus part is feature `bluetoothd`, not used). At runtime the BlueZ daemon for the pairing | Checked at M5 with `cargo tree` and `readelf -d`: no `libdbus-1`; build needs no `dbus-devel`. |
| `fontique` | `libfontconfig` | Load via `dlopen`, do not link. Missing library: warning according to FR-TXT-03. |
| `serialport` (chapter 18) | `libudev` via the default feature `libudev` | `default-features = false`; only on Windows and macOS anyway (ADR 0014). |
| `vergen` | Depends on the backend: `vergen-git2` links libgit2, `vergen-gitcl` calls `git`, `vergen-gix` is pure Rust | Build time only; do not use `vergen-git2`. |
| `opener` | Calls `xdg-open` at runtime; optional feature `reveal` pulls in D-Bus | Do not enable `reveal`. |
| `lp` output (FR-LP) | Program `lp` from CUPS | Only needed for `-L`. |

Pure Rust, no native libraries: `nusb` (talks to usbfs directly, no libusb), `swash`, `image` (PNG feature only), `clap`, `toml`, `serde`, `etcetera`, `tempfile`, `thiserror`, `anyhow`, `log`, `env_logger`, `shlex` and the test crates.

## Further observations

Borderline, watch at the next review:
- `shlex`: last commit 2026-06-12; without a new commit the threshold is exceeded from 2026-12-12. Replacement hardly necessary: the functionality is small and stable; otherwise an exception via ADR.
- `tracing`: last release 2025-12-18; without a new release the threshold is exceeded from 2026-12-18. Since NFR-03 specifies `log` + `env_logger`, `tracing` is not needed (no two crates for the same purpose, NFR-11).
- `cosmic-text`: meets the criteria, but brings many transitive dependencies. Not needed: `swash` already shapes the lines (kerning, ligatures; FR-TXT-06). It would only add mixed scripts and font fallback.

## Detection in CI (`cargo deny`)

Tested on 2026-12-04 with `cargo-deny` 0.22.3 on a test project with `ab_glyph` and `rusb`:

| Check | `ttf-parser` (transitive, unmaintained) | `rusb` (outdated, no advisory) |
|---|---|---|
| `cargo build` | no report | no report |
| `cargo deny check advisories` without `deny.toml` | not reported ("advisories ok") | not reported |
| with `unmaintained = "all"` in `deny.toml` | **error** RUSTSEC-2026-0192, exit 1 | not reported |

Conclusions (adopted in NFR-11):
- `deny.toml` sets `unmaintained = "all"`, `unsound = "all"` and `yanked = "deny"`.
- CI checks on every push and daily on a schedule, because new advisories appear without code changes.
- Crates without an advisory are only found by the regular review according to NFR-11 (this document).

## In use (status M8.5, 2026-12-04)

Direct dependencies in `Cargo.lock` after milestone M8.5. Review on 2026-12-04 after M8.5: `serialport` replaces the own serial port code (ADR 0014, Q-89); `nix` is only a dev dependency now. Review at M8.4 (2026-12-04): new are `qrcode` (exception from NFR-11 for the number of releases, ADR 0013) and the dev dependency `rqrr`. Review at M7 (2026-12-04): new are `windows-sys` and `nix` (ADR 0012, below); `serialport` was rejected. Review at M6 (2026-12-04): `bluer` still 0.17.4 (last release 2025-06-06, last push 2026-08-17, no advisory), the exception of ADR 0006 stays; `shlex` 2.0.1 without a newer commit, the commit threshold is exceeded from 2026-12-12 (see above).

| Crate | Version | Used in | Kind |
|---|---|---|---|
| `clap` | 4.6.10 | `pt-print` | normal (`std`, `help`, `usage`, `error-context`; no derive, no colour) |
| `clap_complete` | 4.6.12 | `pt-print` | normal (`unstable-dynamic`; no default features; shell completion, FR-EXT-12, ADR 0025); fixed version |
| `image` | 0.25.10 | `pt-print-render` | normal (PNG only) |
| `png` | 0.18.1 | `pt-print-render` | normal (1-bit palette PNG with `pHYs`; already in the build via `image`, ADR 0011) |
| `swash` | 0.2.11 | `pt-print-render` | normal (`std`, `scale`, `render`); shaping; its `zeno` rasterizes text (FR-TXT-06) and reads SVG path data (FR-EXT-06) |
| `skrifa` | 0.50.0 | `pt-print-render` | normal (`std`; outlines and hinting of text, M9.10, FR-TXT-06, ADR 0017); already in the build through `swash`, kept at its version |
| `unicode-bidi` | 0.3.18 | `pt-print-render` | normal (`std`, `hardcoded-data`; order of text from right to left, FR-EXT-18). Last release 2024-12-16: exception from NFR-11, ADR 0026 |
| `fontique` | 0.14.0 | `pt-print-render` | normal (`system`, `fontconfig-dlopen`) |
| `flate2` | 1.2.0 | `pt-print-render` | normal, build (`rust_backend`; compressed embedded fonts, FR-PLT-03, ADR 0021); already in the build through `png` |
| `ratex-parser` | 0.1.16 | `pt-print-render` | normal (parses LaTeX formulas, FR-TEX; no default features, so without `mhchem`). MIT, RaTeX: 1,629 stars, 24 releases since 2026-03-12, last 2026-11-16; review 2026-12-20 ✓, ADR 0019 |
| `ratex-layout` | 0.1.16 | `pt-print-render` | normal (layout of formulas; no default features). As `ratex-parser`; 745,129 downloads |
| `ratex-types` | 0.1.16 | `pt-print-render` | normal (display list of `ratex-layout`). As `ratex-parser` |
| `ratex-katex-fonts` | 0.1.16 | `pt-print-render` | normal (the KaTeX fonts, embedded, FR-TEX-03). As `ratex-parser`; the fonts are OFL-1.1, license shipped as `tests/fonts/LICENSE-KaTeX.txt` |
| `qrcode` | 0.15.0 | `pt-print-render` | normal (QR codes, FR-QR-01; no default features). MIT OR Apache-2.0, 565 stars, 29.4 M downloads, last release 2026-11-19, but only 1 release in 24 months: exception, ADR 0013 |
| `bitflags` | 2.13.3 | `pt-print-protocol` | normal |
| `nusb` | 0.2.11 | `pt-print-transport` | normal (ADR 0007) |
| `bluer` | 0.17.4 | `pt-print-transport` | normal, Linux only, feature `bluetooth` (only `rfcomm`, ADR 0006) |
| `tokio` | 1.55.1 | `pt-print-transport` | normal, Linux only, feature `bluetooth` (`rt`, `time`, `io-util`; runtime for `bluer`) |
| `windows-sys` | 0.61.2 | `pt-print-transport` | normal, Windows only (`usbprint`, the only `unsafe` module; ADR 0012). Microsoft, last release 0.101.0 on 2026-11-30, > 2 billion downloads; 0.61 because `etcetera`, `opener`, `normpath` and `tempfile` use it in the Windows build (no further duplicate; `nusb` 0.2.10 allows 0.101 but is not a dependency on Windows). Upgrade when these crates have followed (review 2026-12-24) |
| `serialport` | 4.10.1 | `pt-print-transport` | normal, Windows and macOS only, feature `bluetooth`, no default features (serial ports of paired printers, FR-PLT-02, ADR 0014); dev on Unix (tests with a pseudo terminal). MPL-2.0, 765 stars, 22.6 M downloads, 6 releases in 24 months |
| `nix` | 0.29.0 | `pt-print-transport` | normal, Linux only (`fs`: `access(2)` on the USB device node for `--list-connected-usb -v`, which counts groups and the ACLs of `uaccess`, FR-EXT-19; owner's decision 2026-12-30); dev, Unix (`term`: `openpty` for the tests of `serial.rs`). 0.29 because `bluer` uses it (no duplicate) |
| `toml` | 1.2.3 | `pt-print-core` | normal (`std`, `parse`, `serde`; no default features; ADR 0009) |
| `shlex` | 2.0.1 | `pt-print-core`; `pt-print` (dev) | normal (`--lp-options`, FR-LP-02); dev: README examples |
| `etcetera` | 0.11.0 | `pt-print` | normal (configuration directory, FR-CFG-01) |
| `opener` | 0.9.0 | `pt-print` | normal (preview with `xdg-open`; no default features, no `reveal`) |
| `tempfile` | 3.27.0 | `pt-print` | normal (temporary PNG for `lp` and the preview) and dev |
| `winresource` | 0.1.34 | `pt-print` | build (VERSIONINFO of `pt-print.exe`, NFR-PLT-02, ADR 0015; no default features, used only for Windows targets). MIT, 127 stars, 10.6 M downloads, 12 releases in 24 months, last 2026-10-12; review 2026-12-05 ✓. Transitive: `version_check` 0.9.5 (build time) |
| `thiserror` | 2.0.27 | library crates | normal |
| `serde_json` | 1.0.158 | `architecture-tests` | dev |
| `assert_cmd` | 2.2.2 | `pt-print` | dev |
| `predicates` | 3.1.4 | `pt-print` | dev |
| `clap_mangen` | 0.3.4 | `pt-print` | dev (man page `man/pt-print.1`, generated by a test) |
| `insta` | 1.49.0 | `pt-print-protocol`, `pt-print` | dev (byte stream snapshots) |
| `rqrr` | 0.11.0 | `pt-print-render` | dev (decodes the QR codes in tests, NFR-BC-01). (MIT OR Apache-2.0) AND ISC, 6.1 M downloads, 6 releases in 24 months, last 2026-09-02 |
| `proptest` | 1.12.0 | `pt-print-protocol`, `pt-print-render`, `pt-print-core` | dev (PackBits, Markdown and placeholder property tests) |

`cargo deny check` passes (advisories, bans, licenses, sources). Exception in `deny.toml`: `png` 0.18.1 (via `image`) depends on `miniz_oxide` 0.8 directly and on 0.9 via `flate2`; the duplicate is upstream and allowed with `skip` (ADR 0011). Also skipped: the duplicates of `serialport` 4.10 on Windows and macOS (`windows-sys` 0.52, `nix` 0.26, `bitflags` 1, `io-kit-sys` 0.4, `mach2` 0.4; ADR 0014), `syn` 2 (build time only; `bytemuck_derive` already uses `syn` 3), `thiserror` 1 (`ratex` 0.1; ADR 0019), and `windows-sys` 0.61 and `windows-link` 0.2 (since 2026-12-22: `rustix` 1.1.7 and `tokio` 1.55 already use 0.101, `mio`, `socket2`, `tempfile` and others not yet; only in `Cargo.lock`, Windows builds contain neither `rustix` nor `tokio`; ADR 0012).

## Rejected candidates

| Crate | Reason |
|---|---|
| `comrak` | Markdown is parsed by own code without a dependency (FR-MD-01, Q-48) |
| `pulldown-cmark` | No `++` (insert); Markdown is own code anyway (Q-48) |
| `embed-resource` | Windows resources; meets NFR-11 (64 M downloads), but six dependencies and a hand-written `.rc` file; `winresource` is enough (ADR 0015) |
| `winres` | Windows resources; unmaintained since 2021, `winresource` is its fork (ADR 0015) |
| `latex-rust` | LaTeX formulas; 8 stars, 67,000 downloads, first release 2026-09: does not meet NFR-11; pins a second `skrifa` (ADR 0019) |
| `pulldown-latex` | LaTeX formulas; archived, output is MathML (ADR 0019) |
| `unicodeit` | LaTeX formulas; replaces commands by Unicode characters only, license LPPL (ADR 0019) |
| `ratex-render` | Depends on `ttf-parser` (RUSTSEC-2026-0192) and returns an antialiased PNG; `pt-print` draws itself (ADR 0019) |
| `directories` | Archived |
| `font-kit` | Releases; C dependencies |
| `fontdb` | Releases; only with an ADR exception, `fontique` preferred |
| `fontconfig` | Not platform-independent |
| `font-enumeration` | Not maintained |
| `ab_glyph`, `fontdue` | Dependency `ttf-parser` unmaintained |
| `rusb` | No longer maintained |
