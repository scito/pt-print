# 0001 Layered Cargo workspace with one crate per layer

- Status: accepted
- Date: 2026-12-04
- Requirements: NFA-05, NFA-12, NFA-14

## Context

The C predecessor keeps parsing, rendering and USB access in one program with global state. `pt-print` must be testable without hardware, reusable by a later GUI (chapter 17) and portable to Windows and macOS (chapter 18).

## Options

1. One crate with modules.
2. One crate per layer in a Cargo workspace, with dependency rules checked in CI.

## Decision

Option 2. Crates: `pt-print` (CLI), `pt-print-core`, `pt-print-render`, `pt-print-protocol`, `pt-print-transport`. Allowed edges: CLI → core → {render, protocol}; protocol → transport. Dev-dependencies may point to lower layers to use test doubles (feature `testing`), never upwards and never between render and protocol.

`crates/architecture-tests` reads `cargo metadata` and fails on forbidden edges and on restricted crates outside their layer (`clap` only in the CLI, `nusb`/`bluer` only in transport, font crates only in render, `image` in render and core).

## Consequences

- Rules about options live in the core (`resolve`), syntax in the CLI; the GUI gets the same checks.
- Library crates deny `print_stdout`, `print_stderr` and `exit` (clippy) and warn on missing docs.
- More crates to maintain; workspace inheritance keeps the manifests short.
