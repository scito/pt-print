# 0012 Windows and macOS transports: `usbprint` with `unsafe`, serial ports without `serialport`

- Status: accepted; the serial port part is superseded by [ADR 0014](0014-serial-ports-serialport.md) (`serialport`)
- Date: 2026-12-04
- Requirements: FR-PLT-01, FR-PLT-02, NFR-05, NFR-11, Q-31, Q-32, Q-75

## Context

M7 brings the CLI to Windows and macOS (chapter 18 of the specification).

- USB on Windows: Windows binds Brother printers to its printer class driver `usbprint.sys`. `nusb` uses WinUSB and can only open the printer after a driver change (Zadig), which the specification rules out (Q-31 (c)). `usbprint` offers a device interface (`GUID_DEVINTERFACE_USBPRINT`) that can be opened with `CreateFileW` and read and written with `ReadFile`/`WriteFile` (Q-75 (a)). These are Win32 calls: `unsafe`, which NFR-05 forbids.
- USB on macOS: `nusb` works without a driver.
- Bluetooth on Windows and macOS: a paired printer with the Serial Port Profile appears as a serial port (`COM5`, `/dev/cu.…`, Q-32 (a)). The specification first named the crate `serialport` 4.10.1.

## Options

USB on Windows:
1. `usbprint` device interface through `windows-sys`, `unsafe` confined to one module.
2. Windows spooler (RAW jobs): no status replies, so no tape width and no error reporting.
3. Driver change to WinUSB: ruled out (Q-31).

Serial ports:
1. `serialport` 4.10.1 (MPL-2.0).
2. Windows: the COM port in the `usbprint` module (same overlapped I/O); macOS: POSIX calls of `nix`.

## Decision

- USB on Windows: option 1. The module `crates/pt-print-transport/src/windows.rs` (`cfg(windows)`) is the only place with `unsafe` in the project. The workspace lint `unsafe_code` is `deny` instead of `forbid`, so this module can allow it with `#![allow(unsafe_code)]`; `clippy::undocumented_unsafe_blocks` requires a `// SAFETY:` comment on every block. The architecture test `nfr_05_unsafe_only_in_the_windows_module` fails if `unsafe` appears in any other file. The module offers only the safe interfaces `DeviceDiscovery` (`UsbDiscovery`), `Transport` and `BluetoothConnector` (`ComPortConnector`). On Windows `nusb` is not a dependency.
- Serial ports: option 2. `serialport` pulls five duplicate crates into the tree (`windows-sys` 0.52 besides 0.61, `bitflags` 1, `nix` 0.26 besides 0.29, `io-kit-sys`, `mach2`), each of which `cargo deny` rejects. On Windows a COM port is opened like the `usbprint` interface (exclusive, `SetCommTimeouts`, overlapped reads with a timeout). On macOS `serial.rs` opens the port with safe calls of `nix` 0.29 (raw mode with `cfmakeraw`, `poll` for the timeout, `tcdrain` on close). `nix` 0.29 is already in the tree through `bluer`, so no new version appears.

## Consequences

- `windows-sys` 0.61 (the version `etcetera`, `opener`, `normpath` and `tempfile` use in the Windows build; newest is 0.101; corrected on 2026-12-24: `nusb` was named here too, but is not a dependency on Windows) and `nix` 0.29 (newest 0.32; 0.29 shares the version with `bluer`) are new direct dependencies of `pt-print-transport`, both only per `cfg`. Both crates are maintained (releases 2026-11); the older versions are chosen to avoid duplicates (`docs/dependencies.md`).
- The Windows and macOS code cannot be tested on Linux against hardware. Tested without hardware: VID/PID parsing of the interface path and COM port names (`device_path.rs`, on every platform), `serial.rs` against a pseudo terminal (every Unix), the stream handling (`stream.rs`). The Windows module is checked locally with `cargo clippy --target x86_64-pc-windows-gnu` and in CI on Windows runners. The device tests are a checklist in `docs/device-tests.md` (Q-76).
- Q-75 is confirmed by the device test on 2026-12-20 (PT-P710BT, Windows 11 x86_64): `usbprint` delivers the status replies. Before the test: if `usbprint` delivers no status replies, the spooler (option 2) is challenged again.
- Windows has no bus and device numbers: `UsbDeviceInfo::bus` is 0 and `address` numbers the printers from 1; the CLI prints `<Name> found on USB`.
