# pt-print

Print labels on Brother P-Touch printers on Linux via USB, Bluetooth or CUPS (`lp`), or write them as PNG.

> **Status: under development (milestone M6).** All features of version 1 are implemented: rendering of text, Markdown, images and marks; printing, `--cut` and `--info` over USB and Bluetooth (both tested on a PT-P710BT); `lp`; PNG output; preview; configuration file; man page and udev rule. The layout modes of chapter 5 of the specification follow later.

## About

`pt-print` is a Rust reimplementation of [`ptouch-print`](https://dominic.familie-radermacher.ch/projekte/ptouch-print/) (C) with ideas from [`pt-p710bt-label-maker`](https://github.com/jantman/pt-p710bt-label-maker) (Python). It keeps the command line of `ptouch-print` and talks to the printer directly: no CUPS driver is needed.

## Features

- Text with up to 4 lines, as option (`-t`, `-n`) or positional argument; inline Markdown (`-m`)
- PNG images (`-i`, `-I`), cut marks (`-c`), padding (`-p`), middle mark (`-M`)
- Printing via USB (`-U`), Bluetooth RFCOMM (`-B`) or a CUPS printer with `lp` (`-L`)
- PNG output without a printer (`-w`), preview in the image viewer before printing (`-P`)
- Configuration file for defaults such as font, transport and Bluetooth address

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

With a printer on USB:

```sh
pt-print --info                              # printer, tape width and colors
pt-print Hallo -c Welt                       # positional arguments are text, like -t
pt-print -t $'foo\nbar' -a center           # bash/zsh ANSI-C quoting: real line breaks
pt-print -i logo.png                         # print an image
pt-print --copies 3 'Port 1'                 # three labels, each cut
pt-print --chain 'Part 1' && pt-print --chain 'Part 2' && pt-print -C   # no feed between, then cut
pt-print -P 'Check me'                       # show the label first, print after "y"
```

Every print starts with about 20–30 mm of blank tape (the distance between cutter and print head). Put several labels into one print with `--pad` and cut marks instead of printing them one by one.

Without a printer: write a PNG for a 12 mm tape (76 px at 180 dpi) and look at it, or send the label to a CUPS printer with `lp`, e.g. to check a layout on paper. These examples are run by the tests:

```sh test
pt-print --list-supported
pt-print --force-tape-width 76 -w label.png Hallo -c Welt
pt-print --force-tape-width 76 -w label.png -t 'foo\nbar'     # the program splits at the literal \n
pt-print --force-tape-width 76 -w label.png -t foo -n bar      # single lines
pt-print --force-tape-width 76 -w label.png -- -5V             # text starting with '-'
pt-print --force-tape-width 76 -w label.png -i logo.png -p 30 -c -p 30 -i logo.png
pt-print --force-tape-width 76 -w label.png -m -t '**Kabel** `L1`' -n '---' -n '++230 V++ ~~400 V~~'
pt-print -L 'Layout test'
pt-print -L --lp-options '-d Label_Printer -o fit-to-page' --lp-width-px 300 --copies 2 'Layout test'
```

`-L` renders with `--lp-width-px` (default 203) as tape width at `--lp-dpi` (default 203), turns the image by 90° clockwise (label start first) and runs `lp [--lp-options] [-n copies] <file>`. The output of `lp` (e.g. `request id is …`) is shown unchanged.

`-P` shows the label in the desktop's image viewer (`xdg-open`) and asks `Print this image? [Y|n]`; Enter or `y` prints, any other answer stops with "aborted" (exit code 1). It needs an interactive terminal and a graphical session; over SSH use `-w` and look at the PNG instead. `-w` and `-P` show the label as it lies on the tape, unrotated.

### Line breaks

```sh
pt-print -t 'foo\nbar\nbaz'      # the program splits at the literal \n
pt-print 'foo\nbar\nbaz'         # the same as positional argument
pt-print -t $'foo\nbar\nbaz'     # bash/zsh ANSI-C quoting: real line breaks
pt-print -t foo -n bar -n baz    # single lines
```

In `$'...'` the shell evaluates backslashes itself: double Markdown escapes (`$'a\\*b'` gives `a\*b`). Inside double quotes, `!` (Markdown images) is subject to bash history expansion; use single quotes.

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

## Configuration

Defaults for the global options can be stored in `$XDG_CONFIG_HOME/pt-print/config.toml` (default `~/.config/pt-print/config.toml`). A missing file is ignored; `--config <file>` reads another file, `--no-config` none. With `--debug`, `pt-print` names the file it reads.

The keys are the long option names without `--`: `font`, `code-font`, `font-size`, `font-margin`, `align`, `copies`, `timeout`, `markdown`, `middlemark`, `chain`, `precut`, `preview`, `debug`, `transport` (`"usb"`, `"bluetooth"` or `"lp"`), `bluetooth-address`, `bt-channel`, `margin`, `model`, `lp-dpi`, `lp-width-px` and `lp-options`. Print commands (`-t`, `-i`, …), `--cut`, `--info`, `-w` and `--force-tape-width` are not allowed. Unknown keys and invalid values stop with an error naming the key.

The command line wins over the file. A switch that the file turns on is turned off with `--no-<switch>`, e.g. `--no-markdown`; `-U`, `-B` or `-L` replace `transport`. A commented example with all keys is [`docs/config.example.toml`](docs/config.example.toml); for a Bluetooth printer:

```toml
font = "Roboto:bold"
align = "center"
transport = "bluetooth"
bluetooth-address = "EC:79:49:00:11:22"
bt-channel = 1
```

## Options

<!-- generated from pt-print --help -->
```text
pt-print is a command line tool to print labels on Brother P-Touch printers on Linux.

Usage: pt-print [OPTION...] [TEXT...]

options:
      --debug                  Enable debug output
      --font <file>|<name>     Use font <file> or <name>[:<style>...] (default Roboto)
      --code-font <name>       Font for inline code with --markdown (default Roboto Mono)
      --font-size <size>       Manually set font size, 0 = automatic
      --font-margin <size>     Manually set font top/bottom margin (in px)
  -w, --write-png <file>       Instead of printing, write output to png <file>
      --force-tape-width <px>  Set tape width in pixels, use together with --writepng without a printer connected
      --copies <number>        Sets the number of identical prints
      --timeout <seconds>      Timeout waiting for the printer status. Default: 1, 0 means infinity

print commands:
  -t, --text <text>          Print line of <text>. If the text contains spaces, use quotation marks around it. \n will be replaced by a newline
  -n, --newline <text>       Add text in a new line (up to 4 lines). \n will be replaced by a newline
  -i, --image <file>         Print the given png image (converted to black/white)
  -I, --image-scaled <file>  Print the given png image (converted to black/white), scaled down if higher than the tape width
  -c, --cutmark              Print a mark where the tape should be cut
  -p, --pad <n>              Add n pixels padding (blank tape)
  -m, --markdown             Interpret texts as Markdown: **bold**, *italic*, ++underline++, ~~strikethrough~~, `code`, --- (rule between lines), ![alt](file.png)
  -M, --middlemark           Print a 1mm mark at the top and bottom edge, in the middle of the finished label
  -C, --cut                  Cut the tape immediately (only --timeout, --debug, --config and the --usb/--bluetooth options may be combined)
      --chain                Skip final feed of label and any automatic cut
      --precut               Add a cut before the label (useful in chain mode for cuts with minimal waste)
      --margin <mm>          Margin before and after the label in mm (2-127); default: printer default
  -a, --align <l|c|r>        Align text (when printing multiple lines)
  [TEXT]...                  Text, like --text at the same position

transport:
  -U, --usb                      Print via USB (default)
  -B, --bluetooth-address <MAC>  Print via Bluetooth (RFCOMM) to the paired printer <MAC>
  -N, --bt-channel <n>           RFCOMM channel (default 1)
      --model <name>             Printer model for Bluetooth (default PT-P710BT, see --list-supported)
  -L, --lp                       Print via lp to a CUPS printer
      --lp-dpi <dpi>             Render resolution for --lp (default 203)
      --lp-width-px <px>         Tape width in pixels for --lp (default 203)
      --lp-options <options>     Additional arguments for lp (split like a shell)
  -P, --preview                  Show the image and ask before printing or writing

configuration:
      --config <file>  Read this configuration file
      --no-config      Do not read a configuration file
      --no-markdown    Switch off markdown from the configuration
      --no-middlemark  Switch off middlemark from the configuration
      --no-chain       Switch off chain from the configuration
      --no-precut      Switch off precut from the configuration
      --no-preview     Switch off preview from the configuration
      --no-debug       Switch off debug from the configuration

other commands:
      --info            Show info about detected tape
      --list-supported  Show printers supported by this version
  -h, --help            Give this help list
      --usage           Give a short usage message
  -V, --version         Print program version

Configuration file: $XDG_CONFIG_HOME/pt-print/config.toml (default ~/.config/pt-print/config.toml).

Line breaks in text (all equivalent):
  pt-print -t 'foo\nbar\nbaz'      the program splits at the literal \n
  pt-print 'foo\nbar\nbaz'         the same as positional argument
  pt-print -t $'foo\nbar\nbaz'     bash/zsh ANSI-C quoting: real line breaks
  pt-print -t foo -n bar -n baz    single lines
  pt-print foo -n bar -n baz       the same with a positional argument
In $'...' the shell evaluates backslashes itself: double Markdown escapes ($'a\\*b' gives a\*b).
Inside double quotes, '!' (Markdown images) is subject to bash history expansion.
Texts starting with '-' go after '--': pt-print -- -5V
```
<!-- end of pt-print --help -->

The man page `man/pt-print.1` describes the same options, the configuration file and examples.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Success (also: nothing to do, help, info) |
| 1 | Invalid options or values, configuration file, status, rendering, preview declined, `lp` |
| 2 | Finalizing, cutting or printing failed |
| 5 | Printer not found or not accessible, Bluetooth connection failed |
| 64 | Unknown option or syntax error |

Scripts should rely on exit codes, not on message texts.

## Installation

Fedora 45:

- Build: `cargo` and `rust` (1.100 or newer). No `-devel` packages are needed. Without Bluetooth: `cargo build --release --no-default-features`.
- Runtime: the fonts `google-roboto-fonts` (default font) and `google-roboto-mono-fonts` (inline code with `-m`); `bluez` for Bluetooth (preinstalled on Fedora Workstation); `cups-client` for `-L`; `xdg-utils` and an image viewer for `-P`.
- Debian/Ubuntu (untested): `fonts-roboto`, `bluez`, `cups-client`, `xdg-utils`.

Build and install system-wide (binary, man page, udev rule):

```sh
cargo build --release
sudo install -Dm755 target/release/pt-print /usr/bin/pt-print
sudo install -Dm644 man/pt-print.1 /usr/share/man/man1/pt-print.1
sudo install -Dm644 udev/20-usb-pt-print-permissions.rules /etc/udev/rules.d/20-usb-pt-print-permissions.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=usb --attr-match=idVendor=04f9
```

Or for your user only (the udev rule still needs root; see [USB access](#usb-access)):

```sh
cargo install --locked --path crates/pt-print    # to ~/.cargo/bin
install -Dm644 man/pt-print.1 ~/.local/share/man/man1/pt-print.1
```

`~/.cargo/bin` must be in `PATH`. `man` finds pages in `~/.local/share/man` when `~/.local/bin` is in `PATH`; otherwise add it to `MANPATH`: `export MANPATH="$HOME/.local/share/man:"`. `pt-print` and the C version `ptouch-print` can be installed side by side.

### USB access

`pt-print` opens the printer's USB device node `/dev/bus/usb/<bus>/<device>` directly, so your user needs write access to it. The bus number depends on the USB port; the device number changes every time the printer is plugged in or switched on. The udev rule [`udev/20-usb-pt-print-permissions.rules`](udev/20-usb-pt-print-permissions.rules) grants access (`MODE="0660", TAG+="uaccess"`) to the user at the local seat for every printer of the device table (installation see above; it is generated from the device table). Without the rule, a one-off ACL works until the printer is unplugged or switched off: `sudo setfacl -m u:$USER:rw /dev/bus/usb/001/007` (bus and device from `lsusb -d 04f9:`).

The kernel driver `usblp` claims many Brother printers as `/dev/usb/lp0`. `pt-print` detaches it itself before printing; nothing else is needed. If another program keeps using it, unload it until the next reboot with `sudo rmmod usblp`, or keep it from loading with `echo 'blacklist usblp' | sudo tee /etc/modprobe.d/no-usblp.conf` (this also affects other USB printers).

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
pt-print -B EC:79:49:00:11:22 -N 2 -t Hallo                 # printer on RFCOMM channel 2
pt-print -B EC:79:49:00:11:22 --model PT-P750W -t Hallo   # other model: device profile, untested
```

Store address and channel in the [configuration file](#configuration) (`transport = "bluetooth"`) to print without `-B`. Over Bluetooth `pt-print` always waits until the printer reports "printing completed" (at most 30 s per message).

## Troubleshooting

- **`No P-Touch printer found on USB (remember to put switch to position E)`**: the printer is off, not connected, or in P-Lite mode (switch to "E"). `lsusb -d 04f9:` lists Brother devices.
- **`cannot open PT-…: permission denied: /dev/bus/usb/…`** (exit code 5): the udev rule is missing or not yet applied; see [USB access](#usb-access). Unplug and plug in the printer after installing the rule.
- **`could not connect to bluetooth device … : Host is down`**: the printer is off, out of range, or Bluetooth is disabled on the printer; check the pairing with `bluetoothctl info <MAC>`.
- **`no status reply on bluetooth channel N`**: the printer uses another RFCOMM channel (try `-N 2`), or another program or device is connected to it.
- **`no media`** or another printer error: insert a tape cassette and close the cover.
- **`font 'Roboto' not found`**: install `google-roboto-fonts` (and `google-roboto-mono-fonts` for `-m`), or choose another font with `--font` (`fc-list` shows the installed fonts).
- **`lp command not found`**: install `cups-client`. `lp command exited …` shows the message of `lp`, e.g. an unknown printer name in `--lp-options '-d …'` (`lpstat -p` lists the printers).
- **`--preview requires a graphical environment`**: `-P` needs a desktop session; over SSH write a PNG with `-w` instead.

## Development

```sh
cargo build
cargo test --workspace                     # all tests without hardware
cargo test --workspace --all-features      # also the doc tests of mocks and fixtures
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all --check
cargo deny check
scripts/fa-coverage.sh                     # requirement -> test overview
UPDATE_GOLDEN=1 cargo test                 # regenerate golden images, man page, udev rule and the
                                           # options in this README (review them!)
```

Documentation: [`docs/spezifikation.md`](docs/spezifikation.md) (requirements, German), [`docs/architecture.md`](docs/architecture.md), [`docs/code-style.md`](docs/code-style.md), [`docs/dependencies.md`](docs/dependencies.md), [`docs/adr/`](docs/adr/README.md).

## License and credits

GPL-3.0-only, see [`LICENSE`](LICENSE).

- `ptouch-print` by Dominic Radermacher, GPL-3.0.
- `pt-p710bt-label-maker` by Jason Antman and contributors, CC BY 4.0 (attribution required).
- Brother "Software Developer's Manual – Raster Command Reference PT-E550W/P750W/P710BT" 1.02 as protocol reference (not redistributed).
