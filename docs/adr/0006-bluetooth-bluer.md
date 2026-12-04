# 0006 Bluetooth RFCOMM with `bluer` (exception from NFA-11)

- Status: accepted
- Date: 2026-12-04
- Requirements: FA-BT-01, NFA-11, NFA-15, Q-46

## Context

Bluetooth printing needs RFCOMM on Linux (BlueZ). The review of 2026-12-04 found `bluer` 0.17.4 with its last release on 2025-06-06 and one release in 24 months: it fails the release criteria of NFA-11. The repository is active (last push 2026-08-17) and is the official BlueZ binding.

## Options

1. `bluer` with an exception.
2. Raw RFCOMM sockets via `libc` (needs `unsafe`, forbidden).
3. Serial port via `/dev/rfcomm*` (needs `rfcomm bind`, root).

## Decision

Option 1: `bluer` with feature `rfcomm`, as Linux-only dependency of `pt-print-transport` behind the feature `bluetooth`. The exception is reviewed at every milestone.

## Consequences

- Only the feature `rfcomm` is used. It opens RFCOMM sockets directly and needs no D-Bus: no `libdbus-1` at runtime, no `dbus-devel` for the build (checked at M5 with `readelf -d`). The original assumption that `libdbus-1` is linked was wrong.
- `bluer` is asynchronous: each connection runs a single-threaded `tokio` runtime (`rt`, `time`, `io-util`) and blocks on it, so the other layers stay synchronous. `tokio` is allowed only in `pt-print-transport` (architecture test).
- The byte stream has no packet boundaries; `transport::stream::StreamTransport` collects 32-byte status replies (FA-BT-01) and is tested without hardware.
- Review at M5 (2026-12-04): no new release, last push 2026-08-17, no advisory; the exception stays.
- Review at M6 (2026-12-04): unchanged (0.17.4, last push 2026-08-17, no advisory); the exception stays.
- Review at M7 (2026-12-04): unchanged (0.17.4, no advisory); the exception stays. `nix` 0.29 from `bluer` is reused for the macOS serial port (ADR 0012).
- If `bluer` gets an advisory or stays without release, option 3 or a successor crate is evaluated.
