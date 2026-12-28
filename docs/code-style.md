# Code style and project rules

Rules for code, tests and Git (NFR-10). Where a rule is checked automatically, the check is named.

## Code

| Rule | Why | Checked by |
|---|---|---|
| `rustfmt` with `rustfmt.toml` (edition 2024, width 100) | uniform diffs | CI `cargo fmt --check` |
| Lints in `[workspace.lints]`: `clippy::pedantic` (warn), `unwrap_used`, `expect_used`, `panic` (deny), `unsafe_code` (forbid) | no hidden panics, no `unsafe` | CI `cargo clippy --all-targets --all-features -- -D warnings` |
| `unwrap`/`expect`/`panic!` allowed in tests only (`clippy.toml`) | readable tests | clippy |
| Library crates: `#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]`, `#![warn(missing_docs)]` | libraries return values and errors, the CLI talks to the user | clippy, `cargo doc` with `-D warnings` |
| Visibility: `pub(crate)` before `pub`; small public API per crate | layers stay replaceable | review |
| One module per responsibility (NFR-05); pure functions for layout and encoding; I/O at the edges | testable without I/O | review |
| Named constants for magic numbers (dpi, limits, thresholds); protocol bytes only in command builders | traceable to the spec/reference | review |
| Layer rules (ADR 0001) | see `docs/architecture.md` | `architecture-tests` |

Naming: Rust API guidelines; test names start with the requirement ID (`fr_cli_01_…`, `v3_…`, `nfr_14_…`).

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
