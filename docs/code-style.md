# Code style and project rules

Rules for code, tests and Git (NFR-10). Where a rule is checked automatically, the check is named.

## Code

| Rule | Why | Checked by |
|---|---|---|
| `rustfmt` with `rustfmt.toml` (edition 2024, width 100) | uniform diffs | CI `cargo fmt --check` |
| Lints in `[workspace.lints]`: `clippy::pedantic` (warn), `unwrap_used`, `expect_used`, `panic` (deny), `unsafe_code` (deny; allowed only in `pt-print-transport/src/windows.rs`, ADR 0012) | no hidden panics, no `unsafe` | CI `cargo clippy --all-targets --all-features -- -D warnings` |
| `unwrap`/`expect`/`panic!` allowed in tests only (`clippy.toml`) | readable tests | clippy |
| Library crates: `#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]`, `#![warn(missing_docs)]` | libraries return values and errors, the CLI talks to the user | clippy, `cargo doc` with `-D warnings` |
| Visibility: `pub(crate)` before `pub`; small public API per crate | layers stay replaceable | review |
| One module per responsibility (NFR-05); pure functions for layout and encoding; I/O at the edges | testable without I/O | review |
| Named constants for magic numbers (dpi, limits, thresholds); protocol bytes only in command builders | traceable to the spec/reference | review |
| Layer rules (ADR 0001) | see `docs/architecture.md` | `architecture-tests` |

Naming: Rust API guidelines; test names start with the requirement ID (`fr_cli_01_…`, `v3_…`, `nfr_14_…`).

## Design

Rules against the patterns that made the code larger and less robust than necessary (review of 2026-12-30). They apply to new and changed code. Existing violations are counted by the skill `code-health` (`.claude/skills/code-health/`, metrics in brackets) and must not become more, which `scripts/check.sh` and the CI check without `--clippy` (Q-246); a change that touches such a place removes it if that stays small.

| ID | Rule | Why | Checked by |
|---|---|---|---|
| D1 | What the program knows about an option (name, key, default, range, order-dependent or not) is written once, in the table of `pt-print-core/src/options.rs`, and looked up by `OptionId`; no new list or `match` of option names as text. Command line and configuration file are merged by one function | a new option touched up to 17 places; a forgotten one is noticed late or never | `code-health` (option name literal, option merge by hand) |
| D2 | A value gets its range when it is read, from the command line and from the configuration file alike, and a type that can only hold this range. After that no `try_from(…).unwrap_or(1)`; arithmetic with user values is `checked_…` or `saturating_…` | `copies` in the configuration file above `u32` printed one label; a large `--copies` overflowed the preview | `code-health` (clamped conversion), tests with the limits |
| D3 | No silent fallback: `_ =>` must not stand for "should not happen". Match enums completely; unknown text returns `None` or an error | a new option, model or tape width otherwise gets a wrong value instead of a compiler or test error | `code-health` (silent fallback), review |
| D4 | An error shows the value as the user typed it, not after parsing | the specified text is `'<value>'`; `0100` was reported as `100` | review, tests |
| D5 | Names of values (`auto`, `high`, `center`) stand in one table per enum, from which parsing, output and completion come; upper and lower case as in FR-CLI-10 | the names of about 10 enums were written two or three times each | review, tests |
| D6 | A function returns its results. Events (`RenderEvent`, `Event`) are messages for the user; the program does not read them back | the chosen font size was searched in the event list, which every trial run had to clean up | `code-health` (result from events) |
| D7 | What `-f` tolerates (FR-CLI-14) goes through one helper that returns the error or records it (`Problems` in `vertical.rs`), not through an own `if !force` | the same three lines at 12 places, with different events | `code-health` (force by hand) |
| D8 | Data whose order matters is one list of an enum or struct; no parallel lists that are linked by index | every insertion had to correct the indexes of the other lists | review |
| D9 | Lengths are converted, rounded and formatted in one place (`Length` in `length.rs`, or a helper next to it) | 15 own conversions with 25.4, more than 50 `allow(clippy::cast_…)` | `code-health` (inch literal, cast allowed) |
| D10 | Copying, filling and cropping pixels are methods of `Bitmap` | the bounds check is written, and can be wrong, only once | `code-health` (pixel loop) |
| D11 | Command bytes are written, compared and explained only in `pt-print-protocol` (NFR-13); other crates ask it (e.g. "is this a raster line?") | `--debug` filtered `47` but not `5A`, and listed the empty raster lines | `code-health` (protocol byte) |
| D12 | What a printer supports is asked by one function for model and option; one event reports an option that is ignored | six nearly equal functions, events and messages | review |
| D13 | New functions have at most 60 lines, 5 parameters and a cognitive complexity of 15; files at most 800 lines of production code. More parameters become a struct, a larger file is split by responsibility before something is added | large functions hide the asymmetries listed here | `code-health --clippy` (size), review |
| D14 | Comments follow the rules they name: if a rule `V…`, a milestone or an option is dropped or added, search for its mentions. A doc comment stands directly above its item | outdated comments are worse than none, also for agents | `code-health` (stale documentation) |
| D15 | USB, Bluetooth, `lp`, file and preview share the steps they have in common, as do one label and several, text and Markdown; a new feature is tested for each that it applies to | most errors found were differences between two copies of one flow | review, tests |
| D16 | A state that is empty, missing or unknown is `None` or a variant of an enum, not a value of zeros: no `== T::default()` and no `width == 0` that stands for "no ink", "not given" or "unknown" | text without ink searched its font size for minutes (Q-248, Q-251), and a formula without ink moved the text beside it | `code-health` (zero as empty), review |

