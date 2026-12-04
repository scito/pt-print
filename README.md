# pt-print

Print labels on Brother P-Touch printers on Linux via USB, Bluetooth or CUPS (`lp`), or write them as PNG.

> **Status: under development (milestone M2).** The command line, all option checks of version 1, `--list-supported`, rendering of text, images and marks and PNG output with `-w` work. Printing, `--cut`, `--info` and `--markdown` follow in the next milestones; until then `pt-print` stops with "… is not implemented yet".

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

Build dependencies on Fedora 45: `cargo` and `rust` (1.100). Runtime: nothing beyond a standard installation for USB and PNG; later milestones add BlueZ (Bluetooth), CUPS (`-L`) and the fonts `google-roboto-fonts`, `google-roboto-mono-fonts`.

```sh
cargo build --release
install -m 755 target/release/pt-print ~/.local/bin/
```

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
