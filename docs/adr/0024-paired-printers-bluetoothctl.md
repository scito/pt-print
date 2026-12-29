# 0024 Paired Bluetooth printers from `bluetoothctl`

- Status: accepted
- Date: 2026-12-29
- Requirements: FR-EXT-14, FR-EXT-16, NFR-11, NFR-15, Q-230

## Context

`--list-bluetooth` shows the paired printers with their addresses on Linux. Only the BlueZ service knows them, over D-Bus. `pt-print` uses `bluer` without D-Bus so far (ADR 0006).

## Options

1. `bluer` with the feature `bluetoothd`: links `libdbus-1` and needs `dbus-devel` for the build.
2. The program `bluetoothctl devices Paired` of the package `bluez`, which `-B` needs anyway.
3. D-Bus in pure Rust with `zbus`: a new, large dependency that is not reviewed.

## Decision

Option 2. `pt-print-transport` runs the program behind `BluetoothConnector::paired`, as `lp` and `xdg-open` an external program only for this function (NFR-15).

## Consequences

- No new dependency and no further library at runtime.
- The output of `bluetoothctl` is no fixed interface. Only lines `Device <address> <name>` count; other output without such a line is shown as the reason of the error. Checked with `bluetoothctl` 5.88.
- Without the BlueZ service the program waits without end, so it is stopped after 2 s.
- Control characters in names are removed, as the other device chooses its name.
- If the output changes, option 3 is reviewed.