## Errors and logging

- Libraries: error enums with `thiserror`; the `Display` text is the specified message where one exists (e.g. `ValidationError`).
- Binary: maps errors to messages and exit codes (chapter 10); `anyhow` only there.
- User output is exactly as specified (text, stream, exit code); debug output via `log` (`--debug`).

## Tests

- Test-driven: specification → test → code.
- Every FR ID has at least one test (NFR-02); required IDs are listed in `scripts/fr-required.txt`, `scripts/fr-coverage.sh` checks them in CI.
- Kinds (NFR-14): unit tests next to the code; property tests (`proptest`, regressions committed); golden images under `tests/golden/render/` and `tests/golden/preview/` (color, FR-PRV-01) (update deliberately with `UPDATE_GOLDEN=1`, review the images in the PR); byte-stream snapshots with `insta` (`cargo insta review`, CI runs with `INSTA_UPDATE=no`); CLI tests with `CliRunner` (`crates/pt-print/tests/common`); few `assert_cmd` end-to-end tests; hardware tests `#[ignore]`, only after asking.
- Test data: status fixtures from `pt_print_protocol::testing`, real captures as commented hex under `tests/fixtures/status/` with model, transport and date; test fonts under `tests/fonts/` with licence.
- Test doubles live behind the feature `testing` of the crate that owns the interface and are only enabled as dev-dependency.

## Documentation

- `///` for every public item, with an example where it helps; `cargo doc` without warnings.
- Docs change in the same commit/PR as the code: specification, `docs/architecture.md`, README, man page, `AGENTS.md`.
- Significant decisions as ADR under `docs/adr/` (MADR).
- Language: everything is English, including `docs/specification.md`.

## Dependencies

New dependencies only after the review of NFR-11, recorded in [`dependencies.md`](dependencies.md), with an ADR for exceptions; runtime libraries per NFR-15. `cargo deny check` before every commit that changes `Cargo.toml` or `Cargo.lock`; CI runs it on every push and daily.

## Git and reviews

- Conventional Commits (`feat:`, `fix:`, `docs:`, `test:`, `refactor:`, `chore:`), English messages.
- Small PRs; CI must be green; no force-push to the main branch.
- PR checklist: tests, docs, specification, `AGENTS.md`, `CHANGELOG.md`; a new or major-updated dependency also its row in `docs/dependencies.md` after the NFR-11 review (checked by `nfr_11_dependencies_documented`); for a new or changed feature also the comparison with related projects in `README.md`.
- Every source file starts with an SPDX license identifier line for `GPL-3.0-only`; other files are covered by `REUSE.toml` (checked with `reuse lint` in CI).

## Versions and releases

SemVer; `CHANGELOG.md` per "Keep a Changelog"; the version shown by `--version` comes from `git describe` (build script). Release with `scripts/release.sh`: update the changelog, tag `vX.Y.Z`, bump to the next version, CI green (`scripts/check.sh` locally). The release workflow creates a draft release with the Windows ZIPs, the Linux tarballs, `.deb` packages and the source RPM (FR-INS-05), one CycloneDX SBOM per platform and architecture and `SHA256SUMS`, with generated notes (`scripts/release-notes.sh`); the owner checks the draft and publishes it, which starts the COPR build from the source RPM (`copr.yml`) and the update of the Homebrew formulas (`homebrew.yml`).

## Security

- `cargo deny` (advisories incl. unmaintained/unsound for transitive crates, licences, sources) in CI.
- No secrets in the repository.
- External input: paths are used as given, `--lp-options` are split like a shell but never passed to a shell.
