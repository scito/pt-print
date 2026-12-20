# 0014 Serial ports with `serialport`

- Status: accepted
- Date: 2026-12-04
- Requirements: FR-PLT-02, NFR-11, NFR-15, Q-32, Q-89
- Supersedes: the serial port part of ADR 0012

## Context

On Windows and macOS a paired printer appears as a serial port (`COM5`, `/dev/cu.…`, FR-PLT-02). ADR 0012 (M7) rejected the crate `serialport` because of five duplicate crates and used own code: the COM port in the Windows module with the `usbprint` I/O, and `serial.rs` with POSIX calls of `nix` on macOS.

The owner decided to use `serialport` after all (Q-89): in the long run a maintained library is better than own code for serial ports.

Review of `serialport` on 2026-12-04: 4.10.1 (2026-09-08), MPL-2.0, 765 stars, 22.6 M downloads, 6 releases in 24 months, last push 2026-11-23, MSRV 1.59. It meets NFR-11.

## Decision

- `serialport` 4.10 without default features (no `libudev`, NFR-15), only on Windows and macOS with the feature `bluetooth` (`[target.'cfg(any(windows, target_os = "macos"))'.dependencies]`). Linux keeps RFCOMM with `bluer` (ADR 0006).
- One `SerialConnector` in `serial.rs` for both platforms. `serialport` opens the port exclusively in raw mode (8N1, no flow control, 115200 baud, which a Bluetooth port ignores). Reads use the timeout of the caller; writes and the final flush wait up to 60 s.
- The Windows module keeps only USB through `usbprint`; it stays the only module with `unsafe` (NFR-05). `serialport` has its own `unsafe` code, like every crate that calls the system.
- `serial.rs` is still tested on every Unix against a pseudo terminal: `serialport` and `nix` (for `openpty`) are dev dependencies on Unix.
- `cargo deny` allows the duplicates that `serialport` 4.10 brings (`skip` in `deny.toml`): `windows-sys` 0.52 (Windows), `nix` 0.26, `bitflags` 1, `io-kit-sys` 0.4, `mach2` 0.4 (macOS). Linux release builds do not contain them.

## Consequences

- About 100 lines of own code less (COM port setup in the Windows module, termios and `poll` on macOS, COM port names). Line settings, exclusive access and timeouts are handled by a library that is used widely.
- Port enumeration (`serialport::available_ports`) gives `--list-ports` and the port list after `--bt-port` errors (Q-90); on macOS only the `/dev/cu.*` names are listed.
- Windows and macOS builds compile two versions of `windows-sys` or `nix`. The skips are removed when `serialport` follows; checked at every dependency review.
- `nix` is no longer a normal dependency of `pt-print-transport` (only through `bluer` on Linux and as a dev dependency).
- The device tests P7–P9 (Windows) and P14–P15 (macOS) in `docs/device-tests.md` now test `serialport`: macOS (27.3) and Windows 11 (x86_64) passed on 2026-12-20. On Windows `serialport` does not recognize Bluetooth ports, so `windows.rs` asks SetupAPI for the instance IDs of the ports (Q-163, confirmed on a device on 2026-12-20).
