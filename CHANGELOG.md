# Changelog

All notable changes are documented here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [SemVer](https://semver.org/).

## [Unreleased]

### Added

- Cargo workspace with the layer crates `pt-print`, `pt-print-core`, `pt-print-render`, `pt-print-protocol`, `pt-print-transport` and an architecture test (NFA-12).
- Test infrastructure: `MockTransport`, `MockDiscovery`, `MockClock`, status builder and fixtures with a real PT-P710BT capture, golden-image helper, `CliRunner` (NFA-14).
- Command line with all version 1 checks (V1–V13, V21, V22), positional text arguments, `--help`, `--usage`, `--version`, `--list-supported`.
- CI workflow, `deny.toml`, runtime-library and requirement-coverage scripts.
- Documentation: README, architecture, code style, ADRs 0001–0011.
