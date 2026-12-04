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

- Runtime library `libdbus-1` (allowlisted in NFA-15), build needs `dbus-devel` and `pkg-config`.
- If `bluer` gets an advisory or stays without release, option 3 or a successor crate is evaluated.
