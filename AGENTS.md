# AGENTS.md

Instructions for AI agents working in this repository. Maintained according to NFR-08 of the specification: whenever commands, structure, conventions or rules change, update this file in the same commit/PR.

## Project

`pt-print` prints labels on Brother P-Touch printers via USB, Bluetooth (RFCOMM) or `lp` (CUPS), or writes them as PNG. It is a Rust reimplementation of `ptouch-print` (C) and `pt-p710bt-label-maker` (Python). The command line of `ptouch-print` is kept.

**Status:** Milestones M1–M6 are implemented (2026-12-04): workspace with the layer crates, architecture test, test infrastructure, command line with all version 1 checks, CI, docs skeleton; rendering of text, images and marks and PNG output with `-w`; protocol layer (reference profile PT-P710BT/PT-P750W, device-flag profile), USB transport, printing, `--cut`, `--info`; Markdown (`-m`) with an own inline parser; Bluetooth RFCOMM (`-B`, `bluer`, Linux); configuration file, `lp` (`-L`), preview (`-P`), man page, udev rule. M7 (CLI on Windows and macOS) is implemented (2026-12-04); USB and Bluetooth on Windows (x86_64) and macOS are tested on a device (2026-12-20, Q-75, Q-76); CI runs on GitHub and passes on Linux, Windows and macOS (Q-77, 2026-12-19); M8 (M8.1 `-N auto`, M8.2 simplified Markdown, M8.3 `--quiet`, M8.4 QR codes, M8.5 images as positional arguments) is implemented (2026-12-05); M9 (new functions of `ptouch-print` and the Brother references, sub-steps M9.1–M9.12) is implemented: M9.1 maximum label length, M9.2 `--feed`, M9.3 `--mirror`, M9.4 `--cut-every`, M9.5 `--compress`, M9.6 `--halfcut`, M9.7 `--usb-serial`/`--list-connected` and M9.8 `--high-resolution`, 2026-12-05; M9.10 text rasterization like `ptouch-print` with `skrifa` and `--text-threshold`, 2026-12-12; M9.11 font sizes with decimals, automatic size to 0.1 pt, 2026-12-12, Q-129; M9.9 reference models wait after `--chain` too, 2026-12-19, Q-118, ADR 0018; M9.12 `--compensate-cut`, 2026-12-19, Q-150; M10 (Linux packages: tarball, RPM in COPR, `.deb`, each x86_64 and aarch64, FR-INS-05) is implemented (2026-12-06); M11 (text layout, Q-136): M11.1 no limit of 4 lines is implemented (2026-12-12); M11.2 `--valign`, `--line-distribution`, `--line-spacing`, `--line-gap` is implemented (2026-12-13, Q-138); M11.3 `--vbox` is implemented (2026-12-13, Q-139; `--measure-extra`, Q-141); M11.4 `-f`/`--force` is implemented (2026-12-13, FR-CLI-14); M11.5 `--vmargin` and `--margin` with two values are implemented (2026-12-13, FR-OUT-06, Q-142; `--vmargin` always counts from the edge of the tape, 2026-12-22, Q-167); M11.6 `--tight-lines` is implemented (2026-12-13, Q-143); M11.7 `--max-length`, `--max-font-size`, `--min-font-size` is implemented (2026-12-13, Q-144); M11.8 `--fixed-length` is implemented (2026-12-13, Q-145); M11.9 `-W` is implemented (2026-12-13, Q-146); M11.10 `-r`, `--rotate-repeat`, `--angle` is implemented (2026-12-13, Q-147); M11.11 `-F`, `--cable-diameter`, `--fold-marks` is implemented (2026-12-13, Q-148). M12 (graphic elements, Q-152): M12.1 `--vline` (FR-MRK-04), M12.2 `--invert` (FR-OUT-07, Q-153), M12.3 `--full-width` (FR-OUT-08, Q-154) and M12.4 `--vertical`, `--column-gap` (FR-LAY-09, Q-155) are implemented (2026-12-19). M12.5 `--latex` (LaTeX formulas, FR-TEX, with RaTeX, Q-156, Q-157, ADR 0019) is implemented (2026-12-20). M12.6 `--draw-svg-path`, `--draw-viewbox`, `--draw-stroke`, `--draw-fill` (drawings from SVG path data, FR-EXT-06, Q-172, Q-173, Q-176) is implemented (2026-12-24). M12.7 `--frame`, `--frame-stroke` (frames, FR-OUT-09, Q-179) is implemented (2026-12-24). M12.8 `--frame=thick-thin`, `thin-thick`, `thick-thin-round`, `thin-thick-round` (frames of a thick and a thin line, FR-OUT-09, Q-183) is implemented (2026-12-25), without a device test yet. `--text-file` (text from a file or stdin, FR-TXT-08, Q-177) and text files (`.txt`, `.md`) and `-` as positional arguments (FR-CLI-01, Q-178) are implemented (2026-12-24). Later versions: barcodes, GUI, chapter 19 of the specification. Sub-steps of a milestone are implemented and committed individually. Hardware checklists in `docs/device-tests.md` are run by the owner. Implementation of a milestone starts only once no question for its chapters is open (NFR-09).

