# AGENTS.md

Instructions for AI agents working in this repository. Maintained according to NFR-08 of the specification: whenever commands, structure, conventions or rules change, update this file in the same commit/PR.

## Project

`pt-print` prints labels on Brother P-Touch printers via USB, Bluetooth (RFCOMM) or `lp` (CUPS), or writes them as PNG. It is a Rust reimplementation of `ptouch-print` (C) and `pt-p710bt-label-maker` (Python). The command line of `ptouch-print` is kept.

**Status:** M1–M17 are implemented (M14–M16: simplification of the code, `docs/refactoring-plan.md`; M16.5 is not done, Q-253); M14 has no device test on Windows yet (S7). Update this line in the commit of each step. The header of `docs/specification.md` holds the status of each milestone and the open questions on later versions. Sub-steps of a milestone are implemented and committed individually. Hardware checklists in `docs/device-tests.md` are run by the owner. Implementation of a milestone starts only once no question for its chapters is open (NFR-09).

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
| `docs/refactoring-plan.md` | M14, M15 and M16 (all done): steps of the refactoring in their order, procedure of the autonomous implementation, status |
| `docs/symbols.md` | Overview of the built-in symbols with pictures (NFR-07, Q-220); generated, see "Generated files" |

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
- What is sent to the printer: `crates/pt-print/tests/print_jobs.rs` records it for many calls on one model of each kind; `compare.py` never prints and does not see it. Only a change of FR-OUT, FR-CUT or FR-PRN may change these snapshots.
- Golden images: `tests/golden/render/<id>-<case>.png`, helper `pt_print_render::testing::assert_golden`; color images of the preview: `tests/golden/preview/`, helper `assert_golden_color`; diffs go to `target/golden-diff/`.
- Generated files, checked by tests in `crates/pt-print/tests/{man,docs}.rs`: `man/pt-print.1` and `man/macos/pt-print.1` (from `clap` per platform and `man/sections.roff` with `.\" {linux}`/`.\" {macos}` blocks), `udev/20-usb-pt-print-permissions.rules` (from the device table), the options tables in `README.md` (from the `clap` definitions of all platforms; an option of some platforms only names them, Q-124: so never edit them by hand, regenerate them). README examples in ```` ```sh test ```` blocks are run by the tests.
- Shell completion (FR-EXT-12): files of the packages in `packaging/completions/`; `crates/pt-print/tests/completion.rs` loads them in Bash, Zsh and Fish, `completion_powershell.rs` the line of the README in PowerShell (on Windows 7 and 5.1); they skip a missing shell, unless `PT_PRINT_TEST_SHELLS` is set (CI). `clap_complete` has a fixed version (ADR 0025), raise it by hand and run these tests.
- `docs/symbols.md` and `docs/symbols/*.png` are generated from `data/symbols.tsv` and checked by `crates/pt-print/tests/symbols.rs`; `data/symbols.tsv` comes from `tools/symbols/make_symbols.py` (Unicode, CLDR; only for new versions of them or of the embedded fonts).
- Test fonts: `tests/fonts/` (Roboto, unhinted, and Roboto Mono, OFL-1.1; Noto Sans Symbols, Symbols 2 and Math and Noto Emoji, OFL-1.1, for missing characters, ADR 0022, ADR 0023; the license of the KaTeX fonts, which come from `ratex-katex-fonts`); since M7 also embedded in the program (FR-PLT-03). `tests/fonts-rtl/`: Noto Sans Arabic and Hebrew (OFL-1.1) for text from right to left (FR-EXT-18), not embedded and not among the fonts of other tests. Tests load fonts only from there (`SystemFonts::from_paths`), never from the system, so golden images are reproducible.

- Never put logic in the CLI. Library crates do not write to stdout/stderr, do not call `exit` and read neither arguments nor environment variables.
- Render and protocol do not know each other. `clap` only in the CLI, `ratex-*` only in `crates/pt-print-render/src/math/ratex.rs` (FR-TEX-04), `nusb`/`bluer`/`nix`/`windows-sys` only in transport.
- Platforms: options and messages depend on `core::Platform` (a parameter, tested on Linux for all platforms via `CliRunner::platform`); only transports use `cfg`. Windows MSVC builds link the C runtime statically (`.cargo/config.toml`, ADR 0020); `RUSTFLAGS` replaces these flags. Check Windows code with `cargo clippy --workspace --all-targets --all-features --target x86_64-pc-windows-gnu`; macOS only builds in CI (`macos.yml`; cancelled jobs there mean that GitHub had no free runner, `macos-retry.yml` restarts them up to 10 times).
- Hardware is accessed only through the `Transport` and `DeviceDiscovery` traits (NFR-14).

## Commands

```sh
cargo build                                  # build
cargo test --workspace --all-features        # all tests without hardware, with doc tests (as in CI)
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
scripts/check-archive-version.sh             # NFR-03: version and commit of a source archive inside another repository (last commit)
scripts/check-runtime-deps.sh [binary]       # NFR-15 allowlist of the release binary (Linux, macOS, or DLL imports of a Windows .exe)
.claude/skills/code-health/scripts/health.py [--clippy]   # counts violations of the design rules D1–D16 against the stored baseline (skill code-health)
.claude/skills/code-health/scripts/compare.py [--ref REF] [--all]   # messages, exit codes and images of about 1500 command lines against the last commit (or REF): run it with every refactoring; never prints
scripts/check.sh [--quick]                   # all CI checks locally, summary with the errors of the failed checks (run before a push); full output in target/check/
scripts/release.sh [X.Y.Z]                   # release commit, tag vX.Y.Z, bump to the next version, asks whether to push (--no-push: no question, no push; --force: also without changelog entries, replaces an existing tag of the latest version); shows the expiration date of the COPR token in ~/.config/copr
scripts/homebrew-formula.sh vX.Y.Z           # release in HomebrewFormula/pt-print.rb (finished program) and pt-print-source.rb; the repository is its own tap (run by homebrew.yml when a release is published; homebrew-tap.yml then installs both on macOS, also when they change and weekly)
scripts/release-notes.sh vX.Y.Z              # notes of the draft release on stdout (run by the release workflow; needs gh)
scripts/package-linux.sh tarball|deb|srpm|rpm   # Linux packages into dist/ (FR-INS-05; deb: cargo-deb, rpm: rpm-build)
scripts/copr-chroots.sh [--add]              # chroots of new Fedora versions missing in COPR; --add enables them (run by copr.yml)
scripts/package-macos.sh                     # macOS tarball into dist/ (FR-PLT-06; only on macOS)
scripts/build.sh [--update] [--install|--install-user]  # checks, release build Linux + Windows (MinGW); --update: first deps.sh update --no-check, commits Cargo.lock and docs/dependencies.md without asking if the checks pass (scripts/deps-common.sh)
scripts/build.sh --clean|--clean-dev         # only cargo clean, or cargo clean --profile dev (target/debug)
scripts/build-macos.sh [--update] [--install]           # the same on macOS; Windows natively: scripts/build-windows.ps1
scripts/deps.sh status|update|upgrade|msrv   # outdated deps, embedded fonts and MSRV, cargo update, major upgrades, MSRV = Rust of Fedora 45; update and upgrade ask whether to commit if the checks passed (--no-commit: no question, no commit; update --no-check: no checks either, for --update of the build scripts)
UPDATE_GOLDEN=1 cargo test -p architecture-tests --test dependencies   # versions in docs/dependencies.md from Cargo.lock
reuse lint                                   # SPDX license information (REUSE)
```

## Conventions

- No `unsafe`, except in `crates/pt-print-transport/src/windows.rs` (ADR 0012, every block with `// SAFETY:`); no `unwrap`/`expect`/`panic!` outside tests.
- Every new source file starts with an SPDX license identifier line for `GPL-3.0-only` in a comment (after a shebang); files without comments are covered by `REUSE.toml`. `reuse lint` runs in CI.
- Read the design rules D1–D16 (`docs/code-style.md`, "Design") before writing Rust code. Most common mistakes: knowledge about an option at a second place (D1), a silent `_ =>` fallback (D3), a fix for only one of USB, Bluetooth, `lp`, file and preview (D15).
- Errors as types with `thiserror` in libraries, `anyhow` only in the binary.
- A new option goes into the group of `--help` it belongs to, next to related options (FR-CLI-05), and its README section into the matching part of "Usage", not to the end.
- User-facing messages exactly as specified (text, stderr/stdout, exit code).
- Test names or comments reference the FR ID; every FR ID needs at least one test.
- Prefer a library over writing it yourself. New dependencies only after review per NFR-11, with an entry in `docs/dependencies.md` and an ADR.
- Protocol details (command bytes, parameters, limits, status fields) only from the Brother reference, with a section reference (e.g. `Ref. 4 "ESC i z"`), never from memory or from the predecessor projects (NFR-13). The PDF is kept locally under `docs/` and is not committed.

## Analyses and proposals

Every analysis or proposal of a change states its estimated complexity, before anything is implemented:

| Level | Criteria (the highest one that applies counts) |
|---|---|
| **low** | One crate or only documents; no new option, no changed behaviour beyond the request |
| **medium** | Several crates, a new or changed option, or regenerated golden images or generated docs |
| **high** | New dependency or ADR, change to the layers or to a trait (`Transport`, `DeviceDiscovery`), new protocol commands, breaking change of the command line or config file, platform-specific code, or a device test needed |

- Format: `Complexity: <level> – <reason in one sentence>`, naming the affected crates and the main risk. If the estimate is uncertain, say what it depends on.
- **high**: point this out at the start of the answer, and offer at least one simpler alternative (smaller scope, existing library, split into sub-steps, or not doing it), each with its complexity and what is lost compared to the full solution. Recommend one and wait for the owner's decision before implementing.
- If no reasonable alternative exists, say so and why.
- If a change turns out to be more complex during implementation than estimated, stop at **high**, report it and offer alternatives again.

## Making changes

1. Behaviour change: update the specification first, then tests, then code.
2. Update architecture docs, README, man page and this file in the same step. A new or changed feature also updates the table "Comparison with related projects" in `README.md` (and its date).
3. Record open points as question `Q-nn` in chapter 16 of the specification instead of deciding them silently.
4. Conventional Commits, small PRs.
5. Before pushing a larger change, review its commits with the skill `diff-review` (`.claude/skills/diff-review/`; Claude runs it through the skill `finish-change`): it checks a diff, commit or range against the specification, D1–D16, tests and documentation, and only reports. The whole project is checked by the skill `code-health`.

## Testing without hardware

- PNG output with `--tape-width <mm> -w <file>` (`--model <name>` for another printer) or `--force-tape-width <px> -w <file>`; `-P` instead of `-w` only shows the label.
- Comparing the running program with the version before a change, with a fake `lp`: recipe in `.claude/skills/verify/SKILL.md`.
- `MockTransport` with status fixtures from `pt-print-protocol` (feature `testing`).
- `CliRunner` for in-process CLI tests (NFR-14), with mocks for USB, Bluetooth, `lp` (`MockSpooler`), the image viewer (`MockViewer`), terminal and environment variables.
