# pt-print

Print labels on Brother P-Touch printers on Linux via USB, Bluetooth or CUPS (`lp`), or write them as PNG.

> **Status: under development (milestone M5).** The command line, all option checks of version 1, `--list-supported`, rendering of text, Markdown, images and marks, PNG output with `-w`, and printing, `--cut` and `--info` over USB (tested on a PT-P710BT) and Bluetooth (tested against a simulated printer; the hardware checklist is pending) work. `lp` follows in the next milestone; until then `pt-print -L` stops with "… is not implemented yet".

## About

`pt-print` is a Rust reimplementation of [`ptouch-print`](https://dominic.familie-radermacher.ch/projekte/ptouch-print/) (C) with ideas from [`pt-p710bt-label-maker`](https://github.com/jantman/pt-p710bt-label-maker) (Python). It keeps the command line of `ptouch-print` and talks to the printer directly: no CUPS driver is needed.

## Features

Planned for version 1 (see `docs/spezifikation.md`):

- Text with up to 4 lines, as option (`-t`, `-n`) or positional argument; Markdown (`-m`)
- PNG images (`-i`, `-I`), cut marks (`-c`), padding (`-p`), middle mark (`-M`)
- Printing via USB (`-U`), Bluetooth RFCOMM (`-B`) or `lp` (`-L`); PNG output (`-w`); preview (`-P`)
- Configuration file with defaults

## Supported printers

Output of `pt-print --list-supported`; only the **PT-P710BT** has been tested on a device. Printers in P-Lite mode must be switched to "E" (or hold the PLite button for about 2 seconds).

```
Supported printers (some might have quirks)
PT-9200DX	PT-9200DX	PT-9700PC	PT-2300		PT-2420PC
PT-2450PC	PT-1950		PT-2700		PT-1230PC	PT-2430PC
PT-2730		PT-H500		PT-E500		PT-E550W	PT-P700	
PT-P750W	PT-D450		PT-D600		PT-P900Wc	PT-P710BT
PT-D410		PT-D460BT	PT-D610BT	PT-E310BT	PT-E560BT
```

## Usage

```sh
pt-print --list-supported
pt-print Hallo -c Welt                       # positional arguments are text, like -t
pt-print -t 'foo\nbar'                       # the program splits at the literal \n
pt-print -t $'foo\nbar'                      # bash/zsh ANSI-C quoting: real line breaks
pt-print -t foo -n bar                       # single lines
pt-print -- -5V                              # text starting with '-'
pt-print --force-tape-width 76 -w label.png -t Test   # PNG without a printer
```

### Markdown (`-m`)

With `-m` every line of a text block is inline Markdown ([CommonMark](https://spec.commonmark.org/0.31.2/) plus two extensions); formatting never spans lines.

| Syntax | Result |
|---|---|
| `**bold**`, `__bold__` | bold (`<font>:bold`) |
| `*italic*`, `_italic_` | italic (`<font>:italic`) |
| `++underline++` | underlined |
| `~~strike~~` | struck through |
| `` `code` `` | set in `--code-font` (default `Roboto Mono`) |
| `![alt](logo.png)` | PNG image, scaled to the line height; local paths only |
| `---` (own line, between two text lines) | horizontal rule |
| `[text](url)`, `<https://…>` | the text or URL |
| `\*` | a literal `*` (any ASCII punctuation) |

Block syntax at the start of a line (`# x`, `1. x`, `- x`, `> x`) stays text. Styles combine: `***x***`, `~~**x**~~`. A `*` between digits is emphasis as in CommonMark (`5*3*2` sets `3` italic); write `5\*3\*2`.

```sh
pt-print -m -t '**Kabel** `L1`' -n '---' -n '++230 V++ ~~400 V~~'
pt-print -m -t '![logo](logo.png) Firma'   # single quotes: no history expansion of '!'
```

Scripts should rely on exit codes, not on message texts.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Success (also: nothing to do, help, info) |
| 1 | Invalid options or values, configuration, status, rendering, preview declined, `lp` |
| 2 | Finalizing, cutting or printing failed |
| 5 | Printer not found or not accessible, Bluetooth connection failed |
| 64 | Unknown option or syntax error |

## Installation

Build dependencies on Fedora 45: `cargo` and `rust` (1.100). Runtime: the fonts `google-roboto-fonts` (default font) and `google-roboto-mono-fonts` (inline code with `-m`); for Bluetooth the BlueZ daemon (`bluez`, preinstalled on Fedora Workstation); a later milestone adds CUPS (`-L`). No `-devel` packages are needed to build. Without Bluetooth: `cargo build --release --no-default-features`.

```sh
cargo build --release
install -m 755 target/release/pt-print ~/.local/bin/
```

### USB access

`pt-print` opens the printer's USB device node `/dev/bus/usb/<bus>/<device>` directly and detaches the `usblp` kernel driver, so your user needs write access to that node. The bus number depends on the USB controller the port belongs to; the device number is assigned anew every time the printer is plugged in or switched on. Grant access with a udev rule instead of per device node:

```sh
sudo tee /etc/udev/rules.d/70-pt-print.rules <<'RULES'
# Brother P-Touch label printers: access for the user logged in at the local seat
SUBSYSTEM=="usb", ENV{DEVTYPE}=="usb_device", ATTRS{idVendor}=="04f9", TAG+="uaccess"
RULES
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=usb --attr-match=idVendor=04f9
```

The rule covers all Brother USB devices. To limit it to one model, add its product ID, e.g. `ATTRS{idProduct}=="20af"` for the PT-P710BT (`lsusb -d 04f9:` shows it). The file name must sort before `73-seat-late.rules`, which applies `uaccess`. Without a udev rule, a one-off ACL works until the printer is unplugged or switched off: `sudo setfacl -m u:$USER:rw /dev/bus/usb/001/007` (bus and device from `lsusb`).

### Bluetooth

`pt-print` connects over RFCOMM to a printer that is already paired. Pair it once with `bluetoothctl` (printer switched on, Bluetooth enabled on the printer):

```sh
bluetoothctl
[bluetooth]# scan on                 # wait until "PT-P710BT…" appears with its address
[bluetooth]# pair EC:79:49:00:11:22
[bluetooth]# trust EC:79:49:00:11:22
[bluetooth]# quit
```

Then print with the address (channel 1 unless `-N` says otherwise):

```sh
pt-print -B EC:79:49:00:11:22 --info
pt-print -B EC:79:49:00:11:22 -t Hallo
pt-print -B EC:79:49:00:11:22 --model PT-P750W -t Hallo   # other model: device profile, untested
```

Over Bluetooth `pt-print` always waits until the printer reports "printing completed" (at most 30 s per message).

## Development

```sh
cargo build
cargo test --workspace                     # all tests without hardware
cargo test --workspace --all-features      # also the doc tests of mocks and fixtures
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all --check
cargo deny check
scripts/fa-coverage.sh                     # requirement -> test overview
UPDATE_GOLDEN=1 cargo test                 # regenerate golden images (review them!)
```

Documentation: [`docs/spezifikation.md`](docs/spezifikation.md) (requirements, German), [`docs/architecture.md`](docs/architecture.md), [`docs/code-style.md`](docs/code-style.md), [`docs/dependencies.md`](docs/dependencies.md), [`docs/adr/`](docs/adr/README.md).

## License and credits

GPL-3.0-only, see [`LICENSE`](LICENSE).

- `ptouch-print` by Dominic Radermacher, GPL-3.0.
- `pt-p710bt-label-maker` by Jason Antman and contributors, CC BY 4.0 (attribution required).
- Brother "Software Developer's Manual – Raster Command Reference PT-E550W/P750W/P710BT" 1.02 as protocol reference (not redistributed).