Priority: the **PT-P710BT** is the only test device. Features are implemented for it first and verified on it.

## Documents

| Document | Content |
|---|---|
| `docs/specification.md` | Single source of truth: requirements (`FR-…`, `NFR-…`), open questions (chapter 16) |
| `docs/architecture.md` | Architecture following arc42 (NFR-06) |
| `docs/adr/` | Architecture decision records in MADR format, index in `docs/adr/README.md` |
| `docs/code-style.md` | Rules for code, tests, Git (NFR-10) |
| `docs/dependencies.md` | Review of all dependencies (NFR-11) |
| `docs/brother-references.md` | Brother raster command references per model (URLs, SHA-256, findings); the PDFs are local only (`docs/*_local.pdf`, in `.gitignore`) |
| `docs/device-tests.md` | Manual device tests on the PT-P710BT for open protocol questions; tool: `tools/device-test/pt_devtest.py` (throwaway Python helper, not part of `pt-print`) |

`docs/erweiterungen.md` holds personal notes of the project owner: it is not tracked in Git (`.gitignore`), not part of the project, and agents ignore it (do not read, translate, edit or reference it).

Rules live in these documents and are not duplicated here. If anything conflicts, the specification wins.

## Language

- Everything is English, both content and file/directory names: all documents under `docs/` (including `docs/specification.md` and the ADRs), `README.md`, `AGENTS.md`, `CLAUDE.md`, code, code comments, commit messages, help texts and program messages. There are no translations.

## Workspace layout (NFR-12)

Cargo workspace with one crate per layer under `crates/`; dependencies point downwards only:

| Crate | Responsibility |
|---|---|
| `pt-print` | CLI: parsing (`clap`), reading the config file, messages, exit codes, preview |
| `pt-print-gui` | GUI (later, chapter 17) |
| `pt-print-core` | Use cases, `LabelRequest`, all validations, merging the configuration |
| `pt-print-render` | Text, Markdown, images, marks, composing the 1-bit image |
| `pt-print-protocol` | Brother raster protocol, device and tape tables, status |
| `pt-print-transport` | USB, Bluetooth, serial ports, the Windows module (`usbprint`, only `unsafe`), `MockTransport`/`MockDiscovery`/`MockClock` (feature `testing`) |
| `architecture-tests` | Checks the layer rules against `cargo metadata` |

