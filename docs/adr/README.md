# Architecture decision records

Format: [MADR](https://adr.github.io/madr/) (context, options, decision, consequences). New decisions get the next number; a replaced ADR is marked "superseded by NNNN".

| ADR | Title |
|---|---|
| [0001](0001-layered-workspace.md) | Layered Cargo workspace with one crate per layer |
| [0002](0002-protocol-per-brother-reference.md) | Protocol according to the Brother raster command reference |
| [0003](0003-decisions-e1-e27.md) | Decisions on the known quirks E1–E27 |
| [0004](0004-own-markdown-parser.md) | Own inline Markdown parser |
| [0005](0005-font-crates.md) | Fonts: `swash` for rendering, `fontique` for lookup |
| [0006](0006-bluetooth-bluer.md) | Bluetooth RFCOMM with `bluer` (exception from NFR-11) |
| [0007](0007-usb-nusb.md) | USB with `nusb` |
| [0008](0008-cli-argp-compatibility.md) | argp-compatible command line with `clap` |
| [0009](0009-configuration-file.md) | Configuration file: TOML under the XDG config directory |
| [0010](0010-default-font-roboto.md) | Default font Roboto |
| [0011](0011-png-with-image.md) | PNG input and output with `image` |
| [0012](0012-windows-macos-transports.md) | Windows and macOS transports: `usbprint` with `unsafe`, serial ports without `serialport` |
| [0013](0013-qr-codes-qrcode.md) | QR codes with `qrcode` (exception from NFR-11) |
| [0014](0014-serial-ports-serialport.md) | Serial ports with `serialport` (supersedes part of 0012) |
| [0015](0015-windows-versioninfo-winresource.md) | Windows VERSIONINFO, icon and manifest with `winresource` |
| [0016](0016-linux-packages.md) | Linux packages: tarball, `.deb` with `cargo-deb`, RPM in COPR from a source RPM |
| [0017](0017-text-rasterization-skrifa.md) | Text rasterization like libgd with `skrifa`, `--text-threshold` |
| [0018](0018-chain-bytes-as-c.md) | `--chain` keeps the bytes of the C version and waits for the end of printing |
| [0019](0019-latex-formulas-ratex.md) | LaTeX formulas with RaTeX, drawn by `pt-print` |
| [0020](0020-windows-static-crt.md) | Windows: C runtime linked statically |
| [0021](0021-program-size.md) | Program size: release profile for size, embedded fonts compressed with `flate2` |
| [0022](0022-embedded-symbol-fonts.md) | Embedded Noto fonts for symbols, used for single missing characters |
| [0023](0023-embedded-emoji-font.md) | Embedded Noto Emoji for emoji, Roboto for Roboto Mono |
| [0024](0024-paired-printers-bluetoothctl.md) | Paired Bluetooth printers from `bluetoothctl` |
| [0025](0025-shell-completion-clap-complete.md) | Shell completion answered by the program with `clap_complete` |
| [0026](0026-bidi-unicode-bidi.md) | Text from right to left ordered with `unicode-bidi`, exception from NFR-11 |
| [0027](0027-control-codes-of-the-reference.md) | Reference models get all control codes of the reference (supersedes the bytes of 0018) |