Test locations:
- Unit tests next to the code; CLI tests in `crates/pt-print/tests/` (`CliRunner` in `tests/common/mod.rs`, `assert_cmd` end-to-end tests in `tests/e2e.rs`).
- Status fixtures: `pt_print_protocol::testing`; real captures as commented hex in `tests/fixtures/status/`.
- Golden images: `tests/golden/render/<id>-<case>.png`, helper `pt_print_render::testing::assert_golden`; diffs go to `target/golden-diff/`.
- Generated files, checked by tests in `crates/pt-print/tests/{man,docs}.rs`: `man/pt-print.1` and `man/macos/pt-print.1` (from `clap` per platform and `man/sections.roff` with `.\" {linux}`/`.\" {macos}` blocks), `udev/20-usb-pt-print-permissions.rules` (from the device table), the options tables in `README.md` (from the `clap` definitions of all platforms; an option of some platforms only names them, Q-124: so never edit them by hand, regenerate them). README examples in ```` ```sh test ```` blocks are run by the tests.
- Test fonts: `tests/fonts/` (Roboto, Apache-2.0; Roboto Mono, OFL-1.1; the license of the KaTeX fonts, which come from `ratex-katex-fonts`); since M7 also embedded in the program (FR-PLT-03). Tests load fonts only from there (`SystemFonts::from_paths`), never from the system, so golden images are reproducible.

- Never put logic in the CLI. Library crates do not write to stdout/stderr, do not call `exit` and read neither arguments nor environment variables.
- Render and protocol do not know each other. `clap` only in the CLI, `ratex-*` only in `crates/pt-print-render/src/math/ratex.rs` (FR-TEX-04), `nusb`/`bluer`/`nix`/`windows-sys` only in transport.
- Platforms: options and messages depend on `core::Platform` (a parameter, tested on Linux for all platforms via `CliRunner::platform`); only transports use `cfg`. Windows MSVC builds link the C runtime statically (`.cargo/config.toml`, ADR 0020); `RUSTFLAGS` replaces these flags. Check Windows code with `cargo clippy --workspace --all-targets --all-features --target x86_64-pc-windows-gnu`; macOS only builds in CI (`macos.yml`; cancelled jobs there mean that GitHub had no free runner).
- Hardware is accessed only through the `Transport` and `DeviceDiscovery` traits (NFR-14).

## Commands

```sh
cargo build                                  # build
cargo test --workspace                       # all tests without hardware
cargo test --workspace --all-features        # plus doc tests of mocks/fixtures (CI runs both)
cargo test -p pt-print-protocol <name>       # single test
cargo test -- --ignored                      # hardware tests (only after asking; printer required)
cargo fmt --all --check                      # formatting
cargo clippy --workspace --all-targets --all-features -- -D warnings   # lints
cargo clippy --workspace --all-targets --all-features --target x86_64-pc-windows-gnu -- -D warnings   # Windows code
cargo llvm-cov --workspace --all-features --ignore-filename-regex 'transport/src/usb\.rs$'   # coverage as in CI (at least 80 % of the lines, NFR-02)
cargo insta review                           # review and accept snapshots
cargo deny check                             # licenses, advisories, sources
UPDATE_GOLDEN=1 cargo test                   # regenerate golden images and generated docs, then review them
scripts/fr-coverage.sh                       # requirement -> test overview; required IDs in scripts/fr-required.txt
scripts/check-runtime-deps.sh [binary]       # NFR-15 allowlist of the release binary (Linux, macOS, or DLL imports of a Windows .exe)
scripts/check.sh [--quick]                   # all CI checks locally, with summary (run before a push)
scripts/release.sh [X.Y.Z]                   # release commit, tag vX.Y.Z, bump to the next version, asks whether to push (--no-push: no question, no push; --force: also without changelog entries, replaces an existing tag of the latest version); shows the expiration date of the COPR token in ~/.config/copr
scripts/homebrew-formula.sh vX.Y.Z           # release in HomebrewFormula/pt-print.rb (finished program) and pt-print-source.rb; the repository is its own tap (run by homebrew.yml when a release is published)
scripts/release-notes.sh vX.Y.Z              # notes of the draft release on stdout (run by the release workflow; needs gh)
scripts/package-linux.sh tarball|deb|srpm|rpm   # Linux packages into dist/ (FR-INS-05; deb: cargo-deb, rpm: rpm-build)
scripts/copr-chroots.sh [--add]              # chroots of new Fedora versions missing in COPR; --add enables them (run by copr.yml)
scripts/package-macos.sh                     # macOS tarball into dist/ (FR-PLT-06; only on macOS)
scripts/build.sh [--install|--install-user]  # cargo update, checks, release build Linux + Windows (MinGW)
scripts/build.sh --clean|--clean-dev         # only cargo clean, or cargo clean --profile dev (target/debug)
scripts/build-macos.sh [--install]           # the same on macOS; Windows natively: scripts/build-windows.ps1
scripts/deps.sh status|update|upgrade|msrv   # outdated deps and MSRV, cargo update, major upgrades, MSRV = Rust of Fedora 45
UPDATE_GOLDEN=1 cargo test -p architecture-tests --test dependencies   # versions in docs/dependencies.md from Cargo.lock
reuse lint                                   # SPDX license information (REUSE)
```

## Conventions

- No `unsafe`, except in `crates/pt-print-transport/src/windows.rs` (ADR 0012, every block with `// SAFETY:`); no `unwrap`/`expect`/`panic!` outside tests.
- Every new source file starts with an SPDX license identifier line for `GPL-3.0-only` in a comment (after a shebang); files without comments are covered by `REUSE.toml`. `reuse lint` runs in CI.
- Errors as types with `thiserror` in libraries, `anyhow` only in the binary.
- A new option goes into the group of `--help` it belongs to, next to related options (FR-CLI-05), and its README section into the matching part of "Usage", not to the end.
- User-facing messages exactly as specified (text, stderr/stdout, exit code).
- Test names or comments reference the FR ID; every FR ID needs at least one test.
- Prefer a library over writing it yourself. New dependencies only after review per NFR-11, with an entry in `docs/dependencies.md` and an ADR.
- Protocol details (command bytes, parameters, limits, status fields) only from the Brother reference, with a section reference (e.g. `Ref. 4 "ESC i z"`), never from memory or from the predecessor projects (NFR-13). The PDF is kept locally under `docs/` and is not committed.

## Making changes

1. Behaviour change: update the specification first, then tests, then code.
2. Update architecture docs, README, man page and this file in the same step. A new or changed feature also updates the table "Comparison with related projects" in `README.md` (and its date).
3. Record open points as question `Q-nn` in chapter 16 of the specification instead of deciding them silently.
4. Conventional Commits, small PRs.

## Testing without hardware

- PNG output with `--force-tape-width <px> -w <file>`.
- `MockTransport` with status fixtures from `pt-print-protocol` (feature `testing`).
- `CliRunner` for in-process CLI tests (NFR-14), with mocks for USB, Bluetooth, `lp` (`MockSpooler`), the image viewer (`MockViewer`), terminal and environment variables.
