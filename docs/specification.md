# Specification pt-print

As of: 2026-12-04.
Status: **M1–M12 implemented**: version 1 (M1–M6, 2026-12-04), M7 (CLI on Windows and macOS, 2026-12-04; USB on Windows, USB and Bluetooth on macOS tested on a device 2026-12-20, Bluetooth on Windows not yet, Q-76), M8 (extensions, M8.1–M8.5, 2026-12-05), M9 (new functions of `ptouch-print` and of the Brother references, M9.1–M9.12, 2026-12-19), M10 (Linux packages, 2026-12-06) and M11 (text layout, M11.1–M11.11, 2026-12-13). **M12** (graphic elements): M12.1 `--vline`, M12.2 `--invert`, M12.3 `--full-width` and M12.4 `--vertical` implemented (2026-12-19), M12.5 LaTeX formulas `--latex` implemented (2026-12-20; FR-TEX, Q-156, Q-157). Open are only questions on later versions: `--patch-panel` (Q-14) and the graphical user interface (chapter 17, Q-24–Q-28); barcodes (FR-BC-01) and chapter 19 are challenged before they are implemented (NFR-09).
Language: All documents, including this specification (under `docs/` incl. ADRs, `README.md`, `AGENTS.md`, `CLAUDE.md`, `CHANGELOG.md`, man page), as well as code, code comments and commit messages are in English, both content and file and directory names (Q-47).

Sources:
- `ptouch-print` (C, branch `halfmark_1`): command line, rendering, printer protocol.
- `pt-p710bt-label-maker` (Python, `pt-label-maker`, `pt-barcode-label`): Bluetooth, `lp`, layout modes (flag, rotate, wrap), preview, barcodes.
- **Brother "Software Developer's Manual – Raster Command Reference PT-E550W/P750W/P710BT", version 1.02** (hereafter "Brother reference"): normative source for the printer protocol of the covered models (NFR-13, appendix F).
- Further Brother Raster Command References (retrieved 2026-12-05, overview and analysis in `docs/brother-references.md`): PT-H500/P700/E500 version 1.11, PT-P900/P900W/P950NW/P910BT version 1.02, PT-E310BT/E510/E560BT version 1.00. They are not normative: their models keep the protocol according to device flags (FR-PRN-02), the references serve as documentation only (Q-100).

Purpose: Basis for a reimplementation in Rust. The program is called **`pt-print`**. The command line of `ptouch-print` is retained and extended with the functions of the label maker, positional arguments for text (FR-CLI-01) and a configuration file (FR-CFG).

Versions:
- **Version 1** (initial version, M1–M6): all requirements except chapters 5, 15, 17, 18 and 19 and except those marked M8.x. Platform: Linux.
- **M7**: CLI also on Windows and macOS (chapter 18 without GUI).
- **M8**: Extensions in individually implemented sub-steps: M8.1 automatic search for the Bluetooth channel (FR-BT-03), M8.2 simplified Markdown (FR-MD-08), M8.3 `--quiet` (FR-CLI-12), M8.4 QR codes (FR-QR-01), M8.5 images as positional arguments (FR-CLI-01).
- **M9**: New functions of `ptouch-print` (upstream 2026-09/11) and of the Brother references, in individually implemented sub-steps: M9.1 maximum label length (Q-120), M9.2 `--feed` as alias of `--margin` (Q-107), M9.3 `--mirror` (Q-117), M9.4 `--cut-every` (Q-114, Q-115, Q-121), M9.5 `--compress` (Q-119), M9.6 `--halfcut` (Q-113), M9.7 `--usb-serial` and `--list-connected` (Q-112, FR-EXT-02), M9.8 `--high-resolution` (Q-111, Q-122); M9.9 reference models wait for the end of printing with `--chain` too (Q-118, E22, FR-STS-02; implemented, 2026-12-19); M9.10 text rasterization like the C version and `--text-threshold` (Q-126, FR-TXT-06); M9.11 font sizes with decimals (Q-129, FR-TXT-04); M9.12 `--compensate-cut` (Q-150, FR-PRN-10; implemented, 2026-12-19). Every sub-step first moves its answers from chapter 16 into the requirement chapters. New device flags in appendix A with the step that needs them: `CA` (`ESC i A`, M9.4), `HC` (half cutter, M9.6), `HR` and `HL` (high resolution, on laminated tape only, M9.8), `LC` (loses a raster line with auto cut, M9.12).
- **M11**: Text layout in individually implemented sub-steps (Q-136): M11.1 no limit of 4 lines (Q-135), M11.2 (`--valign`, `--line-distribution`, `--line-spacing`, `--line-gap`, FR-TXT-07), M11.3 (`--vbox`, FR-TXT-07), M11.5, M11.6 vertical placement of text lines (Q-127, Q-128), M11.4 `-f`/`--force` (Q-131), M11.7–M11.11 layout modes for text blocks (chapter 5). Each sub-step starts when its questions are answered (NFR-09).
- **M12**: Graphic elements in individually implemented sub-steps (Q-152): M12.1 vertical line `--vline` (FR-MRK-04), M12.2 white on black `--invert` (FR-OUT-07, Q-153), M12.3 printing up to the edge of the tape `--full-width` (FR-OUT-08, Q-154), M12.4 vertical print of text `--vertical` (FR-LAY-09, Q-155), M12.5 LaTeX formulas in texts with `--latex` (FR-TEX, Q-156, Q-157).
- **Later**: barcodes (FR-BC-01), graphical user interface on all platforms (chapter 17), further extensions (chapter 19).

Printer priority: The **PT-P710BT** takes precedence. It is the only available test device; every function is implemented for it first and verified on it (USB and Bluetooth). Other models are supported according to the device table (appendix A), but not tested on a device.

Related documents (NFR-06…13, all English, Q-47): `README.md`, `AGENTS.md`, `CLAUDE.md`, `docs/architecture.md`, `docs/adr/`, `docs/code-style.md`, `docs/dependencies.md`, `docs/device-tests.md`, `docs/brother-references.md`.

Terms:
- **MUST / SHOULD / MAY** according to RFC 2119.
- **Tape width / `print_width`**: printable height across the tape in pixels.
- **Length / x direction**: direction of the tape feed. An image is `length × print_width` pixels in size; every image column is one raster line of the printer.
- **Job**: one print command from the command line (text, image, cutmark, padding).
- **Text block**: a text job with its lines (`-t` or positional argument, plus following `-n`).
- **Configuration file**: file with default values for global options (FR-CFG).
- **Transport**: path to the printer: USB, Bluetooth (RFCOMM) or `lp` (CUPS).
- **Render dpi**: resolution for rendering and for conversions mm/inch → px. 180 or printer dpi (see E1), with `-L` the value of `--lp-dpi`.

Requirements have an ID (`FR-…` functional, `NFR-…` non-functional) so that tests can refer to them.

---

## 1. Overview

`pt-print` prints labels on Brother P-Touch printers directly via USB or Bluetooth (without CUPS) or alternatively via `lp` to a CUPS printer. It composes texts, images and marks in the order of the command line into a black-and-white image and sends it as raster data to the printer or saves it as PNG.

Flow:

```mermaid
flowchart TD
    A["Parse arguments"] --> A1["Read configuration file and merge with the arguments"] --> A2["Validate"] --> B{"Target?"}
    B -->|"--force-tape-width"| D["print_width = forced"]
    B -->|"-L"| D2["print_width = --lp-width-px"]
    B -->|"USB / -U / -B"| C["Connect, init, read status<br/>print_width = min(tape px, print head px)"]
    C --> E{"--cut?"}
    E -->|"yes"| F["Empty print + cut, end"]
    E -->|"no"| G{"--info?"}
    G -->|"yes"| H["Print info, exit 0"]
    G -->|"no"| I
    D --> I
    D2 --> I
    I["Render and append jobs in order<br/>Text blocks depending on layout mode (chapter 5)"] --> J{"--middlemark?"}
    J -->|"yes"| K["Draw middle mark"]
    J -->|"no"| P
    K --> P{"--preview?"}
    P -->|"yes"| Q{"Confirmed?"}
    Q -->|"no"| X["Exit 1"]
    Q -->|"yes"| L
    P -->|"no"| L{"Output"}
    L -->|"-w"| M["Write PNG"]
    L -->|"-L"| O["Pass to lp"]
    L -->|"Printer"| N["Print copies times, finalize,<br/>wait for end of printing"]
```

---

## 2. Command line

### FR-CLI-01 General behavior
- Options MUST be accepted in short (`-t X`, `-tX`) and long form (`--text X`, `--text=X`).
- Short options without argument MUST be combinable (`-cM`).
- A short option stands for one option per platform: `-B` is `--bt-address` on Linux and `--bt-port` on Windows and macOS (chapter 18, Q-124).
- Unambiguous abbreviations of long options MUST be accepted (argp behavior, e.g. `--middle` for `--middlemark`). Exception (M11.4, Q-131): `--force` is the option `-f`, not an abbreviation of `--force-tape-width`; this needs at least `--force-`.
- **Positional arguments** are text: Each positional argument creates a new text block, exactly like `-t <argument>` at the same position (FR-TXT-01). They count as print commands; their position relative to the other print commands determines the order on the label. Example: `pt-print Hello -c World` is equivalent to `pt-print -t Hello -c -t World`.
  - A following `-n` appends to the text block of a positional argument (FR-TXT-02).
  - Texts starting with `-` go after `--` (`pt-print -- -5V`); everything after `--` is a positional argument.
  - Deviation from the C version, which rejects positional arguments with `No arguments supported` (exit 1) (see NFR-01).
  - **Images as positional arguments (M8.5, Q-44, Q-73)**: Positional arguments with the extension `.png` (case-insensitive) are images and act like `-I <argument>` at the same position (FR-IMG-02, Q-73): images taller than the tape are scaled down. Only the extension matters: if the file is missing, the load error from FR-IMG-03 applies (no silent fallback to text). A text ending in `.png` is given with `-t`. A following `-n` after an image positional argument behaves as after `-I` (FR-TXT-02). Until M8.5, positional arguments are always text.
- Unknown options → error message + hint to `--help`/`--usage`, exit 64.
- The **order** of the print commands (see FR-CLI-03) MUST be preserved; it determines the order on the label.
- Global options (all except print commands) apply to the whole printout, regardless of where they appear. If given multiple times, the **last** one wins.

### FR-CLI-02 General options

| Short | Long (aliases) | Argument | Default | Meaning |
|---|---|---|---|---|
| | `--debug` | – | off | Debug output |
| | `--font` | `<file>` or `<name>` | `Roboto` | Font as file or name with style (FR-TXT-03) |
| | `--code-font` | `<name>` | `Roboto Mono` | Font for inline code with `-m` (new, FR-MD-07); no effect without `-m` |
| | `--font-size` (`--fontsize`) | `<size>` | 0 = automatic | Fixed font size in pt, decimal number with up to 2 decimal places, e.g. `8.5` (M9.11, FR-TXT-04) |
| | `--font-margin` (`--fontmargin`) | – | – | Removed (M11.5, Q-128): error V29 with a hint to `--vmargin` (FR-OUT-06) |
| | `--text-threshold` | `<percent>` | 44, with `--high-resolution` 36 | Coverage in percent from which a dot of text is black; smaller = heavier; a given value applies unchanged in both resolutions (M9.10, FR-TXT-06) |
| `-w` | `--write-png` (`--writepng`) | `<file>` | – | Write PNG instead of printing |
| | `--force-tape-width` | `<px>` | 0 | Set tape width in px (without printer) |
| | `--copies` | `<number>` | 1 | Number of identical printouts |
| | `--timeout` | `<seconds>` | 1, or the minimum of the device (appendix A, Q-110) | Wait time for status response, 0 = infinite |
| `-q` | `--quiet` | – | off | No notices on success (M8.3, FR-CLI-12) |
| `-f` | `--force` | – | off | Errors of an image or text that does not fit become warnings, the label is clipped (M11.4, Q-131, FR-CLI-14); no configuration key |

Numbers are read strictly as in FR-CLI-10 (Q-96): digits only, without sign and spaces; `--font-size` is a decimal number (M9.11, Q-129): digits with an optional decimal separator `.` or `,` (independent of the locale) and up to 2 decimal places, no unit, 0 = automatic, otherwise 0.01–144; `--font-margin` and `--timeout` ≥ 0, `--copies` and `--force-tape-width` ≥ 1, `--text-threshold` 1–100. Otherwise `invalid value for --<option>: '<value>'`, exit 1. Deviation from the C version, which uses `strtol` (invalid input silently yields 0 there, `12pt` yields 12, `--copies 0` prints 1 copy, `--timeout -1` waits infinitely). `-p` takes a length (FR-CLI-13, Q-94).

### FR-CLI-03 Print commands (order-dependent)

| Short | Long | Argument | Meaning | Specification |
|---|---|---|---|---|
| `-t` | `--text` | `<text>` | New text block | FR-TXT |
| | (positional argument) | `<text>` | New text block, like `-t` | FR-CLI-01, FR-TXT |
| `-n` | `--newline` | `<text>` | Append line(s) to the previous text block | FR-TXT-02 |
| `-i` | `--image` | `<file>` | PNG image, not scaled | FR-IMG-01 |
| `-I` | `--image-scaled` | `<file>` | PNG image, scaled down if taller than the tape | FR-IMG-02 |
| `-c` | `--cutmark` | – | Dashed cut mark | FR-MRK-01 |
| `-p` | `--pad` | `<length>` | Blank space in mm (default) or px, e.g. `5`, `2,5`, `30px` (Q-94) | FR-MRK-02 |
| | `--vline` | `[=<length>]` | Vertical line or bar, 1 px without a value (M12.1, Q-152) | FR-MRK-04 |
| `-Q` | `--qrcode` | `<value>` | QR code (M8.4) | FR-QR-01 |
| `-C` | `--cut` | – | Between print commands: cut at this position, the label is split into sections (Q-92); without print commands: cut immediately (Q-93) | FR-CUT |
| `-a` | `--align` | `l`/`left`, `c`/`center`, `r`/`right` | Alignment of the lines of the following text blocks up to the next `-a` (Q-91) | FR-TXT-05 |
| | `--valign` | `center`, `top`, `bottom` | `top`/`bottom`: lines as a compact block at that edge, before `--line-distribution`; `center` (default): as `--line-distribution` says (M11.2, Q-138) | FR-TXT-07 |
| | `--line-distribution` | `around`, `evenly`, `between`, `stack` | How the free space across the tape is distributed, default `around` (M11.2) | FR-TXT-07 |
| | `--line-spacing` | `<factor>` or `normal` | Baseline distance as a factor of the font's line spacing, 0.5–5; `normal` = not given (M11.2, Q-138) | FR-TXT-07 |
| | `--vbox` | `ink`, `measure`, `font`, `cap` | Line box for font size and position, default `ink` (M11.3) | FR-TXT-07 |
| | `--line-gap` | `<length>` or `normal` | Added to the baseline distance: mm (default) or px, 0–20 mm or 0–300 px; `normal` = not given (M11.2, Q-138) | FR-TXT-07 |
| | `--tight-lines` / `--no-tight-lines` | – | Lines stand closer: minimum baseline distance cap height + descender, so descenders may reach down to the top of the capitals of the next line; larger automatic font size (M11.6, Q-128, Q-143) | FR-TXT-07 |
| | `--vmargin` | `<length>` or `<top>:<bottom>` | Margin at the top and bottom edge of the tape for the following jobs: one value for both, two for each edge; mm (default) or px; default 0 (M11.5, Q-128, Q-142) | FR-OUT-06 |
| | `--invert` / `--no-invert` | – | White on black for the following jobs, not for QR codes and `-c`; configuration key `invert` (M12.2, Q-153) | FR-OUT-07 |
| | `--measure-extra` | `<characters>` | Global, not order-dependent: characters added to the measuring text of `--vbox measure`, e.g. `ÄÖÜ`; at most 100 characters, no line break, taken as given (no Markdown, no escapes); empty = none (default, Q-141) | FR-TXT-07 |

### FR-CLI-04 Global print switches (not order-dependent)

| Short | Long | Argument | Meaning | Specification |
|---|---|---|---|---|
| `-m` | `--markdown` | – | Interpret texts as Markdown | FR-MD |
| | `--latex` | – | LaTeX formulas `$…$` in texts, also together with `-m` (M12.5, Q-157) | FR-TEX |
| `-M` | `--middlemark` | – | Middle mark top/bottom | FR-MRK-03 |
| `-8` | `--chain` | – | No feed/cut at the end (Q-124) | FR-PRN-04 |
| `-A` | `--auto-cut` (alias `--precut`, the C name, Q-124) | – | Cut before the label | FR-PRN-03 |
| | `--margin` | `<length>` or `<before>:<after>` | Margin before and after the label in mm (default) or px, one value for both ends or two for each end (M11.5, Q-142), 2–127 mm or 14–900 px, with `--high-resolution` 28–1800 px (Q-39, Q-94, Q-111); if not given, the printer's default | FR-PRN-05 |
| | `--feed` | `<dots>` | Alias of `--margin <dots>px` (the C name, Q-106, Q-107; M9.2): an integer without unit, the same limits and checks (V21, V22); of `--margin` and `--feed` the last one wins | FR-PRN-05 |
| | `--cut-every` | `<n>` | Cut after every n copies, 0–99, default 1; 0 = never between copies (M9.4, Q-114) | FR-OUT-05 |
| | `--mirror` | – | Mirror the label along the tape (M9.3, Q-117) | FR-OUT-04 |
| `-H` | `--high-resolution` (alias `--hires`, Q-106; `-H` Q-124) | – | Twice the resolution along the tape; the label keeps its length (M9.8, Q-111) | FR-PRN-07 |
| | `--compress` | – | Send the raster lines compressed (TIFF PackBits, `Z` for empty lines; M9.5, Q-119) | FR-PRN-08 |
| | `--halfcut` | – | Half cut between labels: the tape is cut, its backing not (printers with a half cutter; M9.6, Q-113) | FR-PRN-09 |
| | `--full-width` | – | Use the whole width of the tape up to its edges (M12.3, Q-154) | FR-OUT-08 |
| | `--compensate-cut` | – | With auto cut, send the raster line twice that the printer loses when it stops to cut (PT-P710BT; M9.12, Q-150) | FR-PRN-10 |
| | `--qr-ecc` | `L`, `M`, `Q`, `H` | Error correction of the QR codes, default `M` (M8.4) | FR-QR-01 |

`-a` (Q-91) applies from its position on the command line to all following text blocks (also with `-m`), up to the next `-a`; a text block has exactly one alignment. Before the first `-a`, the configuration key `align` applies, otherwise `left`. Example: `pt-print -a c 'A\nB' -a r 'C\nD'` centers the first block and right-aligns the second. An `-a` between a text block and an `-n` that would continue this block is an error (V26). Deviation from the C version, in which `-a` applies globally (NFR-01).

`--valign`, `--line-distribution`, `--line-spacing`, `--line-gap` (M11.2, Q-128) `--vbox` (M11.3), `--tight-lines`/`--no-tight-lines` (M11.6; the last of the two wins) `--vmargin` (M11.5, FR-OUT-06; for every job, not only text blocks), `--invert`/`--no-invert` (M12.2, FR-OUT-07; also for every job) and the layout options of FR-CLI-08 (`--max-len`, `--max-font-size`, `--min-font-size`, M11.7; `--fixed-len`, M11.8; `-W`/`--no-wrap`, M11.9) are order-dependent in the same way: each applies from its position to all following text blocks (also with `-m`) up to the next occurrence of the same option; before the first occurrence the configuration key of the same name applies (FR-CFG-02), otherwise the default. Between a text block and an `-n` that continues it they are an error (V26). Unknown or out-of-range values: `invalid value for --<option>: '<value>'`, exit 1 (as FR-CLI-10); `--line-spacing` is a decimal number with `.` or `,` and up to 2 decimal places, `--line-gap` a length as FR-CLI-13; both also take `normal`, which returns to "not given" (Q-138). `--measure-extra` (Q-141) is global like `--font`: the last occurrence wins; more than 100 characters or a line break: `invalid value for --measure-extra: '<value>'`, exit 1; it has no effect, and no warning, without `--vbox measure`.

`-a` with unknown value: `invalid value for --align: '<value>'`, exit 1 (Q-96; the C version reports `unknown alignment, defaulting to left` and aligns left).

### FR-CLI-05 Further commands

| Short | Long | Meaning |
|---|---|---|
| `-h` | `--help` | Print help, exit 0. |
| | `--usage` | Short overview, exit 0 |
| `-V` | `--version` | `pt-print <VERSION>` (from `git describe`), exit 0 |
| | `--info` | Print printer and tape info, exit 0 (FR-INF) |
| | `--list-supported` | List supported printers, immediately exit 0 (FR-INF-02) |
| | `--list-ports` | Windows and macOS only: list serial ports, immediately exit 0 (FR-PLT-02, Q-90) |
| | `--list-connected-usb` (alias `--list-connected`, the C name, Q-124) | List the connected USB printers with their serial numbers, immediately; exit 0, without printers 5 (FR-EXT-02, M9.7) |

Help, usage, version, `--list-supported`, `--list-ports` and `--list-connected-usb` are executed immediately during parsing and thus take precedence over all validations.

Help text header: `pt-print is a command line tool to print labels on Brother P-Touch printers on Linux.`; from M7 on all platforms without platform name: `pt-print is a command line tool to print labels on Brother P-Touch printers.` (Q-74).

**Groups of the help** (Q-159): `--help`, the man pages (subsections of OPTIONS) and the option tables of the README show the options in these groups, which follow the way to the label, and in this order. The groups differ from those of the C version and have no effect on parsing.

| Group | Options |
|---|---|
| content (printed in the order given) | `-t`, positional argument, `-n`, `-i`, `-I`, `-Q`, `-p`, `--vline`, `-c`, `-C` |
| text format | `-m`, `--latex`, `--font`, `--code-font`, `--font-size`, `--min-font-size`, `--max-font-size`, `--text-threshold` |
| text layout (for the following texts) | `-a`, `--valign`, `--line-distribution`, `--line-spacing`, `--line-gap`, `--tight-lines`, `--vbox`, `--measure-extra` (global, its help text says so), `--max-len`, `--fixed-len`, `-W`, `-r`, `--rotate-repeat`, `--angle`, `--vertical`, `--column-gap`, `-F`, `--cable-diameter`, `--fold-marks` |
| label | `--margin`, `--feed`, `--vmargin`, `--invert`, `--mirror`, `--full-width`, `-M`, `--qr-ecc`, `-f` |
| printing and cutting | `--copies`, `-A`, `-8`, `--cut-every`, `--halfcut`, `--compensate-cut`, `-H` |
| output and preview | `-w`, `--force-tape-width`, `-P` |
| printer connection | `-U`, `--usb-serial`, `-B`/`--bt-address`, `-N`, `--bt-port`, `--model`, `--timeout`, `--compress`, `-L`, `--lp-dpi`, `--lp-width-px`, `--lp-options` |
| configuration | `--config`, `--no-config`, the `--no-…` switches of FR-CFG-03 in the order of the groups above |
| information and messages | `--info`, `--list-supported`, `--list-connected-usb`, `--list-ports`, `-q`, `--debug`, `-h`, `--usage`, `-V` |

An order-dependent `--no-…` switch (e.g. `--no-wrap`) stands after its positive form. A new option is added to the group it belongs to, next to related options.

Help epilog: names the path of the configuration file (FR-CFG-01) and the notations for line breaks (FR-TXT-01a).

### FR-CLI-07 Transport (new)
`-U`, `-B` and `-L` are mutually exclusive. If none is given, USB applies (as before).

| Short | Long | Argument | Default | Meaning | Specification |
|---|---|---|---|---|---|
| `-U` | `--usb` | – | (implicit) | Search for USB printer automatically | FR-USB-01 |
| | `--usb-serial` (alias `--serial`, the C name) | `<serial>` | – | Use the USB printer with this serial number (M9.7) | FR-EXT-02 |
| `-B` | `--bt-address` | `<MAC>` | – | Bluetooth (RFCOMM) to a paired printer; Linux only, on Windows and macOS `-B` is `--bt-port` (FR-PLT-02, Q-124) | FR-BT |
| `-N` | `--bt-channel` | `<n>` or `auto` | `auto` | RFCOMM channel; `auto` searches for it (M8.1, FR-BT-03; default since 2026-12-05, Q-63) | FR-BT-01 |
| | `--model` | `<name>` | `PT-P710BT` | Device profile for Bluetooth | FR-BT-02 |
| `-L` | `--lp` | – | – | Output via `lp` to a CUPS printer | FR-LP |
| | `--lp-dpi` | `<dpi>` | 203 | Render dpi for `lp` | FR-LP-01 |
| | `--lp-width-px` | `<px>` | 203 | Tape width for `lp` | FR-LP-01 |
| | `--lp-options` | `<options>` | empty | Additional `lp` arguments (split shell-like) | FR-LP-02 |

Note: The label maker uses `-C` for the Bluetooth channel. Here `-C` is already `--cut`; the channel therefore has the short option `-N` (appendix E).

### FR-CLI-08 Layout options for text blocks (new, order-dependent like `-a`; chapter 5)

All options of this table are order-dependent like `-a` (Q-133 (1)): they apply from their position to the following text blocks up to the next occurrence of the same option; before the first occurrence the configuration key of the same name applies (FR-CFG-02), otherwise the default; between a text block and an `-n` that continues it they are an error (V26). Implemented: `--max-len`, `--max-font-size`, `--min-font-size` (M11.7), `--fixed-len` (M11.8), `-W` (M11.9), `-r`, `--rotate-repeat`, `--angle` (M11.10), `-F`, `--cable-diameter`, `--fold-marks` (M11.11).

| Short | Long | Argument | Default | Meaning | Specification |
|---|---|---|---|---|---|
| | `--max-len` | `<length>` or `none` | none | Maximum length of each text block: mm (default) or px, 1–1000 mm or 1–14172 px; `none` = no limit (M11.7, Q-130, Q-144) | FR-LAY-01, FR-LAY-02 |
| | `--max-font-size` | `<pt>` or `none` | none | Upper limit of the automatic font size, 0.01–144; `none` = no limit (M11.7, Q-144) | FR-LAY-03 |
| | `--min-font-size` | `<pt>` | 4 | Lower limit of the automatic font size, where its search starts, 0.01–144 (M11.7, Q-137) | FR-LAY-03 |
| | `--fixed-len` | `<length>` or `none` | none | Each text block in a segment of exactly this length: mm (default) or px, 1–1000 mm or 1–14172 px; `none` = off (M11.8, Q-130, Q-145) | FR-LAY-04 |
| `-W` | `--wrap` / `--no-wrap` | – | off | Wrap the lines of each text block into `--max-len` or `--fixed-len` as large as possible; configuration key `wrap` (M11.9, Q-132, Q-146) | FR-LAY-05 |
| `-r` | `--rotate` / `--no-rotate` | – | off | Each text block rotated by `--angle`, once; configuration key `rotate` (M11.10, Q-134, Q-147) | FR-LAY-06 |
| | `--rotate-repeat` / `--no-rotate-repeat` | – | off | Each text block rotated by `--angle` and repeated along `--max-len` or `--fixed-len`; configuration key `rotate-repeat` (M11.10, Q-134, Q-147) | FR-LAY-07 |
| | `--angle` | `90`, `180`, `270`, `-90` | 90 | Angle of `-r` and `--rotate-repeat`, counterclockwise; `-90` = `270` (M11.10, Q-134) | FR-LAY-06 |
| | `--vertical` / `--no-vertical` | – | off | Each text block with upright letters one below the other along the tape, every line a column; configuration key `vertical` (M12.4, Q-155) | FR-LAY-09 |
| | `--column-gap` | `<length>` or `normal` | `normal` | Free space between the columns of `--vertical`: mm (default) or px, 0–20 mm or 0–300 px; `normal` = half the font size (M12.4, Q-155) | FR-LAY-09 |
| `-F` | `--flag` / `--no-flag` | – | off | Each text block as a flag label for cables, `--max-len` or `--fixed-len` long; configuration key `flag` (M11.11, Q-130, Q-148) | FR-LAY-08 |
| | `--cable-diameter` | `<length>` or `none` | none (10 % of the length) | Cable diameter for the wrap area: mm (default) or px, 1–50 mm or 1–708 px; configuration key `cable-diameter` (M11.11, Q-130, Q-148) | FR-LAY-08 |
| | `--fold-marks` / `--no-fold-marks` | – | on | Fold marks of the flag label; configuration key `fold-marks` (M11.11, Q-148) | FR-LAY-08 |

### FR-CLI-09 Preview (new)

| Short | Long | Meaning | Specification |
|---|---|---|---|
| `-P` | `--preview` | Show image and ask before output | FR-PRV-01 |

### FR-CLI-11 Configuration (new)

| Short | Long | Argument | Meaning | Specification |
|---|---|---|---|---|
| | `--config` | `<file>` | Read this configuration file instead of the default file | FR-CFG-01 |
| | `--no-config` | – | Read no configuration file | FR-CFG-01 |
| | `--no-markdown`, `--no-middlemark`, `--no-chain`, `--no-auto-cut` (Q-124; no alias `--no-precut`), `--no-preview`, `--no-debug`; with M8.3 `--no-quiet`; with M9.3 `--no-mirror`, with M9.8 `--no-high-resolution`, with M9.5 `--no-compress`, with M9.6 `--no-halfcut`, with M9.12 `--no-compensate-cut`, with M12.3 `--no-full-width`, with M12.5 `--no-latex` | – | Turn off a switch that is turned on in the configuration file | FR-CFG-03 |

`--config` and `--no-config` together → `Options --config and --no-config can't be used together`, exit 1.

### FR-CLI-12 Quiet mode `-q` / `--quiet` (M8.3)
- With `--quiet`, the program writes nothing to stdout and stderr on success. All notices are suppressed, among others `<Name> found on USB bus …`, `connecting to …`, `choosing font size=…`, `image size (…)`, `printing '<file>' requires X.X mm of tape` and the output of `lp` (Q-65, Q-71).
- Output unchanged: error messages (stderr) with exit code according to chapter 10, the requested output of `--info`, `--list-supported`, `--help`, `--usage`, `--version` and the preview question with the lengths before it (FR-PRV-01, Q-97).
- Warnings without abort (`bluetooth support for <name> is untested`, `--margin`, `--high-resolution`, `--compress`, `--halfcut`, `--compensate-cut` and `--full-width` without effect, warnings of the font configuration) are also suppressed (Q-71).
- Likewise suppressed are the remaining messages without abort on stderr (`ptouch_init() failed`, `unknown tape width of <n>mm, please report this.`, `printer with <n> dpi not supported`): `--quiet` suppresses everything that is not an error with exit code ≠ 0 or requested output.
- `--quiet` with `--debug` on the command line → V23 (`Options --quiet and --debug can't be used together`, Q-71).
- Configuration key `quiet` (boolean), turned off with `--no-quiet` (FR-CFG-03). The command line wins (Q-85): `-q` turns off a `debug = true` from the file, `--debug` a `quiet = true`. If the file contains `quiet = true` and `debug = true` → `config file '<file>': 'quiet' and 'debug' can't be used together`, exit 1 (FR-CFG-04).

### FR-CLI-10 Numeric values of new options
All numeric options newly introduced in FR-CLI-07…09 are parsed **strictly** (integer or decimal number with `.`) and must be > 0. Otherwise: `invalid value for --<option>: '<value>'`, exit 1. (Since Q-96 this also applies to the old options from FR-CLI-02, with the ranges given there.)

### FR-CLI-13 Lengths `--pad`, `--margin` (Q-94)
- Two values (`--margin`, `--vmargin`; M11.5, Q-142): `<length>:<length>`, each in the notation below with its own unit, e.g. `3mm:10mm`, `1:2`, `14px:2mm`; one value applies to both ends. `,` is the decimal separator, so the values are separated by `:`. Any other form: `invalid value for --<option>: '<value>'`, exit 1.
- Notation: number, directly followed by an optional unit `mm` or `px` (case-insensitive, no space), e.g. `5`, `2.5`, `2,25mm`, `30px`. Without unit, mm applies.
- mm with up to 2 decimal places; decimal separator `.` or `,`, independent of the locale. px integer only. Signs, exponents and other units are invalid.
- Invalid notation: `invalid value for --<option>: '<value>'`, exit 1 (like FR-CLI-10). The ranges are checked by V21 and V27.
- Conversion: px = `round(mm · dpi / 25.4)`. For `--pad` the dpi of the image along the tape (printer, with `--force-tape-width` 180 dpi, with `-L` `--lp-dpi`; with `--high-resolution` twice the printer dpi, FR-PRN-07), for `--margin` the dpi of the printer along the tape (with `--high-resolution` twice). px apply unchanged in this resolution.

### FR-CLI-14 Forcing output `-f` / `--force` (M11.4, Q-131)
- Global switch (not order-dependent, no configuration key, so errors are not hidden permanently). It applies the same way to every output (printer, `-w`, `-L`, preview): one image for all.
- Without `-f` these cases are errors (exit 1); with `-f` each is a warning on stdout (suppressed by `-q`, FR-CLI-12), the label is produced, exit 0:
  - `-i` higher than the tape (FR-IMG-01): `warning: image '<file>' is higher than the tape: <h> px, tape <print_width> px, clipped`, cut evenly at the top and bottom;
  - a text block higher than the tape (FR-TXT-05, FR-TXT-07, also ink of `--vbox font`/`cap` beyond the tape): `warning: Font size <N> too large for <L> lines, clipped`; the block is placed by `--valign` before it is cut: `center` evenly at the top and bottom (an odd pixel at the bottom), `top` the top stays, `bottom` the bottom stays; the lines stand at the distance `p` without extra space;
  - overlapping lines (FR-TXT-07): `warning: lines <i> and <j> overlap`, once per pair, the lines are drawn over each other;
  - a Markdown horizontal rule over a text line (FR-TXT-07, Q-140): `warning: horizontal rule overlaps line <i>`;
  - a text block longer than `--max-len` or `--fixed-len` (FR-LAY-02, FR-LAY-04, M11.7, M11.8): `warning: text '<first line>' is longer than --<option>: …, clipped`;
  - with `-W` a word longer than `--max-len` or `--fixed-len` (FR-LAY-05, M11.9): `warning: word '<word>' is longer than --<option>: …, clipped`.
- `-f` does not change the automatic font size: it is chosen as without `-f`, including the reduction of `--vbox font`/`cap` and `--tight-lines` and the limit of `--max-len`; if that reaches 4 pt (`--min-font-size`) without fitting, the block is rendered at that size with the warnings above instead of the error.
- Not affected (stay errors): no automatic size fits (`could not estimate needed font size`, `<L> lines do not fit on a tape of <print_width> px`, FR-TXT-04), the maximum label length (FR-PRN-06) and all validations.
- Without a case that needs it, `-f` has no effect and gives no message.

### FR-CLI-06 Validation after parsing
All checks run after reading all options and merging with the configuration file (order-independent). Violations → message `pt-print: <text>: <strerror>` on stderr, exit 1. How values from the configuration file are checked is governed by FR-CFG-04.

| ID | Condition | Message |
|---|---|---|
| V1 | `--force-tape-width` without `-w` | `Option --writepng missing` |
| V2 | `--force-tape-width` with `--info` | `Options --force-tape-width and --info can't be used together` (Q-96; the C version writes `--force_tape_width`) |
| V3 | dropped (Q-93): `-C` without print commands can be combined with any option, see FR-CUT | – |
| V4 | `-m` and `--font` or `--code-font` contains `/` or ends (case-insensitive) in `.ttf`, `.otf`, `.ttc` (file path as in FR-TXT-03, Q-50) | `Option --markdown requires a font name, not a font file` |
| V5 | dropped (Q-135, M11.1): a text block may have any number of lines; the tape width limits them through the font size (FR-TXT-04, FR-TXT-05) | – |
| V6 | dropped with V5 (Q-135, M11.1) | – |
| V7 | More than one of `-U`, `-B`, `-L` | `Options --usb, --bt-address and --lp are mutually exclusive` |
| V8 | `-N`/`--bt-channel` or `--model` without Bluetooth transport (`-B` or `transport = "bluetooth"` from the configuration file) | `Option --<option> requires --bt-address` |
| V9 | `--lp-dpi`, `--lp-width-px` or `--lp-options` without `lp` transport (`-L` or `transport = "lp"`) | `Option --<option> requires --lp` |
| V10 | `-L` with `--info`, `--chain`, `--auto-cut`, `--timeout`, `--cut-every` (M9.4), `--high-resolution` (M9.8), `--compress` (M9.5), `--halfcut` (M9.6), `--compensate-cut` (M9.12) or `--full-width` (M12.3) | `Option --<option> can't be used with --lp` |
| V11 | `--force-tape-width` with `-U`, `-B` or `-L` or with `transport` from the configuration file (Q-51) | `Option --force-tape-width can't be used with --usb, --bt-address or --lp` |
| V12 | Invalid MAC address for `-B` (not `XX:XX:XX:XX:XX:XX`, hex) | `invalid bluetooth address '<value>'` |
| V13 | `--model` not in the device table or P-Lite/not supported | `unknown printer model '<name>' (see --list-supported)` |
| V21 | A value of `--margin` (each of the two, Q-142) less than 2 mm or greater than 127 mm, or less than 14 px or greater than 900 px (Q-94); with `--high-resolution` (command line or configuration file) less than 28 px or greater than 1800 px (FR-PRN-07, Q-111) | `Option --margin must be between 2 and 127 mm or 14 and 900 px`, with `--high-resolution` `… or 28 and 1800 px` |
| V22 | `--margin` with `-w` or `-L` | `Option --margin can only be used when printing via --usb or --bt-address` |
| V29 | `--font-margin` or `--fontmargin` (removed in M11.5, Q-128) | `Option --font-margin was removed, use --vmargin` |
| V32 | A text block (also `-m`) for which both `--fixed-len` and `--max-len` apply, after the order-dependent options and the configuration keys (M11.8, Q-130, Q-145 (3)); `none` resets them | `--fixed-len cannot be combined with --max-len` |
| V31 | A text block (also `-m`) for which `--min-font-size` is larger than `--max-font-size`, after the order-dependent options and the configuration keys (M11.7, Q-137, Q-144 (3)) | `--min-font-size <a> is larger than --max-font-size <b>` |
| V30 | A text block (also `-m`) for which `--tight-lines` and `--line-spacing` or `--line-gap` apply, after the order-dependent options and the configuration keys (M11.6, Q-143); `normal` resets the two | `--tight-lines cannot be combined with --line-spacing or --line-gap` |
| V28 | `--usb-serial` with `-B`, `--bt-port`, `-L` or `--force-tape-width`, or with `transport = "bluetooth"` or `"lp"` from the configuration file (M9.7, Q-112 (5)) | `Option --usb-serial can only be used with --usb` |
| V25 | Option that is hidden on the platform (M7, chapter 18) | `Option --<option> is not supported on this platform` |
| V23 | `--quiet` with `--debug` (M8.3, Q-71) | `Options --quiet and --debug can't be used together` |
| V26 | `-a`, `--valign`, `--line-distribution`, `--line-spacing`, `--line-gap` (M11.2) or `--vbox` (M11.3) or `--vmargin` (M11.5) or `--invert`/`--no-invert` (M12.2) or `--tight-lines`/`--no-tight-lines` (M11.6) or `--max-len`, `--max-font-size`, `--min-font-size` (M11.7) or `--fixed-len` (M11.8) or `--wrap`/`--no-wrap` (M11.9) or `-r`/`--no-rotate`, `--rotate-repeat`/`--no-rotate-repeat`, `--angle` (M11.10) or `-F`/`--no-flag`, `--cable-diameter`, `--fold-marks`/`--no-fold-marks` (M11.11) or `--vertical`/`--no-vertical`, `--column-gap` (M12.4) between a text block and an `-n` that continues it (`-t a -a c -n b`; Q-91, already during parsing); the first such option after the block is named | `Option --<option> can't be used between --text and --newline` |
| V27 | `-p` less than 0.1 mm or greater than 100 mm, or less than 1 px or greater than 1000 px (Q-94) | `Option --pad must be between 0.1 and 100 mm or 1 and 1000 px` |
| V35 | `--vline` less than 0.1 mm or greater than 100 mm, or less than 1 px or greater than 1000 px (M12.1, Q-152) | `Option --vline must be between 0.1 and 100 mm or 1 and 1000 px` |
| V36 | A text block for which `--vertical` and `-r`, `--rotate-repeat`, `-W`, `-F` or `-m` (with M12.5 also `--latex`) apply, after the order-dependent options and the configuration keys (M12.4, Q-155); the first of them in this order is named | `Option --vertical can't be combined with --<option>` |
| V37 | `--column-gap` on the command line, but no text block for which `--vertical` applies (M12.4, Q-155); the configuration key alone is no error | `Option --column-gap can only be used with --vertical` |
| V38 | A text block for which `--vertical` and the angle `180` apply, from the command line or the configuration file (M12.4, Q-155) | `Option --vertical requires --angle 90 or 270` |
| V14 | dropped (Q-130 (2): no `--maxlen-*` and `--cable-diameter-*` variants) | – |
| V15 | A text block for which `-r` and `--rotate-repeat` apply, after the order-dependent options and the configuration keys (M11.10, Q-147 (1)) | `Options --rotate and --rotate-repeat are mutually exclusive` |
| V16 | A text block for which `-W`, `--rotate-repeat` or `-F` applies without `--max-len` or `--fixed-len`, after the order-dependent options and the configuration keys (M11.9, M11.10, M11.11, Q-146 (1), Q-147 (4), Q-148 (1)) | `Option --<option> requires --max-len or --fixed-len` (`wrap`, `rotate-repeat` or `flag`) |
| V17 | A text block for which `-F` and `--rotate-repeat` apply (checked as V16, M11.11; `--fixed-len` gives the length of the flag, Q-130) | `Option --flag can't be used with --rotate-repeat` |
| V18 | A text block for which `-W` and `-r` or `--rotate-repeat` apply (checked as V16, M11.10, Q-147 (4)) | `Text wrap is not implemented for rotated text` |
| V33 | `--angle` on the command line, but no text block for which `-r` or `--rotate-repeat` (with M12.4 also `--vertical`) applies (M11.10, Q-147 (1)); the configuration key `angle` alone is no error | `Option --angle requires --rotate, --rotate-repeat or --vertical` |
| V34 | A text block for which `-F` and an `--angle` of the command line apply (M11.11, Q-134, Q-148 (1)); the configuration key `angle` is ignored for `-F` | `Option --angle can't be used with --flag` |
| V19 | `--cable-diameter`, `--fold-marks` or `--no-fold-marks` on the command line, but no text block for which `-F` applies (M11.11, Q-148 (1)); the configuration keys alone are no error; the first such option is named | `Option --<option> can only be used with --flag` |
| V20 | A text block for which `-m` and `-W` apply (checked as V16, Q-146 (1); Q-15: Markdown works with the other layout modes; `-W` with Markdown is a possible extension, FR-EXT-04) | `Option --markdown can't be combined with --wrap` |
| V39 | A text block for which `--latex` and `-W` apply (checked as V16; with `-m` too, V20 is reported; M12.5, FR-TEX-03) | `Option --latex can't be combined with --wrap` |

V14–V20 concern the layout options (FR-CLI-08, chapter 5) and come with them, not in version 1. V21 and V22 belong to version 1, V25 to M7, V23 to M8.3, V28 to M9.7.

### FR-CFG Configuration file (new)
Default values for global options can be stored in a configuration file. Values on the command line override them.

#### FR-CFG-01 Location
- Default file: `$XDG_CONFIG_HOME/pt-print/config.toml`, without `XDG_CONFIG_HOME` `~/.config/pt-print/config.toml` (Linux; other platforms FR-PLT-05).
- If the default file is missing, the built-in defaults apply, without a message.
- `--config <file>` reads this file instead; if it is missing or not readable → `could not read config file '<file>': <reason>`, exit 1.
- `--no-config` reads no file.
- With `--debug`: `using config file '<file>'` or `no config file found`.
- `--help`, `--usage`, `--version` and `--list-supported` read no configuration file (FR-CLI-05).

#### FR-CFG-02 Format and keys
- TOML (UTF-8). Keys are the long names of the options without `--`; values have the matching TOML type (string, integer, boolean). Example:

  ```toml
  font = "Roboto:bold"
  font-size = 0
  align = "center"
  markdown = true
  transport = "bluetooth"
  bt-address = "EC:79:49:12:34:56"
  bt-channel = 1
  model = "PT-P710BT"
  ```

- Allowed keys (global options only). Aliases of options are no keys: since Q-124 the keys `bluetooth-address` and `precut` are unknown keys (`bt-address`, `auto-cut`).

| Key | Type | Corresponds to |
|---|---|---|
| `font` | string | `--font` |
| `code-font` | string | `--code-font` |
| `font-size` | number (TOML integer or float, up to 2 decimal places), 0 or 0.01–144 (M9.11); strings are invalid | `--font-size` |
| `font-margin` | removed (M11.5, Q-128): `config file '<file>': key 'font-margin' was removed, use 'vmargin'`, exit 1 | – |
| `vmargin` | a length as `margin` (number in mm or string with unit), a string `"<top>:<bottom>"` or an array of two lengths (`[1, 2]`, Q-142) | `--vmargin` before its first occurrence (M11.5) |
| `invert` | `true`, `false` | `--invert`/`--no-invert` before their first occurrence (M12.2) |
| `text-threshold` | integer 1–100 | `--text-threshold` (M9.10) |
| `align` | `left`, `center`, `right` | `-a` before the first `-a` of the command line (Q-91) |
| `valign` | `center`, `top`, `bottom` | `--valign` before its first occurrence on the command line (M11.2) |
| `line-distribution` | `around`, `evenly`, `between`, `stack` | `--line-distribution` before its first occurrence (M11.2) |
| `vbox` | `ink`, `measure`, `font`, `cap` | `--vbox` before its first occurrence (M11.3) |
| `tight-lines` | `true`, `false` | `--tight-lines`/`--no-tight-lines` before their first occurrence (M11.6) |
| `wrap` | `true`, `false` | `--wrap`/`--no-wrap` before their first occurrence (M11.9) |
| `rotate`, `rotate-repeat` | `true`, `false` | `-r`/`--no-rotate`, `--rotate-repeat`/`--no-rotate-repeat` before their first occurrence (M11.10) |
| `angle` | `90`, `180`, `270`, `-90` (number) | `--angle` before its first occurrence (M11.10) |
| `vertical` | `true`, `false` | `--vertical`/`--no-vertical` before their first occurrence (M12.4) |
| `column-gap` | a length as `margin`, or `"normal"` | `--column-gap` before its first occurrence (M12.4) |
| `flag`, `fold-marks` | `true`, `false` | `-F`/`--no-flag`, `--fold-marks`/`--no-fold-marks` before their first occurrence (M11.11) |
| `cable-diameter` | a length as `margin`, or `"none"` | `--cable-diameter` before its first occurrence (M11.11) |
| `max-len`, `fixed-len` | a length as `margin` (number in mm or string with unit), or `"none"` | `--max-len` (M11.7), `--fixed-len` (M11.8) before their first occurrence |
| `max-font-size`, `min-font-size` | number as `font-size` (0.01–144); `max-font-size` also `"none"` | `--max-font-size`, `--min-font-size` before their first occurrence (M11.7) |
| `line-spacing` | number (TOML integer or float, up to 2 decimal places), 0.5–5, or `"normal"` (= not set) | `--line-spacing` before its first occurrence (M11.2) |
| `line-gap` | number in mm (up to 2 decimal places, 0–20) or string with unit such as `"1.5mm"`, `"4px"` (0–300 px), or `"normal"` (= not set) | `--line-gap` before its first occurrence (M11.2) |
| `measure-extra` | string, at most 100 characters, no line break; `""` = none | `--measure-extra` (Q-141) |
| `copies` | integer ≥ 1 | `--copies` |
| `timeout` | integer ≥ 0 | `--timeout` |
| `markdown`, `middlemark`, `chain`, `auto-cut`, `preview`, `debug` | boolean | `-m`, `-M`, `--chain`, `--auto-cut`, `-P`, `--debug` |
| `latex` | boolean | `--latex` (M12.5) |
| `high-resolution` | boolean | `--high-resolution` (M9.8) |
| `compress` | boolean | `--compress` (M9.5) |
| `halfcut` | boolean | `--halfcut` (M9.6) |
| `full-width` | boolean | `--full-width` (M12.3) |
| `compensate-cut` | boolean | `--compensate-cut` (M9.12) |
| `mirror` | boolean | `--mirror` (M9.3) |
| `cut-every` | integer 0–99 | `--cut-every` (M9.4) |
| `transport` | `usb`, `bluetooth`, `lp` | `-U`, `-B`, `-L` (default transport) |
| `bt-address` | string (MAC) | Address for `--bt-address` (Linux) |
| `bt-channel` | integer ≥ 1; from M8.1 also `"auto"` | `-N` |
| `margin` | number in mm (up to 2 decimal places, 2–127) or string with unit such as `"2.5mm"`, `"20px"` (Q-94), or two values as a string `"3mm:10mm"` or an array `[3, 10]` (Q-142); px 14–1800 here, the range of the resolution in use is checked by V21 when printing (FR-PRN-07) | `--margin` |
| `model` | string | `--model` |
| `usb-serial` | string | `--usb-serial` (M9.7); without effect with another transport (FR-CFG-04) |
| `lp-dpi`, `lp-width-px` | integer ≥ 1 | `--lp-dpi`, `--lp-width-px` |
| `lp-options` | string | `--lp-options` |
| `quiet` | boolean | `-q` (M8.3) |
| `qr-ecc` | `L`, `M`, `Q`, `H` | `--qr-ecc` (M8.4) |

- Not allowed are print commands (`-t`, `-n`, `-i`, `-I`, `-c`, `-p`, positional arguments), one-off commands (`-C`, `--info`, `--help` …), `-w` and `--force-tape-width`.
- The layout options of chapter 5 are added with their milestones (Q-43): `max-len`, `max-font-size`, `min-font-size` with M11.7, `fixed-len` with M11.8, `wrap` with M11.9, `rotate`, `rotate-repeat`, `angle` with M11.10, `flag`, `fold-marks`, `cable-diameter` with M11.11.

#### FR-CFG-03 Precedence
- Order: built-in defaults < configuration file < command line. Within the command line, the last value wins as before (FR-CLI-01).
- Switches that are turned on in the file are turned off by `--no-<switch>` (FR-CLI-11). `-m` and `--no-markdown` on the command line: the last one wins.
- Transport: `-U`, `-B` or `-L` on the command line replace `transport` from the file. `transport = "bluetooth"` requires `bt-address`. `-B <MAC>` on the command line replaces `bt-address`.

#### FR-CFG-04 Checking
- Syntax error → `config file '<file>': <message of the TOML parser>`, exit 1.
- Unknown key → `config file '<file>': unknown key '<key>'`, exit 1.
- Wrong type or invalid value (incl. invalid MAC address and unknown model, cf. V12, V13) → `config file '<file>': invalid value for '<key>'`, exit 1.
- `transport = "bluetooth"` without `bt-address` → `config file '<file>': transport 'bluetooth' requires 'bt-address'`, exit 1.
- The combination checks V1–V13, V21, V22 (with chapter 5 additionally V14–V20) refer to the command line; V21 also checks a `margin` from the file against the px range of the resolution in use when it applies (FR-PRN-07). Values from the file that have no effect in the chosen use case are ignored without error (e.g. `font` with `--cut`, `bt-channel` and `model` without Bluetooth, `lp-*` without `lp`, `copies` with `-w`). Exception: A transport from the file counts for the checks as if given on the command line (e.g. V10 with `transport = "lp"` and `--cut`, V11 with `transport` and `--force-tape-width`, Q-51), as long as the command line specifies no transport.

---

## 3. Text

### FR-TXT-01 Text block
- `-t` and every positional argument always create a new text block (FR-CLI-01).
- The text is split into lines at `\n` (two characters backslash + n) and at real line breaks; the separator that occurs first applies. With `--latex` (M12.5) `\n` does not split inside a formula (FR-TEX-01).
- A text block may have any number of lines (M11.1, Q-135); the C version allows at most 4 (V5, dropped). The tape width limits the number through the font size (FR-TXT-04, FR-TXT-05).

### FR-TXT-01a Line breaks in the shell (documentation)
Help (epilog), man page and README MUST show the equivalent notations:

```sh
pt-print -t 'foo\nbar\nbaz'           # program splits the literal \n
pt-print 'foo\nbar\nbaz'              # ditto as positional argument
pt-print -t $'foo\nbar\nbaz'          # bash/zsh ANSI-C quoting: real line breaks
pt-print -t foo -n bar -n baz         # individual lines
pt-print foo -n bar -n baz            # ditto with positional argument
```

Notes that are documented as well:
- In `$'…'` the shell evaluates backslashes itself. Markdown escapes must be doubled there (`$'a\\*b'` yields `a\*b`).
- In double quotes, `!` (images in Markdown) is subject to bash history expansion; use single quotes or `$'…'`.
- In double quotes the shell replaces `$x` in formulas (FR-TEX-01, M12.5); use single quotes.
- Real line breaks also work with multi-line strings in single quotes.

### FR-TXT-02 Appending with `-n`
- `-n` appends its line(s) to the last job if it is a text block; otherwise a new text block is created.
- `-n` also splits at `\n`/line break.

### FR-TXT-03 Font
- `--font` is a **file path** or a **name with style** (Q-45, Q-46). A value counts as a file path if it contains `/` or ends in `.ttf`, `.otf` or `.ttc` (case-insensitive).
- Syntax of the name: `<family>[:<style>]…`. The styles are evaluated by the program itself (no fontconfig pattern) so that the syntax is the same on all platforms (chapter 18):
  - Weight: `thin` (100), `extralight` (200), `light` (300), `regular` (400), `medium` (500), `semibold` (600), `bold` (700), `extrabold` (800), `black` (900).
  - Slant: `italic`, `oblique`.
  - Case-insensitive; an unknown style → `unknown font style '<style>' in '<font>'`, exit 1.
- Family: comparison with the family names of the system fonts, ignoring case and spaces (`RobotoMono` = `Roboto Mono`, `DejaVuSans` = `DejaVu Sans`).
- If the family does not exist: `font '<name>' not found`, exit 1. No silent substitution by another font.
- If the requested style is missing in the family, the closest face of the same family is chosen (font matching rules according to CSS Fonts Level 4); no synthetic bold or italic. With `--debug`: `using font file '<path>'`.
- The system fonts are searched via the platform's interface (Linux: fontconfig). If it is not available: warning `warning: font config not available`; then only file paths work.
- Default `Roboto` (Q-45): narrower than DejaVu Sans (about 14 % shorter labels at the same tape width), license Apache-2.0, on Fedora package `google-roboto-fonts`. Deviation from the C version (`DejaVuSans`, NFR-01).
- Rendering uses the **render dpi** (horizontal and vertical), without antialiasing, in black. In the C version always 180 dpi (see E1). Hinting, glyph positions and the coverage threshold: FR-TXT-06.

### FR-TXT-04 Font size
- Sizes are decimal numbers (M9.11, Q-129). Output of a size N in messages: with `.` as decimal separator, without trailing zeros, at most 2 decimal places, integers without decimal point (C-compatible): `8`, `8.5`, `8.25`.
- With `--font-size N > 0`: size N; output `setting font size=N`. (Until M11.5 `--font-margin` with `--font-size` gave `ignoring setting font margin=M`; `--font-margin` is removed, V29.)
- Otherwise automatic, for each line:
  - Target height `want = print_width / number of lines` (integer division); `print_width` is the space between the `--vmargin` margins (FR-OUT-06).
  - Since M11.2 the general rule of FR-TXT-07 applies: the largest size at which all lines fit with the minimum baseline distance; without `--line-spacing`, `--line-gap`, `--tight-lines` and `--line-distribution stack` it is exactly the rule of this list.
  - Measuring text = line + ``!"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\]^_`abcdefghijklmnoprqstuvwxyz{|}~``.
  - Search in two steps (M9.11, Q-129): (1) starting at `--min-font-size` (default 4 pt, M11.7, Q-137) in whole points upwards, as the C version: the size before the first size whose height of the bounding box of the measuring text is > `want`; result N; (2) then N.1, N.2 … N.9 upwards in steps of 0.1 pt: the size before the first one that is too high, at most N.9. The result is therefore never smaller than that of the C version and less than 1 pt larger. If 4 pt is already too high, no size fits.
  - With `--max-font-size` only sizes up to it (FR-LAY-03); with `--max-len` additionally only sizes at which the block is at most that long (FR-LAY-02, M11.7). If 4 pt (or `--min-font-size`) is already too high, no size fits; the reductions of FR-TXT-07 (`--vbox font`/`cap`, `--tight-lines`) also stop at `--min-font-size`.
  - If no size fits, rendering fails: with one line `could not estimate needed font size`, with L ≥ 2 lines `<L> lines do not fit on a tape of <print_width> px` (M11.1, Q-135; with `-m` L counts the text lines, not the horizontal rules).
- The minimum over all lines is used; output `choosing font size=N`.
- Pixel size = `N · render dpi / 72` (at 180 dpi 1 pt = 2.5 px). TrueType fonts with hinting instructions and `head` flags bit 3 are scaled at the rounded pixel size (FR-TXT-06): for them only steps of 1 px are visible, at 180 dpi about 0.4 pt (8.25 and 8.5 pt both give 21 px). README and man page point this out (Q-129 (7)).

### FR-TXT-05 Layout (without Markdown)
This is the layout with the defaults `--line-distribution around` and without `--line-spacing`/`--line-gap`; FR-TXT-07 generalizes it (M11.2).
- `max_height` = largest height of the bounding box of the lines (without measuring suffix).
- `max_height · lines > print_width` → `Font size N too large for L lines`, rendering fails; with `-f` a warning and clipping (FR-CLI-14).
- Image length = largest line width (width of the bounding box).
- `unused = print_width − max_height · lines`.
- Baseline of line i (0-based): `i · (print_width / lines) + max_height − ofs + (unused / lines) / 2`.
  - `ofs` = bottom edge of the line text minus bottom edge of `"z"` (descender correction).
- x start: `−brect_left + alignment offset`; offset: left 0, centered `(length − line width)/2`, right `length − line width`.
- Error → `could not render text`, exit 1.

### FR-TXT-06 Rasterization and `--text-threshold` (M9.10, Q-126)
- Goal: text has the weight of the C version. libgd 2.3.3 (`gdImageStringFTEx` with a negative colour) loads glyphs with FreeType `FT_LOAD_DEFAULT`, renders them in grayscale at whole-pixel origins, rounds the coverage to 8 levels and sets a pixel from level 4, i.e. from a coverage of about 44 %. A plain 50 % threshold without hinting (`pt-print` up to M9.9) prints visibly thinner (Arial Nova 8, two lines: 1462 instead of 1699 dots).
- **Outlines and hinting:** glyph outlines come from `skrifa` at the pixel size of FR-TXT-04 (render dpi across the tape), with the font variations of FR-TXT-03 (`wght`). Hinting in the normal mode, which corresponds to FreeType `FT_LOAD_DEFAULT` with the TrueType interpreter version 40 (`skrifa` `Target::Smooth` with `SmoothMode::Normal`): outlines are aligned to the pixel grid across the tape only. Fonts without hinting instructions get the automatic hinter, CFF fonts the CFF hinter (`Engine::AutoFallback`). Not the monochrome mode (`FT_LOAD_TARGET_MONO`, `Target::Mono`): libgd does not use it.
- **Pixel size:** TrueType fonts with hinting instructions whose `head` flags set bit 3 (integer pixel sizes) are scaled at the rounded pixel size, as FreeType does (9 pt at 180 dpi: 23 instead of 22.5 px), for the outlines and the shaping; fonts for the automatic hinter keep the exact size. This changes the automatic font size only through the measured heights.
- **Glyph positions:** lines are shaped by `swash` as before (kerning, ligatures, unrounded advances). The origin of every glyph is rounded to the nearest whole dot along the tape; the baseline lies on a whole dot as before. Line widths stay within ±1 dot of the unrounded layout. Not the rounded hinted advances of libgd (they make lines 1.5–3 % shorter, Q-126).
- **Coverage:** every dot gets the area of the outline it covers (0–255, as the FreeType gray rasterizer; outline drawn with y up as in the font, ADR 0017). A dot is black if its coverage is ≥ `round(T · 255 / 100)`, with `T` the threshold in percent (default 44 → 112, in high resolution 36 → 92).
- **`--text-threshold <T>`** (configuration key `text-threshold`, FR-CFG-02): integer 1–100; smaller values print heavier, larger ones thinner. Default 44, with `--high-resolution` 36 (see below). A value given on the command line or in the configuration file applies unchanged in both resolutions; only the default depends on the resolution (owner, 2026-12-12). Read strictly as FR-CLI-02: otherwise `invalid value for --text-threshold: '<value>'`, exit 1.
- **Scope:** all text: `-t`, `-n`, positional arguments, Markdown including bold, italic and the code font (FR-MD-06, FR-MD-07), for every output (printer, `-w`, `-P`, `-L`). Not affected: images (`-i`, `-I`, Markdown images; threshold 128, FR-IMG), QR codes, cut marks, the middle mark, underline and strikethrough (rectangles, FR-MD-06).
- **High resolution** (FR-PRN-07): hinting at the pixel size across the tape, then the outline is scaled by 2 along the tape, the glyph origin is rounded to whole dots at the dpi along the tape. Without `--text-threshold` and without the configuration key the default is 36 instead of 44 (→ 92), so that text keeps the weight of the normal resolution: device test T2 (2026-12-19, Arial Nova 8 with 36, 40 and 44) found 36 the best match. Calculated for Arial Nova, Roboto, DejaVu Sans and Liberation Serif at 8 and 11 pt, 36 gives on average 99.6 % of the black area of the normal resolution, 40 gives 97.5 %, 44 gives 95.7 %.
- **Measuring:** bounding boxes and widths (FR-TXT-04, FR-TXT-05, FR-MD-06) use the same rasterization with the same threshold, so the automatic font size and the layout match the drawn image. Another threshold can therefore change the automatic font size.
- Pixel equality with libgd is not required (NFR-01): the rasterizer, the kerning (GPOS by `swash`, libgd only the `kern` table) and the glyph positions differ. Implementation (2026-12-12, `-w`, 70 px, two lines): the same number of dots as `ptouch-print` for Arial Nova, Roboto, Roboto Mono, DejaVu Sans, Liberation Serif and Noto Sans at 7–14 pt, apart from 1–4 dots in four cases.

### FR-TXT-07 Vertical placement of the lines (M11.2, M11.3, M11.6, Q-128, Q-138, Q-139, Q-143)
- **Options** (order-dependent, FR-CLI-03; configuration keys FR-CFG-02): `--valign center|top|bottom` (default `center`), `--line-distribution around|evenly|between|stack` (default `around`), `--line-spacing <factor>` (0.5–5), `--line-gap <length>` (0–20 mm or 0–300 px), `--vbox ink|measure|font|cap` (default `ink`, M11.3), `--tight-lines` (M11.6). Without these options the result is that of FR-TXT-04 and FR-TXT-05 (C-compatible, NFR-01).
- **Normal line spacing N** of the font at the font size, in px (rounded): ascender − descender + line gap, from the `OS/2` typo metrics if the font sets `USE_TYPO_METRICS` (`fsSelection` bit 7), otherwise from `hhea`; if the `hhea` values are 0, the typo values, and if these are 0 too, `usWinAscent`/`usWinDescent` (as FreeType and HarfBuzz).
- **Line box `--vbox`** (M11.3, Q-128, Q-127): the measure of a line for the automatic font size and for the position, relative to its baseline (top `T`, bottom `B`, height `h = B − T`):
  - `ink` (default, C-compatible): font size from the measuring texts (`h = H`), position by the inked dots of each line (the boxes of FR-TXT-05);
  - `measure`: the measuring texts of all lines (FR-TXT-04, with Markdown FR-MD-06), extended after the ASCII characters by the characters of `--measure-extra` (Q-141, default none); `T` the highest top, `B` the lowest bottom of them; a line with characters beyond them (e.g. `Ä` without `--measure-extra ÄÖÜ`) makes the box taller, so such texts form their own baseline group;
  - `font`: ascender and descender of the font file (as N, without the line gap);
  - `cap`: from the top of `H` to the bottom of `z` (the cap height above the baseline, FR-TXT-05); descenders and ink above the cap height lie outside the box.
  - With `measure`, `font` and `cap` every line of the block has the same box, so the baselines are equidistant, and blocks with the same font size, number of lines and options stand on the same baseline (Q-127).
- **Explicit baseline distance** `L = round(factor · N) + gap`: when `--line-spacing` or `--line-gap` applies to the block (defaults factor 1, gap 0). The value `normal` returns an option to "not given" (Q-138). The gap in mm is converted with the dpi across the tape (printer dpi, with `--force-tape-width` 180, with `-L` `--lp-dpi`; not doubled by `--high-resolution`), px apply unchanged.
- **Minimum distance** `P` of two lines: with explicit `L`: `P = L`, also below `h`, so lines may overlap; with `--tight-lines` `P = min(h, C + D)` (below); otherwise with `around`, `evenly`, `between` the box height `h` (with `ink` the height `H` of the highest measuring text of the lines, FR-TXT-04), with `stack` `max(h, N)`.
- **`--tight-lines`** (M11.6, Q-128, Q-143; `--no-tight-lines` switches it off): `C` = cap height (top of `H` above the baseline, as `--vbox cap`), `D` = descender (lowest bottom of the measuring texts below the baseline); `P = min(h, C + D)`, so descenders may reach down to the top of the capitals of the next line and `--tight-lines` never moves lines apart (with `--vbox cap` it has no effect). `P` is used like an explicit `L`: for the automatic font size, as the box distance `p` of `around`, `evenly`, `between` and as the baseline distance of `stack` (instead of `max(h, N)`), also with `--font-size`. Inked pixels of two lines may touch; if a pixel is inked by two lines, the automatic font size is reduced in steps of 0.1 pt as with `--vbox cap`; with `--font-size` → `lines <i> and <j> overlap`, with `-f` a warning. Together with `--line-spacing` or `--line-gap` an error (V30). Markdown: `C` from the regular face of `--font`, `D` from the measuring texts of FR-MD-06; horizontal rules as Q-140.
- **Automatic font size** (FR-TXT-04, FR-MD-06; whole points then tenths): the largest size at which `(lines − 1) · P + h ≤ print_width` (the space between the `--vmargin` margins, FR-OUT-06). With `ink` and `P = H` this is the rule of FR-TXT-04.
- **`around`, `evenly`, `between` (line boxes):** every line has a box: with `ink` of height `max_height` (FR-TXT-05) whose bottom edge is at the bottom of the line's ink (descender correction `ofs` of FR-TXT-05), otherwise the box of `--vbox`. Box distance (top edge to top edge) at least `p`: with explicit `L` `p = L`, otherwise `p` = the box height. `(lines − 1) · p + box height > print_width` → `Font size N too large for L lines`. The free space `u = print_width − (lines − 1) · p − box height` is distributed with integer divisions:
  - `around`: every box distance grows by `e = u / lines`, the first box starts at `e / 2` (with `p = max_height` exactly FR-TXT-05);
  - `evenly`: `e = u / (lines + 1)`, the first box starts at `e`, so the margins equal the gaps;
  - `between`: `e = u / (lines − 1)`, the first box starts at 0, the last ends at the bottom edge (rounding rest aside); a single line is centered (with `top`/`bottom` see below, Q-138).
  - Box i starts at `start + i · (p + e)`; its baseline is `box top + max_height − ofs_i` with `ink`, otherwise `box top − T`.
- **`stack`:** the baselines are exactly `P` apart (with explicit `L` `L`, otherwise `max(h, N)`). With `ink` the block reaches from the highest to the lowest inked dot of its lines (usually the top of the first and the bottom of the last line), otherwise from the top of the first box to the bottom of the last; if it is higher than the tape → `Font size N too large for L lines`. The free space is placed by `--valign`: `top` 0 above, `bottom` all above, `center` half (integer division) above.
- **`--valign top` and `bottom` take priority** over the distribution (Q-138): the lines form a compact block at the top or bottom edge, and `--line-distribution` only sets how close they stand: `stack` as above, `around` the boxes of `around` without extra space (box distance `p`), `evenly` and `between` are ignored like `around`, with `warning: --line-distribution <value> ignored, --valign <value> applies` (like the other warnings, suppressed by `-q`, FR-CLI-12). This also applies when the value comes from the configuration key `valign`.
- **`--valign center`** (default) is also the reset: the block is placed by the distribution as described above; with `stack` the block is centered, with `between` a single line is centered.
- **Ink outside the box** (`measure` cannot have any; `font`, `cap`; Q-128, Q-139): if inked dots of a line would lie above the top or below the bottom edge of the tape, or with `cap` dots of two lines would overlap (an inked pixel of both lines; dots side by side are allowed, Q-139), the automatic font size is reduced in steps of 0.1 pt until they fit; if even 4 pt does not fit → `could not estimate needed font size` or `<L> lines do not fit on a tape of <print_width> px` (FR-TXT-04); with `--font-size` → `Font size N too large for L lines` (FR-TXT-05) or `lines <i> and <j> overlap`. With `-f` a warning and clipping (FR-CLI-14).
- **Overlap:** if the explicit `L` is smaller than `H`, or with `--tight-lines`, lines may overlap. Dots of two lines may touch (side by side, also diagonally); if a pixel is inked by two lines (as with `--vbox cap`, Q-139) → `lines <i> and <j> overlap` (1-based numbers of the lines), rendering fails; with `-f` a warning, the lines are drawn over each other (FR-CLI-14).
- **Markdown** (FR-MD-04…06): the same rules; a horizontal rule takes part in the overlap check like a line: if one of its pixels is inked by a text line → automatic size reduced, with `--font-size` `horizontal rule overlaps line <i>` (Q-140), with `-f` a warning; `H` from the measuring texts of FR-MD-06, `N` from the regular face of `--font`. With `stack` the ink of a line includes its images (FR-MD-05). Images reach from the top of the line box to the baseline: with `ink` `max_height − ofs` (FR-MD-05), otherwise `−T`; `measure` uses the measuring texts of FR-MD-06. A horizontal rule lies with `around`, `--vbox ink` and without explicit `L` or `--tight-lines` as FR-MD-04, otherwise (`evenly`, `between`, `stack`, an explicit `L`, `--tight-lines`, or `--vbox measure`, `font`, `cap`) in the middle between the bottom of line i and the top of line i+1 (rows `y−1` and `y`, `y` = half of their sum, rounded up).
- Layout modes: chapter 5.

---

## 4. Markdown (`-m`) and LaTeX formulas (`--latex`)

### FR-MD-01 Scope and parser
- Applies to all text blocks (`-t`/`-n`), regardless of the position of `-m`.
- Each line is parsed **on its own**; formatting never spans lines.
- Only **inline formatting** (FR-MD-02, FR-MD-07), images (FR-MD-05), escapes (FR-MD-03) and the horizontal rule (FR-MD-04) are supported. The rules follow CommonMark 0.31 where they are named, with the extensions strikethrough (`~~`, GFM) and underline (`++`), but deliberately deviate from it (word-boundary rule, FR-MD-02). The parser is **own code without external dependency** (module `render::markdown`, Q-48, ADR 0004). Markdown is deliberately **not** compatible with the C version (NFR-01).
- Procedure per line:
  1. Check for horizontal rule (FR-MD-04); if it applies, the line is not parsed further.
  2. Remove leading and trailing spaces and tabs.
  3. Parse the line as inline Markdown and convert it into sections (text with style bit flags, image, code).
- There is no block syntax (M8.2, Q-62 moot): `# x`, `1. Storage`, `> x`, `- x`, `| a |`, ` ``` ` are text without special treatment.
- Links (`[a](b)`), autolinks (`<https://…>`), inline HTML (`<b>`) and entities (`&amp;`) are literal text (Q-69).
- With `--latex` (M12.5) `$…$` is a LaTeX formula (FR-TEX-01); with `-m` alone it is text.

### FR-MD-02 Inline formatting

| Syntax | Style |
|---|---|
| `**x**`, `__x__` | bold |
| `*x*`, `_x_` | italic |
| `++x++` | underlined |
| `~~x~~` | strikethrough |
| `` `x` `` | code (FR-MD-07) |

- Styles are bit flags and can be freely combined/nested (`***x***`, `**_x_**`, `~~**x**~~`, `++**x**++`).
- **Word-boundary rule** (Q-70, deliberately not CommonMark): the same rule applies to all markers. A marker opens only at the start of a word (at the start of the line or after a space or punctuation) and if a non-space follows; it closes only at the end of a word (after a non-space) and if end of line, space or punctuation follows. Punctuation is every character that is neither a letter nor a digit (Unicode) nor a space, thus also `«`, `»`, `„`, `“`, `–` (Q-84): `«**x**»` works.
- **Runs** (Q-83, as CommonMark "process emphasis"): a run of `*` or `_` may be of any length. A closer is paired with the nearest open run of the same character; if both still have at least 2 characters, 2 are used (bold), otherwise 1 (italic). Characters left in a run stay available for further pairs; unpaired runs between opener and closer, and characters left over at the end, are text. The "rule of 3" of CommonMark applies (Q-105): if one of the two runs can both open and close, they pair only if the sum of their original lengths is not a multiple of 3, unless both lengths are multiples of 3. `~~` and `++` are markers only as a run of exactly two characters.
- Examples: `snake_case`, `C++ and C++`, `**open x`, `5*3*2` and `foo**bar**baz` remain text; `**bold**.` is bold; `*a *b*` sets only `b` in italics; `**a*` → `*` + italic `a`; `***x** y*` → italic `x y` with bold `x`.
- Markers without partner are normal text.

### FR-MD-03 Escapes
`\` before an ASCII punctuation character yields the character as text. Before other characters the backslash is retained. In code (FR-MD-07) no escapes apply.

### FR-MD-04 Horizontal rule
- A line that (ignoring spaces) consists of at least 3 identical characters `-`, `*` or `_` is a horizontal rule.
- It occupies no line space; any number of text lines (M11.1), at most one rule between two text lines.
- Horizontal rule as first or last entry or two directly in a row → `a horizontal rule must be placed between two lines of text`, rendering fails.
- Drawing: between text line i and i+1 at `y = (i+1) · (print_width / lines)`, rows `y−1` and `y`, over the whole image length; with `--line-distribution evenly`, `between` or `stack`, or with `--line-spacing`/`--line-gap`, `--tight-lines` or `--vbox measure`, `font`, `cap`, in the middle between the two lines (FR-TXT-07, M11.2, M11.3).

### FR-MD-05 Images
- Syntax `![alt](path)`: the alt text ends at the first `]` (`\]` inside it is allowed). The path has no spaces (parentheses inside must be balanced); if it contains spaces, it is put in angle brackets: `![alt](<my logo.png>)`. An optional title in `"…"` or `'…'`, separated by a space (`![a](x.png "Title")`), and the alt text are ignored. Spaces after `(` and before `)` are allowed; escapes (FR-MD-03) in the path are resolved.
- Prefix `file://` is removed. If the rest contains `://` → `only local image paths are supported: <path>`, rendering fails.
- Loading as FR-IMG-03; error → `could not load image '<path>'`.
- The image is scaled to the height from the top edge of the line to the baseline, `max_height − ofs` (FR-TXT-05; at least 1 pixel; also enlarged, aspect ratio is kept), and converted to black and white (FR-IMG-04). For lines without descenders and for lines with images only, this is `max_height` (Q-61).
- The image stands with its bottom edge on the baseline of the line.
- Incomplete or invalid syntax (`![a](x` without `)`, `![a](my logo.png)`) is normal text.

### FR-MD-06 Rendering
- Style variants according to FR-TXT-03: `<font>`, `<font>:bold`, `<font>:italic`, `<font>:bold:italic`.
- Automatic font size as FR-TXT-04 based on the plain text of the line; if the line contains bold text, it is measured with the bold variant.
- `max_height` from the plain text with the regular variant; if all lines contain only images, `max_height = print_width / lines` applies.
- Section width = advance incl. trailing spaces (measured as width of `text + "|"` minus width of `"|"`); for the last section of a line, the right edge of the visible characters counts. Line width = sum; image length = largest line width.
- Baseline and alignment as FR-TXT-05 and FR-TXT-07 (without `−brect_left` correction).
- Stroke width `t = max(1, max_height / 15)`.
  - Underline: rectangle from `baseline + t` to `baseline + 2t − 1` over the section width.
  - Strikethrough: rectangle from `baseline − xh/2 − t/2`, height t; `xh` = height of the bounding box of `"x"`.

### FR-MD-07 Code
- Inline code `` `x` `` (also ``` ``a`b`` ```) is set with the code font `--code-font` (default `Roboto Mono`, FR-CLI-02; Fedora package `google-roboto-mono-fonts`); style variants as FR-MD-06 (`<code-font>:bold` etc.) if the code is in a bold or italic section.
- The content is literal: no formatting and no escapes in it.
- Underline and strikethrough also apply to code sections.
- Automatic font size (FR-TXT-04) and `max_height` (FR-MD-06): code sections are measured with the code font; the font size is the same for text and code.
- A code span is a run of n backticks up to the next run of exactly n backticks (```` ```a``` ```` is code `a`); without such a run the backticks are text. One space on both sides of the content is removed if the content is not only spaces.
- There are no code blocks (lines are parsed individually; ` ``` ` alone is text, FR-MD-01).

### FR-MD-08 Simplification (M8.2)
Implemented with M8.2 (2026-12-05); FR-MD-01…07 describe the result. Compared to M4: no block syntax and no neutralizing, links, autolinks, entities and inline HTML are text (Q-69), word-boundary rule instead of the CommonMark flanking rules (Q-70, Q-83, Q-84, Q-105), no HTML5 entity table.

### FR-TEX-01 LaTeX formulas `$…$` (M12.5; Q-156, Q-157)
Owner request (2026-12-20): LaTeX notation in texts, in Markdown too.
- A formula stands between two `$` in a line of a text block and is set as LaTeX math in text style (`$R_{ges} = 10\,\mathrm{k}\Omega$`). There is no document syntax: no packages, no `\includegraphics`.
- **`--latex`/`--no-latex`** (global, configuration key `latex`, default off, no short option): formulas in all text blocks; everything outside `$…$` is treated as without the option. Without `--latex` a `$` is always text, with `-m` too, so existing labels do not change.
- **With `-m` and `--latex`** formulas can be used in Markdown. Escapes (FR-MD-03) and code spans (FR-MD-07) take precedence, so `` `$x$` `` and `\$` are text; inside a formula there are no Markdown markers (`$a_1 * b_1$`).
- **Delimiters:** an opening `$` is followed by a non-space; the closing `$` is the next one that follows a non-space and is not followed by a digit. A `$` without a partner is text: `5 $ and 6 $` stays text. `\$` is the character `$`, outside and inside a formula. `$$` and `\(…\)` have no meaning.
- **Line breaks** (FR-TXT-01): with `--latex` the two characters `\n` do not split inside a formula, so `\nu`, `\neq` and `\nabla` work. The text is therefore split only when options and configuration file are merged. A formula never spans a real line break or an `-n`. Consequence: with `--latex` `US$\nCA$` is a formula and an error; `\$` avoids it.

### FR-TEX-02 Scope of commands
- The following are supported and tested: superscript and subscript, Greek letters, `\frac`, `\sqrt`, `\sum`, `\prod`, `\int` with limits, `\left`/`\right`, relations, operators and arrows (`\pm`, `\cdot`, `\times`, `\leq`, `\geq`, `\neq`, `\approx`, `\infty`, `\to`), `\mathrm`, `\mathbf`, `\text`, `\vec`, spaces (`\,`, `\ `, `\quad`) and `pmatrix`. Chemical formulas are written with `\mathrm` (`$\mathrm{H_2SO_4}$`).
- `\ce{…}` (mhchem) is left out for now because of the size of the program (Q-157 (9)) and is an unknown command.
- Whatever else the library understands works without guarantee: it may change with an update or a change of the library (FR-TEX-04).
- **Errors:** a formula the library rejects (unknown command, missing brace) → `invalid formula '<formula>': <reason>`, rendering fails, exit 1, also with `-f`, so that a typing error uses up no tape. Colors (`\color`, `\colorbox` …) → `colors are not supported in formulas`, exit 1.

### FR-TEX-03 Rendering of formulas
- A formula is placed in its line like an image of FR-MD-05, but with a depth: its baseline lies on the baseline of the line. 1 em of the formula is the font size of the block, so text and formulas always have the same size (Q-157 (4)); formulas are not scaled on their own.
- The height and depth of the formulas count for the automatic font size (FR-TXT-04, FR-MD-06), for `max_height` and for the boxes and overlap checks of FR-TXT-07. A high formula such as a fraction therefore reduces the font size of the whole block, all lines included; a separate text block (`-t`) keeps its own size. With `--font-size` nothing is reduced: if the formula does not fit, the error of FR-TXT-05 applies, with `-f` a warning and clipping (FR-CLI-14).
- Formulas are set in the KaTeX fonts (embedded, serif); `--font` and `--code-font` do not apply to them, and there is no option for the font of formulas. Characters missing in these fonts (e.g. `µ`, `²`), which the library does not report, are taken from `--font` (its measures are passed to the layout); if it lacks them too: `no glyph for '<character>' in formula '<formula>'`, exit 1.
- `pt-print` draws the formula itself: glyphs as FR-TXT-06 (outlines, hinting, `--text-threshold`, `--high-resolution`), lines as rectangles on whole dots, at least 1 dot thick, paths (large brackets, root signs) filled with the same coverage threshold.
- **Minimum stroke:** the thin strokes of the KaTeX fonts are 0.04 em. Where that is less than 1 dot (glyphs below 25 px, i.e. 10 pt at 180 dpi, indices below about 14 pt), the outline is widened by the missing part, half of it on each side, so that no stroke gets lost; larger glyphs are unchanged. Without it `±` became `⊥` at 8.4 pt and the minus of an exponent could vanish up to 11.7 pt. Prototype and device test 2026-12-20 (Q-157 (6)).
- With `-m` `++` and `~~` around a formula apply to it as to text; bold and italic do not change it.
- `--mirror`, `--invert`, `-r`, `--rotate-repeat`, `-F`, `--max-len` and `--fixed-len` work as for other text. Not combinable for the same text block: `-W` (V39, with `-m` V20) and `--vertical` (V36).

### FR-TEX-04 Library
- Parsing and layout with RaTeX (`ratex-parser`, `ratex-layout`, both with `default-features = false`, so without `mhchem`), fonts from `ratex-katex-fonts` (OFL-1.1). Not `ratex-render`: it depends on `ttf-parser` (unmaintained, RUSTSEC-2026-0192) and returns an antialiased PNG. Review according to NFR-11 in `docs/dependencies.md`, decision in ADR 0019.
- `ratex-*` 0.1.16 uses `thiserror` 1 next to version 2 of the workspace: exception in `deny.toml` with reference to the ADR.
- **Encapsulation:** only one module of `pt-print-render` uses the library. It returns a type of its own: width, height, depth and a list of glyphs, rectangles and paths; all other code depends only on this type and on messages of `pt-print`. A test checks that no other file uses the crates `ratex-*`. Changing the library (candidate `latex-rust`, Q-156) then means a new adapter and new golden images; labels change their look and length.

---

## 5. Layout modes for text blocks (M11.7–M11.11; from the label maker)

This chapter including the options from FR-CLI-08 and the validations V14–V20 is not part of version 1. It was implemented in the steps M11.7–M11.11 (Q-136, 2026-12-13).

General (Q-133):
- The layout options are order-dependent like `-a` (FR-CLI-08) and apply to every text block (also `-m`) on its own (Q-13). Each text block is rendered into one segment; images, QR codes, cut marks and padding are not affected.
- Limits (`--max-len`, `--max-font-size`, `--min-font-size`) only change the automatic font size of FR-TXT-04 (and with `--max-len` check the length); modes (`-r`, `--rotate-repeat`, `-F`, `-W`, `--fixed-len`) change the layout. Without them FR-TXT-04/05 applies unchanged.
- The vertical placement of FR-TXT-07 (M11.2–M11.6) and `-a` apply in every mode (Q-133 (3)).

### FR-LAY-01 Lengths (M11.7, Q-130)
- `--max-len <length>`, `--fixed-len <length>` and `--cable-diameter <length>`: notation as FR-CLI-13 (number with optional unit, without unit mm, e.g. `60`, `2.5mm`, `300px`); unknown values: `invalid value for --max-len: '<value>'`, exit 1.
- Range of `--max-len` and `--fixed-len`: 1–1000 mm or 1–14172 px (the maximum label length of FR-PRN-06 at 360 dpi); outside: `invalid value for --<option>: '<value>'`.
- mm are converted like `--pad` with the dpi along the tape (printer dpi, with `--high-resolution` twice, with `-L` `--lp-dpi`): `round(mm / 25.4 · dpi)`; px apply unchanged.

### FR-LAY-02 Maximum length without layout mode (M11.7, Q-133 (2), Q-144)
- With `--max-len` and without a mode: the automatic font size (FR-TXT-04, FR-TXT-07, Markdown FR-MD-06) is the largest size of the search grid at which the block also is at most `--max-len` long (its image length: the widest line, with Markdown including images). Segment length = actual length of the block (not padded).
- The height is checked first (Q-144 (5)): if the lines do not fit across the tape even at `--min-font-size`, the message of FR-TXT-04 (`could not estimate needed font size`, `<L> lines do not fit …`).
- Otherwise, if the block is longer than `--max-len` even at `--min-font-size`, or with `--font-size`: `text '<first line>' is longer than --max-len: <a> mm (<p> px), --max-len <b> mm (<q> px)`, rendering fails, exit 1; `<first line>` is the first line of the block as given (with `-m` the Markdown source), mm with one decimal place (px · 25.4 / dpi along the tape). With `-f` (FR-CLI-14) `warning: text '<first line>' is longer than --max-len: …, clipped`: the block is cut to `--max-len`, at its end with `-a left`, at its start with `-a right`, evenly on both sides with `-a center` (an odd pixel at the end).
- `--max-len none` returns to no limit (Q-144 (1)).

### FR-LAY-03 `--max-font-size`, `--min-font-size` (M11.7, Q-137, Q-144)
- `--max-font-size`: upper limit for every automatic font size search (FR-TXT-04, FR-LAY-05…08); `none` returns to no limit. `--min-font-size` (default 4): the search starts there and goes up in steps of 1 pt (e.g. 6.5, 7.5, 8.5 …), then in tenths (M9.11); it is the lower limit of every reduction (FR-TXT-07). Only sizes of this grid are chosen: `--max-font-size` is an upper limit and is not chosen itself if it lies between two of them (min 4, max 9.25: … 9, 9.1, 9.2; Q-144 (4)).
- No influence on `--font-size`. Notation and range as `--font-size` (decimal number with up to 2 decimal places, 0.01–144, Q-129 (6)); `0` and other values: `invalid value for --<option>: '<value>'`, exit 1.
- `--min-font-size` larger than `--max-font-size` for a text block: V31.

### FR-LAY-04 `--fixed-len` (M11.8, Q-130, Q-131, Q-145)
- `--fixed-len <length>` (FR-LAY-01; `none` = off): every following text block (also `-m`) becomes a segment of exactly this length. Images, QR codes, marks and padding are not affected.
- The automatic font size is limited as with `--max-len` of the same length (FR-LAY-02, the same search, the height first); then the block is padded with white to exactly the length: `-a left` the block at the start, `-a right` at the end, `-a center` in the middle (an odd white column at the end). Across the tape the block keeps its rows (FR-TXT-07, `--vmargin`).
- Too long (at `--min-font-size` or with `--font-size`): `text '<first line>' is longer than --fixed-len: <a> mm (<p> px), --fixed-len <b> mm (<q> px)`, exit 1; with `-f` `warning: …, clipped`, the block is clipped by `-a` as with `--max-len` and so fills the segment.
- `--fixed-len` and `--max-len` for the same block: V32, also with `-W`, `-r`, `--rotate-repeat` (FR-LAY-05…07); with `-F` it gives the length of the flag (M11.11).

### FR-LAY-05 Word wrap `-W` (M11.9, Q-132, Q-146)
- `-W`/`--wrap` (order-dependent, `--no-wrap`, configuration key `wrap`): the lines of every following text block are wrapped so that the block fits `--max-len` or `--fixed-len` (L in px, FR-LAY-01) as large as possible; without one of them V16, with `-m` V20.
- Words: every line of the block (a hard line: `-t`, `-n`, `\n`) is split at whitespace; leading and trailing whitespace is dropped, several whitespace characters become one space. Breaks lie only between the words of a hard line; hard lines stay apart. A hard line without words stays one empty line.
- Line breaks for n lines at a size s (balanced, Q-132 (5)(b), Q-146 (4)): the breaks into n lines (at least one line per hard line, at most one word per line) whose widest line (ink width, FR-TXT-05) is the smallest; among them the one with the smallest sum of the squared free space `(L − width)²` of the lines, on a further tie the later breaks.
- Automatic font size (Q-132 (5)(a), (c)): for every n from the number of hard lines up to the number of words, the largest size of the search grid (FR-TXT-04, from `--min-font-size` up to `--max-font-size`) at which n lines fit across the tape (FR-TXT-07 with the vertical options, height measured with the measuring text of the whole block, so it does not depend on the breaks) and the balanced breaks have a widest line ≤ L. The n with the largest size wins, on a tie the smaller n. The block is then rendered with these lines as with `-n` (FR-TXT-05, FR-TXT-07; the size is not larger than the one found).
- With `--font-size` (Q-146 (3)): the smallest n whose balanced breaks at this size fit L; if the n lines are higher than the tape: `Font size N too large for L lines` (FR-TXT-05, `-f` clips).
- If the lines do not fit across the tape even with one line per hard line at `--min-font-size`: the message of FR-TXT-04 (the height first, Q-144 (5)). If a word is longer than L even at `--min-font-size` (or at `--font-size`): `word '<word>' is longer than --max-len: <a> mm (<p> px), --max-len <b> mm (<q> px)` (or `--fixed-len`; the first such word), exit 1; with `-f` `warning: …, clipped` (FR-CLI-14): the block is wrapped at that size as if L were the width of the longest word, so that word stands on a line of its own, and clipped to L by `-a` as FR-LAY-02.
- With `--fixed-len` the block is then padded to L by `-a` (FR-LAY-04). Segment length otherwise = widest line. Not with `-r`, `--rotate-repeat` (V18).

### FR-LAY-06 Rotate `-r` (M11.10, Q-134, Q-147)
- `-r`/`--rotate` (order-dependent, `--no-rotate`, configuration key `rotate`): every following text block (also `-m`, Q-15) is rotated by `--angle` (`90`, default, `180`, `270` or `-90` = `270`, counterclockwise; configuration key `angle`; other values: `invalid value for --angle: '<value>'`, exit 1). `--angle` only sets the angle of `-r` and `--rotate-repeat`; without them V33. With `-W`: V18; with `--rotate-repeat` for the same block: V15.
- The block is laid out unrotated and then turned (Q-133 (3)): `-a`, `--valign`, `--line-distribution`, `--line-spacing`, `--line-gap`, `--vbox`, `--tight-lines` apply to the unrotated block as to a normal text block. `--vmargin` stays a margin at the top and bottom edge of the tape (FR-OUT-06).
- `90` and `270` (Q-147 (2)): the unrotated block is set on a "tape" that runs along the label:
  - with `--fixed-len` L the "tape" is exactly L long, so `--valign` and `--line-distribution` place the lines along the label;
  - with `--max-len` L or without a length it is compact: exactly as long as the block (FR-TXT-07: `(lines − 1) · P + h`, no free space), with `--max-len` at most L;
  - across the tape the widest line of the unrotated block (its ink width, FR-TXT-05; with Markdown including images) must fit the space between the `--vmargin` margins; the block is padded to that space by `-a` before it is turned (with `-a left` the lines start at the bottom edge of the tape with `90`, at the top edge with `270`);
  - automatic font size: the largest size of the search grid (FR-TXT-04, FR-LAY-03) at which the block fits across the tape and, with a length, along L;
  - if the widest line does not fit across the tape even at `--min-font-size`: `could not estimate needed font size` (exit 1, also with `-f`, as FR-TXT-04); with `--font-size`: `Font size <N> too large for <L> lines` (FR-TXT-05; with `-f` a warning and the block clipped across by `-a`);
  - if the block is longer than L even at `--min-font-size`, or with `--font-size`: `text '<first line>' is longer than --<option>: …` (FR-LAY-02, FR-LAY-04), with `-f` a warning and the block cut to L by `--valign` (`top` keeps the start of the unrotated block, `bottom` its end, `center` cuts evenly);
  - `90`: the top edge of the unrotated block comes to the start of the label (the text reads from bottom to top); `270`: to the end of the label (top to bottom).
- `180`: the block is laid out as a normal text block (FR-TXT, FR-LAY-02, FR-LAY-04, FR-MD) and turned upside down.
- Segment length: with `--fixed-len` L, otherwise the length of the turned block.
- In high resolution (FR-PRN-07) the unrotated block is rendered at the dpi across the tape and stretched along it after turning, like images; lengths along the label are measured at that dpi.

### FR-LAY-07 Rotate-repeat `--rotate-repeat` (M11.10, Q-134, Q-147)
- `--rotate-repeat` (order-dependent, `--no-rotate-repeat`, configuration key `rotate-repeat`; no short option, `-R` is dropped): like `-r`, but the turned block is repeated along the label. It needs `--max-len` or `--fixed-len` L (V16); with `-W`: V18.
- `90` and `270`: the font size is that of one compact copy (FR-LAY-06, at most L long); the copies continue the line grid of the block, as if its lines went on (period = lines · P, FR-TXT-07; the same distance as between two lines of the block, without depending on descenders, Q-147 (3)). `180`: the copies stand side by side along the label with the width of a space at that font size between them.
- The first copy starts at the start of the segment; copies are added while they start before L; the last one is cut at L without a message (Q-131 (3)(c)). Segment length = L, also with `--max-len`.

### FR-LAY-08 Flag label `-F` (M11.11, Q-130, Q-148)
For cable flags: the text in each half, the wrap area in the middle.
- `-F`/`--flag` (order-dependent, `--no-flag`, configuration key `flag`): every following text block (also `-m`, Q-15) becomes a flag label of length W = `--max-len` or `--fixed-len` (both mean W, the segment is exactly W long; without them V16; with `--rotate-repeat` V17; with an `--angle` of the command line V34). Images, QR codes, marks and padding are not affected.
- Wrap area w: with `--cable-diameter <length>` (order-dependent, configuration key `cable-diameter`, 1–50 mm or 1–708 px, notation FR-LAY-01; `none` = without) `round(π · diameter)` px along the tape (mm with the dpi along the tape, with `--high-resolution` twice); without it `floor(W / 10)`. Halves `h = floor((W − w) / 2)`; the odd px belongs to the wrap area.
- Fold marks (`--fold-marks`/`--no-fold-marks`, order-dependent, configuration key `fold-marks`, default on): at the inner end of each half, `[h − m, h)` and `[W − h, W − h + m)`, m = 0.3 mm along the tape (at least 1 dot), `floor(print_width / 8)` rows (at least 1) at the top and at the bottom edge of the tape (not inside `--vmargin`, like `-c`).
- Text space of each half: t = h − m − 1 mm with fold marks, otherwise t = h, at the outer end of the half (`[0, t)` and `[W − t, W)`). t < 1 px: `flag label of <a> mm (<p> px) is too short for a wrap area of <b> mm (<q> px)`, exit 1, also with `-f`.
- Without `-r`: the block is laid out as with `--max-len t` (FR-LAY-02; with `-W` wrapped into t, FR-LAY-05), across the tape as a normal text block (FR-TXT-07, `--vmargin`). Both copies are the same, in the same orientation; they are placed in their text spaces by `-a` mirrored with respect to the cable (Q-130): `left` at the outer end, `right` at the inner end, `center` in the middle.
- With `-r`: the block is laid out as FR-LAY-06 with the length t (compact, padded across the tape by `-a`); the left copy is turned clockwise, the right one counterclockwise (top edge towards the wrap area); along the tape `--valign` places them: `bottom` at the outer end, `top` at the inner end, `center` in the middle (Q-148 (4)).
- A copy longer than t at `--min-font-size` or with `--font-size`: `text '<first line>' is longer than half of the flag: <a> mm (<p> px), half <b> mm (<q> px)`, exit 1; with `-f` `warning: …, clipped`, each copy clipped to t with the outer end kept for `left` (Q-131 (3)(a)); with `-r` cut by `--valign` (`bottom` keeps the outer end). With `-W` a word too long: the message of FR-LAY-05 with `--max-len` of the length t.

### FR-LAY-09 Vertical print `--vertical` (M12.4, Q-155)
Owner request (2026-12-19, with a photo): text in vertical direction, the letters upright one below the other along the tape, every line a column.
- `--vertical`/`--no-vertical` (order-dependent like `-r`, configuration key `vertical`, default off): every following text block is set vertically. Images, QR codes, marks and padding are not affected. Example: `pt-print --vertical -t Vertikal -n 01234567890`.
- **Columns:** every line of the block (`-t`, `-n`, `\n`) is a column, the first one on the left when the label is held upright. Every letter is set on its own (no ligatures, no kerning); combining characters, joined emoji and Hangul syllables count as one letter. A space is an empty place of full height. Within a column the letters are centered by their ink width. The letters with the same number form a row across the columns.
- **Distance of the letters:** the rows are placed along the label as FR-TXT-07 places lines across the tape, with the same options: `--line-spacing`, `--line-gap`, `--tight-lines`, `--vbox`, `--measure-extra` (only with `--vbox measure`) and `--line-distribution`. Without them the distance is `h` of FR-TXT-07 (a little less than the normal line spacing), with `stack` at least the normal line spacing; the photo has about `--line-spacing 1.2`.
- **Distance of the columns `--column-gap <length>`** (order-dependent, configuration key `column-gap`, notation and range as `--line-gap`: 0–20 mm or 0–300 px, `normal` = default): the free space between two columns, each as wide as its widest letter. Default: half the font size (rounded px).
- **`-a` acts along the label**, as with normal text: `left` (default) sets the columns to the start of the text (top), `center` exactly to the middle (with an odd difference half a row off the longest column), `right` to the end (bottom). With `--fixed-len` it also places the block in the segment.
- **`--valign` acts across the tape**, as with normal text: `center` (default), `top` or `bottom` places the columns between the `--vmargin` margins, at the same edges as these (with `--angle 90` `top` is the right edge of the upright label). It has no priority over `--line-distribution` here, so there is no warning (Q-138).
- **`--line-distribution` with `--fixed-len`:** `evenly` and `between` spread the rows of the longest column over the length, `-a` then only places shorter columns; ink beyond the ends (`--vbox font`, `cap`) moves the block inwards. `around` (default) and `stack` keep the letters together, `-a` places the block.
- **Direction:** the upright block is turned by `--angle` (FR-LAY-06): `90` (default) the start of the text comes to the start of the label, `270` to its end. `180`: V38.
- **Automatic font size:** the largest size of the search grid (FR-TXT-04, FR-LAY-03) at which the columns fit across the tape and, with `--max-len` or `--fixed-len`, the block fits along the label. Without a length only the tape width limits it, so a single column becomes large and the label long. If the columns do not fit across the tape even at `--min-font-size`: `could not estimate needed font size` (also with `-f`); with `--font-size`: `Font size <N> too large for <L> lines`, with `-f` a warning and clipped by `--valign`. Too long: the message of FR-LAY-02, with `-f` cut by `-a`.
- **Overlap:** if a pixel is inked by two letters of a column (`--line-spacing` below 1, `--vbox cap`, `--tight-lines`): `letters <i> and <j> of '<line>' overlap`, exit 1, with `-f` a warning; with `--vbox cap` and `--tight-lines` the automatic font size is reduced first (FR-TXT-07).
- **Not combinable** for the same text block: `-r`, `--rotate-repeat`, `-W`, `-F`, `-m` (V36). With `markdown = true` in the configuration file `--no-markdown` has to be added, as with `-W` (V20).
- Segment length: with `--fixed-len` exactly this length, otherwise from the first to the last inked dot of the block. High resolution as FR-LAY-06, `--invert` as for other text blocks (FR-OUT-07), `--full-width` gives more space across the tape (FR-OUT-08).

---

## 6. Images

### FR-IMG-01 `-i` / `--image`
Load image (FR-IMG-03), convert to black and white (FR-IMG-04), append **without** scaling. If it is taller than the tape: `image '<file>' is higher than the tape: <h> px, tape <print_width> px` (with `--vmargin` taller than the space between the margins: `image '<file>' is higher than the space between the --vmargin margins: <h> px, space <n> px`, FR-OUT-06), exit 1, for every output (printer, `-w`, `-L`, preview; M11.4, Q-131; before M11.4 printing failed with FR-PRN-02 step 1 and PNG output was possible); with `-f` the warning `warning: image '<file>' is higher than the tape: <h> px, tape <print_width> px, clipped` and the image is cut evenly at the top and bottom (an odd pixel at the bottom) (FR-CLI-14).

### FR-IMG-02 `-I` / `--image-scaled`
Like `-i`, but if the image is taller than `print_width` (the space between the `--vmargin` margins, FR-OUT-06), it is scaled down to it (aspect ratio is kept, width at least 1 px). Smaller images are not enlarged.

### FR-IMG-03 Loading
- Path `-` reads from stdin (without format check).
- Otherwise PNG only (signature `89 50 4E 47 0D 0A 1A 0A` in the first 8 bytes; file must have at least 10 bytes).
- Error → `failed to load image file`, exit 1.

### FR-IMG-04 Black-and-white conversion
- Every PNG (palette, grayscale, RGB, with/without alpha) is accepted.
- When scaling, first high-quality resampling (bilinear/bicubic) in true color.
- Per pixel: transparent palette color → white; otherwise `lum = (299·R + 587·G + 114·B) / 1000`, alpha blended onto white `lum = (lum·(127−a) + 255·a) / 127` (gd alpha 0 = opaque … 127 = transparent); `lum < 128` → black.
- Result: 1-bit image (index 0 white, 1 black).

---

## 7. Marks and blank space

### FR-MRK-01 Cutmark `-c`
Image 9 px long; vertical dashed line at x = 5 over the whole tape width; pattern periodic 6 px from y = 0: 3 px white, 3 px black (black at `y mod 6 ∈ {3,4,5}`).

### FR-MRK-02 Padding `-p <length>`
White image of the given length (FR-CLI-13): in mm (default) 0.1–100 mm, in px 1–1000 px, otherwise V27. mm are converted to px with the dpi of the image, at least 1 px. Deviation from the C version (Q-94): there the value is a number of px, and values outside 1…256 (incl. non-numeric) yield 1 px; `-p 10` yields 10 mm here instead of 10 px, invalid values are an error.

### FR-MRK-03 Middle mark `-M`
- Drawn onto the finished image after all jobs; position independent of its place on the command line.
- Length `L = round(render dpi / 25.4)` px (1 mm; at 180 dpi = 7).
- x = image length / 2 (integer). Line from y = 0 to L−1 and from `print_width − L` to `print_width − 1`, dash pattern as FR-MRK-01 (phase relative to the start of the line).
- Without other jobs: own white image of length L with the mark.

### FR-MRK-04 Vertical line `--vline[=<length>]` (M12.1, Q-152)
Owner request (2026-12-19): a vertical line of 1 px from the bottom to the top of the tape, which can be repeated for a thicker line or a bar.
- Print command, order-dependent like `-c` and `-p`: black image of the given length along the tape, without white space around it (that is what `-p` is for). Without a value 1 px. The value is only accepted with `=`, so that in `--vline 5` the `5` stays a text.
- Repeating: jobs are appended without a gap (FR-OUT-01), so `--vline --vline` is a line of 2 px, the same as `--vline=2px`; `--vline -p 2px --vline` is a double line.
- Length in the notation of FR-CLI-13: mm (default) or px, 0.1–100 mm or 1–1000 px like `--pad`, otherwise V35. mm are converted with the dpi of the image along the tape, at least 1 px; px count raster lines, so with `--high-resolution` 1 px is half as wide (FR-PRN-07).
- Height: the space between the `--vmargin` margins (FR-OUT-06), by default the whole `print_width`. The line ends at the printable area, not at the edge of the tape (appendix B; on 12 mm tape 0.6 mm stay white at each edge, device test V1); up to the edge: FR-OUT-08.
- With auto cut the PT-P710BT loses about one raster line at one place (FR-PRN-10): a line of 1 px exactly there can be missing; `--compensate-cut` prevents this. The README mentions it.

---

## 8. Composition, preview and output

### FR-OUT-01 Composition
Jobs are rendered in order and appended horizontally. Height = maximum of the partial images, top-aligned, rest white.

### FR-OUT-04 Mirror `--mirror` (M9.3, Q-117)
- Mirrors every label along the tape (the start of the label becomes its end), e.g. for clear tape stuck on the inside of a window, so that it reads correctly from the outside.
- The rendering layer mirrors the composed image of each section (FR-OUT-01, after the middle mark `-M`); with `-C` every section is mirrored on its own and the order of the sections stays (FR-CUT). The image is the same for every output: printer (every model), `-w`, `-L` (mirrored, then rotated, FR-LP-01) and the preview `-P`. The printer command `ESC i M` bit 7 (ref. 4 "ESC i M") is not used; the byte sequence is that of the mirrored image.
- Configuration key `mirror`, turned off with `--no-mirror` (FR-CFG-03).

### FR-PRV-01 Preview `-P`
- After composition (incl. `-M`) and before any output, the image is shown (temporary PNG in the default image viewer, e.g. via `xdg-open`).
- Before the question, stdout shows the lengths (Q-97): `label length: <mm> mm (<px> px)` (mm with one decimal place, from px and render dpi along the tape, FR-PRN-07), for several sections (FR-CUT) one line `label <n> length: …` each. If a label is shorter than the minimum length (FR-INF-01), `note: label[ <n>] is shorter than the minimum of <mm> mm (<px> px); the printer feeds at least <tape> of tape, margins included` follows (`<tape>` = minimum tape length of the printer without trailing zeros, e.g. `24.5 mm`, `27 mm`). The minimum length exists only if the printer is known and has a minimum tape length in appendix A (printer or `-w` with tape width from the printer, Q-103); with `--force-tape-width` and `-L` only the lengths.
- Then the question on stdout `Print this image? [Y|n]`; answer from stdin. Default is yes: empty input (Enter), `y` and `Y` confirm; any other input and EOF without input count as not confirmed.
- Not confirmed → `aborted` on stderr, write/print nothing, exit 1 (Q-64).
- stdin is not a terminal → `--preview requires an interactive terminal`, exit 1.
- No graphical environment (e.g. via SSH; on Linux neither `DISPLAY` nor `WAYLAND_DISPLAY` set) → `--preview requires a graphical environment`, exit 1. No substitute by an ASCII preview or output of a file path (Q-06); for checking without a graphical environment, `-w` serves.
- Image viewer cannot be started → `cannot open image viewer: <reason>`, exit 1.
- Both checks happen before any output; nothing is written or printed.
- Applies to all outputs (`-w`, `-L`, printer).

### FR-OUT-02 PNG output `-w`
- Write image as 1-bit/palette PNG; resolution = render dpi (with `--high-resolution` along the tape twice, FR-PRN-07).
- Output `printing '<file>' requires X.X mm of tape` (length / resolution · 25.4).
- Write error → `writing image '<file>' failed` on stderr, exit 1 (Q-52).
- `--force-tape-width` less than 1 (since Q-96 also 0, which previously counted as "not set") or not a number → `pt-print: invalid value for --force-tape-width: '<n>'` on stderr, exit 1 (Q-53).
- Notices during rendering (`setting font size=`, `choosing font size=`, `ignoring setting font margin=`, `warning: font config not available`, with `--debug` `using font file '<path>'`) and the length on stdout, errors on stderr with exit 1 (Q-54).
- No image (no jobs, no `-M`) → write nothing, exit 0.
- With `-U`/`-B` the printer is only queried for the tape width; with `-L`, `--lp-width-px` applies. Nothing is printed.

### FR-OUT-03 Printing
For each copy: send FR-PRN-02, then finalize with `chain = --chain OR not last copy` (FR-PRN-04). Finalization error → `ptouch_finalize(<chain>) failed`, exit 2. Afterwards, with Bluetooth, wait for the end of printing (FR-STS-02).
Reference models (PT-P710BT, PT-P750W) send `ESC i M 40` (auto cut, ref. 4 "ESC i M") in every page when `--copies` > 1 and every copy is cut (`--cut-every 1`, FR-OUT-05), so that every copy is cut; without this command the PT-P710BT cuts only after the last page (device test U4, Q-60). Which copies are cut: FR-OUT-05.

### FR-OUT-06 Vertical margin `--vmargin` (M11.5, Q-128, Q-142)
- `--vmargin <length>` or `<top>:<bottom>` (FR-CLI-13, mm without unit): white margins at the top and bottom edge of the tape. Converted with the dpi across the tape (the printer dpi; with `--force-tape-width` 180; with `-L` `--lp-dpi`; not doubled by `--high-resolution`). Default 0.
- Order-dependent like `-a` (FR-CLI-03): it applies from its position to all following jobs up to the next `--vmargin`; before the first one the configuration key `vmargin` applies (FR-CFG-02); between a text block and its `-n` an error (V26).
- Every job after it is rendered into the space between the margins, `n = print_width − top − bottom` px, and placed below the top margin: text and Markdown (automatic font size and position, also with `--font-size`; FR-TXT-04, FR-TXT-07; with `-f` clipped at the margins), `-I` (scaled to `n`), `-i` (higher than `n`: error, with `-f` cut evenly, FR-IMG-01), QR codes (module size from `n`, FR-QR-01) and the layout modes of chapter 5. Not the cut mark (`-c`), the middle mark (`-M`) and `-p`: they keep the whole tape width.
- If no dot remains (`n < 1`) for a job that uses it: `--vmargin of <top> px and <bottom> px leaves no dot on a tape of <print_width> px`, rendering fails, exit 1.
- The same image for every output (printer, `-w`, `-L`, preview).
- Replaces `--font-margin` (removed, V29): with `--font-margin <m>` px the C version only made the automatic font size smaller and kept the position; `--vmargin <m>px` also keeps the text away from the edges.

### FR-OUT-07 White on black `--invert` (M12.2, Q-153)
Owner request (2026-12-19, Q-152 (5)): print white on black.
- `--invert`/`--no-invert`, order-dependent like `--vmargin` (FR-CLI-03): applies from its position to the following jobs; before the first one the configuration key `invert` (FR-CFG-02). Between a text block and its `-n`: V26.
- Every job it applies to is inverted over the whole `print_width` and its length: the space of `--vmargin` is black too. Text, Markdown, images (`-i`, `-I`), `-p` (black space) and `--vline` (white line): `--invert -p 2 A -p 2` is a black field with space around the text.
- A flag label (FR-LAY-08) is inverted as a whole, its fold marks are white.
- Never inverted: QR codes (many scanners do not read them white on black; inverted padding next to a QR code counts as a neighbour, so that the code keeps its quiet zone, Q-88) and the cut mark `-c`. The middle mark `-M` is drawn in the opposite color of the ground at its place.
- The margins of the printer (`--margin`) stay white; the README mentions it.

### FR-OUT-08 Printing up to the edge of the tape `--full-width` (M12.3, Q-154)
Owner request (2026-12-19): the label uses the whole width of the tape instead of ending at `print_width` of appendix B.
- `--full-width` (global, configuration key `full-width`, `--no-full-width`; default off, also with `--invert`): `print_width` is the width of the tape in dots (ref. 2.3.2: 3.5 / 6 / 9 / 12 / 18 / 24 mm: 24 / 42 / 64 / 84 / 128 / 170), at most the width of the print head; Ref-P900 2.3.2 at 360 dpi for 3.5 / 6 / 9 / 12 / 18 / 24 / 36 mm: 48 / 84 / 128 / 170 / 256 / 340 / 512. It applies to everything: text (larger automatic font size), images, QR codes, marks, `--vline` and `--invert`. On 24 mm tape nothing changes (print head 128 dots, about 3 mm stay white at each edge).
- **Overlap:** `--vline` and the black ground of `--invert` are printed 2 dots of 1/180 inch (4 at 360 dpi) beyond each edge (at most the print head), so that no white edge remains if the tape does not run exactly centered; first 4 dots, reduced to 2 (owner, 2026-12-19), so that less is printed beside the tape, which ran nearly centered (device test V3). Device tests V4 and V5 (12 mm, 2026-12-19, with 4 dots): the print reaches the top edge, at the bottom about 0.3 mm stay white, probably because film and base tape are laminated with an offset; more overlap would not help. Repeated with 2 dots (2026-12-19): OK (owner). Text, images, QR codes and marks have no overlap; if the tape is not centered, its edge can cut them off, which `--vmargin` prevents. `image size` (FR-PRN-02) shows the rows sent, including the overlap.
- `--vmargin` counts from the edge of the tape; at an edge with a margin other than 0 `--vline` has no overlap. The ground of `--invert` covers the margin (FR-OUT-07) and keeps it.
- `-P` and `-w` show the label in the width of the tape, without the overlap. With `--force-tape-width` a width of appendix B at 180 dpi stands for its tape (`76` gives 84 rows), any other value is taken as the width of the tape. `-L`: error V10; `full-width = true` from the file has no effect with `-L` (FR-CFG-04).
- **Models:** only models with a Brother reference (appendix A, addendum). Others: warning `--full-width is not supported for <name>, ignored`. Heat shrink tube and tapes whose width in dots the references do not give (21 mm): `--full-width is not supported for this tape, ignored`. `--quiet` suppresses both (FR-CLI-12).
- Without effect with `--info` and a standalone `-C`.
- The README mentions that this prints beyond the print area of the Brother reference (2.3.5, E13) and that dots beside the tape may soil the print head or the platen roller. 9 and 18 mm are not tested on the device.

### FR-OUT-05 Cutting copies `--cut-every <n>` (M9.4, Q-114, Q-115, Q-121, Q-123)
- `--cut-every <n>` (C name; configuration key `cut-every`, FR-CFG-02) cuts after every n copies (`--copies`); the copies in between stay together as one **strip**. Range 0–99, digits only; otherwise `invalid value for --cut-every: '<value>'`, exit 1 (configuration: `invalid value for 'cut-every'`). Default 1: every copy is cut, on every model (Q-123 (1); deviation from C, which does not cut between copies without `--cut-every`). `0`: never between copies, all copies form one strip.
- Strips: n copies each (n ≥ `--copies` or `0`: one strip of all copies); a remainder smaller than n forms the last strip. The end of the last strip is cut, with `--chain` not (FR-PRN-04, E20). Without effect (`--copies` 1) it is ignored without a message.
- With more than one section (`-C` between print commands, FR-CUT) `-C` decides alone: every section and every copy is cut as before, `--cut-every` is ignored without a message (Q-123 (3)).
- **Reference models** (PT-P710BT, PT-P750W; ref. 3: the PT-P710BT ignores `ESC i A`, device test A1; switching auto cut per page fails, A2): with strips of one copy as before (`ESC i M 40` in every page, FR-OUT-03). A longer strip is **one page** (Q-149): its copies are joined into one image, between two copies the margin after the first plus the margin before the second as white raster lines (twice the value sent with `ESC i d`, FR-PRN-05; without `--margin` twice the printer default of 14 dots, i.e. 4 mm, with `--high-resolution` 2 mm, FR-PRN-07), so the strip looks as if its copies were pages of their own.
  - Several strips: one job as the sections of `-C` (FR-CUT): `ESC i M 40` in every page, `0C` between the strips, `1A` at the end (with `--chain` `0C`, FR-PRN-04). The blank tape between cutter and print head comes once at the start and is cut off; `--auto-cut` and `-C` at the start change nothing.
  - One strip of all copies: as a single label, i.e. without `ESC i M` the blank tape (about 23 mm) stays attached at the start, as with the C version; `--auto-cut` or `-C` at the start send `ESC i M 40`, which cuts it off.
  - If a strip joined this way is longer than the maximum of FR-PRN-06, all strips are printed as separate pages instead: one job per strip (Q-121 (a), device test A3), pages without `ESC i M`, `0C` between them, `1A` at the end of the strip; after "printing completed" (E22) the next strip starts as a new job with invalidate and initialize (FR-USB-02), without a new status request. Every strip then starts with the blank tape. The check of FR-PRN-06 itself stays per label.
  - The lengths shown before printing and in the preview stay those of the single labels.
- **Models with flag `CA`** (`ESC i A` in their Brother reference: PT-P900 family, PT-E310BT, PT-E560BT; Ref-P900, Ref-E5 4 "ESC i A"): if copies are cut between them, every page sends `ESC i M 40` and `ESC i A n` after the steps of FR-PRN-02 step 7 (as C); `0C` between the pages, `1A` at the end. With one strip of all copies neither command is sent (no `ESC i A 00`).
- **Other models**: one job; a page that ends a strip ends with `1A` (print, feed, cut), the others with `0C`, as between the sections of `-C` (FR-CUT).
- `--auto-cut` and `-C` at the start (Q-92) send auto cut in the first page; in a strip of several copies printed as separate pages (models without `CA`, reference models only with strips that are too long, see above) it would cut the strip after the first copy. Then a cut of its own comes first, as the standalone `-C` (FR-CUT: one white raster line, `1A`, E26; about 25 mm of tape), after the preview and the lengths; then the strips follow without auto cut in their first page (Q-123 (2)). Reference models wait for the cut to complete and start a new job (invalidate + initialize) for the first strip; models without reference send the strips in the same job after the `1A`. Only on models with flag `PC`; with every copy cut (`--cut-every 1`) and on models with `CA`, `--precut` stays in the first page as before.
- With strips of more than one copy, the lengths before printing and in the preview (FR-PRN-02, FR-PRV-01) end with the note `note: <k> strip[s] of <n> labels[ and 1 strip of <r> label[s]]` (e.g. `note: 3 strips of 2 labels`, `note: 2 strips of 3 labels and 1 strip of 1 label`).
- `-w` ignores `--cut-every` (one file per section, FR-CUT); `-L`: error V10. `--cut` alone (FR-CUT): without effect.

### FR-LP-01 Output via `lp` (`-L`)
- No printer access via USB/Bluetooth. `print_width = --lp-width-px` (default 203), render dpi = `--lp-dpi` (default 203).
- The image is rotated by 90° clockwise before output (Q-05): the tape width (`--lp-width-px`) becomes the page width, the label length runs in the feed direction, the start of the label (left image edge) comes first. `-w` and the preview (`-P`) show the unrotated image.
- The rotated image is written as PNG (black on white) to a temporary directory and printed with `lp [--lp-options…] [-n <copies>] <file>` (`-n` only with `--copies > 1`). The directory is always deleted afterwards.
- The output of `lp` on stdout (e.g. `request id is PT-12 (1 file(s))`) is passed through unchanged to stdout (Q-65).
- `lp` not in `PATH` → `lp command not found`, exit 1.
- `lp` exit ≠ 0 → `lp command exited <n>: <output>`, exit 1.

### FR-LP-02 `--lp-options`
Split like a shell argument list (quotes, backslash), without invoking a shell. Empty string → no options. Not splittable (open quote, backslash at the end) → `pt-print: invalid value for --lp-options: '<value>'`, exit 1 (Q-66).

---

## 9. Printer communication

The protocol (FR-USB-02/03, FR-STS, FR-PRN, FR-CUT, FR-INF-01) is identical for USB and Bluetooth; only the transport differs (layers see NFR-12).

For the models covered by the Brother reference (PT-P710BT, PT-P750W), NFR-13 applies: where this chapter (derived from the C version) contradicts the reference, the reference applies. The known contradictions are listed in chapter 13 (E13, E17–E27) and are decided during the challenge.

### FR-USB-01 Device search (USB, `-U` or without transport option)
- Search all USB devices; the first device from the device table (appendix A) wins; with `--usb-serial` the first one with this serial number (FR-EXT-02). Output on stderr: `<Name> found on USB bus <b>, device <d>, serial <s>` (`serial -` if the device has no serial number; with M9.7, as C, Q-112 (4)).
- P-Lite mode devices → hint (switch from EL to E or PLite button ~2 s), error.
- `FLAG_UNSUP_RASTER` → `Unfortunately, that printer currently is unsupported (it has a different raster data transfer)`, error.
- No device → `No P-Touch printer found on USB (remember to put switch to position E)`, exit 5.
- Interface 0; detach active kernel driver; claim interface. Bulk OUT endpoint `0x02`, bulk IN `0x81`. Packets max. 128 bytes; writing without timeout; incomplete writing is an error.

### FR-BT-01 Bluetooth connection (`-B`)
- RFCOMM connection to the MAC address on channel `-N`/`--bt-channel`. Without `-N` (and without `bt-channel` in the configuration file) the channel is searched as with `-N auto` (FR-BT-03, Q-63). The printer must already be paired (BlueZ, Linux).
- Message on stderr: `connecting to <MAC> on channel <n>`.
- Error → `could not connect to bluetooth device <MAC> on channel <n>: <reason>`, exit 5.
- Data stream without packet boundaries: sending without 128-byte limit; reading collects bytes until 32 bytes are available (timeout as FR-USB-03).
- If no status response arrives via Bluetooth on a fixed channel (timeout according to FR-USB-03), `ptouch_getstatus() failed` is followed by the hint `no status reply on bluetooth channel <n>: the printer may use another channel (option -N/--bt-channel) or another program is connected to it`, exit 1. The cause is a wrong channel (the connection succeeds nevertheless) or a second connection during a print (device tests B1, B7, B10).
- The connection is closed after the end of printing (FR-STS-02) or at program end.

### FR-BT-02 Device profile with Bluetooth
Bluetooth provides no VID/PID. Flags, dpi, `max_px` and `pin_offset` come from the `--model` entry of the device table (default `PT-P710BT`, case-insensitive comparison). For models other than PT-P710BT: warning `bluetooth support for <name> is untested`. Automatic detection of the model is not part of version 1 (FR-EXT-01, Q-04).

### FR-BT-03 Automatic channel search `-N auto` (M8.1)
- With `-N auto` (`--bt-channel auto`, configuration `bt-channel = "auto"`, Q-67), and without `-N` and `bt-channel` (default, Q-63), the program searches for the RFCOMM channel itself: channels 1 to 30 in ascending order (Q-68). Values other than an integer ≥ 1 or `auto` → `invalid value for --bt-channel: '<value>'`, exit 1 (FR-CLI-10); in the configuration file `invalid value for 'bt-channel'` (FR-CFG-04). As with all global options, the last value wins.
- Per channel: connect (message `connecting to <MAC> on channel <n>` as FR-BT-01), initialize and send a status request as in the normal flow (FR-USB-02, FR-USB-03), wait for the response with the timeout from FR-USB-03 (`--timeout`); during the search at least 1 s per channel applies, even with `--timeout 0` (Q-80); afterwards `--timeout` applies again as given. If a valid status response arrives, the connection of this channel is reused for the whole flow and `found printer on channel <n>` is reported on stderr.
- Connection refused (`Connection refused`: no service on the channel), no status response or an invalid response (byte 0 ≠ `0x80` or byte 1 ≠ `0x20`, foreign service): close the connection, next channel. Any other connection error (e.g. `Host is down`, `No route to host`, `Permission denied`) aborts the search immediately with the error from FR-BT-01, exit 5 (Q-81).
- No channel responds → `no status reply on any bluetooth channel (1-30): the printer may be busy or another program is connected to it`, exit 1 (Q-82).
- With a channel number, FR-BT-01 applies (fixed channel, no search).
- Tests without hardware via the `BluetoothConnector` mock (NFR-14); device test on the PT-P710BT (channel 2).

### FR-USB-02 Initialization
100 × `0x00` followed by `1B 40` (ESC @), one packet (102 bytes). Errors only as message `ptouch_init() failed`, no abort.

### FR-USB-03 Status
- Send `1B 69 53` (ESC i S); then read up to 32 bytes from `0x81` every 100 ms until data arrives.
- Abort after `timeout · 10` attempts (never with `timeout = 0`) → `timeout (N sec) while waiting for status response`.
- Without `--timeout` and without the configuration key `timeout`, the timeout is the minimum status timeout of the device (appendix A, `min_timeout`) if it has one, otherwise 1 s (Q-110, as `ptouch-print`). The device is the one found on USB, with Bluetooth the one of `--model` (FR-BT-02); the channel search `-N auto` uses it as well (FR-BT-03). An explicit value always wins, also a smaller one.
- Valid: 32 bytes, byte 0 = `0x80`, byte 1 = `0x20`. Field layout see appendix C.
- Tape width in px from byte 10 (mm) via the tape table (appendix B) depending on dpi (180 → `px`, 360 → `px360`, otherwise message `printer with N dpi not supported`), limited to `max_px`. Unknown width → `unknown tape width of Nmm, please report this.` (px = 0); no message for width 0 together with the error bit "no media", because no tape was detected (Q-151).
- 16 bytes → print raw data; other length → `read error: got N instead of 32 bytes`; wrong identifier → print raw data, read again once. All cases: `ptouch_getstatus() failed`, exit 1.
- `print_width = min(tape width px, max_px)`.

### FR-STS-01 Status evaluation (new)
For every valid status response, the status type (byte 18) is evaluated:

| Type | Meaning | Behavior |
|---|---|---|
| `00` | Reply to status request | normal |
| `01` | Printing completed | normal |
| `02` | Error | Error text according to the table below, exit 2 (exit 1 on the first status; exceptions for `--info` and `-w` below) |
| `04` | Turned off | `printer turned off`, exit 2 |
| `05` | Notification (byte 22: `01` cover open, `02` cover closed) | print with `--debug` |
| `06` | Phase change | print with `--debug` |
| other | | `invalid status type 0x<hh>`, exit 2 |

First status with type `02` and at least one error bit (Q-151), treated like error bits in a reply of type `00` (Q-56):
- `--info` shows the information with the names of the error bits (FR-INF-01), exit 0.
- `-w` with the tape width from the printer continues if the status contains a tape width of the tape table; otherwise it stops with the error text.
- Printing and `--cut` stop with the error text, exit 1. Type `02` without an error bit stops every action.

Error texts (first matching bit, byte 8 then byte 9). The PT-P710BT reports an open cover as "no media" (device tests U9, B8, I2), so the text names both causes. The text for "wrong media" contains an instruction, because the PT-P710BT leaves this error only after switching off and on, not even after `ESC @` (device test Z3/Z4, Q-37):

| Byte | Bit | Text |
|---|---|---|
| 8 | `01` | `no media (no tape or cover open)` |
| 8 | `04` | `cutter jam` |
| 8 | `08` | `weak batteries` |
| 8 | `40` | `high-voltage adapter` |
| 9 | `01` | `wrong media: the tape in the printer does not match the print job; switch the printer off and on, check the tape and print again` |
| 9 | `10` | `cover open` |
| 9 | `20` | `overheating` |
| other | | `unknown printer error 0x<hhhh>` |

### FR-STS-02 Wait for end of printing
- Bluetooth: after finalizing the last copy, read status messages until type `01` (printing completed) or an error arrives; timeout 30 s per message → `timeout while waiting for printing to complete`, exit 2.
- USB: models without Brother reference do not wait, like the C version (E12, Q-07).
- Reference models wait on all transports after every page (E22), with `--chain` also after the last page, which ends with `0C` (M9.9, Q-118 (2)), so that the next command can follow at once. Timeout and errors as above.
- Models without reference do not wait after the last page with `--chain`, on any transport (Q-118 (4)).

### FR-PRN-01 Encode raster line
- Line buffer `max_px / 8` bytes, all 0.
- Print pixel i (0 = bottom image row) sets bit `p = offset + i`: byte `(buffer size − 1) − p/8`, bit `p mod 8`. Pixels outside the buffer are ignored.
- `offset = max_px/2 − image height/2 + pin_offset`.
- Sending: with `FLAG_RASTER_PACKBITS`: `47 (len+1) 00 (len−1) <data>` (one uncompressed PackBits run); otherwise `47 len 00 <data>`. With `--compress` on reference models: FR-PRN-08.

### FR-PRN-02 Print flow (one image)
Before the first page (after a possible warning about `--margin`), stdout shows the lengths of the labels and the note on the minimum length as in the preview (FR-PRV-01, Q-98), once for all copies; not again with `--preview`. `--quiet` suppresses them (notice without abort, FR-CLI-12). Not with `-w` (there `printing '<file>' requires …`, FR-OUT-02) and `-L`.
1. Image height > tape width → `image is too large (WpX x HpX)` + `maximum printing width for this tape is Npx`, abort.
2. Output `image size (WpX x HpX)`.
3. `FLAG_RASTER_PACKBITS` → `4D 02`.
4. Raster start: with `FLAG_P700_INIT` `1B 69 61 01` and then discard a status (32 bytes, 1 s timeout); otherwise `1B 69 52 01`.
5. Reference models: `1B 69 7A` according to E18 (Q-37). Otherwise: `FLAG_USE_INFO_CMD` → `1B 69 7A n1…n10`: n3 (byte 5) = tape width mm from status, n5…n8 (bytes 7–10) = number of raster lines (image length) little endian, n9 (byte 11) = `0x02` with `FLAG_D460BT_MAGIC`, otherwise 0.
6. `FLAG_D460BT_MAGIC` → `1B 69 64 01 00 4D 00`.
7. `FLAG_HAS_PRECUT` and `--auto-cut` → `1B 69 4D 40`.
8. `--high-resolution` (FR-PRN-07) or `--halfcut` (FR-PRN-09) → `1B 69 4B n` with bit 6 or bit 2, plus bit 3 without chain; otherwise `FLAG_D460BT_MAGIC` and chain → `1B 69 4B 00 00` (5 bytes, as before).
9. Every image column (x = 0 … length−1) as raster line (FR-PRN-01).

### FR-PRN-03 Precut
Only effective with `FLAG_HAS_PRECUT`, otherwise ignored.

### FR-PRN-04 Finalize
`chain` and no `FLAG_D460BT_MAGIC` → `0C` (print, do not cut); otherwise `1A` (print, feed, cut).

### FR-PRN-05 Margin `--margin` (new, Q-39)
- Without `--margin` no margin command is sent (as C); the printer's default applies. Device test PT-P710BT: corresponds to 14 dots (2 mm) before and after the label.
- With `--margin <length>` (FR-CLI-13) the program sends per page `1B 69 64 n1 n2` with the margin in dots = `round(mm · dpi / 25.4)` or the value in px directly (n1 + n2·256, ref. 2.3.3, 4 "ESC i d"); at 180 dpi 2 mm = 14 dots, 127 mm = 900 dots; with `--high-resolution` the dpi along the tape (FR-PRN-07). The margin applies before and after the print image (device test M4) and with `--chain` between the labels.
- Only for models with Brother reference (PT-P710BT, PT-P750W). For other models: warning `--margin is not supported for <name>, ignored`, continue without margin command.
- `--feed <dots>` (C name, M9.2, Q-107) is `--margin <dots>px`: digits only (otherwise `invalid value for --feed: '<value>'`, exit 1), then the same checks and messages as `--margin` (V21, V22; `--feed 0` is V21, unlike C, which accepts 0–1000 dots). No configuration key of its own (`margin`, FR-CFG-02).
- Two values `--margin <before>:<after>` (M11.5, Q-142): `ESC i d` gets the smaller value; the difference is added to every page as white raster lines at the end with the larger margin (before: at the start of the image, printed first; after: at its end), so with `--chain` and between copies each label keeps its margins (after the first plus before the second). The added lines count for the maximum label length (FR-PRN-06) and appear in the label lengths of FR-PRN-02 and in the preview (with `-w` and `-L` there is no `--margin`, V22). Both values are checked by V21. `--feed` keeps one value.
- `--pad` remains white image content independently of this (FR-MRK-02).
- A margin below 2 mm is not possible (V21): with 0 dots the PT-P710BT prints beyond the cut (device test M3).

### FR-PRN-06 Maximum label length (M9.1, Q-120)
- A label (one page; with `-C` every section, FR-CUT) may be at most 1000 mm long, on heat shrink tube 500 mm (Brother references 2.3.4). The check applies to every model (Q-120 (3)); the length is the image length in raster lines, without margins.
- Maximum in px = `7086 · dpi / 180`, on heat shrink tube `3543 · dpi / 180` (rounded down). This is the smallest value of the references (7086 dots at 180 dpi; Ref-E5 gives 7087, Ref-P900 14173 at 360 dpi), so it stays within every reference. Heat shrink tube = media type `11` or `17` in the status (appendix C); without a status (`--force-tape-width`, `-L`) tape.
- Printer (FR-OUT-03): after rendering and before the preview and before anything is sent, a label longer than the maximum is an error: `label is too long: <mm> mm (<px> px), the maximum is <max mm> mm (<max px> px)`, on heat shrink tube `…, the maximum for heat shrink tube is 500 mm (<max px> px)`; with several sections `label <n> is too long: …` for the first one that is too long. Exit 1 (chapter 10). `--copies` does not change the check.
- `-w`, `-L` (and their preview): no error, a note on stdout for every label that is too long: `note: label[ <n>] is longer than the maximum of 1000 mm (<max px> px)` (heat shrink tube: `… of 500 mm …`). With `-P` it follows the lengths (FR-PRV-01), otherwise it comes before the output (`printing '<file>' requires …`, FR-OUT-02, or the output of `lp`). `--quiet` suppresses it (notice, FR-CLI-12).
- E26 (no length check) remains valid for the minimum length.

### FR-PRN-07 High resolution `--high-resolution` (M9.8, Q-111, Q-122)
- `--high-resolution` (alias `--hires`, the C name, Q-106; configuration key `high-resolution`, FR-CFG-02) prints with twice the resolution along the tape: 180 × 360 dpi (across × along), on the PT-P900 family 360 × 720 dpi (Brother references 2.3.1), with `ESC i K` bit 6 (ref. 4 "ESC i K"). Unlike C, which sends the image unchanged (half as long), the label keeps its length and gets finer details along the tape (Q-111 (2) (b); device test H2).
- **Models:** only models with flag `HR` (appendix A: high resolution according to their Brother reference). Other models: warning `--high-resolution is not supported for <name>, ignored`, printing continues at normal resolution. Models with flag `HL` print high resolution only on laminated tape (Ref-P900, Ref-E5 4 "ESC i z"): if the status reports another media type than `01` (laminated tape, appendix C), warning `--high-resolution needs laminated tape on <name>, ignored`; otherwise `ESC i z` n2 = `09` (ibid.). The PT-P710BT has no such restriction (Ref-P710). Both warnings come after the status request and before rendering, also with `-w` and the tape width from the printer; `--quiet` suppresses them like the warning of `--margin` (FR-CLI-12).
- **Rendering:** across the tape the printer dpi, along the tape twice (the "dpi along the tape"). Texts (also Markdown) get the font size of the normal resolution; their outlines are hinted across the tape and scaled by 2 along the tape before rasterization, so they keep their size and get finer edges; the coverage threshold is lowered automatically (FR-TXT-06). Images (`-i`, `-I`, Markdown images), QR codes and cut marks keep their size on the tape: every image column is sent twice. Lengths in mm (`--pad`, `--margin`, the 1 mm of the middle mark) are converted at the dpi along the tape (FR-CLI-13); values in px count raster lines at this resolution (`-p 30px` is half as long as without `--high-resolution`, V27 unchanged).
- **Margin:** `--margin` in dots at the dpi along the tape (device test H2: `ESC i d` counts at 360 dpi in high resolution); range 2–127 mm or 28–1800 px (V21; Ref-E5 2.3.3: 28 … 1800). Without `--margin` no `ESC i d` (Q-122 (b)), the printer default applies; the minimum length (FR-INF-01, Q-97) counts the default of 14 dots at the dpi along the tape, as `ESC i d` counts them (assumption, not measured).
- **Lengths:** the lengths in mm (FR-PRV-01, FR-PRN-02, FR-OUT-02) stay the same, the px values count at the dpi along the tape; the maximum (FR-PRN-06) stays 1000 mm (14172 px at 360 dpi, ref. 2.3.4); `image size` shows the doubled length.
- **Protocol:** reference models send `ESC i K` after `ESC i M` and before `ESC i d` (ref. 2.1) with bit 6 and bit 3 (no chain), i.e. `ESC i K 48` (device test H2); with `--chain` bit 3 = 0, `ESC i K 40`, as C, and the page still ends with `0C` (E20, Q-118 (5), device test S4). Models without reference: as C, `ESC i K` with bit 6, plus bit 3 without `--chain`, after `ESC i M` (FR-PRN-02 step 8); it replaces the chain command `1B 69 4B 00 00` of `FLAG_D460BT_MAGIC`.
- **`-w`:** the PNG holds the image at the dpi along the tape in x and the dpi across in y (pHYs 360 × 180 dpi), twice as many columns as without `--high-resolution`; `printing '<file>' requires X.X mm` is unchanged. With `--force-tape-width` 180 × 360 dpi, without a model check.
- **Preview** (FR-PRV-01): every row of the image is doubled across the tape, so that the viewer shows the label in its real proportions (PNG 360 × 360 dpi).
- `-L`: error V10. Without effect with `--info` and a standalone `-C`.

### FR-PRN-08 Compression `--compress` (M9.5, Q-119)
- `--compress` (configuration key `compress`, FR-CFG-02; `--no-compress`, FR-CFG-03) sends the raster lines with real TIFF PackBits compression (ref. 4 "M"). Default off: without it the bytes stay those of the C version (E24, FR-PRN-01).
- **Models:** only reference models (PT-P710BT, PT-P750W), on every transport. Other models, also those with `FLAG_RASTER_PACKBITS`, keep the literal run of the C version: warning `--compress is not supported for <name>, ignored` (as `--margin`, FR-PRN-05), printing continues uncompressed. The warning comes after the status request and before rendering; `--quiet` suppresses it (FR-CLI-12).
- **Protocol:** `4D 02` as the last control code (ref. 2.1, as without `--compress`). A raster line with all pins 0 is sent as `5A` (ref. 4 "Z": only with TIFF compression). Every other line: the PackBits encoding of its bytes (runs of two or more equal bytes as repeat runs, ref. 4 "M" example); if that is longer than the line (16 bytes), the line is sent as one literal run of 17 bytes, as the reference demands ("more than 16 bytes … treated as being all different"). `47 n1 n2` holds the length of the compressed data (ref. 4 "G").
- Device test P2 (2026-12-05, USB, 24 mm): the label looks the same as without compression, no error; 2515 instead of 9069 bytes. The printer starts only after the whole page has arrived (buffered printing, Ref. 5) and needed 0.5 s longer; over USB there is no gain, a gain is expected over Bluetooth only.
- Without effect with `-w`, the preview image (`-P`), `--info` and a standalone `-C`; with `-P` and printing afterwards it applies to the print. `-L`: error V10; `compress = true` from the file has no effect with `-L` (FR-CFG-04).

### FR-PRN-09 Half cut `--halfcut` (M9.6, Q-113)
- `--halfcut` (the C name; configuration key `halfcut`, FR-CFG-02; `--no-halfcut`, FR-CFG-03) sets bit 2 of `ESC i K` ("half cut on", ref. 4, Ref-P900, Ref-E5 4 "ESC i K"): the printer cuts the tape between the labels but not its backing; the cut after the last label stays a full cut (printer behaviour, not measured: no test device has a half cutter).
- **Models:** only models with flag `HC` (appendix A: a half cutter according to their Brother reference): PT-P750W (ref. 4: bit 2 "not used in PT-P710BT"), PT-P900, PT-P900Wc, PT-P950NW, PT-P910BT (Ref-P900), PT-E310BT, PT-E560BT (Ref-E5). Other models, also the PT-P710BT: warning `--halfcut is not supported for <name>, ignored` (as `--margin`, FR-PRN-05; Q-113 (b)), printing continues without it. The warning comes after the status request and before rendering; `--quiet` suppresses it (FR-CLI-12).
- **Protocol:** `ESC i K` in every page, at the place of FR-PRN-07 (reference models after `ESC i M`/`ESC i A`, before `ESC i d`, ref. 2.1; models without reference FR-PRN-02 step 8), with bit 2, bit 6 with `--high-resolution`, and bit 3 (no chain) without `--chain`: `ESC i K 0C`, the example of Ref-P900 and Ref-E5 2.1. It replaces the chain command `1B 69 4B 00 00` of `FLAG_D460BT_MAGIC` as in FR-PRN-07. Auto cut (`ESC i M`) and `ESC i A` stay as without `--halfcut` (FR-OUT-03, FR-OUT-05).
- Applies to every cut between labels: copies (`--copies`, `--cut-every`, FR-OUT-05) and the sections of `-C` (FR-CUT, Q-113). Not for the cut of its own: the standalone `-C`/`--cut` and the cut before strips (FR-OUT-05) are full cuts without `ESC i K` bit 2.
- Without effect with `-w`, `-P` (the image), `--info`. `-L`: error V10; `halfcut = true` from the file has no effect with `-L` (FR-CFG-04).

### FR-PRN-10 Compensation of the cut `--compensate-cut` (M9.12, Q-150)
- **Cause:** with auto cut (`ESC i M 40`) the printer stops in the middle of a longer label as soon as its start has reached the cutter, cuts the blank tape or the previous label off and goes on 0.4–1.3 dots short (average 0.8), always 161 dots of 1/180 inch (22.7 mm) after the cut. A vertical stroke at this place gets thinner or is missing. Measured on the PT-P710BT (device tests Y1, Y2, Z1–Z12, 2026-12-19), also with `ptouch-print` and Brother Design&Print; the Brother reference does not mention it.
- `--compensate-cut` (configuration key `compensate-cut`, FR-CFG-02; `--no-compensate-cut`, FR-CFG-03) sends the raster line at this place twice. Default off: without it the bytes stay those of the C version (NFR-01).
- **Place** (raster lines of the page from 0, `m` = the margin sent with `ESC i d`, otherwise 14 dots): line `161 − m`, i.e. 147 with the default margin. With `--high-resolution` the two lines `320 − m` and `321 − m` (1/360 inch, `m` in dots of 1/360 inch; 306 and 307 with the default margin), each sent twice (`306 306 307 307`). White lines of a two-valued `--margin` (FR-PRN-05) are part of the page and count.
- **Pages:** every page sent with `ESC i M 40`: `--auto-cut`, `-C`, `--copies`, `--cut-every` (a strip as one page, FR-OUT-05, only at its one place). Unchanged: pages without auto cut (nothing is cut while they are printed; no warning, so the key can stay in the file), pages that end before the place, a place in the margin, and a page that would get longer than the maximum (FR-PRN-06). The standalone `-C` is not affected.
- **Lengths:** the printed label keeps its length, because the added line replaces the lost one. Label lengths (FR-PRN-02, FR-PRV-01) do not count it; `image size` and `ESC i z` show the raster lines sent, including it.
- **Models:** only models with flag `LC` (appendix A): PT-P710BT, the only model measured. Other models: warning `--compensate-cut is not supported for <name>, ignored` (as `--halfcut`, FR-PRN-09), printing continues without it; `--quiet` suppresses it (FR-CLI-12).
- Without effect with `-w`, `-P` (the image), `--info`. `-L`: error V10; `compensate-cut = true` from the file has no effect with `-L` (FR-CFG-04).
- The README explains the effect, this option and the alternative `--no-auto-cut`.

### FR-CUT `-C` / `--cut`
- **Standalone** (no print commands except `-a`): after the status query, print a white image 1 × `print_width` (FR-PRN-02 without chain/precut), then `1A`. Error → `cut failed`, exit 2. Then end. This applies only when printing via USB or Bluetooth (Q-93): with `--info` the program only shows the information, with `-w` or `-L` it outputs nothing, because there is nothing to print. Options without effect (e.g. `--font`, `--copies`, `-M`) are ignored like values from the configuration file.
- **Between print commands** (Q-92): `-C` is an order-dependent print command (FR-CLI-03) and cuts at its position, e.g. `pt-print -t Cable1 -C -t Cable2`. The print commands between two cuts form a **section**; each section is a separate label with its own image and its own middle mark (`-M`). `-a` continues to apply across `-C` (Q-91). An `-n` after `-C` starts a new text block.
  - `-C` at the start acts like `--auto-cut`, `-C` at the end cuts even with `--chain` (the label is not chained). Several `-C` in a row count as one cut; sections without visible content (only `-a`) are dropped.
  - Printer (FR-OUT-03): each section is one page. Reference models send auto cut (`ESC i M 40`) in every page and end all pages except the last with `0C` (like `--copies`, Q-60). Models without reference end a page before a new section with `1A` (print, feed, cut), because they do not know auto cut. `--copies n` prints the whole sequence n times (section 1, 2, 1, 2, …). `image size` and the check "image is too large" apply per section.
  - `-w <file>`: with more than one section, one file per section, `<name>-1.<extension>`, `<name>-2.<extension>` … (without extension `<name>-1` …), each with `printing '<file>' requires X.X mm of tape`.
  - `-L`: one `lp` job per section and copy (without `-n`); the outputs of `lp` are passed through one after another.
  - `-P`: The preview shows all sections in one image, with a cut mark (FR-MRK-01) at each cut between two sections; the question is asked once.

### FR-INF-01 `--info`
Output (then exit 0):
```
printer has <dpi> dpi, maximum printing width is <max_px> px
maximum printing width for this tape is <tape_px>px
[minimum label length = <mm> mm (<px> px) (the printer feeds at least 24.5 mm of tape, margins included)]
media type = 0x<hh> (<text>)
media width = <mm> mm
tape color = 0x<hh> (<text>)
text color = 0x<hh> (<text>)
error = 0x<hhhh>[ (<error>, …)]
```
With `--debug` additionally the 32 raw bytes (16 per line, `0x%02x`). Texts: appendix D.

The line `minimum label length` (Q-97) only for models with a minimum tape length in appendix A (Q-103): because of the position of the cutter, the printer always feeds at least this length of tape, margins included (Brother references 2.3.4: 24.5 mm, PT-E310BT/E560BT 24.7 mm, PT-P900 family 27 mm; E26, device test PT-P710BT: about 25 mm). Output: `minimum label length = <mm> mm (<px> px) (the printer feeds at least <tape> of tape, margins included)`. Minimum length of the label in px = `round(minimum tape length · dpi / 25.4)` − 2 · margin in dots; margin = for reference models `--margin` or `margin` of the configuration file (FR-PRN-05), for models with flag `DM` 1 dot (E28), otherwise the printer's default of 14 dots (device test PT-P710BT; minimum of the Brother references: 2 mm at 180 dpi, 1 mm at 360 dpi). At 180 dpi and 24.5 mm without `--margin`: 174 − 2 · 14 = 146 px = 20.6 mm; PT-P900Wc: 383 − 2 · 14 = 355 px = 25.0 mm; PT-E560BT: 175 − 2 · 1 = 173 px = 24.4 mm. Shorter labels are printed, followed by blank tape. If the margins alone are longer than the minimum tape length, the line is omitted. The minimum print data length of 4.4 mm (ref. 2.3.4) is not shown.

If error bits are set, their names follow in bit order in parentheses (Q-95), e.g. `error = 0x1008 (weak batteries, cover open)`; names as in FR-STS-01, `wrong media` and `no media` without the additions. This also applies if the printer answers with status type `02` (error), e.g. with the cover open (Q-151). Bits that the reference does not define appear as `unknown 0x<hhhh>`. Without errors the line stays as in C (`error = 0x0000`). The status response does not provide a battery charge level (ref. 4 "ESC i S": only the bit "Weak batteries").

### FR-INF-02 `--list-supported`
Header line `Supported printers (some might have quirks)`, then all device names except P-Lite entries, 5 columns tab-separated (names < 8 characters get an additional tab), trailing empty line.

---

## 10. Exit codes

| Code | Meaning |
|---|---|
| 0 | Success (also: nothing to do, help, info) |
| 1 | Validation error; configuration file invalid or not readable (FR-CFG); status not readable or printer error before printing; image/text not renderable; label too long for the printer (FR-PRN-06); preview declined; `lp` error |
| 2 | Finalizing, cutting or printing failed (incl. printer error during printing) |
| 5 | Printer not found/openable, Bluetooth connection failed |
| 64 | Unknown option / syntax error (EX_USAGE) |

---

## 11. Documentation

- Messages and help texts are in English. A translation is currently not planned; the `.po` files of the C version are not adopted.
- FR-DOC-01: Man page and README describe all options and the configuration file (FR-CFG) and contain examples for: multi-line text (FR-TXT-01a), positional arguments, Markdown, Bluetooth, `lp`, configuration file, preview; with chapter 5 additionally flag label with cable diameter, rotate/repeat, wrap; with M8 additionally automatic channel search, `--quiet`, QR code and image as positional argument.

## 12. Installation

- FR-INS-01: Binary `pt-print` to `/usr/bin`, man page `pt-print.1` to `man1`. The name does not collide with the C version (`ptouch-print`); both can be installed in parallel.
- FR-INS-02: udev rule `20-usb-pt-print-permissions.rules`: for every VID/PID of the device table `MODE="0660", GROUP="lp", TAG+="uaccess"`, so that no root is needed: `uaccess` for the user at the local seat, the group `lp` for services (web interface, print server) whose user is in this group (Q-109, as `ptouch-print`).
- FR-INS-03: No configuration file is installed. A commented example is in the repository as `docs/config.example.toml` and is shown in the README.
- FR-INS-04: For version 1, the project MUST build and run on **Fedora 45** (x86_64, aarch64). Other distributions are not required (best effort). Distribution packages: FR-INS-05 (Q-10, Q-125). Runtime prerequisite for the default fonts: `google-roboto-fonts` and `google-roboto-mono-fonts` (README); from M7 optional, because the fonts are embedded (FR-PLT-03, Q-34).
- FR-INS-05: Linux packages for **x86_64 and aarch64** (Q-125, M10), built by the release workflow on a tag `v*` and attached to the draft release with SBOM and `SHA256SUMS` (FR-PLT-06):
  - (a) Tarball `pt-print-<version>-linux-<arch>.tar.gz` with the binary, the man page, the udev rule (FR-INS-02), `docs/config.example.toml` and the licenses; installation by hand according to the README.
  - (b) RPM for Fedora 45, published in the COPR repository `scit0/pt-print` (`dnf copr enable scit0/pt-print`; the name `scito` was taken in the Fedora accounts); installs binary, man page and udev rule (to `/usr/lib/udev/rules.d`, followed by `udevadm control --reload`), `Recommends: bluez cups-client xdg-utils`. COPR builds only from a source package: the release workflow builds the SRPM (`packaging/rpm/pt-print.spec`, source archive and the vendored crates, as the COPR build has no network) and attaches it to the draft release; COPR builds it with Fedora's Rust for both architectures (`copr-cli build`, by the owner after publishing the release). The version in the spec file follows `Cargo.toml` (`scripts/release.sh`).
  - (c) `.deb` for Debian/Ubuntu (`amd64`, `arm64`, untested, best effort as FR-INS-04) with the same content and recommendations, built with `cargo-deb` from `[package.metadata.deb]` of the crate `pt-print`; maintainer scripts reload the udev rules.
  - Tarball and `.deb` contain the same release binary, built natively on the CI runner of each architecture and checked against NFR-15; the release workflow also builds one SBOM per architecture. CI builds the `.deb` and the RPM on every push, so a broken package shows up before a release. Not planned: official Fedora package, AUR, nixpkgs, Flatpak, Snap, AppImage (Flatpak possibly with the GUI, Q-27).

---

## 13. Known quirks of the originals

For each row it must be determined whether the Rust version **keeps** or **corrects** it. Proposal in the last column.

| # | Quirk | Proposal |
|---|---|---|
| E1 | Text is always rendered at 180 dpi, also on 360 dpi printers (label becomes half as large) | **Decided** (Q-02): correct, render with printer dpi |
| E2 | In PNG mode without printer, the resolution is not set; the mm value is then wrong | **Decided** (Q-02): correct: use 180 dpi or render dpi |
| E3 | Output `debug: called ptouch_get_dpi() with NULL ptdev` without `--debug` | **Decided** (Q-02): correct: remove |
| E4 | `max_pixels=…, offset=…` is printed on every print | **Decided** (Q-02): correct: only with `--debug` |
| E5 | Return value of image printing is ignored; after "image is too large" finalization happens anyway | **Decided** (Q-02): correct: abort, exit 1 |
| E6 | Translations are always loaded from `/usr/share/locale`, `TEXTDOMAINDIR` is ignored | **Decided** (Q-02): dropped: no translation (chapter 11) |
| E7 | Man page states exit 1 for syntax errors, actually 64 | **Decided** (Q-02): keep (64), correct the documentation |
| E8 | `-a` applies globally, although per text block would be conceivable | **Decided** (Q-02): keep |
| E9 | PNG shorter than 10 bytes: file handle is not closed | **Decided** (Q-02): correct |
| E10 | Status reading without USB timeout; only the loop counts attempts | **Decided** (Q-02): correct: USB timeout 100 ms per attempt |
| E11 | Chain command D460BT sends 5 instead of 4 bytes | **Decided** (Q-02): keep (verified on the device) |
| E12 | C does not wait for "printing completed" after printing; the label maker waits | **Decided** (Q-07): keep for USB with models without reference, waiting only with Bluetooth (FR-STS-02); for reference models see E22 |
| E13 | Tape widths in px differ: C 18 mm = 120, 12 mm = 76, 9 mm = 52; label maker (P710BT) 112 / 70 / 50 plus margins. The Brother reference (ch. 2.3.2, 2.3.5) gives for PT-P710BT/P750W a print area of 24 / 32 / 50 / 70 / 112 / 128 pins for 3.5 / 6 / 9 / 12 / 18 / 24 mm (appendix F). Consequence: for reference models, C prints beyond the allowed print area into the margin pins, since the image is centered (FR-PRN-01): at 18 mm 8 pins too many (4 per side), at 12 mm 6 (3 each), at 9 mm 2 (1 each) | **Decided** (Q-03): keep, tape table of the C version (appendix B) for all models, also for reference models. Device test 2026-12-04: on 12 mm the 76 pins print cleanly onto the tape (reference area of 70 pins leaves about 1 mm margin); 24 mm identical (128 pins). 9 mm and 18 mm not tested (`docs/device-tests.md`) |
| E14 | Label maker uses its own fixed protocol for the PT-P710BT (auto notify `1B 69 21 00`, mode `1B 69 4D 40`, `1B 69 4B 08`, margin `1B 69 64 00 00`, real PackBits, zero lines `5A`) | **Decided** (Q-02): not adopted as a template. For reference models the Brother reference applies (NFR-13), which contains most of these commands; for other models the protocol according to device flags (FR-PRN-02) |
| E15 | Label maker: label length at least equal to tape width; 4 px spacing on the right | **Decided** (Q-02): not adopted |
| E16 | Label maker: every text becomes its own label | **Decided** (Q-02): here one label from all jobs (C behavior) |
| E17 | C sends `1B 69 52 01` as raster start for the PT-P710BT (without flag `P7`). Reference (ch. 2.1, 4 "ESC i a"): switch to raster mode with `1B 69 61 01`, per page | **Decided** (Q-02): correct for reference models: `1B 69 61 01`. Device test R1: `1B 69 52 01` of the C version works as well, but is not documented in the reference (NFR-13). |
| E18 | C sends no print information command for PT-P710BT/P750W (without flag `IC`); for other models n1 (validity flags), n2 (media type) and n9 (page) are 0 or a special code. Reference (ch. 4 "ESC i z"): n1 = validity flags, n2 = media type, n9 = 0 first page / 1 further pages | **Decided** (Q-37): correct for reference models: per page `1B 69 7A 84 <media type> <width mm> 00 <raster lines LE> <page 00/01> 00`; n1 = `84` (`PI_WIDTH \| PI_RECOVER`, example of the reference), media type (byte 11) and width (byte 10) from the status query directly before the job. Device test: the PT-P710BT checks the width regardless of the flags; on mismatch error "wrong media" with instruction (FR-STS-01) |
| E19 | `--auto-cut` (C: `--precut`) sends `1B 69 4D 40`. According to the reference (ch. 4 "ESC i M") bit 6 is "Auto cut"; the reference knows no precut | **Decided** (Q-36): keep as C. Device tests (C0, C6, U12): without `ESC i M` the PT-P710BT cuts only after the label, and the blank tape between cutter and print head (about 23 mm) stays attached at its start; with it the printer cuts this piece off before the label |
| E20 | `--chain` ends with `0C`. Reference (ch. 2.1, 4 "FF", "Control-Z"): `0C` ends every page except the last, `1A` always the last; chain printing is controlled via `ESC i K` bit 3 ("No chain printing") | **Decided** (Q-36): keep as C (`0C` with `--chain`). Device tests (2026-12-19): with `--chain --auto-cut` (S1, S3, S4) the labels come out with the next job, each cleanly cut, without blank pieces, as with the bytes of the reference (K1); with `--chain` alone (C6) they come out as one connected strip. The blank piece and the cut through the text of device test C5 come from a job that `pt-print` does not send (`ESC i K 08`, no chain, with `0C`). Confirmed for all models (Q-118). Without a pause the next command fails (S2), hence the waiting of FR-STS-02 (M9.9) |
| E21 | C writes USB packets of up to 128 bytes. Reference (appendix A): bulk endpoints with max. 64 byte packet size | **Decided** (Q-02): keep (the USB stack splits bulk transfers itself); document in the transport layer |
| E22 | Reference (ch. 1, 5): after sending the print data, no command may be sent until the message "Printing completed", not even a status query; with several pages, waiting happens per page. C does not wait via USB (E12) | **Decided** (Q-02): correct for reference models: wait for status type `01` on all transports (this answers Q-07 for these models). Device test 2026-12-04: works via USB; after "printing completed" a phase change to "ready to receive" follows, which must be read. |
| E23 | Reference (ch. 3, 4 "ESC i S") notes that PT-E550W/PT-P750W do not support the status query; C (and `--info`) uses it for all models | **Decided** (Q-38): keep; PT-P750W counts as untested until a device is available |
| E24 | C sends every raster line as one uncompressed PackBits literal run and never `5A`. Reference (ch. 4 "M", "G", "Z"): real PackBits compression and `5A` for empty lines are allowed; the literal run is valid PackBits as well | **Decided** (Q-02): keep (byte-identical to the C version); real compression opt-in with `--compress` for reference models (FR-PRN-08, Q-119) |
| E25 | C sends no margin (`ESC i d`); reference (ch. 2.1, 2.3.3): margin 14…900 dots at 180 dpi (2 mm…127 mm) | **Decided** (Q-39): keep (no margin command, printer default = 14 dots); new option `--margin <mm>` (FR-PRN-05) |
| E26 | `--cut` (FR-CUT) prints a single raster line. Reference (ch. 2.3.4): minimum length 31 dots (4.4 mm) at 180 dpi, maximum length 7086 dots (1000 mm; heat shrink tube 3543) | **Decided** (Q-40): keep as C, no padding, no length check. Device test: labels below 31 raster lines and `--cut` with one empty line are printed without error; the printer itself feeds at least about 25 mm |
| E27 | C sends no command "Switch automatic status notification" (`1B 69 21 n`); the label maker sends `1B 69 21 00` (E14). Reference (ch. 4 "ESC i !"): PT-P710BT only, `00` = notify status automatically (default), `01` = do not notify. Waiting for "Printing completed" (FR-STS-02, E22) requires automatic notification | **Decided** (Q-02): correct for PT-P710BT: send `1B 69 21 00` per page, so that the default does not depend on the device state; not for PT-P750W |
| E28 | Flag `DM` (PT-D410, PT-D460BT, PT-D610BT, PT-E310BT, PT-E560BT): C sends `1B 69 64 01 00 4D 00` ("n3 must be 0x4D") and n9 = `02` in the print information command. According to the reference PT-E310BT/E510/E560BT (ch. 2.1, 5) this is `ESC i d 01 00` (margin 1 dot, below the documented minimum of 14 dots) followed by `4D 00` (compression off); n9 = `02` means "last page" (always `02` for jobs with one page); `1B 69 4B 00` for `--chain` is `ESC i K` without set bits (chain printing) | **Decided** (Q-102): keep, byte sequence as C (Q-100: no reference profiles for these models); the meaning is documented here and in `docs/brother-references.md` |

---

## 14. Non-functional requirements

### NFR-01 Compatibility
- Same options, aliases, abbreviations, validations and exit codes as above (exceptions only according to chapter 13).
- **Message texts** may be improved compared to the C version (Q-08): clearer, consistently worded, with context (e.g. file name, option, expected value). The texts of this specification are authoritative; today they are largely the texts of the C version. Improved texts are first updated here, then implemented and tested; tests continue to check exactly against the specification. README and man page point out that scripts should rely on exit codes, not on message texts.
- Deliberate deviations from the C version: default font `Roboto` instead of `DejaVuSans` and own syntax for styles (FR-TXT-03), program name `pt-print` (instead of `ptouch-print` in `--version` and messages), improved message texts (see above), positional arguments as text (FR-CLI-01), configuration file (FR-CFG), no translation (chapter 11), Markdown according to CommonMark with inline code and `--code-font` (chapter 4; edge cases such as `5*3*2`, escapes and image paths behave differently than in C); strict numbers and `-a` with unknown value as error instead of `strtol` and silent corrections (FR-CLI-02, Q-96); font sizes with decimals and the automatic font size to 0.1 pt (FR-TXT-04, M9.11, Q-129); no limit of 4 lines per text block (FR-TXT-01, M11.1, Q-135); `--font-margin` removed in favour of `--vmargin` (V29, FR-OUT-06, M11.5, Q-128); `--force` is `-f` and no longer abbreviates `--force-tape-width`, and an image higher than the tape is an error for every output including `-w` (FR-CLI-14, FR-IMG-01, M11.4, Q-131).
- Pixel equality with libgd is **not** required (different rasterizer); the weight of text follows libgd (normal hinting, coverage threshold 44 %, FR-TXT-06, Q-126); required is the same geometry within ±1 px for layout formulas and identical byte sequences in the printer protocol for identical images. Exception: for models covered by the Brother reference, the reference is authoritative (NFR-13); decided deviations from the C version are listed in chapter 13.

### NFR-02 Automated tests
- Every FR ID MUST be covered by at least one automated test; test names or comments reference the ID.
- **Unit tests** (`#[cfg(test)]`): Markdown (mapping to sections, examples from FR-MD-01…07 including the word-boundary rule, runs and the rule of 3, as table-driven tests), font size search (with measuring trait), configuration file (parsing, precedence, errors), black-and-white conversion, raster encoding, tape tables, status parsing and error texts, status texts; with chapter 5 additionally word wrap, flag geometry, length conversion.
- **Property tests** (`proptest`): parser does not crash on arbitrary UTF-8; escapes are idempotent; raster encoding sets exactly as many bits as there are black pixels in the print area; with chapter 5: word wrap loses no words and respects `maxlen` where possible; PackBits according to NFR-14.
- **Protocol tests**: exclusively against the `MockTransport` (NFR-14); byte stream as snapshot per device flag combination or reference profile (FR-USB-02/03, FR-STS, FR-PRN-*, FR-CUT), additionally the test vectors from NFR-13.
- **Golden images** for rendering (NFR-14): generated images for representative jobs, with chapter 5 incl. `-W`, `-r`, `-R`, `-F`; ship the test fonts Roboto (Apache-2.0) and Roboto Mono (OFL-1.1; Q-11, Q-45) in the repo (`tests/fonts/` with license file), so that tests are system-independent.
- **CLI tests**: mostly in-process with the `CliRunner` (NFR-14), few end-to-end tests of the binary with `assert_cmd`: all validations V1–V13, V21, V22 (with chapter 5 additionally V14–V20) and FR-CFG-04, positional arguments, configuration file with precedence of the command line, exit codes, `--help`, `--list-supported`, PNG output with `--force-tape-width`, printing via `MockTransport`, `-L` with mock `lp`, preview with simulated input.
- **Hardware tests** optional, marked with `#[ignore]`, to be run manually; they are the only tests with a real transport.
- CI (e.g. GitHub Actions) runs on every push: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, coverage with `cargo llvm-cov` (target ≥ 80 % lines without USB backend).

### NFR-03 Best practices
- Stable Rust edition, MSRV in `Cargo.toml` (`rust-version`) = `major.minor` of the Rust version Fedora 45 currently ships as stable update (Q-10, FR-INS-04, Q-104). Fedora updates Rust within a release about every 6 weeks; the MSRV follows (`scripts/deps.sh msrv --set`, source: Bodhi), so the dependencies can stay current while the build with `dnf install cargo rust` keeps working. The MSRV is never newer than Fedora's Rust. CI checks the build with the MSRV, read from `Cargo.toml`.
- No `unsafe` in own code. Only exception: the Windows USB module from FR-PLT-01 (Q-31, from M7). For it, the workspace lint `unsafe_code` is lowered from `forbid` to `deny` and allowed only in this module with `#[allow(unsafe_code)]`; every `unsafe` site carries a `// SAFETY:` comment.
- No `unwrap()`/`expect()` outside of tests; errors as types with `thiserror` in the library, `anyhow` only in the binary.
- Logging via `log` + `env_logger` (or `tracing`); `--debug` sets level `debug`. User output remains `println!`/`eprintln!` with the specified texts.
- Check dependencies with `cargo deny` (licenses, advisories); the project's license remains GPL-3.0.
- Documentation: `///` for public API, README with build/test, man page still shipped (e.g. generated with `clap_mangen`).
- Version number from `git describe` (e.g. `vergen` or `build.rs`).

### NFR-04 Use libraries
Proposal; every dependency must meet the criteria from NFR-11, alternatives are allowed if they meet the requirements better. Result of the review of 2026-12-04 and proposed replacement crates: `docs/dependencies.md` (Q-46).

| Purpose | Crate |
|---|---|
| CLI parsing, help, abbreviations (`infer_long_args`), order of print commands incl. positional arguments (`ArgMatches::indices_of`) | `clap` (derive + builder where needed) |
| USB | `nusb` (`rusb` rejected, Q-46) |
| Bluetooth RFCOMM (BlueZ) | `bluer` (feature `rfcomm`); exception from NFR-11 (releases) via ADR, Q-46 |
| Split `lp` options | `shlex` |
| Preview in the default viewer | `opener` |
| Temporary files | `tempfile` |
| Read/write PNG, resampling | `image` |
| Find font (family and style according to FR-TXT-03) | `fontique` (cross-platform: fontconfig, DirectWrite, Core Text); style syntax parsed by ourselves (Q-46). |
| Render/measure glyphs | `swash` for shaping (`ab_glyph`, `fontdue` rejected: `ttf-parser` unmaintained, Q-46); from M9.10 outlines and hinting with `skrifa` (already used by `swash`, direct dependency with ADR) and rasterization with `zeno` (re-exported by `swash`) (FR-TXT-06, Q-126) |
| Markdown (FR-MD) | no library: own inline parser (FR-MD-01, Q-48). `comrak` and `pulldown-cmark` rejected (dependency for a small, well-defined scope; `pulldown-cmark` without `++`). |
| LaTeX formulas (FR-TEX, M12.5) | `ratex-parser`, `ratex-layout`, `ratex-katex-fonts`; drawn by ourselves, without `ratex-render` (FR-TEX-04, Q-156) |
| Read configuration file (FR-CFG) | `toml` + `serde` (with `deny_unknown_fields`) |
| Configuration directory per platform | `etcetera` (XDG on Linux, FR-PLT-05; `directories` archived) |
| Windows VERSIONINFO resource (build time) | `winresource` (NFR-PLT-02, ADR 0015) |
| Errors | `thiserror`, `anyhow` |
| Tests | `assert_cmd`, `predicates`, `tempfile`, `insta`, `proptest` |

### NFR-05 Clean code
- Layers, crates and dependency rules: see NFR-12.
- One module per responsibility within the layers, e.g. `render::{text, markdown, layout::{wrap, rotate, flag}, image, marks, compose, png}`, `protocol::{device, tape, status, command, raster, packbits, session}`, `core::{request, config, validate, usecase::{print, cut, info}, output::{png, printer, lp}}`, `cli::{args, config_file, map, messages, preview, exit}`.
- Pure functions for layout and encoding (input → output, without I/O), so that they are directly testable; I/O only at the edges (file, USB, stdout).
- Configuration values (default font, 180 dpi, marker length 1 mm, image threshold 128, text threshold 44 %, 36 % in high resolution (FR-TXT-06), wrap factor 0.8, flag share 10 %, fold marks 2 px / 12.5 %) as named constants.
- Device table and tape table as declarative, typed data (`const` arrays with `bitflags` for device flags).
- Small functions with meaningful names; no global mutable state (the C version uses global `arguments`/`jobs`).
- Extensibility: new job kinds (e.g. barcode, QR code from chapter 15) are added via a common trait/enum for "render segment", without changing existing modules.
- Portability (preparation for chapter 18): platform-dependent parts (USB driver handling, Bluetooth, font search, `lp`, installation paths) lie behind traits or in separate modules with `#[cfg(target_os = …)]`. Rendering, job model, protocol and core logic are platform-independent. Linux-specific crates (e.g. `bluer`) only as platform-specific dependency (`[target.'cfg(target_os = "linux")'.dependencies]`) of the transport layer.

### NFR-06 Documentation of architecture and concepts
- `docs/architecture.md` MUST exist and be kept up to date. Structure based on arc42 (compact):
  1. Goals and constraints (reference to this specification)
  2. Context: user, shell, printer (USB/Bluetooth), CUPS/`lp`, fontconfig, image viewer
  3. Building blocks: layers and crates (NFR-12) with responsibility, public API and dependency direction; modules per crate
  4. Runtime view: flow of printing via USB, Bluetooth, `lp`, PNG; `--cut`; `--info`
  5. Cross-cutting concepts: coordinate system and render dpi, job and segment model, layout modes, Markdown parser, black-and-white conversion, raster encoding, `Transport` trait, protocol profiles (reference vs. device flags, NFR-13), status evaluation, configuration file and precedence (FR-CFG), error handling and exit codes, events/logging vs. user output, test strategy
  6. Architecture decisions (references to ADRs)
  7. Risks and technical debt
- Diagrams as Mermaid in Markdown (no binary files).
- Essential decisions as ADR under `docs/adr/NNNN-title.md` (English, MADR format: context, options, decision, consequences). At least: layer cut and crate split (NFR-12), protocol according to the Brother reference and handling of models not covered (NFR-13), decisions on E1–E27, Markdown parser as own build (justification against `comrak` and `pulldown-cmark`, Q-48), font rendering crate, Bluetooth crate, CLI compatibility with argp, format and location of the configuration file.
- Changes to architecture or concepts are reflected in the documentation in the same commit/PR.
- The public API of the library is documented with `///`; `cargo doc` runs without warnings (`#![warn(missing_docs)]`).

### NFR-07 README.md
`README.md` (English, since the audience is public as with both originals) MUST contain at least:
- **About**: purpose, origin (Rust reimplementation of `ptouch-print` and `pt-p710bt-label-maker`), no CUPS driver needed.
- **Features**: text (multi-line, Markdown, as option or positional argument), images, marks, layout modes (once implemented), USB/Bluetooth/`lp`, PNG output, preview, configuration file.
- **Supported printers**: generated from the device table or output of `--list-supported`; note that only the PT-P710BT is tested on a device; note on P-Lite mode (switch to E).
- **Configuration**: location of the file, all keys, example (`docs/config.example.toml`), precedence of the command line, `--no-<switch>`.
- **Installation** (without building): Linux packages and tarball (FR-INS-05), Windows ZIP, Homebrew formula (FR-PLT-06), runtime dependencies (according to NFR-15: BlueZ for Bluetooth, CUPS for `-L`, fonts; package names for Debian/Ubuntu without guarantee); links to **Building** (Q-125).
- **Building**: build dependencies for Fedora 45, the build scripts first (`scripts/build.sh`, `scripts/build-macos.sh`, `scripts/build-windows.ps1`), then by hand: `cargo install`, building from source, installation of binary, man page and udev rules (system-wide and user-local with `PATH`/`MANPATH`), cross build for Windows, build on macOS.
- **USB access**: udev rule; problem with the kernel driver `usblp` and solutions (automatic detaching by the program, `rmmod usblp`, udev rule for unbind).
- **Bluetooth**: pairing with `bluetoothctl` (scan, pair) or with the Bluetooth settings of the desktop (e.g. KDE: the printer only needs to be paired, not connected), re-pairing when the printer has lost the pairing (`Permission denied`), channel (`-N`), storing the address in the configuration file.
- **Usage**: in the order of the groups of `--help` (FR-CLI-05, Q-159): quick start, content, font and markup, lines and length, rotated/vertical/flag labels, margins and appearance, several labels and cutting, PNG/preview/`lp`; a new function gets its section there, not at the end. Examples as in the originals, among others `--info`, generating and checking a PNG, printing an image, several images with `--pad` in one print (tape loss of approx. 20–30 mm at the start of each print because of the distance cutter–print head), text as positional argument, multi-line text incl. `$'foo\nbar'` (FR-TXT-01a), Markdown, `lp` for layout tests, `--chain` + `--cut`; with chapter 5 flag label with cable diameter, rotate/repeat, wrap.
- **Options**: overview of the options of all platforms together (Q-124), generated from the option definition (the same as `--help`), not maintained by hand: one table per group of `--help`, with short option, long option, aliases and argument; an option that exists only on some platforms names them (e.g. `Linux only`, chapter 18). New options and platforms are thus covered without extra work.
- **Exit codes**, **Troubleshooting** (e.g. no access to the USB device, printer not found, Bluetooth connection fails, font not found).
- **Development**: build, tests, lint, coverage, hardware tests (`--ignored`), reference to `docs/`.
- **License and credits**: license of the project (GPL-3.0); naming of the originals and authors (ptouch-print: Dominic Radermacher, GPL-3.0; pt-p710bt-label-maker: CC BY 4.0, attribution required; pil_autowrap).
- Examples in the README are run as tests, as far as possible without a printer (e.g. with `--force-tape-width -w`), so that they do not become outdated.

### NFR-08 Instructions for Claude (`AGENTS.md`, `CLAUDE.md`)
- **`AGENTS.md`** in the root directory MUST exist and be **maintained**. It contains the instructions for AI agents, in English, short and up to date:
  - Project overview in a few sentences; reference to `docs/specification.md` (functional source of truth), `docs/architecture.md`, `docs/code-style.md` and `docs/dependencies.md`.
  - Workspace structure: crates and their responsibility (NFR-12), where tests, fixtures and goldens are.
  - Commands: build, test, single test, lint (`cargo fmt`, `cargo clippy -- -D warnings`), coverage, snapshot review (`cargo insta review`).
  - Conventions: no `unsafe`, no `unwrap`/`expect` outside of tests, error types with `thiserror`, user messages exactly as specified, tests reference FR IDs, new dependencies only after review according to NFR-11 and with ADR; search for a suitable library before implementing it yourself (exceptions: NFR-11); no new runtime dependencies outside the allowlist from NFR-15. All documents including the specification, file and directory names, code comments and commit messages are in English.
  - Architecture: layer rules from NFR-12 (logic never in the CLI, no output/`exit` in libraries); protocol details only from the Brother reference with section reference (NFR-13), never from memory.
  - Rules for changes: on behavior changes, first adapt the specification, then tests, then code; update documentation (architecture, README, man page, `AGENTS.md`) in the same step.
  - Hints without hardware: PNG output with `--force-tape-width`, `MockTransport` with status fixtures, `CliRunner` (NFR-14). The test device is the PT-P710BT; hardware tests only after asking.
- **Maintenance**: if commands, structure, conventions or rules change, `AGENTS.md` is adapted in the same commit/PR. The PR checklist (NFR-10) contains the item "`AGENTS.md` up to date". `AGENTS.md` refers to the documents under `docs/` instead of duplicating rules.
- **`CLAUDE.md`** in the root directory imports `AGENTS.md` (`@AGENTS.md`) and contains only Claude-specific additions, e.g. notes on tools and permissions. Project-wide settings for Claude Code (e.g. allowed commands such as `cargo test`) are in `.claude/settings.json` (checked in); personal settings in `.claude/settings.local.json` (not checked in).
- Area-specific instructions MAY exist as `CLAUDE.md` in subdirectories (e.g. in the protocol crate or under `tests/`); Claude loads them when working there.
- The specification challenge (NFR-09) MAY be stored as a reusable slash command under `.claude/commands/spec-challenge.md`.

### NFR-09 Procedure: challenge the specification before implementation
- Before implementation starts (and before each milestone for its chapters), the specification is **challenged** to uncover implicit knowledge and contradictions.
- Procedure:
  1. A reviewer (human or Claude Code) goes through the specification chapter by chapter and asks targeted questions: ambiguities, missing error cases, limits, interactions of options, untestable wording, assumptions about hardware and environment.
  2. Questions are recorded in the catalog (chapter 16) with ID `Q-nn`, status `open`/`answered`/`rejected`.
  3. Answers flow into the affected requirements; larger decisions additionally as ADR. The question refers to the changed place.
  4. Decisions on E1–E27 are set from "Proposal" to "Decided" in chapter 13.
- Acceptance criterion: implementation of a milestone starts only when no question on its chapters is `open`.
- Implementation in milestones, each test-driven and with documentation update:
  - **M1** Skeleton with the layer crates and architecture tests (NFR-12), test infrastructure (`MockTransport`, `MockDiscovery`, `MockClock`, status fixtures, golden/snapshot helpers, `CliRunner`; NFR-14), CI, documentation skeleton (README, architecture, code style, dependencies, `AGENTS.md`, `CLAUDE.md`), review of the proposed crates according to NFR-11, CLI with all validations of version 1 and positional arguments (syntax in the CLI, rules in the core)
  - **M2** Text, images, marks, composition, PNG output
  - **M3** Protocol layer according to NFR-13 and USB transport, first reference profile PT-P710BT (verified on the device), then device flags for the remaining models; `--info`, `--cut`, `--list-supported`
  - **M4** Markdown
  - **M5** Bluetooth (PT-P710BT), status evaluation, wait for end of printing
  - **M6** Configuration file (FR-CFG), `lp`, preview, man page, packaging
  - **M7** CLI on Windows and macOS (chapter 18 without GUI: FR-PLT-01…06 as far as the CLI is concerned, NFR-PLT-01)
  - **M8** Extensions; the sub-steps are challenged, implemented and committed individually, in this order:
    - **M8.1** automatic search for the Bluetooth channel with its own option (FR-BT-03)
    - **M8.2** simplify Markdown: only the necessary inline functionality, no block syntax and no neutralizing, leaner code (FR-MD-08)
    - **M8.3** quiet mode `--quiet` (FR-CLI-12)
    - **M8.4** QR codes (FR-QR-01)
    - **M8.5** images as positional arguments (FR-CLI-01, Q-44)
  - **M10** Linux packages: tarball, RPM in COPR, `.deb`, each for x86_64 and aarch64 (FR-INS-05, Q-125)
  - **M11** text layout (Q-136): M11.1 no limit of 4 lines; M11.2 `--valign`, `--line-distribution`, `--line-spacing`; M11.3 `--vbox`, common baseline; M11.4 `-f`/`--force`; M11.5 `--vmargin`; M11.6 `--tight-lines`; M11.7 scope of the layout options, `--max-len`, `--max-font-size`, `--min-font-size` (Q-137); M11.8 `--fixed-len`; M11.9 `-W`; M11.10 `-r`, `--rotate-repeat`, `--angle`; M11.11 `-F`, `--cable-diameter`, `--no-fold-marks`
  - **M12** graphic elements (Q-152): M12.1 `--vline` (FR-MRK-04); M12.2 `--invert` (FR-OUT-07, Q-153); M12.3 `--full-width` (FR-OUT-08, Q-154); M12.4 `--vertical` (FR-LAY-09, Q-155); M12.5 LaTeX formulas (FR-TEX, Q-156, Q-157)
  - **later** barcodes (FR-BC-01), graphical user interface on all platforms (chapters 17, 18), further extensions (chapter 19)

### NFR-10 Code style and project rules
- `docs/code-style.md` MUST describe the rules that apply in the project, each with a short justification and a reference to where they are checked automatically:
  - **Code style**: `rustfmt.toml`, lints centrally in `Cargo.toml` (`[workspace.lints]`, e.g. selected `clippy::pedantic`), naming, module structure, visibility (`pub(crate)` before `pub`).
  - **Error handling and logging**: error types, context, exit codes, separation of log vs. user output, no `unwrap`/`expect`/`panic!` in production code.
  - **Tests**: test-driven, test names with FR ID, kinds and tools according to NFR-14 (unit, property, golden images, byte stream snapshots, `CliRunner`, hardware), handling of snapshots and goldens (`cargo insta review`), test data, status fixtures and fonts.
  - **Documentation**: `///` with examples, documentation in the same PR as the code, ADR obligation.
  - **Dependencies**: reference to NFR-11 and `docs/dependencies.md`.
  - **Git and reviews**: Conventional Commits, small PRs, PR checklist (tests, documentation, specification, `AGENTS.md`, changelog, for new or changed features the comparison with related projects in `README.md`), CI must be green, no force push to `main`.
  - **Versioning and releases**: SemVer, `CHANGELOG.md` according to "Keep a Changelog", release procedure.
  - **Licensing**: every source file carries an SPDX license identifier line for `GPL-3.0-only`; other files are covered by `REUSE.toml`; `reuse lint` in CI.
  - **Security**: `cargo deny` (advisories, licenses, sources), no secrets in the repo, handling of external input (paths, `lp` options without shell).
- Rules that can be checked automatically MUST be checked in CI (fmt, clippy, deny, tests, documentation build). Optionally locally via pre-commit hook.
- `AGENTS.md` refers to this document instead of duplicating rules.
- Changes to the rules are made via PR with justification.

### NFR-11 Selection and maintenance of dependencies
- **Library before own build**: if there is a maintained library for a functionality that meets the requirements, it MUST be used. Own implementation only if no library meets the requirements or the quality criteria; the justification is in an ADR. Requirements may be adapted so that a library fits. Deliberately defined as own build: the Markdown parser (FR-MD-01, Q-48). An own build is also allowed if a library violates NFR-15.
- **Open source only**: allowed are exclusively dependencies under an OSI-approved open source license that is compatible with GPL-3.0 (e.g. MIT, Apache-2.0, BSD-2/3-Clause, ISC, Zlib, MPL-2.0, LGPL, GPL-3.0, Unicode-3.0). Not allowed: proprietary, "source-available" (e.g. BSL, SSPL, Commons Clause) or unlicensed packages. Also applies to transitive dependencies and shipped data (e.g. fonts).
- **Quality criteria** (all must be met; exceptions only with ADR):

| Criterion | Minimum requirement |
|---|---|
| Maintained | Repository not archived or marked as deprecated; last commit ≤ 6 months; issues/PRs are handled |
| Regular updates | Last release ≤ 12 months; at least 2 releases in the last 24 months; compatible with the current stable Rust version and the MSRV |
| Adoption | ≥ 100 GitHub stars **or** ≥ 100 000 downloads on crates.io; exception for official bindings of a project (e.g. `bluer` from BlueZ) |
| Security | No open RustSec advisory (`cargo deny check advisories`) |
| Quality | Documentation on docs.rs, tests and CI in the repository, manageable transitive dependencies |
| Origin | Only from crates.io, no git or path dependencies |

- **Documentation of the review**: `docs/dependencies.md` lists for every direct dependency: purpose, version, license, repository, stars, downloads, last release, review date, result, ADR if any. Reviewed but rejected candidates are listed with reason.
- **Enforcement**: `deny.toml` with license allowlist, advisories, `sources` (crates.io only) and ban on duplicate major versions where possible; check in CI.
  - Advisories: vulnerabilities, "unmaintained" and "unsound" for all crates incl. transitive ones as errors (`unmaintained = "all"`, `unsound = "all"`; the default of `cargo deny` reports "unmaintained" only for direct dependencies, tested with 0.22.3 on `ttf-parser` via `ab_glyph`); yanked versions as errors (`yanked = "deny"`). Exceptions only in `deny.toml` with comment, advisory ID and reference to an ADR.
  - CI runs `cargo deny check` on every push/PR **and on a daily schedule** on the main branch, because new advisories appear without code changes. Locally: `cargo deny check` before every commit that changes `Cargo.toml` or `Cargo.lock`.
  - Limit: only what is in the RustSec database is detected. Crates that are no longer maintained without an advisory (e.g. `rusb`, review 2026-12-04) are found only by the regular review according to the criteria above.
- **Maintenance**: automatic update PRs (Dependabot, daily, `.github/dependabot.yml`); patch and minor updates are merged automatically when CI is green (`.github/workflows/dependabot-automerge.yml`), major updates after a review. `scripts/deps.sh` shows outdated dependencies and the MSRV (`status`), updates compatibly (`update`) and to new major versions (`upgrade`). The table "In use" of `docs/dependencies.md` is checked against `Cargo.lock` by the test `nfr_11_dependencies_documented`: a new, removed or major-updated dependency fails until its row is reviewed and updated by hand; compatible versions are written with `UPDATE_GOLDEN=1`. `Cargo.lock` is checked in; the criteria are re-checked at every milestone and before every release and updated in `docs/dependencies.md`. If a dependency fails, replacement or own build is decided via ADR.
- **Economy**: enable only needed features (`default-features = false` where sensible); no two crates for the same purpose. Runtime dependencies: NFR-15.

### NFR-12 Layered architecture and separation of core logic/CLI
The entire functional logic MUST be usable and testable without the CLI. The CLI is a thin adapter; the same core logic is later used by the GUI (chapter 17).

**Layers** (one crate each in the Cargo workspace; dependencies only from top to bottom):

```mermaid
flowchart TD
    CLI["pt-print (CLI, binary)"] --> CORE
    GUI["pt-print-gui (GUI, later)"] -.-> CORE
    CORE["pt-print-core (core logic / use cases)"] --> RENDER
    CORE --> PROTO
    PROTO["pt-print-protocol (Brother raster protocol)"] --> TRANS
    RENDER["pt-print-render (rendering)"]
    TRANS["pt-print-transport (USB, Bluetooth)"]
```

| Layer / crate | Responsibility | Does NOT contain |
|---|---|---|
| **Transport** `pt-print-transport` | Open, write, read with timeout and close the byte stream to the printer. Trait `Transport`; implementations USB (`nusb`: open device by VID/PID or bus/address, detach kernel driver (Linux), claim interface, bulk endpoints, splitting into packets), Bluetooth RFCOMM (`bluer`, Linux), later serial port (FR-PLT-02), `MockTransport` (feature `testing`, NFR-14). USB enumeration behind trait `DeviceDiscovery`, returns only VID/PID/bus/address. Typed `TransportError` (not found, access denied, timeout, disconnected, I/O). Platform code via `cfg`; features `usb`, `bluetooth`. | Brother commands, status size/format, device table, images |
| **Protocol** `pt-print-protocol` | Brother raster protocol according to NFR-13: device and tape table, protocol profiles (reference or device flags), typed commands (invalidate, initialize, raster mode, auto status, print info, mode/advanced mode/margin/compression, raster `G`/`Z`, print/feed) as pure functions → bytes, TIFF PackBits, raster encoding, status query and parsing (32 bytes, error bits, status types, phases), flow control of a print session via `&mut dyn Transport` (init → status → pages → wait for end of printing). Input: a lean 1-bit raster image type/trait that this crate defines itself. Time (polling, timeouts) via an injectable `Clock` trait. | Rendering, fonts, PNG, command line, user texts |
| **Render** `pt-print-render` | Job and segment model, text, Markdown, layout modes, images, marks, composition into a 1-bit image, read/write PNG. Inputs: jobs, `print_width`, render dpi, font source via trait `FontProvider` (platform search or embedded test font). | Printer, protocol, transport, command line |
| **Core** `pt-print-core` | Use cases as library API: printing, render only (PNG/preview), cutting, info, supported printers. Model `LabelRequest` (jobs, global options, target: USB / Bluetooth / `lp` / PNG). All functional rules, in particular the combination checks V1–V13, V21, V22 (with chapter 5 additionally V14–V20) as typed `ValidationError`. Configuration: parse the content of the configuration file (passed as text), check it and merge it with the arguments (FR-CFG-02…04), as a pure function so that the GUI reuses it. Determination of `print_width` and render dpi (status, model, `--lp-*`, `--force-tape-width`). Adapter render image → protocol raster image. Output adapters PNG, printer, `lp` (process invocation behind a trait, so that it is testable). Reports progress and warnings (e.g. `image size`, `choosing font size`, `connecting to …`, clipping warnings) as typed events via a trait `Reporter`. | Argument parsing, texts for the user, `stdout`/`stderr`, `process::exit`, interactive input/output |
| **CLI** `pt-print` | Parsing with `clap` incl. compatibility (FR-CLI-01: abbreviations, order of print commands, strict numbers, syntax errors → exit 64), determine the location of the configuration file and read the file (FR-CFG-01), mapping to `LabelRequest`, calling the core, formulating all messages exactly as specified (from errors and events), mapping of error types to exit codes (chapter 10), preview (image viewer, question), help, man page, logging initialization. | Render, layout, validation or protocol logic |

**Rules:**
- Allowed dependencies: CLI/GUI → core → {render, protocol}; protocol → transport. Render and protocol do not know each other; transport depends on no project crate. No cycles, no shortcuts (the CLI does not access protocol or transport directly).
- Every layer has a small, documented public API; everything else is `pub(crate)`. Types of a lower layer are passed upwards only where functionally necessary (e.g. device table for `--list-supported`).
- Library crates (transport, protocol, render, core) print nothing to `stdout`/`stderr`, do not terminate the process and read no environment variables or arguments; they return values, typed errors (`thiserror`) and events. Logging via `log`/`tracing` is allowed.
- Validation: syntax (unknown option, missing argument, number format) in the CLI; all rules about option combinations and values in the core, so that CLI and GUI check identically.
- Every layer is testable on its own (details NFR-14): protocol against `MockTransport` (byte stream snapshots), render with embedded test font (golden images), core with `MockTransport`, mock `lp` and test reporter without process start, CLI with `CliRunner`. Every use case of the core has tests that run without the CLI.
- **Enforcement in CI**:
  - Architecture test in the workspace that evaluates `cargo metadata` and allows only the permitted edges between project crates; furthermore `clap` only in the CLI, `nusb`/`bluer` only in transport, font/image crates only in render (or core for PNG output).
  - In the library crates: `#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]`, `#![warn(missing_docs)]`.
- New functions are implemented in the matching layer (e.g. barcode/QR in render, serial Bluetooth port in transport, further printer model in protocol); a change that violates a rule of this section needs an ADR.

### NFR-13 Protocol layer according to the official Brother reference
- The **normative source** for the protocol of PT-P710BT and PT-P750W (covered according to the title: PT-E550W/P750W/P710BT) is the Brother "Software Developer's Manual – Raster Command Reference PT-E550W/P750W/P710BT", **version 1.02**: <https://download.brother.com/welcome/docp100064/cv_pte550wp750wp710bt_eng_raster_102.pdf> (SHA-256 of the checked file: `71524839e6a99c24bfa241fe9bab7d31ef1dffef9f1e32e1dc2ad7a2d5e62709`).
  - The PDF is **not** checked into the repository (the terms of use prohibit redistribution). `docs/architecture.md` lists URL, version, checksum and retrieval date; with a new version of the reference, deviations are checked and documented.
- **Details from the reference, not from memory**: command bytes, parameter meanings, orders, limits and status fields MUST be verified in the reference; the C version, the label maker, other projects or memory do not count as evidence. Every command building block and every protocol test names the section of the reference in its `///` comment or test name (e.g. `Ref. 4 "ESC i z"`). Code reviews check these references.
- **Precedence**: for covered models, in case of contradiction the reference applies before the C version and the label maker. Every deviation of the previous specification from the reference is listed in chapter 13 (E13, E17–E27) and decided via ADR. Models without an available reference use the protocol according to device flags (FR-PRN-02, C behavior) and are listed as "not covered by a reference" in the `--list-supported` documentation and architecture (Q-41).
- **Commands to be modeled** (typed, no "magic" bytes outside of the command building blocks; bytes and sections in appendix F):
  - Initialization (once per job): invalidate (100 × `00`), initialize (`ESC @`).
  - Status query `ESC i S` (response fixed 32 bytes) and evaluation of all fields, status types, phases and notifications (ref. 4 "ESC i S").
  - Control codes per page in the order of the reference (ref. 2.1): raster mode `ESC i a 01`; automatic status notification `ESC i !` (PT-P710BT only); print information `ESC i z` (validity flags, media type, width, length, number of raster lines, starting/following page); various mode `ESC i M` (auto cut, mirroring); `ESC i A` (PT-P750W only); advanced mode `ESC i K` (half cut, no chain, special tape, high resolution, no buffer clearing); margin `ESC i d`; compression `M`.
  - Raster data: `G n1 n2 <data>` with k = n1 + n2·256; without compression 16 bytes per line (128 pins); with TIFF PackBits according to the rules of the reference (repetition negative, literal positive, each count − 1; if the result is > 16 bytes, as one literal of 17 bytes); `Z` (`5A`) for empty lines only in TIFF mode. Bit position: MSB first, pin assignment and margins per tape width according to ref. 2.3.5.
  - Page end: `0C` for every page except the last, `1A` for the last.
- **Flow according to the reference** (ref. 1, 5): check status before sending (media matches, no error); after sending a page, no commands (not even a status query) until the message "Printing completed"; evaluate error status during printing. The session flow control enforces this (e.g. via state machine or typestate), so that a command in the state "printing" does not compile or is a typed error.
- **Limits** from the reference are checked before sending and reported as typed errors: length 31…7086 dots at 180 dpi (heat shrink tube up to 3543), margin 14…900 dots, bytes per raster line ≤ 16, media width from the status must match the tape table. Message texts and exit codes: Q-40.
- **Model specifics** (ref. 3, 4): PT-P710BT does not support `ESC i A`, no half cut and only raster mode; PT-E550W/PT-P750W do not support `ESC i !`, the reference notes the same for `ESC i S` (Q-38). Unsupported commands are not sent for the model; an attempt is a programming error (test).
- **USB** (ref. appendix A): VID `0x04F9`, PID PT-E550W `0x2060`, PT-P750W `0x2062`, PT-P710BT `0x20AF`; one interface; endpoint 1 bulk IN (status), endpoint 2 bulk OUT (data), max. packet size 64 bytes. Implemented in the transport layer (E21).
- **Tests**: test vectors taken directly from the reference MUST exist as unit tests, at least:
  - Print information example (ref. 2.1: 24 mm tape, 180 dpi): `1B 69 7A 84 00 18 00 AA 02 00 00 00 00`.
  - PackBits example (ref. 4 "M"): 20 × `00`, 2 × `22`, `23 BA BF A2 22 2B` → `ED 00 FF 22 05 23 BA BF A2 22 2B`.
  - For every tape width from ref. 2.3.5, the position of the print area in the 16-byte raster line (left margin, print area, right margin).
  - Property test: PackBits encoding and decoding are lossless, result ≤ 17 bytes per line.
  - Complete byte sequence of a job with one and with several pages per reference model against the `MockTransport` (snapshot according to NFR-14), incl. waiting for "Printing completed".
- **Hardware verification**: before completing M3/M5, a checklist in `docs/` is worked through on the PT-P710BT (USB and Bluetooth) (tape widths, margins, chain/cut, status with open cover/missing tape); results are recorded there with date and firmware version.

### NFR-14 Testability: hardware only via the transport interface
**Principle**: printer hardware is accessed exclusively via the trait `Transport` (byte stream) and the trait `DeviceDiscovery` (USB enumeration). No other code uses `nusb`, `bluer` or device files directly (architecture test, NFR-12). Thus every test except the hardware tests (`#[ignore]`) runs without a printer, without root privileges and without a Bluetooth stack.

Further dependencies on the environment are injectable as well: time (`Clock`, for status polling and timeouts), fonts (`FontProvider`), process invocation for `lp`, image viewer and preview question, stdin/stdout/stderr of the CLI.

#### MockTransport
Implements `Transport` in the crate `pt-print-transport` behind the feature `testing` (activated only as `dev-dependency` of the upper layers, never in the release binary). It knows no Brother commands.
- **Recording**: all written bytes are stored in order, additionally the boundaries of the individual `write` calls (for tests of packet sizes, FR-USB-01/E21). Access: `written() -> &[u8]`, `writes() -> &[Vec<u8>]`, `take_written()`.
- **Providing responses** (prepared as a script):
  - Queue: responses are delivered by `read` in order.
  - Trigger: a response only becomes readable after a certain byte sequence has been written (e.g. status query), so that tests detect "response before request".
  - Chunking: a response can be delivered in parts (e.g. 32 bytes as 5 + 27 as with RFCOMM, FR-BT-01).
- **Injecting errors**: timeout when reading, connection loss, write error, incomplete write after n bytes, error when opening/closing; each as `TransportError`.
- **Time**: timeouts are simulated via a `MockClock`; tests never really wait (timeout tests according to FR-USB-03, FR-STS-02 run in milliseconds).
- **Strict**: reading without a prepared response is a timeout. `finish()` reports a test failure if prepared responses were not fetched or the transport was not closed.
- `MockDiscovery` provides prepared USB device lists (no device, P-Lite device, unsupported device, several devices) and opens `MockTransport` instances for them.

#### Status fixtures
The status format is protocol knowledge and is therefore located in the crate `pt-print-protocol` (feature `testing`):
- Builder for 32-byte status responses with fields according to appendix C/ref. 4 ("ESC i S"): model, media width/type, error bits, status type, phase, notification, tape/text color.
- Named fixtures, at least: ready (per tape width from appendix B/F), phase change "printing", "Printing completed", errors (every bit from FR-STS-01), cover open/closed, turned off, unknown status type, wrong identifier, 16-byte and other short responses.
- Recordings of real devices as hex files under `tests/fixtures/status/` with origin (model, firmware, transport, date). A test ensures that builder and recording match for the same state.
- Scenario helpers combine fixtures into flows, e.g. "printing one page" (status ready → phase printing → Printing completed → phase ready to receive) or "tape runs out during printing".

#### Golden images for rendering
- For every FR from chapters 3–8 (text, Markdown, layout modes once implemented, images, marks, composition) there is at least one golden image: 1-bit PNG under `tests/golden/render/<fr-id>-<case>.png`, generated from a job described in the test with fixed `print_width`, render dpi and embedded test font.
- Comparison **pixel-exact** against the own goldens (the font is in the repo, the rasterizer version is pinned via `Cargo.lock`). The ±1 px tolerance from NFR-01 applies only to comparisons with the C version.
- On deviation, the test writes the actual image and a difference image to `target/golden-diff/` and additionally prints both images as ASCII raster, so that the deviation is readable in the CI log.
- Update only deliberately (e.g. `cargo insta review` for binary `insta` snapshots or `UPDATE_GOLDEN=1`); changed goldens are reviewed visibly as images in the PR. Choose the tool according to NFR-11 (proposal: `insta` with binary snapshots, otherwise a small helper in the test crate).
- Golden images from the C version are not used (Q-12). The geometry according to NFR-01 (±1 px) is checked by unit tests of the layout formulas (FR-TXT-04, FR-TXT-05, chapters 6 and 7).

#### Snapshot tests for the protocol byte stream
- Every protocol and core use case that sends bytes is checked as a snapshot (`insta`) of the byte stream recorded by the `MockTransport`. At least per reference profile and per device flag combination from appendix A: `--info`, `--cut`, printing one page, `--copies 3`, `--chain`, `--auto-cut`, errors before and during printing.
- The snapshot is an **annotated hex dump**: one command per line with bytes, command name and reference section, e.g. `1B 69 61 01   ESC i a  switch to raster mode   (Ref. 4)`. Read status responses appear at their position marked with `<<`. The annotation is produced by a decoder in the protocol crate, which `--debug` also uses. Long raster data is not truncated.
- Snapshot changes are accepted with `cargo insta review` and justified in the PR (reference to FR, E number or reference section). In CI, `INSTA_UPDATE=no` is set; new or changed snapshots make the build fail.

#### Property tests for PackBits
With `proptest` (Rust counterpart to Python's `hypothesis`, incl. shrinking; the regression files under `proptest-regressions/` are checked in):
- Round trip: `decode(encode(x)) == x` for arbitrary byte sequences (empty, 1…16 bytes like a raster line, and longer up to 1024 bytes).
- Size: for 16-byte raster lines the result is at most 17 bytes (ref. 4 "M"); in general at most `n + ceil(n / 128)`.
- Well-formedness: every counter byte value is in the valid range (repetition 2…128, literal 1…128); the reserved value `0x80` is never produced.
- Compatibility: the C literal run (FR-PRN-01, E24) is read correctly by the decoder; the reference example from NFR-13 is additionally a fixed test case.
- Robustness: the decoder does not crash on arbitrary input, but returns an error for invalid data.

#### CLI tests with `CliRunner`
- The CLI is built as a function `run(args, env) -> ExitCode`; `main` only calls it with the real environment. `env` bundles all external effects: stdin, stdout, stderr, environment variables (`XDG_CONFIG_HOME`, `HOME` …), transport/discovery factory, clock, `lp` invocation, image viewer, file system base directory (incl. configuration directory).
- `CliRunner` (test helper in the CLI crate, analogous to Click's `CliRunner`) calls `run` in-process and returns exit code, stdout, stderr, the recorded bytes of the `MockTransport` and written files. Example: `CliRunner::new().usb(mock).invoke(["-t", "Hello"])`.
- This tests without hardware: all validations V1–V13, V21, V22 (with chapter 5 additionally V14–V20) with exact messages and exit codes, printing/`--info`/`--cut` via USB and Bluetooth with status fixtures, error and timeout paths, `-L` with mock `lp` (check arguments and temporary file), preview with simulated input (`y`, `n`, no terminal, no graphical environment, image viewer cannot be started), positional arguments mixed with print commands, configuration file (default location, `--config`, `--no-config`, precedence of the command line, `--no-<switch>`, all errors from FR-CFG-04).
- The release binary contains no test switches (no hidden options or environment variables for injecting a mock transport).
- A small number of end-to-end tests additionally starts the real binary with `assert_cmd`: `--help`, `--usage`, `--version`, `--list-supported`, a syntax error (exit 64), PNG output with `--force-tape-width`, `-L` with mock `lp` in the `PATH`.

#### Coverage
- Every FR ID has at least one test of one of the kinds above (NFR-02); an overview FR ID → tests is generated in CI from the test names and missing IDs make the build fail.

### NFR-15 Few runtime dependencies
Goal: the binary runs on a standard installation (Fedora 45 Workstation) without additional packages; only individual functions need services or programs that are required for them anyway.

- **Pure Rust preferred**: crates that link or compile C libraries (`-sys` crates, `cc` builds) are only allowed if there is no equivalent alternative in pure Rust; the justification is in `docs/dependencies.md` and an ADR. This also applies to transitive dependencies and to features: C dependencies via default features are avoided with `default-features = false` (e.g. `serialport` without `libudev`).
- **Allowlist Linux** (dynamically linked or loaded via `dlopen`; all preinstalled on Fedora 45 Workstation):

| Library | Reason | Kind |
|---|---|---|
| glibc (`libc`, `libm`) and `libgcc_s` | Rust standard library | linked |
| `libdbus-1` | Bluetooth via BlueZ (`bluer`) | allowed, but not linked: `bluer` with only feature `rfcomm` needs no D-Bus (checked with M5) |
| `libfontconfig` | Font search (`fontique`, FR-TXT-03) | via `dlopen`, not linked; if it is missing, FR-TXT-03 applies (warning, file paths only) |

- Not allowed at runtime, among others: `libusb` (USB via `nusb`), `libudev`, `libgd`, `libpng`/`zlib`, `freetype`, `harfbuzz`, `libgit2`, `oniguruma`, `openssl`.
- **External programs and services** only for the function that needs them, and with a clear message if they are missing: `lp` (CUPS, only `-L`), default viewer via `xdg-open` (only `-P`), BlueZ daemon (only `-B`). Printing via USB and PNG output need none of these.
- **Build**: SHOULD be possible without `-devel` packages (`bluer` with feature `rfcomm` needs no `dbus-devel`, checked with M5); the README lists the build dependencies (NFR-07).
- **Check in CI**: the release binary is checked with `readelf -d` (`NEEDED` entries) against the allowlist; an unlisted library makes the build fail. `cargo deny` additionally bans known `-sys` crates outside the allowlist (`bans.deny`, e.g. `libusb1-sys`, `libudev-sys`, `libgit2-sys`, `onig_sys`, `freetype-sys`).
- An extension of the allowlist needs an ADR. For Windows and macOS the same applies analogously: only system libraries of the platform (chapter 18).
- **Windows**: `pt-print.exe` MUST start on a standard installation of Windows 11 without the Visual C++ Redistributable; the C runtime is linked statically (Q-158, ADR 0020). CI and the release workflow check the DLL imports against an allowlist of DLLs that come with Windows (x86_64 and ARM64).

---

## 15. Barcodes and QR codes (QR codes M8.4, barcodes later)

Requirement from `pt-barcode-label`. FR-QR-01 and the QR part of NFR-BC-01 belong to M8.4 (Q-72); FR-BC-01 follows later and is challenged beforehand. Option names are proposals.

### FR-BC-01 Barcode as print command
- `--barcode <value>` (order-dependent like `-t`) creates a barcode segment.
- `--symbology <name>`: default `Code128`; at least Code128, Code39, EAN-13, EAN-8, UPC-A, ITF; invalid values for the symbology → error, exit 1.
- Text below the barcode (default on), can be turned off with `--barcode-no-text`.
- `--barcode-ratio <0..1>` (default 0.5): share of the tape width for the bars, the rest for the text.
- `--barcode-max-text`: shrink bars to `--min-bar-height-mm` (default 6.35 mm), text as large as possible, implies wrapping; not with `--barcode-ratio`.
- Wrapping of the barcode text at whitespace and after `- _ / . :`, line spacing 4 px.
- Warning if the bar height falls below 6.35 mm.
- With `-F`: two rotated barcodes at both ends of the label.
- `--max-len` and `--fixed-len` apply as with text.

### FR-QR-01 QR code as print command (M8.4)
- `-Q`/`--qrcode <value>` (print command, order-dependent like `-t`; Q-72) creates a QR segment. The value is encoded as UTF-8; the encoding mode (numeric, alphanumeric, byte) and the smallest fitting QR version are chosen by the library. No Markdown, no escapes.
- Size: module size `m = floor(print_width / (n + 2))` px (`print_width`: the space between the `--vmargin` margins, FR-OUT-06) with `n` modules per side (quiet zone 1 module at top and bottom; the tape edge does not count). The segment is centered across the tape; modules scaled by integers, without antialiasing. Quiet zone in the longitudinal direction: 4 modules to an adjacent print command (text, image, QR code, cut mark), 1 module at the start and end of the label and next to `-p` (the spacing is chosen explicitly there; Q-88). The segment is `(v + n + h) · m` px long (`v`, `h`: quiet zone front and back).
- `--qr-ecc L|M|Q|H` (global, default `M`, configuration key `qr-ecc`); other values → `invalid value for --qr-ecc: '<value>'`, exit 1. No effect without `--qrcode`.
- Empty value → `QR code content must not be empty`, exit 1.
- Content too long for the tape width (`m < 1`) → `QR code too large for the tape: <n> modules, <print_width> px`, rendering fails, exit 1.
- Content too long for any QR code (beyond version 40 with the chosen ECC) → `QR code content too long for --qr-ecc <ecc>`, rendering fails, exit 1 (Q-87).
- No `--qr-text` (Q-72): text is set as a separate print command before or after it (`-Q https://x.ch -t "x.ch"`).
- Quiet zone across the tape 1 module instead of the 4 modules of the QR standard (Q-72), so that the modules stay larger on narrow tapes; device test with a phone scanner on 2026-12-04 readable on 12 and 24 mm.
- Tests: golden images; generated codes are read back with a decoder (NFR-BC-01).

### NFR-BC-01 Libraries
`qrcode` (QR, M8.4; does not meet NFR-11, exception via ADR 0013, Q-86), later `barcoders` (1D barcodes); review according to NFR-11 and ADR before use. Tests: generated codes are read back with the decoder `rqrr` (only as dev dependency). The library is used only in `pt-print-render` (NFR-12).

---

## 16. Challenge catalog (open questions)

Initial list from the creation of this specification; extended during the challenge (NFR-09).

| ID | Chapter | Question | Status |
|---|---|---|---|
| Q-01 | 2 | `-C` is `--cut`; the label maker uses `-C` for the Bluetooth channel. Does the channel remain long form only? | answered: short option `-N` (FR-CLI-07) |
| Q-02 | 13 | Are the proposals on E1–E27 accepted as they are? Especially E1 (render dpi on 360 dpi printers changes the label size) and E17–E27 (protocol according to the Brother reference). | answered: all E1–E27 decided in chapter 13; device tests 2026-12-04 in `docs/device-tests.md` |
| Q-03 | 9, 13 | Which tape widths in px apply to the PT-P710BT (E13)? Who verifies on the device? | answered: tape table of the C version for all models (E13), device test 2026-12-04 on 12 and 24 mm |
| Q-04 | 9 | Which printers besides the PT-P710BT should be supported via Bluetooth? Is automatic model detection (device name `PT-P710BTxxxx`) desired? | answered: version 1 only PT-P710BT tested, other models with `--model` and warning (FR-BT-02); automatic model detection later (FR-EXT-01) |
| Q-05 | 8 | Should `-L` pass the image to `lp` rotated or unrotated (tape direction vs. paper)? Which test printers are there? | answered: rotated, start of label first (FR-LP-01) |
| Q-06 | 8 | How should the preview work without a graphical environment (SSH): error, ASCII preview in the terminal or output of a file path? | answered: error (FR-PRV-01) |
| Q-07 | 9 | Should waiting for "printing completed" also happen via USB (E12), e.g. for scripts with `--chain` and `-C`? | answered: reference models wait on all transports (E22); models without reference do not wait via USB (E12, FR-STS-02) |
| Q-08 | 2 | Must message texts remain exactly as in C (scripts may parse them) or may they be improved? | answered: may be improved; the specification is authoritative (NFR-01) |
| Q-09 | 14 | Which platforms are targeted: Linux only (x86_64, aarch64/Raspberry Pi)? macOS/Windows excluded? | answered: Linux first; Windows and macOS in a further phase (chapter 18). Architectures and minimum versions: Q-29, Q-30 (chapter 18) |
| Q-10 | 14 | Which MSRV and which distributions (Debian stable, Ubuntu LTS, Fedora) must be able to build? Packaging (deb/rpm) desired? | answered: version 1 for Fedora 45, MSRV = Rust version of Fedora 45; packaging not required, possibly later (FR-INS-04, NFR-03) |
| Q-11 | 3 | Ship fonts for tests in the repo: is the license of DejaVu ok? Default font still `DejaVuSans`? | answered: test font under an OSI-approved license according to NFR-11, no DejaVu in the repo (NFR-02). Choice of test font and default font: Q-45 |
| Q-12 | 14 | Tolerance for image comparisons: is ±1 px geometry sufficient, or should golden PNGs from the C version serve as reference? | answered: no; own golden images pixel-exact, geometry via tests of the layout formulas (NFR-14) |
| Q-13 | 5 | How do layout modes behave with several `-t`: is each segment `maxlen` long (as specified), or does `maxlen` apply to the whole label? | answered (owner, 2026-12-12): `--max-len` applies to every text block (segment) on its own; a limit for the whole label would be an option of its own later (M11.7) |
| Q-14 | 5 | Should `--patch-panel` from the label maker be adopted after all (possibly without short option)? | open |
| Q-15 | 5 | Should Markdown become combinable with `-W/-r/-R/-F` later (V20)? | answered (owner, 2026-12-12): V20 is kept only for `-W`; Markdown works with `-r`, `--rotate-repeat` and `-F` (the Markdown block is rendered as with `--max-len` and then rotated or copied; M11.10, M11.11), and with `--max-len`/`--fixed-len` (M11.7, M11.8); `-W` with Markdown (wrapping parsed sections: styles across line breaks, words across style changes, code and images as units, rules between the groups of wrapped lines) is a possible extension (FR-EXT-04) |
| Q-16 | 2 | Does the program name remain `ptouch-print` (conflict when installed in parallel with the C version)? | answered: `pt-print`, crates `pt-print-*` (NFR-12, FR-INS-01) |
| Q-17 | 11 | Should the help be translated as well (today only messages)? | rejected: currently no translation (chapter 11) |
| Q-18 | 14 | License: GPL-3.0 like ptouch-print; does this settle the adoption of ideas/code from the CC-BY-4.0 project (attribution)? | answered: GPL-3.0; no code is adopted from the label maker, mention in the credits (NFR-07). If code is adopted later, a license notice is placed in the file. Check the license of pil_autowrap before chapter 5 |
| Q-19 | 9 | Several printers connected at the same time: selection via option (e.g. `--usb-device <bus>:<dev>` or serial number)? | answered: version 1 takes the first device found (FR-USB-01); selection later (FR-EXT-02) |
| Q-20 | 2 | Is a configuration file for defaults (font, Bluetooth address, model) desired, e.g. `~/.config/ptouch-print/config.toml`? | answered: yes, `~/.config/pt-print/config.toml` (FR-CFG) |
| Q-21 | 14 | Are the thresholds in NFR-11 appropriate (6 months commit, 12 months release, 100 stars / 100 000 downloads)? | answered: thresholds remain; exceptions via ADR |
| Q-22 | 14 | Do the crates proposed in NFR-04 (in particular `fontconfig`, `bluer`, `opener`, `toml`, `comrak`) meet the criteria from NFR-11? Review in M1. | answered: reviewed on 2026-12-04, result in `docs/dependencies.md`; decisions on replacements and exceptions: Q-46 |
| Q-23 | 14 | Should the project documents under `docs/` remain in German, while README and code comments are in English? | answered, superseded by Q-47 |
| Q-24 | 17 | GUI toolkit: `egui`/`eframe` (recommendation), `iced` or Slint? Is Slint's own UI language (`.slint`) compatible with "Rust only"? | open |
| Q-25 | 17 | Separate program `pt-print-gui` or sub-option `pt-print --gui`? | open |
| Q-26 | 17 | Should labels be savable/loadable as a file (format, e.g. TOML with the jobs), and should the CLI read this file as well? | open |
| Q-27 | 17 | Distribution of the GUI: Flatpak, distribution packages or only `cargo install`? | open |
| Q-28 | 17 | Is X11 tested at all (e.g. only manually before releases) or only "best effort"? | open |
| Q-29 | 18 | Which target architectures: Linux x86_64/aarch64, Windows x86_64 (also ARM64?), macOS Apple Silicon (also Intel?) | answered: Linux x86_64/aarch64, Windows x86_64/ARM64, macOS Apple Silicon; no macOS Intel (chapter 18) |
| Q-30 | 18 | Minimum versions: Windows 10 or 11? macOS from which version? | answered: Windows 11, macOS 27.2 (chapter 18) |
| Q-31 | 18 | USB on Windows: document the WinUSB driver via Zadig, ship an own driver installer or go through the Brother printer driver/spooler? | answered: (c) no driver change, access via the Windows API; `unsafe` only there as a documented exception (FR-PLT-01, NFR-05, 2026-12-04); variant: Q-75 |
| Q-32 | 18 | Bluetooth on Windows/macOS: via the virtual serial port (COM port or `/dev/cu.*`) or native APIs? | answered: (a) virtual serial port with `--bt-port`; options that make no sense (`-B`, `-N`) are hidden on the platform (FR-PLT-02, chapter 18, 2026-12-04) |
| Q-33 | 18 | Replacement for `-L` on Windows (no `lp`): omit, Windows print dialog/spooler, or PNG only? | answered: (a) hidden on Windows, alternative `-w` (FR-PLT-04, 2026-12-04) |
| Q-34 | 18 | Should a font (e.g. DejaVu Sans) be embedded in the program so that results look the same on all platforms? | answered: Roboto and Roboto Mono embedded, only if not installed; no substitute for explicitly chosen fonts (FR-PLT-03, 2026-12-04) |
| Q-35 | 18 | Signing (Windows Authenticode, macOS notarization): needed, and who provides certificates/Apple developer account? | answered: M7 without signing (Windows ZIP/`cargo install`, macOS Homebrew from source/`cargo install`); signing and installers later with the GUI (FR-PLT-06, 2026-12-04) |
| Q-36 | 9, 13 | `--precut` and `--chain` with reference models (E19, E20): is `--precut` mapped to "Auto cut" (`ESC i M` bit 6), or is the option dropped there? Is chain printing controlled via `ESC i K` bit 3 and is the last page always ended with `1A`? How does the printer behave with `0C` at the end (check on the device)? | answered: `--precut` and `--chain` as C (E19, E20); consequences see E20 and `docs/device-tests.md` |
| Q-37 | 9, 13 | Which validity flags does `ESC i z` set (E18)? With `PI_KIND`/`PI_WIDTH` the printer reports an error on wrong media (ref. 4) – desired as protection, or only `PI_WIDTH \| PI_RECOVER` as in the reference example (`84`)? | answered: `84` (E18); error "wrong media" with instruction (FR-STS-01) |
| Q-38 | 9 | The reference notes that PT-E550W/PT-P750W do not support `ESC i S` (E23). Typo in the document or real restriction? How does `--info` then obtain tape width and status? (Check on the PT-P750W; currently no PT-P750W is available.) | answered: keep until verification (E23); PT-P750W counts as untested and will be picked up again as soon as a device is available |
| Q-39 | 9 | Margin (`ESC i d`, E25): which default (e.g. 14 dots = 2 mm, minimum according to the reference) and should it be configurable via option? How does it interact with `--pad` and `--chain`? | answered: default as C without margin command; option `--margin <mm>` 2–127 (FR-PRN-05, V21, V22) |
| Q-40 | 9 | Limits of the reference (E26, NFR-13): pad labels below 31 dots or error? Does this also apply to `--cut`? Message texts and exit codes for length and margin violations? | answered: as C (E26); no messages for length violations |
| Q-41 | 9, 14 | Should the respective official Brother references be obtained for further models (e.g. PT-P700, PT-P900 series, PT-D/PT-E) and integrated as in NFR-13? Which models have priority? | answered for version 1: only PT-P710BT and PT-P750W according to the reference; further models according to device flags (C behavior); obtaining further references later |
| Q-42 | 14 | Crate cut according to NFR-12: five crates (transport, protocol, render, core, CLI) or transport and protocol as modules of one crate with an enforced module boundary? Does `lp` belong in the core (output adapter, as specified) or as its own "transport"? | answered: five crates, `lp` as output adapter in the core (NFR-12) |
| Q-43 | 2, 5 | Configuration file: with chapter 5, should layout options (e.g. `max-font-size`, `cable-diameter-mm`) also be allowed as defaults? Are several profiles needed (e.g. `[profile.office]`, selection with `--profile`) for several printers? | answered: no profiles in version 1, later FR-EXT-03; the layout options are also configuration keys, added with M11.7–M11.11 (FR-CFG-02) |
| Q-44 | 2 | Positional arguments: should they later also recognize images (e.g. extension `.png`), as in the label maker, or remain pure text? | answered: yes, in a later version based on the extension `.png` (FR-CLI-01); version 1 text only |
| Q-45 | 3, 14 | Default font: does `DejaVuSans` remain (as C), or does a narrower font similar to Arial Nova become the default? Measurement 2026-12-04 (label length at the same tape width, Arial Nova = 100 %): DejaVu Sans 109 %, Liberation Sans 105 %, Noto Sans 103 %, Roboto 94 % (Apache-2.0, Fedora `google-roboto-fonts`), Noto Sans SemiCondensed 94 % (OFL-1.1, Fedora `google-noto-sans-fonts`), PT Sans 94 % (OFL-1.1, not in Fedora 45). Which font serves as test font (NFR-02)? | answered: `Roboto` as default and test font, `Roboto Mono` as code font (FR-CLI-02, FR-TXT-03, NFR-02) |
| Q-46 | 14 | Result of the crate review (`docs/dependencies.md`): replace `rusb` by `nusb`? Replace `ab_glyph`/`fontdue` (depend on `ttf-parser`, reported as unmaintained) by `swash`? Reject `directories` (archived) and `font-kit`, use `etcetera` and `fontconfig`? Allow `bluer` despite rare releases via ADR? | answered: `nusb`, `bluer` (exception via ADR), `etcetera`, `swash`, `fontique` for the font search (own style syntax, FR-TXT-03); duplicate `read-fonts` version via exception in `deny.toml` (NFR-04, `docs/dependencies.md`) |
| Q-47 | Header, 14 | Which documents are in German? | answered: only this specification (de-CH); all other documents in English, incl. file and directory names (`docs/architecture.md`, `docs/device-tests.md`, ADRs). Updated 2026-12-05: the specification has been translated to English as well (`docs/specification.md`, IDs `FR-…`/`NFR-…` instead of `FA-…`/`NFA-…`); all documents are in English |
| Q-48 | 4, 14 | Markdown with a library (`comrak`) or own parser? | answered: own parser without dependency (FR-MD-01, NFR-04, NFR-11); justification via ADR |
| Q-49 | 14 | Which runtime dependencies outside a standard installation are allowed? | answered: as few as possible; allowlist and check in CI according to NFR-15 |
| Q-50 | 2, 3 | V4 names as font file a value with `/` or the extension `.ttf`, `.otf`, `.pfb` (as the C version); FR-TXT-03 defines a file path as a value with `/` or the extension `.ttf`, `.otf`, `.ttc`. Which list applies (for both places)? | answered: `.ttf`, `.otf`, `.ttc` for both (V4, FR-TXT-03) |
| Q-51 | 2 | FR-CFG-04: a transport from the configuration file counts for the checks as if given on the command line. Does this also apply to V11 (`--force-tape-width` with `-U`, `-B` or `-L`)? Taken literally, nobody with `transport = "usb"` in the file can then use `--force-tape-width -w`. | answered: yes, V11 also applies to a transport from the configuration file |
| Q-52 | 3 | FR-OUT-02: exit code for `writing image '<file>' failed`? The C version ends with exit 0 despite the write error. | answered: exit 1 (message on stderr) |
| Q-53 | 2, 3 | `--force-tape-width` with 0 counts as "not set"; what applies to a negative value? The C version renders with a negative width. | answered: `pt-print: invalid value for --force-tape-width: '<n>'` on stderr, exit 1 |
| Q-54 | 3 | To which channel do the messages during rendering go? The C version writes all of them to stdout, including errors (`could not render text`, `failed to load image file`, `Font size N too large for L lines`). | answered: notices (`setting font size=`, `choosing font size=`, `ignoring setting font margin=`, `warning: font config not available`, `printing '<file>' requires X.X mm of tape`, with `--debug` `using font file '<path>'`) on stdout, errors on stderr with exit 1 |
| Q-55 | 9 | E22 requires reference models to wait for "Printing completed" after every page. With `--chain` the last page ends with `0C` (E20); according to device test C5 the job then stays open and the printer remains in the phase "printing". Should the program wait in this case (with the risk of the 30 s timeout and exit 2) or not? | answered: after a last page with `0C` there is no waiting, after all other pages there is; replaced by Q-118 (2) for reference models |
| Q-56 | 9 | FR-STS-01 evaluates only status type `02` as an error on the first status. What applies if the response is of type `00`, but error bits are set (byte 8/9)? The reference (ch. 1 (3)) requires sending only without errors; the C version prints anyway. | answered: printing and `--cut` abort with the error text according to FR-STS-01, exit 1; `--info` and `-w` show or ignore the error bits |
| Q-57 | 9 | FR-USB-01 names no message if the found device cannot be opened or the interface cannot be claimed (e.g. missing permissions). C: `libusb_open error :<reason>` or `interface claim error: <reason>`. | answered: `cannot open <Name>: <reason>` on stderr, exit 5 |
| Q-58 | 9 | PT-P750W has the flag `P7`: the C version reads a status response after `ESC i a 01` and discards it. The reference mentions no response to `ESC i a`. Does the discarding still apply in the reference profile? | answered: no discarding in the reference profile; a response of type `00` while waiting for "Printing completed" is skipped |
| Q-59 | 9, 10 | What does `--debug` print when printing? The C version prints individual notices (`enable PackBits mode`, `send print information command` …). | answered: every sent control sequence (without raster lines) and every read status response annotated as in the byte stream snapshots, with prefix `debug: ` on stdout; plus `max_pixels=…, offset=…` (E4) |
| Q-60 | 8, 9 | Are copies (`--copies`) cut? Device test U4 (PT-P710BT, 2026-12-04): two copies as two pages (`0C`, then `1A`) without `ESC i M` come out as one strip without a cut in between; cutting happens only after the last page. Device test C4 with `ESC i M 40` (auto cut) resulted in a cut between the pages. The C version sends `ESC i M 40` only with `--precut` (E19), so it does not cut between copies either. Variants: (a) as C, no cut between copies; (b) reference models always send `ESC i M 40` per page (cut after every copy, `--precut` remains without effect); (c) as (b), but only with `--copies` > 1 | answered: (c), reference models send `ESC i M 40` per page with `--copies` > 1, every copy is cut (FR-OUT-03); other models as C; replaced by Q-114 (2026-12-05) |
| Q-61 | 4 | Image in a text line (FR-MD-05): the image is scaled to `max_height` and stands with its bottom edge on the baseline. If the text of the line has descenders (`g`, `y`), the baseline lies above the bottom edge of the line by the descender; the image then protrudes above the line by this amount and is clipped for the top line (golden image `fr-md-05-image-in-text`: frame missing at the top). The C version behaves the same. Options: (a) leave as specified (C-compatible); (b) scale the image to the height above the baseline (`max_height − ofs`), bottom edge on the baseline; (c) scale the image to `max_height` and align it to the top edge of the line (bottom edge then on the descender). | answered: (b), FR-MD-05 (2026-12-04) |
| Q-62 | 4 | Autolink at the start of a line: FR-MD-01 step 3 inserts `\` before `<` at the start of a line (neutralize HTML block). Thus `<https://x.ch>` appears with angle brackets at the start of a line, but in the middle of the line as a URL without brackets (FR-MD-01 "Links … yield their text"). Options: (a) leave as specified; (b) neutralize `<` at the start of a line only if no autolink follows (inline HTML remains text anyway). | answered: (b), FR-MD-01 (2026-12-04) |
| Q-63 | 2, 9 | Default of the RFCOMM channel (`-N`, FR-CLI-07): the device test on the owner's PT-P710BT (2026-12-04) resulted in channel 2; on channel 1 the connection succeeds, but no status response arrives (B1). The label maker uses 1 as default. Options: (a) keep default 1, the hint from FR-BT-01 names `-N`; (b) default 2; (c) without `-N` first channel 1, if there is no status response automatically try channels 2…n; (d) determine the channel via SDP query (needs BlueZ via D-Bus, `bluer` feature `bluetoothd`, NFR-15). | answered: (a), default 1; the hint from FR-BT-01 names `-N` (2026-12-04); changed by the owner on 2026-12-05: default `auto`, the channel search of FR-BT-03 (M8.1) runs without `-N`; a channel number skips the search |
| Q-64 | 8 | Preview not confirmed (FR-PRV-01): message or only exit 1? | answered: `aborted` on stderr, exit 1 (2026-12-04) |
| Q-65 | 8 | What happens to the output of `lp` on success (`request id is …`)? | answered: pass through unchanged to stdout (FR-LP-01, 2026-12-04) |
| Q-66 | 8 | `--lp-options` cannot be split (open quote, backslash at the end, FR-LP-02): (a) error `pt-print: invalid value for --lp-options: '<value>'`, exit 1, like FR-CLI-10; in the configuration file `invalid value for 'lp-options'` (FR-CFG-04); (b) pass the string unsplit as one argument to `lp`. | answered: (a) (2026-12-04) |
| Q-67 | 9 | Name of the option for the automatic channel search (FR-BT-03, M8.1): (a) `--bt-auto-channel` without short option, key `bt-auto-channel` (boolean); (b) value `auto` for `-N` (`-N auto`, `bt-channel = "auto"`); (c) other name. | answered: (b) `-N auto`, `bt-channel = "auto"` (FR-BT-03, 2026-12-04) |
| Q-68 | 9 | Flow of the channel search (FR-BT-03): range 1–30 ascending with the `--timeout` per channel; abort immediately if the device is unreachable (exit 5); `--bt-auto-channel` with `-N` → error V24. Alternatives: first try the channel from `-N`/`bt-channel`, then the remaining ones; channel via SDP query (needs D-Bus, NFR-15, cf. Q-63 (d)). | answered: channels 1–30 each with `--timeout`, abort if the device is unreachable (FR-BT-03); the question about `-N` is dropped with Q-67 (b) (2026-12-04) |
| Q-69 | 4 | Scope of the simplified Markdown (FR-MD-08, M8.2): (a) kept are bold, italic, underlined, strikethrough, code, images, escapes and horizontal rule `---`; dropped are links, autolinks, entities and inline HTML rules (literal text); (b) as (a), additionally the horizontal rule (block element) is dropped; (c) as (a), links still yield their text. | answered: (a) (FR-MD-08, 2026-12-04) |
| Q-70 | 4 | Marker rules in the simplified Markdown (FR-MD-08): (a) still CommonMark flanking rules (`snake_case`, `C++ and C++` remain text, `5*3*2` sets `3` in italics), simplified implementation; (b) simple pairs: a marker opens only at the start of a word and closes only at the end of a word (simpler, deviates from CommonMark: `5*3*2` remains text). | answered: (b) simple word-boundary rule (FR-MD-08, 2026-12-04) |
| Q-71 | 2 | `--quiet` (FR-CLI-12, M8.3): are warnings without abort (untested model, `--margin` without effect, unknown alignment, font configuration) and the output of `lp` suppressed as well? What applies with `--debug`: (a) error V23; (b) `--debug` wins; (c) the last one wins? | answered: suppress warnings and `lp` output; with `--debug` error V23 (FR-CLI-12, 2026-12-04) |
| Q-72 | 15 | QR codes (FR-QR-01, M8.4): short option `-Q` (free) or long form only? `--qr-text` in M8.4 or text as separate print command? Adopt quiet zone of 1 module and default ECC `M` as is? | answered: `-Q`, no `--qr-text`, quiet zone 1 module, default `M` (FR-QR-01, 2026-12-04) |
| Q-73 | 2 | Image as positional argument (FR-CLI-01, M8.5): like `-I` (scaled down if taller than the tape) or like `-i` (unscaled, as previously assumed in Q-44; images that are too tall fail when printing)? | answered: like `-I` (FR-CLI-01, 2026-12-04) |
| Q-74 | 2, 18 | Help text header (FR-CLI-05) ends with `on Linux.`: from M7 on all platforms `…on Brother P-Touch printers.` or platform-dependent (`on Linux`, `on Windows`, `on macOS`)? | answered: without platform (FR-CLI-05, 2026-12-04) |
| Q-75 | 18 | Windows USB without driver change (FR-PLT-01, Q-31), variant: (a) directly via the device interface of the Windows printer driver (`usbprint.sys`, `GUID_DEVINTERFACE_USBPRINT`, `CreateFile`/`WriteFile`/`ReadFile`): bidirectional, status response and thus tape width, errors and end of printing as on Linux; whether the PT-P710BT delivers status responses this way is checked by a device test at the start of M7; (b) via the Windows spooler as RAW print job: no status response, thus no tape width (must be given via option), no error messages, no waiting for the end of printing, `--info` not possible. | answered: (a); (b) only as fallback if (a) fails in the device test at the start of M7 (FR-PLT-01, 2026-12-04); device test P1 (2026-12-20, Windows 11 x86_64): the PT-P710BT delivers status responses, (a) stays |
| Q-76 | 18 | Which test devices (Windows PC, Mac with PT-P710BT) are there for the device tests of M7? | answered: none; M7 is implemented without device test, Windows and macOS marked as untested in the README, checklist for later (chapter 18, 2026-12-04); since 2026-12-20 the owner has a Windows 11 PC (x86_64): USB tested, Bluetooth open; and a Mac (Apple Silicon, macOS 27.3): USB and Bluetooth tested |
| Q-77 | 18 | CI on Windows/macOS, release ZIP and Homebrew formula need a remote; the repository has none. | answered: GitHub repository follows; workflows and formula are written in M7 and run from the first push (NFR-PLT-01, FR-PLT-06, 2026-12-04) |
| Q-78 | 18 | How are the platform-dependent options (help, man page, V25) built and tested: platform as parameter or `cfg` per platform? | answered: platform as parameter, tests on Linux for all platforms; man pages `man/pt-print.1` and `man/macos/pt-print.1` (chapter 18, 2026-12-04) |
| Q-79 | 18 | Local Windows cross build on Fedora? | answered: yes, `x86_64-pc-windows-gnu` with `mingw64-gcc` (NFR-PLT-01, 2026-12-04) |
| Q-80 | 9 | FR-BT-03 with `--timeout 0` (infinite): on a wrong channel the connection succeeds, but no response ever arrives (device test B1); the search would hang on channel 1. (a) With `auto`, at least 1 s per channel applies, `--timeout 0` takes effect only after the search; (b) error (new rule V26) with `-N auto` and `--timeout 0`; (c) as specified (hangs). | answered: (a) at least 1 s per channel (FR-BT-03, 2026-12-04) |
| Q-81 | 9 | FR-BT-03: which connection errors lead to the next channel, which abort? Only "Host is down" → abort is specified. Proposal: only "Connection refused" (channel without service) → next channel; any other connection error (Host is down, No route to host, Permission denied, …) → abort immediately with FR-BT-01, exit 5. An invalid status response (byte 0 ≠ `0x80`, foreign service) counts as no response → next channel. | answered: as proposed (FR-BT-03, 2026-12-04) |
| Q-82 | 9 | FR-BT-03: message if no channel responds. Device test B10 shows that no response arrives on the correct channel during a print. (a) as specified `no status reply on any bluetooth channel (1-30)`; (b) with hint: `no status reply on any bluetooth channel (1-30): the printer may be busy or another program is connected to it`. | answered: (b) (FR-BT-03, 2026-12-04) |
| Q-83 | 4 | FR-MD-08: how are runs of identical marker characters read (`*`, `_`)? (a) A run is one marker: 1 = italic, 2 = bold, 3 = bold and italic; a marker pairs only with one of equal length (`***x***` bold+italic, `**a*` remains text, `***x** y*` remains text); longer runs are text; `~~` and `++` only exactly twice. (b) As CommonMark: runs are split when pairing (`**a*` → `*` + italic `a`, `***x** y*` → italic with bold `x`); more complex. | answered: (b) (FR-MD-08, 2026-12-05) |
| Q-84 | 4 | FR-MD-08: what counts as "punctuation" before an opener or after a closer in the word-boundary rule? (a) every character that is neither letter nor digit (Unicode) nor space, thus also `«`, `»`, `„`, `“`, `–` (`«**x**»` works); (b) only ASCII punctuation (`«**x**»` remains text). | answered: (a) (FR-MD-08, 2026-12-05) |
| Q-85 | 2 | FR-CLI-12: V23, like all combination checks, refers to the command line (FR-CFG-04). What applies if `quiet` or `debug` comes from the configuration file? (a) The command line wins: `-q` turns off a `debug = true` from the file and `--debug` a `quiet = true`; if both are `true` in the file → file error `'quiet' and 'debug' can't be used together` (FR-CFG-04, exit 1); (b) V23 also when one of the two values comes from the file. | answered: (a) (FR-CLI-12, 2026-12-04) |
| Q-86 | 15 | NFR-BC-01: `qrcode` does not meet NFR-11 (review 2026-12-04: releases 0.15.0 on 2026-11-19 and 0.14.1 on 2024-07-05, i.e. only 1 release in 24 months). (a) `fast_qr` 0.14 (MIT, releases 2026-09-01, 2025-06-13, 2025-04-19; 466 000 downloads; MSRV 1.59) as encoder, `rqrr` 0.11 (MIT/Apache-2.0 and ISC, releases 2026-09-02, 2026-01-27; 6 million downloads) as decoder for tests only instead of `rxing`; (b) `qrcode` with exception via ADR. | answered: (b) `qrcode` with exception (ADR 0013); decoder for tests `rqrr` (NFR-BC-01, 2026-12-04) |
| Q-87 | 15 | FR-QR-01: content too long for any QR code (beyond version 40 with the chosen ECC): (a) own message `QR code content too long for --qr-ecc <ecc>`, exit 1; (b) the same message as for a tape that is too narrow. | answered: (a) (FR-QR-01, 2026-12-04) |
| Q-88 | 15 | FR-QR-01: device test Q2 readable, but 1 module spacing to text, images or another QR code is too tight. How much spacing in the longitudinal direction? (a) 4 modules to neighbors, 1 module at the start/end of the label; (b) fixed 2 mm; (c) always 4 modules; (d) half the code height. | answered: (a); `-p` does not count as a neighbor (FR-QR-01, 2026-12-04) |
| Q-89 | 18 | FR-PLT-02: serial ports with the crate `serialport` instead of own code (ADR 0012)? Advantage: less own code, line settings and port list from the library; disadvantage: five duplicate crates on Windows and macOS. | answered: `serialport`, better in the long term (ADR 0014, 2026-12-04) |
| Q-90 | 18 | FR-PLT-02: should `pt-print` list the serial ports (`serialport::available_ports`), e.g. in the error message for `--bt-port` or as `--bt-port auto`? | answered: hint with port list on errors and `--list-ports`, no `--bt-port auto` (FR-PLT-02, FR-CLI-05, 2026-12-04) |
| Q-91 | 2 | FR-TXT-05: `-a` no longer applies globally, but from its position up to the next `-a` (owner's request). Which alignment does a block have if `-a` is between `-t` and its `-n`: (a) the one at the start of the block; (b) the last `-a` in the block; (c) error? What applies before the first `-a`: (a) configuration, otherwise `left`; (b) always `left`? | answered: (c) error V26; before the first `-a` configuration, otherwise `left` (FR-CLI-03, 2026-12-04) |
| Q-92 | 2, 8 | FR-CUT: `-C` also between print commands (`-t a -C -t b`), standalone as before (owner's request). What do `-w`, `-P`, `-L` produce: one image with cut mark, one file per section or error? What does `-C` mean at the start, at the end, doubled? Do `-M` and `--copies` apply per section or to the whole sequence? | answered: one file or one `lp` job per section, preview as one image with cut marks; `-C` cuts at its position (at the start like `--precut`, at the end also with `--chain`, doubled = single); `-M` per section, `--copies` repeats the whole sequence (FR-CUT, 2026-12-04) |
| Q-93 | 2 | FR-CUT: with `-C` between print commands (Q-92), V3 no longer fits: `-C` is an ordinary print command, the list of allowed options for the standalone cut seems arbitrary. Is V3 dropped? | answered: V3 is dropped; `-C` without print commands cuts immediately only when printing via USB or Bluetooth, not with `--info`, `-w` or `-L`; options without effect are ignored; V10 no longer applies to `--cut` (FR-CUT, 2026-12-04) |
| Q-94 | 2, 7, 9 | FR-CLI-13: `--pad` and `--margin` should know mm and px, default mm, mm with decimal places (owner's request). What applies to invalid values and which ranges? How many decimal places, which decimal separator (locale)? | answered: invalid → `invalid value`, ranges `--pad` 0.1–100 mm or 1–1000 px (V27), `--margin` 2–127 mm or 14–900 px (V21); up to 2 decimal places, `.` and `,` always, independent of the locale (same behavior in scripts); `-p` thus breaks compatibility with C (FR-MRK-02). The key `margin` of the configuration file was previously not applied and now applies as FR-CFG-03 (2026-12-04) |
| Q-95 | 7 | FR-INF-01: can `--info` show the battery charge level (owner's request)? The reference knows no charge level, only the error bit "Weak batteries" (byte 8, bit 3); the reserved bytes are fixed `00h`. Evaluating undocumented bytes contradicts the requirement to take protocol details only from the reference. | answered: no charge level; `--info` names the set error bits, e.g. `(weak batteries)`. Whether the printer already sets the bit on a status query is shown by device test I1 (FR-INF-01, 2026-12-04) |
| Q-96 | 2 | FR-CLI-02: leftovers from C without use in Rust: `strtol` for `--font-size`, `--font-margin`, `--copies`, `--timeout`, `--force-tape-width` (invalid → silently 0, `--copies 0` → 1 copy, `--timeout -1` → almost infinite, negative `--font-margin` enlarges the font), `-a` with unknown value only as a warning, typo `--force_tape_width` in V2. The configuration file already checks the same values strictly. | answered: strict numbers with the ranges of the configuration file, `-a` with unknown value is an error, V2 names `--force-tape-width`; the aliases `--fontsize`, `--fontmargin`, `--writepng` and the output formats remain (FR-CLI-02, 2026-12-04) |
| Q-97 | 7, 8 | FR-PRV-01, FR-INF-01: the preview should show the length in mm and px and point out the minimum length; `--info` should show the minimum length (owner's request). Which minimum length (ref. 2.3.4: print data 4.4 mm or 24.5 mm of tape, which the printer always feeds)? What without a known reference model? Total length or per section? | answered: 24.5 mm of tape minus both margins; only for models with reference, otherwise only the length; length and note per section; the lengths belong to the preview and remain with `--quiet` (FR-PRV-01, FR-INF-01, 2026-12-04) |
| Q-98 | 8, 9 | FR-PRN-02: the lengths and the note on the minimum length (Q-97) should also appear when printing (owner's request). Doubled with `--preview`? With `--quiet`? Also with `-L` and `-w`? | decided: before the first page, once for all copies; not doubled after the preview; `--quiet` suppresses them; only when printing via USB or Bluetooth (`-w` has its length output, `-L` knows no minimum length) (FR-PRN-02, 2026-12-05) |
| Q-99 | Appendix A | Should the candidates from the Brother references (PT-P900 `2083`, PT-P950NW `2086`, PT-P910BT `20c7`, PT-E510) go into the device table and thus into `--list-supported` and the udev rule? With which flags: (a) like the closest model of the C version (PT-P900Wc or PT-E560BT), untested; (b) only when an owner tests the model? The PT-E510 additionally needs its USB PID. Does Bluetooth apply to the PT-P910BT as to other models with `--model` and warning (FR-BT-02)? | answered: yes, (a): PT-P900, PT-P950NW, PT-P910BT with the flags of the PT-P900Wc in appendix A, untested; PT-P910BT via Bluetooth according to FR-BT-02; PT-E510 follows once the PID is known (appendix A, 2026-12-05) |
| Q-100 | 9, 14 | NFR-13: do the new references (PT-H500/P700/E500, PT-P900 family, PT-E310BT/E510/E560BT) become normative for their models like the Brother reference, with their own reference profile (differences among others: 200 bytes invalidate, `ESC i z` n9 = `02` for the last page, `ESC i !` default "do not notify", minimum length 24.7 mm or 27 mm, battery level in the status)? Or do these models stay with the protocol according to device flags, and the references serve as documentation only? No test device available. | answered: no; protocol according to device flags, references as documentation only (2026-12-05) |
| Q-101 | 9 | The reference PT-H500/P700/E500 gives `g` = `67` for "Raster graphics transfer", all other references and the C version `G` = `47`. Does `47` remain (as C, in use by PT-P700 owners), and is the deviation documented as a probable error of the reference? | answered: no change, `47` remains; the deviation is documented in `docs/brother-references.md` (2026-12-05) |
| Q-102 | 13 | The reference PT-E310BT/E510/E560BT explains the quirks of the flag `DM`: `1B 69 64 01 00 4D 00` is `ESC i d` (margin 1 dot, below the documented minimum of 14 dots) plus `4D 00` (no compression), n9 = `02` means "last page". Should this be added as new quirk E28 in chapter 13, and does the reference (Q-100) then apply to PT-E310BT/E560BT or still the C version? | answered: yes, E28; byte sequence still as C (Q-100) (2026-12-05) |
| Q-103 | 7, 8, appendix A | FR-INF-01, FR-PRV-01: the minimum tape length (24.5 mm) is hard-coded and applies only to reference models, but differs per printer (24.5 / 24.7 / 27 mm). Does it belong in the device table per device? Minimum length (a) as before only for PT-P710BT and PT-P750W or (b) for every model whose Brother reference gives a value (only as data, the protocol stays according to Q-100)? | answered: (b); minimum tape length per device in appendix A; margin for models without reference 14 dots, with `DM` 1 dot (E28) (FR-INF-01, FR-PRV-01, 2026-12-05) |
| Q-104 | 14 | NFR-03: MSRV fixed at the Rust version Fedora 45 had at its release, or following Fedora's Rust updates, or no MSRV? | answered: the MSRV follows the Rust version Fedora 45 ships as stable update (`scripts/deps.sh msrv`); dropping it would break the build with Fedora's Rust (FR-INS-04) (2026-12-05) |
| Q-105 | 4 | FR-MD-08: does the "rule of 3" of CommonMark (rules 9 and 10 of "Emphasis": a run that can both open and close pairs only if the sum of the original run lengths is not a multiple of 3, unless both are multiples of 3) also apply with the word-boundary rule? With Q-70 a run can only both open and close if punctuation stands on both sides (`"**"x**`). (a) No, pairing only by character as in FR-MD-08 (simpler); (b) yes, as CommonMark. | answered: (b) (FR-MD-08, 2026-12-05) |
| Q-106 | 2 | Since the specification was written, ptouch-print gained the options `--serial`, `--list-connected`, `--feed`, `--halfcut`, `--cut-every` and `--hires` (upstream 2026-09-22 to 2026-11-09). Does "the command line of ptouch-print is kept" (FR-CLI-01) also cover options added later? (a) accept all, unsupported ones with a warning; (b) only the implemented ones, with the C names; (c) own names where pt-print has its own concept, the C names as aliases | answered: (c), C names as aliases (owner, 2026-12-05); details per option in Q-107, Q-111 to Q-114 |
| Q-107 | 2, 9 | `--feed <dots>` (C) as alias of `--margin` (FR-PRN-05): C accepts 0–1000 dots for every model; pt-print 2–127 mm or 14–900 px (V21), only for reference models, otherwise warning. (a) `--feed <n>` ≡ `--margin <n>px` with the limits and checks of `--margin` (0 → V21 error, device test M3); (b) the C range 0–1000, but the pt-print model restriction; (c) as C, every model and every value. Also as configuration key `feed`, or only `margin`? | answered: (a), same limits and checks as `--margin` (owner, 2026-12-05); configuration key only `margin`, as aliases have no keys of their own (e.g. `--fontmargin`); implemented in FR-CLI-04, FR-PRN-05 (M9.2) |
| Q-108 | Appendix A | PT-2430PC (`202d`): ptouch-print sets `FLAG_HAS_PRECUT` (upstream 54e046f, tested by its owner on the device: `--precut` cuts between chained labels). Take over? The P-Lite variant `2031` stays unchanged | answered: yes, flag `PC` for `202d` (owner, 2026-12-05) |
| Q-109 | 12 | udev rule: ptouch-print additionally sets `GROUP="lp"` (upstream a137e1a), so that services (web interface, print server) in the group `lp` can print without root; `TAG+="uaccess"` only covers users at the console. Take over? | answered: yes, `GROUP="lp"` in the generated rule, explained in the README (owner, 2026-12-05) |
| Q-110 | 9, appendix A | The PT-E560BT stays busy about 2.2 s after a label, so the default `--timeout 1` fails for a job sent directly after another one (upstream 41c4af0). (a) Column `min_timeout` in appendix A (PT-E560BT: 10 s, others: default 1 s), used when `--timeout` is not given; an explicit `--timeout` and the configuration key `timeout` take precedence; (b) raise the global default | answered: (a) (owner, 2026-12-05) |
| Q-111 | 2, 7, 8, 9 | `--hires` (C: `ESC i K` bit 6, 2× resolution along the tape; the image is sent unchanged, so the label is half as long). Ref-P710 lists 180 × 360 dpi for the PT-P710BT, so it can be tested. Open: (1) own name (e.g. `--high-resolution`) with alias `--hires` (Q-106)? (2) Rendering: (a) as C, the image unchanged (half length); (b) render text, marks and mm lengths at 2× along the tape, so that the label keeps its length and only gets sharper; `-i` images (a) or scaled? (3) Models: only those with high resolution according to a reference (device flag), others error or warning? (4) `--margin`/`--pad` in mm: conversion along the tape with 360 dpi; limits of `--margin` double (Ref-E5: 28–1800)? (5) `-w`: PNG with 360 × 180 dpi as C, or a doubled image? Preview and lengths (FR-PRV-01, FR-INF-01)? (6) Ref-E5: high resolution only with laminated tape; check the media type from the status? (7) Combination with `-L` (error, as `--lp-dpi` has no second axis)? | answered (owner, 2026-12-05): (1) `--high-resolution` with alias `--hires`, configuration key `high-resolution`; (2) (b), the label keeps its length and gets sharper; (3) device flag for the models with high resolution according to a reference, other models: warning `--high-resolution is not supported for <name>, ignored` (as `--margin`); (4) lengths in mm keep their length, px count in the resolution along the tape, the limits of `--margin` in px double; (5) `-w` writes the image twice as long with 360 × 180 dpi (along × across) in the PNG, the preview shows it at the right length, the lengths (FR-PRV-01, FR-INF-01) in mm stay; (6) check the media type where the model's reference restricts high resolution (Ref-E5: laminated tape only; Ref-P710 does not restrict it); device test H1/H2 (2026-12-05, PT-P710BT): 180 × 360 dpi works, the block of 200 raster lines is as long as 100 at normal resolution, details are finer; `ESC i d` counts dots at 360 dpi along the tape (margins about half with the same value, Ref-P710 does not say so); (7) error V10 with `-L` (`Option --high-resolution can't be used with --lp`); (8) see Q-122; implemented as FR-PRN-07 (M9.8) |
| Q-112 | 2, 9, 19 | FR-EXT-02 is implemented now, following ptouch-print `--serial <serial>` / `--list-connected` (upstream 7fa1e1a). Open: (1) names: own (e.g. `--usb-serial`) with aliases, or the C names? (2) Output of `--list-connected` (C: `<name>\tserial <s>\t(USB bus <b>, device <d>)` plus ` - unsupported` or ` - in P-Lite mode, unsupported`; exit 0 with printers, 5 without)? (3) Serial check before the P-Lite and "unsupported" checks, as C, so that another printer in the wrong mode does not end the search? (4) Messages: `<name> found on USB bus <b>, device <d>, serial <s>`; not found: `No P-Touch printer with serial <s> found`, exit 5? (5) Combination with `-B`, `-L`, `-w` (error as V-check or ignored)? (6) Configuration key `serial`? (7) Windows (`usbprint`) and macOS: is the serial number available there? | answered (owner, 2026-12-05): (1) own names with the C names as aliases, the names themselves open (proposal: `--usb-serial` with alias `--serial`; `--list-usb` with alias `--list-connected`); (2)–(4) as C; (5) error as new V-check; (6) configuration key; (7) check before the implementation, options hidden on platforms without serial numbers (as `-B`, FR-PLT-02); names: `--usb-serial` with alias `--serial`, `--list-connected` stays (fits `--list-supported`, `--list-ports`) (owner, 2026-12-05); (7) checked 2026-12-05: available on all platforms (nusb 0.2.9 `DeviceInfo::serial_number` from sysfs and IOKit, Windows from the device interface path), so the options are visible everywhere; (4) the found line always names the serial number, and with `--usb-serial` every checked printer gets it (owner, 2026-12-05). Implemented as FR-EXT-02 (M9.7) |
| Q-113 | 2, 9 | `--halfcut` and `--cut-every` are implemented as in C (owner, 2026-12-05). C sends `--halfcut` as `ESC i K` with bit 2 plus the chain bit to every model and thereby replaces the chain command of `FLAG_D460BT_MAGIC`; according to the references only the PT-P900 and PT-E310BT/E510/E560BT families have a half cutter, the PT-P710BT does not (ref. 3). (a) As C: send to every model, the printer ignores it; (b) only models with a half cutter (device flag), otherwise warning `--halfcut is not supported for <name>, ignored` (as `--margin`); (c) as (b), but error. Does `--halfcut` change anything for `-C` (half cut instead of full cut between sections)? | answered: (b), device flag for models with a half cutter, otherwise warning (owner, 2026-12-05); `--halfcut` also applies between the sections of `-C` (owner, 2026-12-05); implemented as FR-PRN-09 (M9.6), the device flag `HC` according to the references: besides the PT-P900 and E families also the PT-P750W (ref. 4 "ESC i K": bit 2 "not used in PT-P710BT"); like the other new switches with configuration key `halfcut`, `--no-halfcut` and V10 with `-L` |
| Q-114 | 2, 8, 9 | `--copies` should no longer cut every copy (owner, 2026-12-05; replaces Q-60 (c)): cut only after the last copy, as C (E19). Instead `--cut-every <n>` (1–99, as C) cuts after every n labels, implemented like `-C` (pages with auto cut, Q-92). Open: (1) do labels count as copies, or as sections × copies when `-C` is used? (2) A remainder smaller than n is cut at the end (unless `--chain`)? (3) `--cut-every` without `--copies` > 1: error, warning or ignored? (4) `-w`, `-P`, `-L`: what do they show or pass on (cut marks in the preview, `lp -n`)? (5) Models without a reference profile: C sends `ESC i M 40` plus `ESC i A n`; take over unchanged? (6) Configuration key `cut-every`? | answered (owner, 2026-12-05): (1) labels count as copies; default `--cut-every 1`, i.e. every copy is cut as before (Q-60 (c)), `--cut-every n` keeps n copies together; (2) a remainder smaller than n is cut at the end, with `--chain` not; (3) without effect (`--copies` ≤ n) it is ignored without a message; (4) `-w` ignores it, `-P` shows the label as before plus a note with the strips (e.g. `3 strips of 2 labels`), with `-L` error V10 (`Option --cut-every can't be used with --lp`); (5) models without a reference profile and without `ESC i A` as the PT-P710BT (Q-121 (a)): one job per strip, copies ended with `0C`, the strip with `1A`; (6) configuration key `cut-every` (FR-CFG-02); range 0–99 on the command line and in the file, `0` = never cut between copies: all copies form one strip, cut at the end (with `--chain` not); on models with `ESC i A` no `ESC i A 00` is sent, the strip is built as in (5); details Q-123; implemented as FR-OUT-05 (M9.4) |
| Q-115 | 9 | Ref. 3 says the PT-P710BT does not support `ESC i A` (cut each n labels). Device tests A1/A2 (`docs/device-tests.md`) check whether it works anyway and whether auto cut can be switched per page. If A1 works, `--cut-every` uses `ESC i A` on the PT-P710BT (deviation from the reference, as quirk E29); otherwise they switch auto cut per page (A2) as before (owner, 2026-12-05). Owner's idea: with `ESC i A` the standalone `-C` would not need to print an empty raster line (FR-CUT). According to ref. 4 "ESC i A" ("the number of pages printed before automatically cutting", valid only with auto cut) it is not a command but a setting of the pages that follow: the printer cuts only at the end of a printed page (`0C`/`1A`), and the reference has no "cut now" command. The standalone `-C` therefore still needs a page; its empty raster line prints nothing, and the about 25 mm of blank tape are the printer's minimum feed (device test L3, Q-40). `-C` between print commands already cuts after every section with auto cut (Q-92). Proposal: `ESC i A` only for `--cut-every` (Q-114), `-C` unchanged. | answered: `-C` stays unchanged (owner, 2026-12-05). Device tests 2026-12-05: A1 four cut labels, `ESC i A` is ignored by the PT-P710BT (as ref. 3); A2 (auto cut switched per page) fails, the printer printed six captions with large white gaps and kept feeding tape until aborted. Neither works on the PT-P710BT; how `--cut-every` cuts there: Q-121 |
| Q-116 | 11 | The table "Comparison with related projects" in the README shows the state of ptouch-print before the new options (Q-106). Update the ptouch-print column now (`--serial`, `--feed`, `--halfcut`, `--cut-every`, `--hires`, udev group `lp`), independently of the implementation in pt-print? | answered: yes (owner, 2026-12-05) |
| Q-117 | 2, 7, 8, 9 | Mirror printing (Ref. 4 "ESC i M" bit 7), e.g. for clear tape stuck on the inside of a window or cabinet door so that it reads correctly from the outside. Neither pt-print nor ptouch-print support it. Open: (1) take it over? (2) Implementation: (a) the rendering layer mirrors the composed image along the tape, so it works with `-w`, `-L`, `-P` and every model, and the byte sequence stays unchanged; (b) the printer bit `ESC i M` bit 7, only for reference models (others: warning as with `--margin`), `-w` and `-P` show the image unmirrored or mirror it themselves. Proposal (a). (3) Name `--mirror`, configuration key `mirror` and `--no-mirror` (FR-CFG-03)? (4) With `-C` (Q-92) every section is mirrored on its own, the order of the sections stays? Device test X1 (`docs/device-tests.md`) is only needed for (b) | answered (owner, 2026-12-05): (1) yes; (2) (a), the rendering layer mirrors the image, device test X1 not needed; (3) `--mirror`, configuration key `mirror`, `--no-mirror`; (4) yes, every section mirrored on its own, the order stays; implemented as FR-OUT-04 (M9.3) |
| Q-118 | 9, 13 | E20 again: `--chain` on reference models according to the reference, `ESC i K` bit 3 = 0 (chain printing) and the last page ends with `1A`, instead of `0C` as C. Device tests 2026-12-04: C3 (`ESC i K 00`, `1A`) stays in the printer and comes out with the next label, cleanly cut, and saves about 25 mm per label; C5 (`0C`) first gives a blank cut piece of about 25 mm, leaves the job open (Q-55: no waiting), and the label comes out with a longer trailing margin and a cut that can go through the text. Open: (1) correct E20 for reference models: with `--chain` `ESC i K 00`, otherwise `ESC i K 08`, the last page always `1A`? (2) After `1A` the printer reports "printing completed" (C3): wait as after every other page (E22), so Q-55 no longer applies? (3) `-C` at the end and `--copies` unchanged (Q-92)? (4) Models without reference stay as C (`0C`, chain command of `DM`)? (5) `--high-resolution` sends `ESC i K` and so always sets bit 3: until this question is answered, FR-PRN-07 sends `ESC i K 40` with `--chain` (as C) and ends with `0C` (E20); does M9.9 change it with (1)? Device test K1 checks two chained labels in a row; K1 done (2026-12-13, `docs/device-tests.md`): C3, C3, C2 give three separately cut labels of about 27 mm (text about 21 mm, about 3 mm margin before and after), no blank pieces, every job reports "printing completed" and returns to "receiving". Correction (2026-12-19): C5 is not today's behaviour, it sends `ESC i K 08` (no chain), `pt-print --chain` sends no `ESC i K`. Device tests S1–S4 (2026-12-19) of `pt-print --chain --auto-cut`: (1) S1 is as clean as K1; without `--auto-cut` the labels stay connected (C6); (3) `--copies` (S3) and (5) `--high-resolution` (S4) as expected; (2) S2 fails: without a pause the next command gets no status reply (USB and Bluetooth), because `--chain` returns before the label is printed (Q-55, against E22). Device test C6: "printing completed" arrives after `0C` (0.5 s and 1.5 s after sending), followed by the phase change to "receiving", so waiting as after every other page works without a timeout | answered (owner, 2026-12-19): (1) the bytes of `--chain` stay as today (`0C`, no `ESC i K`; E20; comparison of both variants in ADR 0018); (2) reference models wait for "printing completed" after the last page with `--chain` too (FR-STS-02, E22; replaces Q-55); (3) `-C` at the end and `--copies` unchanged; (4) models without reference stay as C; (5) `--high-resolution` with `--chain` unchanged (`ESC i K 40`, `0C`) |
| Q-119 | 9, 13, 14 | E24 again: real TIFF PackBits compression and `Z` (`5A`) for empty raster lines (Ref. 4 "M", "G", "Z") for reference models; today every line is one literal run of 17 bytes. The encoder exists (`packbits::encode`, property tests, NFR-14). Size: the test label P1/P2 (12 mm, 465 raster lines) has 9069 bytes uncompressed and 3115 bytes compressed; the gain is largest with Bluetooth (RFCOMM), narrow tapes and white areas. Risk (Ref. 5, appendix F "Flow"): with compressed data the printer starts only after the whole page has arrived (buffered printing) instead of during reception (concurrent printing), so long labels may start later; the reference gives no buffer size. Open: (1) take it over for reference models? (2) For all transports or only Bluetooth? (3) Models with flag `PB` keep the literal run of the C version (E24)? (4) Decide after measuring: device tests P1/P2 over USB; over Bluetooth only with a pt-print prototype (prints need the owner's approval) | answered (owner, 2026-12-05), implemented as FR-PRN-08 (M9.5); device tests P1/P2 (2026-12-05, USB, 24 mm): both look the same, no error; 9069 vs 2515 bytes, both sent in under 0.05 s; "printing completed" after 9.27 s (P1) and 9.77 s (P2). Over USB no gain; a gain is only possible over Bluetooth, where the transfer is slower. Answered (owner, 2026-12-05): opt-in, option `--compress` with configuration key `compress` and `--no-compress` (FR-CFG-03), default off; for reference models on every transport; models without a reference profile: warning `--compress is not supported for <name>, ignored` (as `--margin`), models with flag `PB` keep the literal run of the C version (E24); without effect with `-w` and `-P`, error V10 with `-L`. |
| Q-120 | 8, 9, 13 | Maximum length (Ref. 2.3.4): TZe tape 7086 dots (1000 mm) at 180 dpi, heat shrink tube 3543 dots (500 mm), high resolution 14172 dots. NFR-13 requires checking the limits before sending, but pt-print does not check the maximum length (E26 only decides the minimum length): a longer label is sent as it is, and what the printer does then is unknown (a device test would use more than 1 m of tape). Open: (1) error before anything is sent, e.g. `label is too long (<l> mm), the maximum for <name> is 1000 mm`, exit 1 (chapter 10), or only a warning? (2) Per page, i.e. per section (Q-92), independent of `--copies`? (3) Only reference models, or a column `max_length` in appendix A for every model whose reference gives a value (as the minimum length, Q-103 (b))? (4) Heat shrink tube (media type `11`/`17` from the status): 500 mm? (5) `-w`, `-L`, `-P`: no check, but a note with the lengths (FR-PRV-01)? | answered (owner, 2026-12-05): (1) error before anything is sent, exit 1; (2) per page (section), independent of `--copies`; (3) one general check for every model, no column: 1000 mm (7086 dots at 180 dpi, ref. 2.3.4), with high resolution the same 1000 mm; (4) heat shrink tube (media type `11`/`17` from the status): 500 mm; (5) `-w`, `-L`, `-P`: no error, a note with the lengths; implemented as FR-PRN-06 (M9.1) |
| Q-121 | 8, 9 | `--cut-every <n>` on the PT-P710BT: `ESC i A` is ignored and switching auto cut per page fails (Q-115, device tests A1, A2). Device test U4 (before Q-60 (c)) showed that pages without `ESC i M` in one job (`0C` … `1A`) come out as one strip, cut only after the last page. (a) One job per strip: n pages without `ESC i M`, `0C` between them, `1A` at the end; the next strip as a new job (needs a device test with n ≥ 2 and two strips); (b) `--cut-every` is not supported on the PT-P710BT: warning `--cut-every is not supported for <name>, ignored` (as `--margin`), every copy cut as today; (c) error. For models whose reference has `ESC i A` (PT-P900, PT-E310BT/E510/E560BT families) `ESC i A` as C (Q-113)? | answered: (a), device test A3 (2026-12-05): two jobs gave two strips of two labels each, cut only at the end of each job; `ESC i A n` as C for the models whose Brother reference has it (PT-P900, PT-P900Wc, PT-P950NW, PT-P910BT, PT-E310BT, PT-E560BT; device flag) (owner, 2026-12-05); implemented as FR-OUT-05 with flag `CA` (M9.4) |
| Q-122 | 9 | Q-111 (8): in high resolution `ESC i d` counts dots at 360 dpi along the tape (device test H2: 14 dots gave about half the margin of H1). Without `--margin` pt-print sends no `ESC i d` (FR-PRN-05), so the printer default applies; whether that default is 14 dots at 360 dpi (1 mm) in high resolution is unknown. (a) With `--high-resolution` always send `ESC i d` with twice the default (28 dots), so that the margin stays 2 mm; with `--margin` the value converted at 360 dpi (FR-CLI-13); (b) send nothing without `--margin` and accept the printer default; (c) decide after a device test H3 (H2 without `ESC i d`). Also: the minimum tape length and the minimum margin (V21, 2 mm) in high resolution: same in mm, twice in dots? | answered: (b), without `--margin` no `ESC i d`, the printer default applies (owner, 2026-12-05); with `--margin` the value in dots at 360 dpi along the tape; minimum tape length and minimum margin stay the same in mm and count twice in dots (Q-111 (4)) |
| Q-123 | 8, 9 | M9.4 (FR-OUT-05): Q-114 and Q-121 leave open: (1) default `--cut-every 1` on models without reference and without `ESC i A`, which do not cut between copies today (as C): (a) cut every copy on all models; (b) keep C until `--cut-every` is given. (2) `--precut` (or `-C` at the start) with strips of several copies: auto cut in the first page cuts the strip after the first copy, switching per page fails (A2): (a) a separate cut first (as standalone `-C`, about 25 mm of tape); (b) warning, ignored; (c) error. (3) With `-C` sections: (a) `-C` always cuts, `--cut-every` only decides between copies; (b) `-C` decides alone, `--cut-every` is ignored | answered (owner, 2026-12-05): (1) (a); (2) (a) a separate cut first (changed by the owner on 2026-12-05, first (b) warning, ignored); (3) (b); implemented as FR-OUT-05 (M9.4) |
| Q-124 | 2, 11, 18 | Option names (owner, 2026-12-06): `--bluetooth-address` becomes `--bt-address`; `--bt-port` gets `-B`; `--list-connected` becomes `--list-connected-usb` with alias `--list-connected`; `--precut` becomes `--auto-cut` with `-A` and alias `--precut`; `--chain` gets `-8`; `--high-resolution` gets `-H`; the README lists the options of all platforms and names the platforms of platform-specific options. Open: (1) `-B` on Windows and macOS; (2) old names `--bluetooth-address` and configuration keys `bluetooth-address`, `precut`; (3) `--no-precut`; (4) format of the README overview | answered: (1) `-B` is `--bt-address` on Linux and `--bt-port` on Windows and macOS (FR-CLI-01, chapter 18); (2) no aliases, the keys are `bt-address` and `auto-cut`, the old keys are unknown keys (FR-CFG-02); (3) `--no-auto-cut` without alias (FR-CLI-11; the alias `--no-precut` was removed again by the owner on 2026-12-06); (4) one Markdown table per group, generated (NFR-07), 2026-12-06 |
| Q-125 | 11, 12, 14, 17 | Packaging for Linux (follows Q-10, FR-INS-04, NFR-07, NFR-15): a package installs the binary, the man page `man/pt-print.1` and the udev rule `udev/20-usb-pt-print-permissions.rules` (the main reason for a package; without one the user copies the rule by hand) and recommends BlueZ (`-B`) and CUPS (`-L`). Options: (a) release tarball (binary, possibly static with musl; man page, udev rule, licenses, SBOM, `SHA256SUMS`) built by `release.yml`, also the source for `cargo binstall` (binary only); (b) RPM in a COPR repository (`cargo-generate-rpm` or a spec file with vendored crates) for Fedora 45; (c) official Fedora package (`rust2rpm`; every crate dependency must be packaged in Fedora, package review and maintenance); (d) `.deb` with `cargo-deb` as release artifact, possibly an APT repository or PPA; (e) AUR `PKGBUILD`, nixpkgs (left to the community?); (f) Flatpak, Snap, AppImage: poorly suited to the CLI (the udev rule still has to go on the host, RFCOMM sockets and `lp` need sandbox exceptions), Flatpak only for the GUI (Q-27). Proposal: (a), then (b), then (d). Open: which options, from which version/milestone, and aarch64 in addition to x86_64? | answered (owner, 2026-12-06): (a), (b) and (d), each for x86_64 and aarch64 (FR-INS-05, M10); the README gets a chapter Installation for the variants without building, the former chapter Installation becomes Building and is linked from it (NFR-07) |
| Q-126 | 3, 9 | FR-TXT-03/FR-TXT-04, NFR-01: text is printed thinner than with the C version (owner, 2026-12-12: labels printed earlier with `ptouch-print` in Arial Nova 8 cannot be reproduced; photo comparison confirms the C label is visibly heavier). Cause (experiment 2026-12-12, libgd 2.3.3 `gdft.c`, FreeType 2.14): libgd loads glyphs with `FT_LOAD_DEFAULT` (normal hinting: TrueType interpreter v40, outlines snapped vertically only), renders them in **grayscale** at integer glyph origins, rounds the coverage to 8 levels and sets a dot from level 4 (coverage ≥ about 112/255 = 44 %); `pt-print` renders unhinted with `swash` (its hinting is fixed to smooth mode, `hint(true)` changes nothing visible) and sets a dot from 50 % (`COVERAGE_THRESHOLD = 128`, NFR-05). Dots for Arial Nova 8, both lines: libgd 1699, FreeType monochrome renderer 1612, `pt-print` 1462. A throwaway prototype with `skrifa` 0.44 (normal hinting, already in the build through `swash`) and `zeno` 0.3 (coverage, threshold 112, integer glyph origins) gives the same glyph shapes as libgd (1030 vs 1036 dots for the e-mail line); only the width of spaces still differs. `skrifa` `Target::Mono` gives the same outlines as FreeType `FT_LOAD_TARGET_MONO`, but that is not what libgd uses. Open: (1) should text match the C version by default (NFR-01) or stay as it is; (2) how: (a) normal hinting with `skrifa` + coverage threshold 44 % + integer glyph origins (replaces the `swash` glyph rendering in `pt-print-render`), (b) FreeType (native library, NFR-15), (c) only a lower fixed threshold without hinting, (d) a new option for the stroke weight (name, value range, config file key, also for Markdown and `--code-font`?); (3) `--high-resolution` (FR-PRN-07): `pt-print` scales outlines by 2 along the tape before rasterization; with (a) hinting acts vertically only (across the tape, 180 dpi), so this stays compatible; in the prototype the hires text is slightly lighter (2979/2 vs 1581 dots), is the threshold adjusted for it? `ptouch-print --hires` does not adapt text (rendered at 180 × 180 dpi, label half as long); (4) golden images change with (1)/(2), verify with a device test on the PT-P710BT. | answered (owner, 2026-12-12): (1) yes, text matches the C version by default; (2) (a) rendering with `skrifa` (normal hinting, coverage threshold) plus (d) a new option `--text-threshold <1–100>` (percent of coverage from which a dot is black, smaller = heavier), default 44 (libgd), configuration key `text-threshold`, for all text including Markdown and `--code-font`; images (`-i`) keep their own threshold; (3) with `--high-resolution` the threshold is lowered automatically so that text keeps about the same weight (prototype: 40 % instead of 44 %, i.e. 102/255, gives 3213 vs target 3162 dots), the exact rule is set after a device test on the PT-P710BT; (4) golden images are regenerated. (5) glyph positions along the line: shaped by `swash` (kerning, unrounded advances), only the origin of each glyph is rounded to a whole dot (line length as today, at most ±1 dot); not the rounded hinted advances of libgd (prototype, Arial Nova 8: 1.5–3 % shorter, e.g. 210 vs 213 px for the e-mail line).; specified as FR-TXT-06 (M9.10), device tests T1, T2. Owner, 2026-12-12: only the default depends on the resolution (44, high resolution 40), a value of the user applies unchanged. |
| Q-127 | 3, 8 | FR-TXT-05, FR-OUT-01: every text block is centered vertically on its own by the height of its inked pixels, so text blocks next to each other in one label have different baselines. Measurement 2026-12-12 (`-w`, Roboto, 76 px, `-t HHH -t aaa -t ggg`, the same in `ptouch-print`): baselines at y ≈ 63, 57 and 51. The same happens between labels of a series (a single line `HHH` has its baseline at y = 63, `aaa` at y = 57, at the same font size 29). Open: (1) is this a bug to fix (deviation from the C version, NFR-01) or kept for compatibility; (2) if fixed: a common baseline for all text blocks of a label (e.g. from the font metrics, see Q-128 (2)), or only for blocks with the same number of lines and the same font size; (3) does it also apply to Markdown blocks (FR-MD-06) and to the layout modes (chapter 5); (4) golden images that change. | answered (owner, 2026-12-12): (1) no rule of its own and no change without options (C-compatible): stable baselines come from `--vbox` (Q-128): with `--vbox measure`, `font` or `cap` blocks with the same font size, number of lines and vertical options stand on the same baseline by themselves, also across the labels of a series; (2) settled by (1), a common baseline across blocks with different sizes is not intended; (3) `--vbox` applies to text, Markdown and the layout modes of chapter 5; (4) no golden images change, since the default stays `ink`. Implemented with M11.3. |
| Q-128 | 3, 4, 5 | FR-TXT-04, FR-TXT-05, FR-MD-06, FR-LAY-05: vertical placement of text lines; today (C-compatible) the font size is found with a measuring text, but each line is placed by the inked height of the actual text (`max_height`): every line gets a strip `print_width / lines`, the box of `max_height` sits in it shifted by `(unused / lines) / 2` (margin = half a gap), the baseline lies at the bottom of the box, raised by the line's own descender. Measurements 2026-12-12 (`-w`, Roboto, 76 px; `pt-print` and `ptouch-print` agree within 1 px): `HHH` single line 12 px white above and below, `aaa` 18 px; `HHH`/`ggg` baselines not equidistant (the line with descenders is raised); `ÄÉ`/`aaa` leaves a 20 px gap between the lines, 3 px at the top; four lines `Hxg` at 7 pt with 1 px margin. `--font-margin` only changes the font size, not the position, and is ignored with `--font-size`. `-W` (FR-LAY-05) uses another model (4 px line spacing, block centered). Open: should the user be able to choose the vertical layout, and how? Candidates: (1) `--valign <center\|top\|bottom>`: position of the text block across the tape; (2) `--vbox <ink\|font\|cap>`: reference for centering and baseline: inked pixels (today), font ascender + descender (baseline independent of the text), or cap height (descenders reach into the margin, larger font possible); (3) `--line-distribution <around\|evenly\|between\|stack>`: free space as margin = half gap (today), margin = gap, margin = 0, or lines stacked with the font's line spacing and the block placed by `--valign`; with a single line `around` and `evenly` center it, for `between` the position is undefined (centered, or placed by `--valign`?); (4) `--line-spacing <factor or px>` for `stack`, possibly also replacing the fixed 4 px of `-W`; (5) `--baseline-grid`: baselines at equal distances, descenders may overlap the ascender area of the next line, font size computed for this (larger text with 3–4 lines); (6) `--vmargin <length>` (FR-CLI-13): real top/bottom margin for position and size, relation to `--font-margin` (keep, alias, deprecate); (7) later `--line-scale` (relative size per line, e.g. title and subtitle 2:1); (8) instead of or in addition to (1)–(6) one preset option, e.g. `--text-layout <classic\|baseline\|compact\|spread>` (classic = today; owner 2026-12-12: not `c`, `ptouch`, `legacy`, `compat`, `ink` or `strips`; baseline = `font` + `evenly`, compact = `cap` + `stack` + `--baseline-grid`, spread = `between`). Further: default stays C-compatible (NFR-01)?; configuration file keys (FR-CFG-02); scope (`-t`/`-n`, Markdown including images in lines FR-MD-05 and horizontal rules FR-MD-04, layout modes of chapter 5); interaction with `--font-size`; milestone. Owner request (2026-12-12): with two or more lines the lines have the normal line spacing and the remaining space goes to the margins according to `--valign`: half above and half below with `center`, all below with `top`, all above with `bottom` (candidates (1) + (3) `stack` + (4) default; a preset for it, e.g. `--text-layout stack`?). Open for this: (i) definition of the normal line spacing, proposal: line height from the font file (ascender + descender + line gap, `hhea` or `OS/2` typo metrics, as CSS `line-height: normal`), relation to the fixed 4 px of `-W`; (ii) automatic font size with `stack`: the largest size at which all lines with normal line spacing fit (`print_width − 2·margin`), so the remaining space is only the rounding rest unless `--font-size` or a margin is given; (iii) reference for the block edges (candidate (2)): inked pixels of the first and last line or ascender of the first and descender of the last line. Scope of the options, proposal (2026-12-12): `--valign`, `--line-distribution`, `--line-spacing` and `--text-layout` are order-dependent like `-a` (FR-CLI-03, Q-91): they apply from their position to all following text blocks up to the next occurrence of the same option, the configuration key is the value before the first occurrence, and between a text block and an `-n` that continues it they are an error (as V26); example: `pt-print --valign center "Server" --valign top --line-distribution stack 'Rack 3\nHE 12'`. `--vmargin` and `--baseline-grid` stay global (like `--font-margin`; the grid only makes sense for the whole label). Conflict with Q-127: with different vertical settings per block a common baseline for the whole label is not possible; a common baseline then only for blocks with the same vertical settings, number of lines and font size (Q-127 (2)). Layout modes of chapter 5 (2026-12-12): they have their own vertical rules: `-W` 4 px line spacing, block centered (FR-LAY-05); `--fixed-len-px` centers the finished text segment horizontally and vertically (FR-LAY-04); `-F` centers each copy in its half horizontally and vertically (FR-LAY-08); `-r`/`-R` center the block horizontally in the box before rotating (across the tape after rotation, FR-LAY-06, FR-LAY-07). Open: (iv) do `--valign`, `--line-distribution`, `--line-spacing` and `--vbox` also apply in these modes (e.g. `stack` with normal line spacing instead of the 4 px of `-W`, `--valign top` for `--fixed-len-px` and `-F`), or do the modes keep their own rules; (v) with `-r`/`-R` the lines run across the tape, so `--valign` would act along the label and `-a` across it: keep this meaning, swap them, or exclude the options (new validation like V18); (vi) when chapter 5 is challenged again (NFR-09), take these options into account. | open; owner (2026-12-12): no preset option `--text-layout` for now (candidate (8)), only the single options.; owner (2026-12-12) on candidate (4): `--line-spacing` applies only with `--line-distribution stack` (otherwise error, message open; revised below: it applies to all distributions); a number without unit is a factor of the normal line spacing (`1` = normal, `1.2` = 20 % more, `0.9` tighter; range open), a length with unit `px` or `mm` (notation as FR-CLI-13, e.g. `3px`, `0.5mm`) is added to the normal line spacing (baseline to baseline); note: unlike `--pad` and `--margin` a number without unit is not mm here; default `1`; the fixed 4 px of `-W` (FR-LAY-05) is replaced by it (Q-132).; owner (2026-12-12), generalization of `--line-spacing` and answer to (ii): `--line-spacing` applies to every distribution as the distance from baseline to baseline: with `stack` exactly this distance, with `around`, `evenly` and `between` a minimum distance (the remaining space is then distributed as before). Without `--line-spacing`: `stack` uses `1` (normal line spacing), `around`, `evenly` and `between` keep today's rule (lines measured with the measuring text may touch, C-compatible). Automatic font size for all distributions with one rule: the largest size at which all lines fit with the minimum distance (FR-TXT-04, whole points then tenths, M9.11); today's search is this rule with the minimum distance of the measuring text. With `--font-size` no search: if the block with this distance is higher than the tape, error as FR-TXT-05 (with `-f` clipped, Q-131). Open: how the minimum distance and the measuring text are combined exactly (e.g. baseline distance = max(measuring text height, line spacing)), and whether a factor below the measuring text height (lines overlapping) is allowed.; owner (2026-12-12), split and overlap: `--line-spacing <factor>` takes only a factor of the normal line spacing N of the font (ascender + descender + line gap from the font file); a new option `--line-space <length>` (renamed to `--line-gap`, see below) (notation as FR-CLI-13, without unit mm, e.g. `2mm`, `3px`) is added to N; so the baseline distance L = `--line-spacing` · N or N + `--line-space`. Overlap (open point 2): lines never overlap through these options, only `--baseline-grid` (candidate (5)) lets descenders reach into the ascender area of the next line; consequence for open point 1: the baseline distance is max(H, L) with H the height of the measuring text, so the options can only move lines apart. Still open: both options together (L = factor · N + length, or error); range of the factor (e.g. 0.5–5) and of the length; the names `--line-spacing` and `--line-space` are easy to confuse, alternative e.g. `--line-gap <length>`.; owner (2026-12-12), revised: the length option is named `--line-gap <length>` (not `--line-space`, too close to `--line-spacing`); both options may be given together: L = `--line-spacing` · N + `--line-gap` (defaults 1 and 0); overlap revised to variant (b): with `--line-spacing` or `--line-gap` given, the baseline distance is exactly L for every distribution (`stack` exact, the others at least L), also below H, so a small factor (e.g. 0.8) may let lines overlap, at the user's risk; without these options: `around`, `evenly`, `between` keep H (today), `stack` uses max(H, N). Still open: ranges (factor e.g. 0.5–5, `--line-gap` up to e.g. 20 mm; FR-CLI-13 has no sign, so no negative gap); is `--baseline-grid` (candidate (5)) still needed, since a factor below 1 now also lets lines overlap.; owner (2026-12-12): ranges `--line-spacing` 0.5–5 (decimal number), `--line-gap` 0–20 mm (px limit as the same length, set with the implementation); `--baseline-grid` is kept (it chooses the font size for overlapping lines on a fixed grid, `--line-spacing` below 1 only changes the distance).; owner (2026-12-12), answers to (i) and (iii) and the defaults: (i) N = ascender − descender + line gap from `OS/2` typo metrics if the font sets `USE_TYPO_METRICS` (`fsSelection` bit 7), otherwise from `hhea`; if a table or value is missing, the other one (as FreeType and HarfBuzz); (iii) until `--vbox` (M11.3): `around`, `evenly` and `between` measure the block edges at the inked pixels (today, C-compatible), `stack` at the measuring text (top of the measuring text of the first line to its bottom in the last line), which matches the font size search and gives a stable baseline; defaults: `--valign center`, `--line-distribution around` (without options as today). Still open for M11.2: confirm the scope proposal (order-dependent like `-a`, configuration keys `valign`, `line-distribution`, `line-spacing`, `line-gap`); with Markdown, where a horizontal rule (FR-MD-04) lies with `evenly`, `between` and `stack` (proposal: in the middle between the two lines).; owner (2026-12-12): both confirmed: `--valign`, `--line-distribution`, `--line-spacing` and `--line-gap` are order-dependent like `-a` (FR-CLI-03, Q-91: from their position to all following text blocks up to the next occurrence of the same option, the configuration keys `valign`, `line-distribution`, `line-spacing`, `line-gap` are the values before the first occurrence, between a text block and an `-n` that continues it an error as V26); a horizontal rule (FR-MD-04) lies in the middle between the two lines with `evenly`, `between` and `stack` (with `around` as today). The questions for M11.2 are answered.; owner (2026-12-12), answers for M11.3 (`--vbox`, candidate (2)): values `ink`, `measure`, `font`, `cap`: `ink` = today (font size from the measuring text, block edges at the inked pixels), `measure` = font size and block edges from the measuring text (FR-TXT-04), `font` = from N of (i) (ascender to descender of the font file), `cap` = from the cap height, measured as the inked height of `H` above the baseline (as the baseline is measured at `z`, FR-TXT-05), descenders may reach into the margin; `--vbox` determines the automatic font size and the position with the same measure; with `cap`, if the descenders of the text would reach beyond the tape, the font size is reduced until they fit; if even 4 pt does not fit, error (with `-f` a warning and clipping, Q-131); default `ink` for every distribution: this revises (iii) for `stack`, which measures at the inked pixels as well (M11.2 is not implemented yet, so nothing changes for users), and `--vbox measure` gives the stable variant; `--vbox` is order-dependent like `-a` (configuration key `vbox`, error between a text block and its `-n` as V26) and applies to text, Markdown and the layout modes of chapter 5. The questions for M11.3 are answered (Q-127).; owner (2026-12-12), answers for `--vmargin` (candidate (6), M11.5 after the revision of Q-136): `--vmargin <length>` (notation as FR-CLI-13, without unit mm, converted with the dpi across the tape: printer dpi, with `-L` `--lp-dpi`, not doubled by `--high-resolution`) is a real margin at the top and at the bottom, one value for both (unequal margins with `--valign`); it reduces the height for the automatic font size and for the position, also with `--font-size`; range 0 up to just below half the tape width, error when rendering if no dot remains between the margins (message with the implementation); order-dependent like `-a` (configuration key `vmargin`, error between a text block and its `-n` as V26); it applies to every job after it: text, Markdown and layout modes, `-I` is scaled to the height between the margins, `-i` higher than that is an error (with `-f` a warning and clipping, Q-131), QR codes keep the margin (FR-QR-01: module size from the height between the margins); not to the cut mark (`-c`) and the middle mark (`-M`), they mark the tape and keep the whole tape width; `--font-margin` (alias `--fontmargin`, configuration key `font-margin`) is removed: using it is an error with a hint to `--vmargin` (exit 1, text with the implementation; deviation from the C version, NFR-01). The questions for `--vmargin` are answered; it needs `-f` (Q-131), which therefore comes before it (M11.4, Q-136). Implemented in M11.5 (2026-12-13, FR-OUT-06; two values Q-142).; owner (2026-12-12), answers for `--baseline-grid` (candidate (5), M11.6): it changes only the automatic font size: the minimum baseline distance of the size search becomes P = cap height (inked height of `H`, as `--vbox cap`) + descender (bottom of the measuring text below the baseline), instead of H, so descenders may reach down to the top of the capitals of the next line and the font gets larger; the remaining space is distributed by `--line-distribution` as without it; order-dependent like `-a` with `--no-baseline-grid`, configuration key `baseline-grid` (true/false); if the inked pixels of two lines touch or overlap, error naming the lines, with `-f` a warning (Q-131). Still open: (a) with `--line-spacing`/`--line-gap` given as well: which minimum wins (proposal: the explicit L, `--baseline-grid` then has no effect, or error); (b) the name: the baselines are equidistant only with `stack` (and `evenly` with equal lines), so `--baseline-grid` may mislead, alternatives e.g. `--tight-lines`, `--overlap-lines`; (c) does the collision check also apply when `--line-spacing` below the measuring text height lets lines overlap (proposal: yes, the same check whenever lines may overlap).; owner (2026-12-12), answers to (a)–(c): (a) `--line-spacing` and `--line-gap` stay additive (L = factor · N + gap); either of them together with the size option for overlapping lines is an error (message with the implementation); (b) `--baseline-grid` is renamed `--tight-lines` (`--no-tight-lines`, configuration key `tight-lines`); earlier mentions of `--baseline-grid` in this question mean `--tight-lines`; (c) the collision check (error, with `-f` warning) applies whenever lines may overlap: with `--tight-lines` and with `--line-spacing`/`--line-gap` below the measuring text height. The questions for M11.6 are answered.; owner (2026-12-13), `--vbox cap` at the top as well: the rule for descenders also applies to ink above the cap height (accents such as `Ä`, ascenders such as `l`, `(`, `|`): if inked pixels of the text would reach beyond the top or the bottom edge of the available height (tape width minus `--vmargin`), the font size is reduced until they fit; if even `--min-font-size` (Q-137) does not fit, error, with `-f` a warning and clipping (Q-131).; M11.2 implemented (2026-12-13): `--valign`, `--line-distribution`, `--line-spacing`, `--line-gap` moved to FR-TXT-07, FR-CLI-03, FR-CFG-02, FR-TXT-04, FR-MD-04, V26; points left open are Q-138.; M11.3 implemented (2026-12-13): `--vbox` moved to FR-TXT-07, FR-CLI-03, FR-CFG-02, V26; points left open are Q-139.; M11.6 implemented (2026-12-13): `--tight-lines` moved to FR-TXT-07, FR-CLI-03, FR-CFG-02, V26, V30; points left open were Q-143. |
| Q-129 | 2, 3, 11 | FR-CLI-02, FR-CLI-10, FR-CFG-02, FR-TXT-04, FR-TXT-06, FR-LAY-03: owner request (2026-12-12): the font size can also be given as a decimal number, e.g. `--font-size 8.5`. Today `--font-size` and the configuration key `font-size` are integers ≥ 0 (Q-96); the C version reads them with `strtol` (`8.5` becomes 8), libgd itself takes a `double`. In `pt-print-render` the size is an integer (`font_size: i64`), the pixel size is already computed as `f32` (pt · dpi / 72). Effect: at 180 dpi 1 pt = 2.5 px, so 8 pt = 20 px, 8.5 pt = 21.25 px, 9 pt = 22.5 px; TrueType fonts with hinting instructions and `head` flags bit 3 are scaled at the rounded pixel size (FR-TXT-06), so for them only steps of 1 px = 0.4 pt are visible (8.25 and 8.5 pt both give 21 px), for other fonts every value. Open: (1) notation: decimal separator `.` only (FR-CLI-10) or also `,` (as FR-CLI-13); number of decimal places (proposal: up to 2, as mm); unit suffix `pt` allowed or not (proposal: no); (2) range: 0 = automatic as today; lower and upper limit for other values (today none; e.g. > 0 to 144 as the search limit of FR-LAY-03)?; (3) configuration file: `font-size` as TOML integer or float (`8` and `8.5`), strings like `"8,5"` not allowed?; (4) messages `setting font size=N` and `choosing font size=N`: integers as today without `.0` (C-compatible), otherwise the value as given or with at most 2 decimal places?; (5) automatic font size (FR-TXT-04): keep whole pt steps from 4 pt (C-compatible), or finer steps (0.5 pt, or whole px at the render dpi), which gives larger text but changes the automatic size compared with the C version and the golden images?; (6) `--max-font-size` (chapter 5, FR-LAY-03) also decimal (proposal: yes, same notation); (7) is the rounding to whole px of (Effect) documented for the user (man page, README), e.g. as a note that some fonts only change in steps of about 0.4 pt at 180 dpi?; (8) milestone (proposal: own sub-step of M9). | answered (owner, 2026-12-12): as proposed: (1) separator `.` or `,`, up to 2 decimal places, no unit; (2) 0 = automatic, otherwise 0.01–144; (3) TOML integer or float, no strings; (4) integers without `.0`, otherwise at most 2 decimal places; (5) automatic font size to 1 decimal place (0.1 pt; two-step search, whole points as C, then tenths); (6) `--max-font-size` also decimal; (7) note in README and man page; (8) M9.11. Specified in FR-CLI-02, FR-CFG-02, FR-TXT-04, FR-LAY-03. |
| Q-130 | 2, 5 | FR-CLI-08, FR-LAY-01, FR-LAY-04, FR-LAY-08, FR-CLI-13: owner (2026-12-12): lengths of the layout options are given like the implemented lengths (`--pad`, `--margin`, FR-CLI-13): number with optional unit, without unit mm, e.g. `--max-len 60`, `--max-len 2.5mm`, `--max-len 300px`. Open: (1) names: `--max-len` (owner's spelling) or `--maxlen` (today's spec, label maker `--maxlen-px`); `--fixed-len <length>` instead of `--fixed-len-px`; `--cable-diameter <length>` instead of `--cable-diameter-mm`/`-inches`; (2) keep the label maker names `--maxlen-px`, `--maxlen-mm`, `--maxlen-inches`, `--fixed-len-px`, `--cable-diameter-mm`, `--cable-diameter-inches` as hidden aliases, or drop them (then V14 for `--maxlen-*` is dropped); (3) inches: dropped (FR-CLI-13 knows only mm and px) or new unit `in`; (4) ranges and messages per option (as V21, V27), e.g. `--max-len` 1 mm up to the maximum label length (FR-PRN-06); (5) conversion with the dpi along the tape as `--pad` (with `--high-resolution` twice, FR-PRN-07), FR-LAY-06 `ceil(maxlen)` becomes `maxlen` in px; (6) configuration keys (Q-43). | partly answered (owner, 2026-12-12): (1) `--max-len <length>`, `--fixed-len <length>`, `--cable-diameter <length>` (FR-LAY-08 like the other lengths, without unit mm); (2) no compatibility with the label maker is needed (only its ideas are taken over), so no hidden aliases: `--maxlen-*`, `--fixed-len-px`, `--cable-diameter-mm`/`-inches` are dropped, V14 is dropped; (3) inches are dropped, a unit `in` for all lengths may follow later. Still open: (4)–(6); owner (2026-12-12), answers to (4)–(6): (4) `--max-len` 1–1000 mm or 1 px up to the same length in px (maximum label length, FR-PRN-06), notation as FR-CLI-13; (5) converted like `--pad` with the dpi along the tape (with `--high-resolution` twice), px unchanged, FR-LAY-06 `ceil(maxlen)` becomes the length in px; (6) configuration keys `max-len` and `max-font-size` as the values before the first occurrence (Q-43); ranges and keys of `--fixed-len` and `--cable-diameter` with M11.8 and M11.11. The questions for M11.7 are answered; owner (2026-12-12), answers for `--fixed-len` (FR-LAY-04, M11.8): `--fixed-len L` limits the automatic font size like `--max-len L` and then pads the segment with white to exactly L; too long only if even 4 pt or `--font-size` does not fit: error naming the lengths in mm and px, with `-f` a warning and clipping as `--max-len` (at the end, with `-a right` at the start, with `-a center` on both sides; replaces "clipped evenly on both sides" of FR-LAY-04); the block lies in the segment according to `-a` (left, center, right) and vertically according to the options of M11.2–M11.6 (Q-133 (3)); `--fixed-len` and `--max-len` for the same block is an error; range 1–1000 mm or the same length in px, converted like `--pad`, configuration key `fixed-len`; with `-F` still an error (V17). The questions for M11.8 are answered; owner (2026-12-12), answers for `-F` (FR-LAY-08, M11.11): the length W of the flag comes from `--max-len` or `--fixed-len` (both mean W with `-F`; V17 for `--fixed-len` is dropped, `-F` with `--rotate-repeat` stays an error); wrap area = π · `--cable-diameter`, converted with the dpi along the tape (with `--high-resolution` twice), `--cable-diameter` 1–50 mm or the same length in px, without it 10 % of W as today, configuration key `cable-diameter`; fold marks in mm instead of px: 1 mm between text and mark, 0.3 mm wide (at least 1 dot), length 12.5 % of the tape width, the same size in every resolution; `--no-fold-marks` with the configuration key `fold-marks` (true/false); position of the two copies in their halves (owner, 2026-12-12): mirrored with respect to the cable: `-a left` puts each copy at the outer end of its half (away from the wrap area), `-a right` at the inner end (next to the wrap area), `-a center` in the middle, so both sides of the folded flag stand the same way to the cable; without an explicit `-a` the default `left` of `-a` applies as everywhere (no exception for `-F`), so by default both copies stand at the outer ends of their halves (owner, 2026-12-12, revising an earlier answer that centered them); with `-r` the same applies to the position along the tape given by `--valign` of the unrotated text; a half that is too short for the wrap area stays an error (message with the lengths in mm and px); a copy that does not fit into its half: error naming the lengths in mm and px, with `-f` a warning and clipping (Q-131 (3)(a)). The questions for M11.11 are answered |
| Q-131 | 2, 5, 6, 9 | FR-LAY-04, FR-LAY-05, FR-LAY-08: owner (2026-12-12): with `--fixed-len`, text longer than the given length is an error naming the given and the actual length (exit 1); with a new option `-f`/`--force` the error becomes a warning and the text is clipped as specified today. Open: (1) message texts, proposal: `text is longer than --fixed-len: <actual> mm (<px> px), given <length> mm (<px> px)`, with `-f` `warning: text is longer than --fixed-len …, clipped`; (2) `--force` breaks the abbreviation `--force` for `--force-tape-width` (FR-CLI-01, argp behaviour, NFR-01): today `--force 76` means `--force-tape-width 76`, with a new option `--force` it is the switch and `76` becomes a text; accept, or another long name (e.g. `--allow-clipping`) with `-f`; (3) which further cases follow the same pattern (error, with `-f` warning), candidates: (a) `-F`: a copy does not fit into its half (today warning and clipping, FR-LAY-08); (b) `-W`: no font size fits, text may be clipped (today silent, FR-LAY-05); (c) `-R`: the last copy is clipped at the segment end (FR-LAY-07, today silent; probably intended); (d) `-i`: image taller than the tape, printing fails (FR-IMG-01), with `-f` clip to the tape width; (e) FR-TXT-05 `Font size N too large for L lines` with `--font-size`, with `-f` clipped; not proposed: the maximum label length (FR-PRN-06, limit of the Brother references), the warnings `… is not supported for <name>, ignored` (FR-PRN-05, FR-PRN-07–09) and `bluetooth support for <name> is untested` (FR-BT-02); (4) `-f` global (not order-dependent), configuration key `force` or not (proposal: not, a default that hides errors); (5) does `-f` also apply to `-w` and `-L` (proposal: yes, the same image). | partly answered (owner, 2026-12-12): (2) the option is `-f`/`--force`; `--force` is no longer an abbreviation of `--force-tape-width` (deliberate deviation from the abbreviation rule of FR-CLI-01, to be listed in NFR-01; `--force-tape-width` must then be written out or abbreviated to at least `--force-`). Still open: (1), (3)–(5); answered (owner, 2026-12-12): (1) messages name lengths in mm and px, e.g. `text is longer than --fixed-len: 62.3 mm (441 px), given 60 mm (425 px)`, with `-f` `warning: …, clipped`; mm as in the length messages of FR-PRN-06; exact texts per case with the implementation; (3) error without `-f`, warning and clipping with `-f` for: (d) `-i` higher than the tape or than the space between the `--vmargin` margins (clipped evenly at the top and bottom); (e) `--font-size` too large (FR-TXT-05) and descenders with `--vbox cap` that do not fit even at 4 pt; (a) `-F` copy too large for its half (M11.11) and (b) `-W` without a fitting size (M11.9); not: `L lines do not fit` / `could not estimate needed font size` with the automatic font size (stays an error, M11.1), (c) `-R` last copy clipped (no message), the maximum label length (FR-PRN-06) and the warnings `… not supported for <name>, ignored`; (4) `-f` is global (not order-dependent), no configuration key, so errors are not hidden permanently; (5) `-f` applies the same way to every output (printer, `-w`, `-L`, preview): one image for all; so `-i` higher than the tape becomes an error with `-w` as well (today PNG output is possible, FR-IMG-01). The questions for M11.4 are answered. Owner (2026-12-13), details for M11.4 (cases added since: FR-TXT-07 overlapping lines, Q-140 rule, Q-139 ink of `font`/`cap`): (i) `-i` higher than the tape: `image '<file>' is higher than the tape: <h> px, tape <print_width> px` (exit 1, for every output, replaces the C messages of FR-PRN-02 step 1 for this case, deviation NFR-01), with `-f` `warning: image '<file>' is higher than the tape: <h> px, tape <print_width> px, clipped`; (ii) text errors with `-f`: the error text as a warning, with `, clipped` where something is cut off: `warning: Font size <N> too large for <L> lines, clipped`, `warning: lines <i> and <j> overlap`, `warning: horizontal rule overlaps line <i>` (stdout, suppressed by `-q`, as the other warnings, FR-CLI-12), exit 0; (iii) a text block higher than the tape is placed by `--valign` before it is clipped: `center` cut evenly at the top and bottom (odd pixel at the bottom), `top` the top stays, `bottom` the bottom stays; (iv) `-f` does not change the automatic font size: it is chosen as without `-f` (including the shrinking of `font`/`cap`), `-f` only turns what would still be an error into a warning (e.g. `cap` too large even at 4 pt: rendered at 4 pt and clipped). Implemented in M11.4 (2026-12-13, FR-CLI-14). |
| Q-132 | 5 | FR-LAY-05, FR-LAY-03: (1) `print_width` is the tape width in px across the tape (terms, chapter 1): from the printer status (minimum of tape and print head), `--force-tape-width` or `--lp-width-px`; in FR-LAY-05 the height available for the wrapped lines (`lines · (s_i + 4) ≤ print_width`). Not considered: `--font-margin` (FR-TXT-04 subtracts it), clarify; (2) FR-LAY-05 counts font sizes in px at the render dpi (`s0 = --max-font-size` or 144), FR-TXT-04, FR-LAY-03 and `--max-font-size <pt>` (FR-CLI-08) in pt: unify to pt (with decimals, Q-129) or keep px for `-W` and convert `--max-font-size`; (3) `s_i + 4` assumes that a font size in px is the line height; with pt and real line heights (ascender + descender) this changes, see Q-128 (i) and the measuring text of FR-TXT-04; (4) the step `0.8^i` (up to 20 % smaller than necessary): use the search of FR-TXT-04 (whole points, then tenths, M9.11) instead. | open; owner (2026-12-12): can the algorithm of `-W` be improved (better result)? Proposal (5): (a) for every number of lines n = 1 … (as long as 4 pt fits) the font size as FR-TXT-04 for n lines (`want = (print_width − 2·font_margin) / n`, measuring text, whole points then tenths, M9.11), so wrapped text is laid out exactly like lines given with `-n` (FR-TXT-05 or Q-128); (b) for this size the line breaks that minimize the widest line (balanced lines instead of greedy: e.g. `Server Rack` / `Room 3` instead of `Server Rack Room` / `3`), computed exactly by trying the possible break points (few words on a label); (c) the n with the largest font size wins, on a tie the smaller n; (d) a word longer than `--max-len` at 4 pt may be broken after `-`, `_`, `/`, `.`, `:`, `@` (as the barcode text, FR-BC-01), otherwise error as Q-131 (3)(b); (e) no fixed 4 px line spacing, no `0.8^i` steps, no `s_i + 4` estimate; (f) the 4-line limit (V5) also for wrapped text or not; answered (owner, 2026-12-12), M11.9: `-W` works as proposed in (5)(a)–(c): for every number of lines n = 1, 2, … the font size as for lines given with `-n` (FR-TXT-04 with the measuring text, whole points then tenths, M9.11, and the vertical options of M11.2–M11.6, Q-133 (3)), with balanced line breaks (the breaks that minimize the widest line), the n with the largest font size wins, on a tie the smaller n; this replaces the `0.8^i` steps, the 4 px line spacing and the estimate `s_i + 4` of FR-LAY-05, and settles (2)–(4): sizes in pt, the available height as for all text (`print_width` minus `--vmargin`, `--font-margin` is removed); (5)(d): no break inside words: lines break only at whitespace; a word longer than the length even at 4 pt is an error, with `-f` a warning and clipping (Q-131); explicit line breaks (`\n`, `-n`) stay hard breaks, several whitespace characters become one; `-W` needs `--max-len` or `--fixed-len` (V16 extended by `--fixed-len`); (5)(f) settled by Q-135 (no limit of lines). The questions for M11.9 are answered |
| Q-133 | 5 | Chapter 5 "General", challenge (2026-12-12): owner (2026-12-12): no compatibility with `pt-p710bt-label-maker` is needed, only its ideas are taken over (names, defaults and short options may differ; appendix E becomes a list of the ideas taken over). (1) "Layout options are global and apply to each text block individually": conflicts with the proposal of Q-128 (vertical options order-dependent like `-a`) and leaves Q-13 open (`--max-len` per segment or for the whole label); options: (a) global as written, (b) order-dependent like `-a` (per text block, e.g. one rotated and one normal block in one label), (c) mixed: modes (`-r`, `-R`, `-F`, `-W`) and lengths order-dependent, `--max-font-size` global; also open: QR codes (FR-QR-01, after chapter 5 was written), `-C` sections and the 4-line limit V5 per block; (2) "Without layout option, FR-TXT-04/05 applies unchanged": not true for `--max-len` and `--max-font-size` without a mode (FR-LAY-02, FR-LAY-03 change FR-TXT-04); proposal: distinguish layout modes (`-r`, `-R`, `-F`, `-W`, `--fixed-len`) from limits (`--max-len`, `--max-font-size`) and say for each which FR-TXT rules apply; (3) "multi-line blocks are stacked with the font's line spacing and aligned according to `-a`": contradicts FR-TXT-05 (equal strips per line, no line spacing of the font) and FR-LAY-05 (4 px), "line spacing of the font" is not defined (Q-128 (i)); `-a` defaults to `left`, the label maker to `center` (appendix E), `-r` centers horizontally regardless of `-a` (FR-LAY-06); proposal: one vertical model for all modes as decided in Q-128, `-a` applies in every mode. | owner (2026-12-12), answers for M11.7: (1) all layout options of chapter 5 (`-r`, `--rotate-repeat`, `-F`, `-W`, `--fixed-len`, `--max-len`, `--max-font-size`, `--angle`, `--cable-diameter`, `--no-fold-marks`) are order-dependent like `-a` (from their position to the following text blocks, switches with `--no-…` to switch them off, e.g. `--no-rotate`; error between a text block and its `-n` as V26), so one label can have a rotated and a normal block; (2) limits and modes are distinguished: `--max-len` without a mode reduces the automatic font size until the widest line fits (FR-LAY-02); if it does not fit even at 4 pt or with `--font-size`, error naming the lengths in mm and px, with `-f` a warning and the text clipped at its end (with `-a right` at its start, with `-a center` evenly on both sides); `--max-len` applies to text blocks only (with Markdown), not to images, QR codes, marks and padding; (3) one vertical model for every mode: the options of M11.2–M11.6 and `-a` apply in every layout mode, the special rules (4 px of `-W`, fixed centering of `-r`, `--fixed-len`, `-F`) are dropped; with `-r` and `--rotate-repeat` they apply to the unrotated text before rotating. The questions for M11.7 are answered |
| Q-134 | 5 | FR-LAY-06, FR-LAY-07, FR-LAY-08: owner (2026-12-12): the rotation becomes freely selectable (today `-r` = 90° counterclockwise only). Open: (1) option: (a) `-r`/`--rotate` gets a value (`--rotate <degrees>`); a required value breaks `-r` without value of the label maker, an optional value is ambiguous with texts (`-r Hallo`) and needs `--rotate=<degrees>`; (b) new option `--angle <degrees>`, `-r` stays the switch for `--angle 90` (label maker compatible); (c) `-r` takes `90`, `180`, `270` only; (2) angles: any (e.g. 45°, decimals?) or multiples of 90° only; direction counterclockwise as today; 0 = not rotated; negative values; (3) rendering for any angle: rotate the outlines before rasterization (sharp edges, `zeno` transform), not the 1-bit image; (4) size search for any angle: the bounding box of the rotated block must fit into `print_width` × `max-len`; (5) with `-R` (repeat spacing along the label for any angle) and `-F` (left copy clockwise, right counterclockwise: how with a given angle?); (6) order-dependent per text block or global (Q-133 (1)); (7) Markdown with rotation (V20, Q-15). | partly answered (owner, 2026-12-12): `-r` stays as specified (90° counterclockwise); new option `--angle <degrees>` with the values `90`, `180`, `270` and `-90` (= 270) for now (variant (c), any angles maybe later); it applies to `-r` and `--rotate-repeat`; `--rotate-repeat` has no short option (`-R` is dropped, FR-LAY-07). Still open: does `--angle` alone rotate (without `-r`) or does it need `-r`/`--rotate-repeat` (otherwise error); `--angle 0`; (4)–(7); owner (2026-12-12), answers for M11.10: `--angle` only sets the angle of `-r` and `--rotate-repeat` (default 90), `--angle` without one of them is an error, valid values 90, 180, 270, -90 (`--angle 0` is invalid); `-r` does not need a length: without `--max-len`/`--fixed-len` the rotated text fills the tape width (font size from the width across the tape, label length from the text height), with a length additionally limited; `--rotate-repeat` still needs `--max-len` or `--fixed-len` (V16 changed accordingly); `-F` keeps its own rule (left copy clockwise, right copy counterclockwise, top edge towards the middle of the label), `--angle` together with `-F` is an error; (6) settled by Q-133 (1) (order-dependent like `-a`); (7) Markdown with rotation: see Q-15 and V20 (owner asks whether V20 can be dropped completely).; (7) answered in Q-15: Markdown works with `-r` and `--rotate-repeat`. The questions for M11.10 are answered |
| Q-135 | 2, 3, 4, 5 | FR-CLI-06 V5, V6, FR-TXT-01, FR-TXT-02, FR-MD-04, FR-LAY-05: owner (2026-12-12): V5 (more than 4 text lines in a text block is an error, `Only up to 4 lines are supported`, as the C version) is dropped in general, also without layout mode; deviation from the C version (NFR-01). Consequences and open points: (1) V6 (more than 7 entries = 4 lines + 3 horizontal rules, already during parsing) is dropped as well, and with it `MAX_LINES`/`MAX_TEXT_ENTRIES`; FR-MD-04 "up to 4 text lines + 3 horizontal rules" is dropped; (2) the number of lines is then only limited by the tape: with the automatic font size the minimum of 4 pt (FR-TXT-04, `could not estimate needed font size`), with `--font-size` FR-TXT-05 (`Font size N too large for L lines`); is that enough, or a clearer message for the automatic case, e.g. `<L> lines do not fit on a tape of <print_width> px` (and with `-f` as Q-131?); (3) an upper limit against misuse (e.g. thousands of lines from a file) is not needed, since rendering fails early at 4 pt; (4) texts to update: help of `-n` ("up to 4 lines"), README (features, options, comparison table), man page, chapter 14 configuration values ("max. 4 lines"), FR-LAY-05 ("The 4-line limit (V5) does not apply"), Q-132 (5)(f) is settled; (5) milestone: own sub-step of M9 (independent of chapter 5), e.g. M9.12. | answered (owner, 2026-12-12): V5 and V6 are dropped as proposed in (1)–(4); (2) with the automatic font size a clearer message when the lines do not fit at 4 pt: `<L> lines do not fit on a tape of <print_width> px` (exact text with the implementation); (5) milestone M11.1 (M10 is the Linux packages, so the new milestone is M11). Specified in FR-TXT-01, FR-TXT-04, FR-MD-04, FR-CLI-06 (V5, V6). |
| Q-136 | 3, 5 | Milestone plan M11 (owner request 2026-12-12: implementation steps for the vertical placement and the layout modes of chapter 5), proposal; every step is implemented and committed on its own and starts only when its questions are answered (NFR-09): **M11.1** drop V5/V6, clearer message for too many lines (Q-135); **M11.2** vertical placement, basis: line height from the font metrics, `--valign <center\|top\|bottom>`, `--line-distribution <around\|evenly\|between\|stack>`, `--line-spacing` (order-dependent like `-a`; default C-compatible), Markdown included (Q-128 (1), (3), (4), owner request on `stack`; needs Q-128 (i)–(iii) and the defaults); **M11.3** `--vbox <ink\|font\|cap>` and a common baseline of text blocks next to each other (Q-127, Q-128 (2)); **M11.4** `--vmargin <length>` and its relation to `--font-margin` (Q-128 (6)); **M11.5** `--baseline-grid` (Q-128 (5)); **M11.6** chapter 5 basis: scope of the layout options (global or order-dependent, Q-133 (1)), `--max-len <length>` and `--max-font-size` without layout mode (FR-LAY-01–03, Q-13, Q-130, Q-133 (2)); **M11.7** `-f`/`--force` and `--fixed-len <length>` with error/warning (FR-LAY-04, Q-131), further `-f` cases as decided in Q-131 (3); **M11.8** `-W` with the new algorithm (FR-LAY-05, Q-132), vertical model of M11.2; **M11.9** `-r`, `--rotate-repeat`, `--angle` (FR-LAY-06, FR-LAY-07, Q-134); **M11.10** `-F`, `--cable-diameter <length>`, `--no-fold-marks` (FR-LAY-08, Q-130). Later, outside M11: `--line-scale` (Q-128 (7)), Markdown with layout modes (Q-15), patch panel (Q-14), `--text-layout` presets (Q-128 (8)). Order: the vertical placement first, because the layout modes use its model (Q-133 (3)); M11.6 before M11.7–M11.10, because they all need `--max-len`. | answered (owner, 2026-12-12): plan as proposed; listed under versions (chapter 1) and NFR-09.; revised (owner, 2026-12-12): `-f`/`--force` becomes a step of its own before `--vmargin`, because `--vmargin` needs it (`-i` higher than the space between the margins, Q-128): **M11.4** `-f`/`--force` with the cases decided in Q-131 (3) that exist without chapter 5 (e.g. `-i` higher than the tape, `--font-size` too large, `--vbox cap`); **M11.5** `--vmargin` (was M11.4); **M11.6** `--baseline-grid` (was M11.5); **M11.7** chapter 5 basis (was M11.6); **M11.8** `--fixed-len` with error/warning (was M11.7 without `-f`); **M11.9** `-W` (was M11.8); **M11.10** `-r`, `--rotate-repeat`, `--angle` (was M11.9); **M11.11** `-F`, `--cable-diameter`, `--no-fold-marks` (was M11.10). M11.4 starts when Q-131 (1), (3)–(5) are answered. |
| Q-137 | 2, 3, 5 | FR-TXT-04, FR-LAY-03, FR-CLI-08: owner request (2026-12-12): analogous to `--max-font-size` a new option `--min-font-size <pt>` (default 4) replaces the fixed lower limit of 4 pt of the automatic font size. | answered (owner, 2026-12-12): the automatic search starts at `--min-font-size` and goes up in steps of 1 pt (e.g. 6.5, 7.5, 8.5 …), then in tenths (M9.11); with the default 4 it is the same as today; no influence on `--font-size` (as `--max-font-size`, FR-LAY-03); notation and range as `--font-size` (0.01–144, up to two decimal places), order-dependent like `-a`, configuration key `min-font-size`; larger than `--max-font-size` is an error (message with the implementation); every message and rule that names the lower limit of 4 pt uses the value of `--min-font-size` instead (e.g. `could not estimate needed font size`, `L lines do not fit …`, `-W`, `--vbox cap`, `--max-len`); implemented with `--max-font-size` in M11.7. |
| Q-138 | 3, 4 | FR-TXT-07 (M11.2), points Q-128 leaves open, implemented with the proposals until the owner decides: (1) `--valign` with `around`, `evenly`, `between`: these distributions use all free space, so `--valign` has no effect there; proposal: no effect and no message (alternative: error or warning when `--valign` applies to such a block). (2) A single line with `between`: no gap to put the space into; proposal: placed by `--valign` (default `center`, so the same as `around`). (3) `--vbox ink` (default, M11.3) and "baseline distance": with `around`, `evenly`, `between` the lines keep their boxes of FR-TXT-05, which stand on the bottom of the ink (descender correction), so `--line-spacing`/`--line-gap` set the distance of the boxes; it is the baseline distance only for lines with the same depth (e.g. `Hxa` above `Hxg`: the baselines are `ofs` closer); with `stack` the baselines are exactly `L` apart; proposal: keep this, `--vbox measure` (M11.3) gives exact baselines for all distributions. (4) Range of `--line-gap` in px (Q-128: "set with the implementation"): proposal 0–300 px (20 mm are 142 px at 180 dpi, 283 px at 360 dpi). (5) Once given, `--line-spacing`/`--line-gap` cannot be reset to "not given" for later blocks (`--line-spacing 1` is explicit: baseline distance N, no longer the measuring-text height H); proposal: accept, as `-a` has no "unset" either. | answered and implemented (2026-12-13, M11.2 addendum: FR-TXT-07, FR-CLI-03, FR-CFG-02); proposals implemented in M11.2; owner (2026-12-13): (2) kept: a single line with `between` is placed by `--valign`; (3) kept; (4) 0–300 px; (5) a reset is wanted: the value `normal` (`--line-spacing normal`, `--line-gap normal`, also as configuration value `"normal"`) returns to "not given" (around/evenly/between: H, stack: max(H, N)); (1) revised: `--valign` has priority: when `--valign` applies to a block (command line or configuration key `valign`, always), `--line-distribution` is ignored for it, with a warning (suppressed by `-q`); the user shall be able to choose between `stack` and `around` (as today) for such a block. Still open: (a) how this choice is made when `--line-distribution` is ignored; (b) how a block gets back to "no `--valign`" after an earlier `--valign` (e.g. `--valign normal`); (c) the text of the warning; (d) whether the default `center` without any `--valign` counts as given (proposal: no).; owner (2026-12-13), (b) and (d): no extra value: `center`, the default, is also the reset: with `--valign center` (or no `--valign`) `--line-distribution` applies fully; only `top` and `bottom` have priority. Proposal for (a) and (c), not objected to: with `--valign top` or `bottom` the block is set as a compact block at the top or bottom edge; `--line-distribution` then only sets how close the lines stand: `stack` at max(H, N) (or exactly L), `around` as dense as today (the boxes of FR-TXT-05 without extra space, or L apart); `evenly` and `between` are ignored with `warning: --line-distribution <value> ignored, --valign <value> applies` (suppressed by `-q`). A compact centered block is `--line-distribution stack` with the default `center`. |
| Q-139 | 3, 4 | FR-TXT-07 (M11.3, `--vbox`), points Q-128 leaves open, implemented with the proposals until the owner decides: (1) `--vbox font`: ink outside the ascender–descender box is rare (some accented capitals, symbols) but possible; proposal: the same rule as for `cap` (automatic size reduced until the ink fits the tape, with `--font-size` an error). (2) `--vbox cap` with several lines: the descenders of a line reach into the capitals of the next line when the boxes stand close (automatic size, `around`); proposal: the automatic size is also reduced until no dots of two lines touch; with `--font-size` `lines <i> and <j> overlap` (with `-f` from M11.4 a warning). (3) `--vbox measure` takes the measuring text of each line (line + suffix, FR-TXT-04), so a block with `Ä` (above the suffix) has a higher box, and so another baseline, than one without (Q-127 holds only for texts within the suffix); alternative: the box of the suffix alone, the same for every text, with accents handled by the rule of (1); proposal: as specified (measuring text). (4) Messages: no new ones, the existing ones of FR-TXT-04 and FR-TXT-05 (`could not estimate needed font size`, `<L> lines do not fit …`, `Font size N too large for L lines`). (5) The bottom of the `cap` box is the bottom of `z` (as the baseline of FR-TXT-05), not the mathematical baseline. | answered; owner (2026-12-13): (1) `font` shrinks like `cap` (as implemented); (2) changed: with `cap` dots of two lines may touch (side by side, also diagonally); only if they overlap (an inked pixel of both lines) the automatic size is reduced, with `--font-size` `lines <i> and <j> overlap`; owner (2026-12-13): the check for an explicit `L` (`--line-spacing`/`--line-gap`, FR-TXT-07 "Overlap") behaves the same, touching dots are allowed, only overlapping ones are an error; with `-f` (M11.4, Q-131) both errors become warnings, as FR-TXT-07 already says; (3) changed: with `measure` the measuring text is extended by `ÄÖÜ` (only for `measure`, `ink` stays C-compatible), so German texts share one baseline; cost: a smaller font for every text (Roboto 30 pt: ASCII box 76 px, with `ÄÖÜ` 82 px, about 8 %; `É` 85 px and `Å` 87 px were not added, such texts form their own baseline group); (4) no new messages; (5) the bottom of the `cap` box is the bottom of `z`. Changes (2), including the explicit `L`, and (3) implemented (2026-12-13). Open point of the horizontal rule: Q-140. |
| Q-140 | 4 | FR-MD-04, FR-TXT-07 (Q-139): with `--vbox cap` (and an explicit `L` below the line height) lines stand so close that a horizontal rule between them crosses descenders or touches accents (golden image `fr-txt-07-vbox-cap-markdown`: the rule crosses the `g` of `**Hg**` and touches the dots of `Äb`); the overlap check covers only text lines, not the rule. Proposal: the rule counts as a line of its own in the check: if one of its pixels is inked by a text line, the automatic size is reduced, with `--font-size` `lines <i> and <j> overlap` (message open, e.g. `horizontal rule overlaps line <i>`); alternative: keep it, the user sees it in the preview. Owner (2026-12-13): the rule takes part in the overlap check (FR-TXT-07) whenever lines may overlap (`--vbox cap`, explicit `L` below the line height): if a pixel of the rule is inked by a text line, the automatic size is reduced as for overlapping lines; touching (side by side, also diagonally) is allowed, as for lines (Q-139); with `--font-size` the message is `horizontal rule overlaps line <i>` (1-based number of the text line, rules not counted, as FR-TXT-04), exit 1, followed by `could not render text` as for the other text errors; with `-f` (M11.4, Q-131) a warning. Implemented (2026-12-13). | answered |
| Q-141 | 2, 3 | FR-TXT-07, FR-CLI-03, FR-CFG-02 (owner idea 2026-12-13): the characters that `--vbox measure` adds to the measuring text (Q-139 (3): fixed `ÄÖÜ`) become a user option. Owner (2026-12-13): name `--measure-extra <characters>` (configuration key `measure-extra`), global (not order-dependent); it counts only with `--vbox measure` (`ink` stays C-compatible, `font` and `cap` do not use the measuring text); the value replaces the fixed characters, default empty, so without the option `measure` measures the line plus ASCII only (this revises Q-139 (3); `--measure-extra ÄÖÜ` gives the behaviour implemented for Q-139). Open, with proposals: (1) value: any text without line break, taken as it is (no Markdown, no escapes), at most e.g. 100 characters; an empty value is allowed (reset of the configuration key); (2) characters the font lacks: as for the text, the fallback glyph is measured, no message; (3) `--measure-extra` without any `--vbox measure`: no warning (it may come from the configuration file); (4) Markdown (FR-MD-06): appended after the ASCII suffix in the face of the suffix, as today. Owner (2026-12-13): proposals (1)–(4) confirmed; implemented (2026-12-13). | answered |
| Q-142 | 2, 7 | FR-PRN-05, FR-CLI-13, FR-CFG-02, Q-128 (`--vmargin`, M11.5): owner request (2026-12-13): `--vmargin` and `--margin` are generalized: one value means both ends (symmetric, as today), two values set the two ends separately. Owner (2026-12-13): (1) notation `<length>:<length>` (`,` is the decimal separator of FR-CLI-13), each value with its own optional unit, e.g. `--vmargin 1:2` (top 1 mm, bottom 2 mm), `--margin 3mm:10mm` (before 3 mm, after 10 mm); (2) `--margin` with two different values on the printer: the smaller value is sent with `ESC i d` (ref. 4), the difference is added as white raster lines at the end with the larger margin (they count for the maximum label length, FR-PRN-06); (3) with `--chain` each label keeps its margins: between two labels the margin after the first plus the margin before the second; (4) configuration keys `margin` and `vmargin`: a single value as today, or a string in the notation of the command line (`"3mm:10mm"`), or an array of two values (`[3, 10]`, numbers in mm or strings with unit). Further points: (a) "before" is the start of the label (left in the PNG and the preview, printed first), "after" its end; for `--vmargin` the first value is the top (the first row of the image); (b) every value has the range of the single value (V21 for `--margin`: 2–127 mm, 14–900 px, with `--high-resolution` 28–1800 px; `--vmargin` as Q-128) and the message names the option and the whole value as given; for `--vmargin` the sum must leave at least one dot; (c) `--feed <dots>` (C name) keeps one value; (d) milestone: with M11.5 (`--vmargin`), `--margin` in the same step. Owner (2026-12-13): proposals (a)–(d) confirmed. Implemented in M11.5 (2026-12-13, FR-OUT-06, FR-PRN-05). | answered |
| Q-143 | 3, 4 | FR-TXT-07, FR-TXT-04, FR-MD-06, V26, Q-128 (`--tight-lines`, M11.6): Q-128 says `--tight-lines` only changes the automatic font size: the minimum baseline distance becomes P = cap height (top of `H`) + descender (bottom of the measuring text below the baseline) instead of H. Challenge before M11.6 (NFR-09), open: (1) placement: today the boxes of `around`, `evenly`, `between` stand at least the box height `max_height` apart, so the larger font of the size search does not fit and gives `Font size N too large`; proposal: P is also the box distance `p` for every distribution (as an explicit `L`), with `stack` the baseline distance is exactly P (instead of max(h, N)), and P also applies with `--font-size` (only the size search is skipped); (2) `--vbox`: with `cap` the box (cap height) is already smaller than P, with `font` larger; proposal: P = min(h, cap height + descender), so `--tight-lines` never moves lines apart and has no effect with `cap`; (3) overlapping ink with the automatic size (Q-128 (c): error naming the lines): proposal as `--vbox cap` (Q-139): the automatic size is reduced in steps of 0.1 pt until no pixel is inked by two lines (touching allowed), the error `lines <i> and <j> overlap` only with `--font-size`, with `-f` a warning; (4) together with `--line-spacing`/`--line-gap` (Q-128 (a): error): proposal: checked per text block after the order-dependent options and the configuration keys are applied, message `--tight-lines cannot be combined with --line-spacing or --line-gap`, exit 1 (new validation V30); the value `normal` (Q-138) resets them; (5) Markdown: cap height from the regular face of `--font`, descender from the measuring texts of FR-MD-06, horizontal rules as in Q-140. | answered (owner, 2026-12-13): all proposals: (1) P is the box distance of every distribution and the baseline distance of `stack`, also with `--font-size`; (2) P = min(h, cap height + descender); (3) the automatic size is reduced as with `--vbox cap`, the error only with `--font-size`, with `-f` a warning; (4) V30 as proposed; (5) Markdown as proposed. Implemented in M11.6 (2026-12-13, FR-TXT-07, V30). |
| Q-144 | 2, 3, 5 | FR-LAY-02, FR-LAY-03, FR-TXT-04, FR-CLI-08, Q-133, Q-137 (M11.7): challenge before M11.7 (NFR-09), open details: (1) resetting the order-dependent value options for the following blocks (switches have `--no-…`, Q-133 (1)): proposal: the value `none` for `--max-len` and `--max-font-size` (as `normal` of Q-138, also as configuration value `"none"`), `--min-font-size 4` returns to the default; (2) message for a text block longer than `--max-len` (at `--min-font-size` or with `--font-size`; Q-133 (2): lengths in mm and px): proposal `text '<first line>' is longer than --max-len: <a> mm (<p> px), --max-len <b> mm (<q> px)`, exit 1, with `-f` `warning: … , clipped`; mm with one decimal place; (3) `--min-font-size` larger than `--max-font-size` (Q-137: error): proposal: checked per text block after the order-dependent options and the configuration keys (as V30), new validation V31 `--min-font-size <a> is larger than --max-font-size <b>`, exit 1; (4) the search grid with decimal limits (Q-137: from `--min-font-size` in whole points, then tenths): proposal: the candidates are min, min + 1, … up to the last ≤ max, then tenths above it up to ≤ max, and at the end `--max-font-size` itself if it lies between two candidates (e.g. min 4, max 9.25: … 9, 9.1, 9.2, 9.25); (5) order when both fail at `--min-font-size`: proposal: the height first (`could not estimate needed font size` / `<L> lines do not fit …`, FR-TXT-04), the length of (2) only if the height fits. | answered (owner, 2026-12-13): (1) as proposed: `none` for `--max-len` and `--max-font-size` (also configuration value `"none"`), `--min-font-size 4` is the default; (2) as proposed, with the first line of the block; (3) as proposed (V31); (4) only the grid: `--max-font-size` is an upper limit, a value between two candidates is never chosen itself (min 4, max 9.25: … 9, 9.1, 9.2); (5) as proposed: the height first. The questions for M11.7 are answered. Implemented in M11.7 (2026-12-13, FR-LAY-01–03, FR-CLI-08, FR-TXT-04, V31). |
| Q-145 | 2, 3, 5 | FR-LAY-04, FR-CLI-08, Q-130, Q-131 (M11.8, `--fixed-len`): challenge before M11.8 (NFR-09), open details: (1) reset and range: proposal: `--fixed-len none` (also configuration value `"none"`) as `--max-len` (Q-144 (1)); range and conversion as `--max-len` (FR-LAY-01: 1–1000 mm or 1–14172 px, mm with the dpi along the tape); (2) message (Q-131 (1) gave `text is longer than --fixed-len: 62.3 mm (441 px), given 60 mm (425 px)`): proposal the same form as `--max-len` (Q-144 (2)): `text '<first line>' is longer than --fixed-len: <a> mm (<p> px), --fixed-len <b> mm (<q> px)`, with `-f` `warning: …, clipped`, clipped by `-a` as `--max-len`; (3) `--fixed-len` and `--max-len` for the same block (Q-130: error): proposal: checked per text block after the order-dependent options and the configuration keys (as V30, V31), new validation V32 `--fixed-len cannot be combined with --max-len`, exit 1; (4) placement in the segment: proposal: `-a left` the block at the start, `right` at the end, `center` in the middle with an odd white pixel at the end; across the tape the block keeps its rows (the segment has the tape width); `--fixed-len` applies to text blocks only (also `-m`), not to images, QR codes, marks and padding (as `--max-len`, Q-133 (2)). | answered (owner, 2026-12-13): (1)–(4) as proposed: `--fixed-len none`, range and conversion as `--max-len`; the message in the form of `--max-len`; V32 `--fixed-len cannot be combined with --max-len`; placement by `-a`, text blocks only. The questions for M11.8 are answered. Implemented in M11.8 (2026-12-13, FR-LAY-04, V32). |
| Q-146 | 2, 5 | FR-LAY-05, FR-CLI-08, V16, V18, V20, Q-132, Q-133 (M11.9, `-W`): challenge before M11.9 (NFR-09), open details: (1) switch: proposal: `-W`/`--wrap` order-dependent like `-a` (Q-133 (1)) with `--no-wrap`, configuration key `wrap` (true/false); V16 (`--wrap` without `--max-len` or `--fixed-len`, message `Option --wrap requires --max-len or --fixed-len`) and V20 (`-m` with `-W`) are checked per text block after the order-dependent options and the configuration keys (as V30–V32), V16 also when `wrap = true` comes from the configuration file; (2) a word longer than the length even at `--min-font-size` (Q-132: error, with `-f` warning and clipping): proposal `word '<word>' is longer than --max-len: <a> mm (<p> px), --max-len <b> mm (<q> px)` (or `--fixed-len`), exit 1; with `-f` `warning: …, clipped`, the block is rendered at `--min-font-size` with the long word on a line of its own and clipped by `-a` as FR-LAY-02; (3) `-W` with `--font-size` (no size search): proposal: the smallest n whose balanced line breaks fit the length at this size; if the n lines are higher than the tape: `Font size N too large for L lines` (FR-TXT-05, `-f` clips); (4) balanced breaks with the same widest line: proposal: among them the one with the most even lines (smallest sum of the squared free space of the lines), on a further tie the later breaks; leading and trailing whitespace of a line is dropped, several whitespace characters become one (Q-132). | answered (owner, 2026-12-13): (1)–(4) as proposed: `--wrap`/`--no-wrap` order-dependent, configuration key `wrap`, V16 and V20 per text block; `word '<word>' is longer than --max-len: …` (or `--fixed-len`), with `-f` a warning and clipping; with `--font-size` the smallest n that fits; on a tie the most even lines, then the later breaks. The questions for M11.9 are answered. Implemented in M11.9 (2026-12-13, FR-LAY-05, V16, V20). |
| Q-147 | 2, 5 | FR-LAY-06, FR-LAY-07, FR-CLI-08, V15, V16, V18, Q-133, Q-134 (M11.10, `-r`, `--rotate-repeat`, `--angle`): challenge before M11.10 (NFR-09), open details: (1) options: proposal: `-r`/`--rotate` with `--no-rotate`, `--rotate-repeat` with `--no-rotate-repeat` and `--angle <degrees>` are order-dependent like `-a`, configuration keys `rotate`, `rotate-repeat` (true/false) and `angle`; both switches for one block: V15 per text block (as V30–V32); `--angle` on the command line without any rotated text block: new validation V33 `Option --angle requires --rotate or --rotate-repeat` (a block that is not rotated just ignores the angle, the key `angle` alone is no error); (2) layout of the unrotated block (Q-133 (3): the options apply before rotating; with 90° and 270° its width becomes the height across the tape): proposal: the block is set as a text block whose "tape" is the label length: with `--fixed-len` exactly L long, so `--valign` and `--line-distribution` place the lines along the label; with `--max-len` or without a length compact (the lines at their minimum distance P of FR-TXT-07, no free space), at most L long; across the tape the widest line must fit the space between the `--vmargin` margins and the block is padded to it by `-a` (before rotating); the automatic font size is the largest size of the grid at which both fit; too long at `--min-font-size`: `text '…' is longer than --max-len: …` (FR-LAY-02, `-f` clips); too wide: `could not estimate needed font size`; with 180° the block is set as normal text and turned; (3) `--rotate-repeat` spacing (FR-LAY-07 today: block height + line spacing): proposal: the copies continue the line grid, period = lines · P (as if the text went on as further lines); copies from the start of the segment while they start before L, the last one clipped (no message, Q-131 (3)(c)); with 180° along the label with the width of a space between the copies; (4) V18 (`-W` with `-r`/`--rotate-repeat`) and V16 for `--rotate-repeat` (`Option --rotate-repeat requires --max-len or --fixed-len`) per text block as V16 of M11.9. **Answer (2026-12-13):** (1) as proposed; (2) as proposed; (3) line grid as proposed, period = lines · P; this is what `pt-p710bt-label-maker` does in effect (period = ink height of the block + ink gap of two lines measured with `FOO`, about lines · P, longer by the descender if the text has one), here exact and without depending on descenders; (4) as proposed. | answered |
| Q-148 | 2, 5 | FR-LAY-08, FR-CLI-08, V16, V17, V19, Q-130, Q-131 (3)(a), Q-134, Q-15 (M11.11, `-F`, `--cable-diameter`, `--no-fold-marks`): challenge before M11.11 (NFR-09), open details: (1) options and checks: proposal: `-F`/`--flag` with `--no-flag`, `--fold-marks`/`--no-fold-marks` and `--cable-diameter <length>` (`none` = 10 % of W) order-dependent like `-a`, configuration keys `flag`, `fold-marks`, `cable-diameter`; `-F` needs `--max-len` or `--fixed-len` (V16: `Option --flag requires --max-len or --fixed-len`); V19 checked as V33: `--cable-diameter`, `--fold-marks` or `--no-fold-marks` on the command line without any `-F` text block (the keys alone are no error); `--angle` with `-F` (Q-134): new V34 `Option --angle can't be used with --flag` for a `-F` text block to which an `--angle` of the command line applies (the key `angle` is ignored for `-F`); (2) geometry: proposal: the segment is exactly W long (also with `--max-len`); wrap area w = round(π · diameter) px along the tape (FR-LAY-01), without `--cable-diameter` floor(W / 10); halves h = floor((W − w) / 2), the odd px goes to the wrap area; fold marks 0.3 mm wide (at least 1 dot) at the inner end of each half, `[h − m, h)` and `[W − h, W − h + m)`, 12.5 % of the tape width long at the top and bottom edge of the whole tape (not inside `--vmargin`, like `-c`); text space t = h − m − 1 mm with fold marks, otherwise t = h; t < 1 px: `flag label of <a> mm (<p> px) is too short for a wrap area of <b> mm (<q> px)`, exit 1 (also with `-f`); (3) the copies: proposal: without `-r` each copy is the block laid out as with `--max-len t` (FR-LAY-02, largest size; with `-W` wrapped into t, FR-LAY-05; also `-m`), both copies the same, the same orientation, placed by `-a` mirrored (Q-130), across the tape as a normal text block (FR-TXT-07, `--vmargin`); too long at `--min-font-size` or with `--font-size`: `text '<first line>' is longer than half of the flag: <a> mm (<p> px), half <b> mm (<q> px)`, with `-f` a warning and the copy clipped by `-a` (the outer end stays with `left`); with `-r` the unrotated block as FR-LAY-06 with the length t (compact), the left copy turned clockwise, the right one counterclockwise (top edge to the middle), `-a` across the tape; (4) with `-r`, which `--valign` puts the copies at the outer ends (Q-130: the position along the tape by `--valign`): proposal: `top` = inner end (the top edge of the unrotated block faces the wrap area), `bottom` = outer end, `center` = middle. **Answer (2026-12-13):** (1)–(4) as proposed. The questions for M11.11 are answered. | answered |
| Q-149 | 8, 9 | FR-OUT-05, E19 (owner, 2026-12-19): on the PT-P710BT every strip of several copies starts with about 23 mm of blank tape, also the second strip and the strip after the cut of `--auto-cut` (device tests U12, U13). Cause: the cutter sits about 25 mm after the print head. After every `1A` this piece is blank; with `ESC i M 40` the printer cuts it off before the label, without it stays attached (C0, C6; so E19 "visibly changes nothing" is wrong). Strips have no `ESC i M`, because auto cut would cut after every copy (A2), and each is a job of its own (Q-121 (a)). Open: (1) reference models: (a) one page per strip: the copies are joined into one image, with the two margins as white lines between them, sent as the sections of `-C`: `ESC i M 40` in every page, `0C` between the strips, `1A` at the end (device test T1), so the blank tape comes once at the start, cut off, and the cut of its own of Q-123 (2) is not needed; (b) as today. (2) A single strip of all copies (`--cut-every 0`) without `--auto-cut`: (a) as a single label: no `ESC i M`, the blank tape stays attached; (b) always `ESC i M 40`. (3) A strip longer than the maximum of FR-PRN-06: (a) pages and jobs as today; (b) error | answered (owner, 2026-12-19): (1) (a), (2) (a), (3) (a); U12 imitated with `-t Strip -p 4 -t Strip -C -t Strip` prints as expected; implemented (2026-12-19); replaces Q-121 (a) and Q-123 (2) for reference models except for strips that are too long (FR-OUT-05) |
| Q-150 | 9 | Owner (2026-12-19, device tests T1–T3): the last `0` of the second line is one dot narrower on all labels, also on the one of `ptouch-print`, and with `--high-resolution` its right edge is missing. The rendered images are correct (all `0` identical), so the printer loses one raster line. Place: about 146–150 dots (21 mm) after the start of the image, with `--high-resolution` about 1 mm later, as its default margin is 1 mm shorter. Assumption: with auto cut (`ESC i M 40`) the printer stops there, because the start of the label has reached the cutter, cuts the blank tape or the previous label off, and starts again about one dot short. Device tests Y1 and Y2 (2026-12-19) confirm it: without auto cut no line is missing, with a larger `--margin` the place moves as calculated. (1) Is the assumption right? Answered: yes. Open: (2) (a) document it (README: without `--auto-cut` nothing is cut while printing; `--margin` moves the place); (b) compensate it by sending the raster line at this place twice (needs the exact place, measured on the device); (c) nothing. Owner (2026-12-19): test (b); if it works, as a new option; the README explains the effect in any case, with the option or as in (a). Device tests Z1–Z5 (2026-12-19): the place is always the same, 161 dots of 1/180 inch (22.7 mm) after the cut, i.e. line 161 minus the margin (147 with the default margin, 122 with `--margin 5.5`, 154 with `--high-resolution`); the amount varies between 0.4 and 1.3 dots (average 0.8), so one line sent twice leaves at most about 0.6 dots. Device tests Z6–Z8 (2026-12-19): with the line sent twice no step of the pattern is missing and the last `0` is as wide as the others. Brother: the reference does not mention the effect (2.3.4 names only the position of the cutter as the reason for the minimum length; 4 "ESC i M", "ESC i K", "ESC i d" say nothing about a stop while printing), and no support page of Brother that describes it was found. The software of Brother does not compensate it: a label of Design&Print 2 2.8.1 shows the same loss of about 0.7 dots (device test Z11, 2026-12-19). (3) Answered (owner, 2026-12-19): `--compensate-cut`, `--no-compensate-cut`, configuration key `compensate-cut`, default off (bytes as C); only with auto cut and only on the PT-P710BT, the only model measured, others get a warning; with `--high-resolution` two lines are doubled; README section with cause, option and the alternative `--no-auto-cut`. (4) Answered by measurement: the place with `--high-resolution`: lines 153 and 154 in 1/180 inch are affected; doubling line 154 restores the length, but line 153 is still lost (device tests Z9, Z10, 2026-12-19). With line 153 doubled (lines 306 and 307 of 1/360 inch) no step is missing on three labels (device test Z12, 2026-12-19). So the doubled line is 161 − margin, and with `--high-resolution` the two lines from 320 − margin (margin in dots of the resolution; other margins than the default are measured only without `--high-resolution`, Z3). Implemented as M9.12 (FR-PRN-10), confirmed with the option itself (device tests Z13, Z14, 2026-12-19). | answered |
| Q-151 | 7, 9 | FR-INF-01, FR-STS-01, Q-56, Q-95: device test I2 (2026-12-19): with the cover open `--info` prints only `no media` and ends with an error. The PT-P710BT answers the status request with status type `02` (error), and FR-STS-01 stops on it on the first status, also for `--info`; but according to Q-56 and Q-95 `--info` shows the error bits. So the names after `error = …` only appear if the printer sets the bits in a normal reply (type `00`). The same applies to `-w` with the tape width from the printer (Q-56: ignores the error bits). (1) Should `--info` show the information with status type `02` too, with `error = 0x0001 (no media)` and exit 0? Proposal: yes, as C, which does not evaluate the status type; printing and `--cut` still stop. (2) `-w` without `--force-tape-width`: proposal: continue if the status contains a known tape width, otherwise the error text as today. (3) The PT-P710BT reports an open cover as "no media" (device tests U9, B8, I2), so the message misleads. Proposal: `no media (no tape or cover open)` for this bit when an operation stops; the name in `--info` stays `no media`. (1)–(3) answered (owner, 2026-12-19): as proposed (FR-STS-01, FR-INF-01), confirmed by device test I3. (4) Without tape or with the cover open the printer reports the width 0 mm, and `--info` prints `unknown tape width of 0mm, please report this.` as C (FR-USB-03), although there is nothing to report. Proposal: leave the message out if the status reports "no media" (error bit) and the width 0. Answered (owner, 2026-12-19): yes (FR-USB-03). | answered |
| Q-152 | 2, 7, 8 | FR-MRK-04, FR-CLI-03, FR-CLI-13, FR-OUT-06, FR-PRN-07 (`--vline`): owner request (2026-12-19): print a vertical line of 1 px from bottom to top, repeatable for a thicker line or a bar; ideas of the owner: something like HTML (`<vline>`) or an option. Considered: a tag in the text needs an exception to Q-69 (inline HTML is text) and an escape, and it is unclear how a line in one text line of a block spans the whole height; the character `\|` does not span the tape (61 of 76 px, 5 px wide), and `│` and `█` are missing in Roboto. Open: (1) syntax: (a) an option `--vline[=<length>]`, 1 px without a value; (b) two options, `--vline` (1 px) and `--bar <length>`; (c) a tag in the text; proposal: (a). (2) Does `--vmargin` shorten the line? Proposal: yes, unlike `-c`; the default 0 gives the full height. (3) `--high-resolution`: is 1 px one raster line (0.07 mm) or as wide as at normal resolution (0.14 mm)? Proposal: one raster line, as `-p`. (4) Range: proposal: as `--pad`, 0.1–100 mm or 1–1000 px, with an error like V27. (5) Scope: only `--vline`, or also a frame around the label (`--frame`) and white on black (`--invert`) as sub-steps of their own? Dashed, dotted, gray or hatched lines later. Answered (owner, 2026-12-19): (1)–(4) as proposed (FR-MRK-04); (5) `--vline` and `--invert` (M12.1, M12.2), no `--frame`; the details of `--invert` are Q-153. | answered |
| Q-153 | 2, 6, 7, 8, 15 | FR-OUT-07, FR-CFG-02, V26 (`--invert`, M12.2): owner (2026-12-19, Q-152 (5)): white on black. Challenge before M12.2 (NFR-09), open: (1) Scope: (a) order-dependent `--invert`/`--no-invert` for the following jobs, so that a label can have black and normal parts; (b) global for the whole label; proposal: (a), with the configuration key `invert`. (2) Area: the whole `print_width` over the length of the job, so that the space of `--vmargin` is black too, or only the space between the margins? Proposal: the whole `print_width`; otherwise the text would touch the edge of the black area. (3) `-p` and `--vline`: proposal: inverted too (black space, white line), so that `--invert -p 2 A -p 2` gives a black field with space around the text. (4) QR codes: many scanners do not read white on black; proposal: never inverted. (5) Images (`-i`, `-I`): proposal: inverted. (6) Cut mark `-c`: proposal: not inverted. Middle mark `-M`: it is drawn after the composition and would be invisible on black; proposal: drawn in the opposite color of the ground. (7) The margins of the printer (`--margin`) stay white; proposal: documented only. (1)–(7) answered (owner, 2026-12-19): as proposed (FR-OUT-07). | answered |
| Q-154 | 2, 7, 8, 9 | FR-OUT-08, FR-PRN-01, FR-MRK-04, FR-OUT-07, E13 (`--full-width`, M12.3): owner (2026-12-19, device test V1): `--vline` does not reach the edges of the tape, also with `--vmargin 0`. Cause: `print_width` is the width of appendix B, 76 dots on 12 mm, while the tape is 84 dots wide (11.9 mm, ref. 2.3.2); 0.6 mm stay white at each edge. Device test W1: on 12 mm all 128 pins print without a margin and without smearing (one test); on 24 mm the print head is narrower than the tape (128 of 170 dots), about 3 mm always stay white. Open: (1) What is printed up to the edge: (a) only `--vline` and the ground of `--invert`, text, images and QR codes stay in `print_width`; (b) everything, i.e. a larger `print_width`, so larger text that the edge may cut off; proposal: (a). (2) Scope: global or order-dependent like `--vmargin`? Proposal: global, with the configuration key `full-width` and `--no-full-width`. (3) Width: the tape width in dots of ref. 2.3.2 (3.5 / 6 / 9 / 12 / 18 / 24 mm: 24 / 42 / 64 / 84 / 128 / 170) plus an overlap for a tape that does not run exactly centered, at most the print head; proposal: 4 dots per edge, to be confirmed by a device test on 12 mm. (4) Wear: dots beside the tape heat the print head without tape and may soil head or platen roller; W1 does not answer this. Proposal: off by default, with a note in the README. (5) Default: should `--invert` switch it on? Proposal: no. (6) `--vmargin` other than 0: proposal: its margins count from `print_width` as today and win, so a line shortened by `--vmargin` is not extended at that edge. (7) `-w`, `-P`: proposal: the image shows the width of the tape (84 rows on 12 mm) without the overlap; `-L` and `--force-tape-width`, where the tape is not known: error. (8) Models: only those whose reference gives the tape width in dots, others a warning and ignored? Proposal: yes; 9 and 18 mm are not tested on the device. Answered (owner, 2026-12-19): (1) (b), everything: text, images and QR codes too; (7) the preview works with `--full-width`, without a printer as well (`-w` with `--force-tape-width`); the rest as proposed. Consequences of (1): `--vmargin` counts from the edge of the tape, not from the former `print_width` (6), and the overlap (3) applies only to `--vline` and the ground of `--invert` (FR-OUT-08). | answered |
| Q-155 | 2, 3, 5 | FR-LAY-09, FR-LAY-06, FR-TXT-07, FR-CLI-08, FR-CLI-06, FR-CFG-02 (`--vertical`, M12.4): owner request (2026-12-19, with a photo of a label): text in vertical direction, letters upright one below the other along the tape, two lines as two columns. Today only by hand: `-r` with a monospaced font and the text transposed into rows (`V 0\ne 1\n…`); leading spaces do not count (FR-TXT-05), so a longer second column only fits with `-a right`, and two `-t` follow each other along the label instead of forming columns. Estimated from the photo: letter distance about 1.4 × font size (about 1.2 × the normal line spacing), column distance about the normal line spacing (`--line-distribution stack`). Open: (1) name: proposal `--stacked`/`--no-stacked` without short option; not `--vertical`, too close to `--valign` and `--vmargin`. (2) Axes of the placement options: (a) they follow the reading direction: `-a` along the label, `--valign`, `--line-distribution`, `--line-spacing`, `--line-gap` across the tape between the columns; (b) they follow the upright block as with a transposed `-r`: `-a` across, the others along. Proposal: (a), as a line of the text stays a line for all options. (3) Letter distance: proposal: normal line spacing and a new option `--letter-spacing <factor>` (0.5–5); alternatively 1.2 as default, as on the photo. (4) Spaces: (a) an empty place of full height; (b) half height. Proposal: (a), the columns keep the same grid. (5) `-a center` with columns whose lengths differ by an odd number of characters: (a) exactly centered, the column is half a letter distance off the grid of the others; (b) rounded to the grid. Proposal: (a). (6) Combinations: proposal: first version without `-r`, `--rotate-repeat`, `-W`, `-F` and `-m` (error); `-m` with bold and italic and `-F` are possible extensions. With `markdown = true` in the configuration file `--no-markdown` is then needed, as with `-W` (V20). (7) `--vbox`, `--tight-lines`, `--measure-extra`: proposal: error on the command line, ignored from the configuration file. (8) `--angle`: proposal: `90` (default) and `270`, `180` is an error. (9) Milestone: own milestone or a sub-step of an existing one? | answered (owner, 2026-12-19): (1) `--vertical`/`--no-vertical`; (2) in the end both keep their direction on the tape: `-a` along the label, `--valign` across the tape; `--line-distribution`, `--line-spacing`, `--line-gap`, `--tight-lines`, `--vbox` and `--measure-extra` act on the distance of the letters; with `--fixed-len` only `evenly` and `between` spread the letters, otherwise `-a` places the block; (3) no option of its own, `--line-spacing`; new is `--column-gap <length>` for the distance of the columns, default half the font size (as on the photo); (4) (a); (5) (a), exactly centered; (6) error with `-r`, `--rotate-repeat`, `-W`, `-F` and `-m`, `--no-markdown` has to be added with `markdown = true`; (7) superseded by (2), these options work; (8) as proposed; (9) M12.4; implemented as FR-LAY-09 |
| Q-156 | 2, 3, 4, 14 | FR-TEX, FR-MD-01, FR-TXT-01, NFR-11 (M12.5): owner request (2026-12-20): LaTeX notation. Library or own parser, which library, relation to `-m`? Compared on 2026-12-20: RaTeX 0.1.16 (1,629 stars, 745,000 downloads of `ratex-layout`, since 2026-03, MIT; KaTeX fonts only, `\ce`, clean layout in the test; `thiserror` 1 as duplicate) and `latex-rust` 3.0.3 (8 stars, 67,000 downloads, since 2026-09, does not meet NFR-11; any font with a MATH table, e.g. Noto Sans Math, that suits Roboto better; no `\ce`, `\vec` and fractions set less well; pins `skrifa` 0.39 next to 0.50). Rejected before: `pulldown-latex` (archived), `unicodeit` (Unicode only, license LPPL). Answered (owner, 2026-12-20): a library, RaTeX; formulas in Markdown too; sub-step M12.5; `\ce` was first to be switched on, then left out (Q-157 (9)). It is encapsulated so that a later change stays possible (FR-TEX-04). | answered |
| Q-157 | 2, 3, 4, 5 | FR-TEX-01…03 (M12.5), open: (1) Name: proposal `--latex`/`--no-latex` without short option, global like `-m`, configuration key `latex`; formulas apply with `-m` without `--latex`. (2) Delimiters: proposal: the rule of FR-TEX-01, so that prices such as `5 $` stay text. Existing labels with `-m` that contain `$x$` change. (3) `\n` inside a formula does not split the line; proposal: yes. Consequence: `US$\nCA$` with `-m` becomes the formula `\nCA` and an error; `\$` avoids it. (4) Size: 1 em = font size of the line, a fraction reduces the whole block; proposal: yes, no option to scale formulas; `\displaystyle` works in the formula. (5) Missing characters: (a) error `no glyph for '<character>' in formula '<formula>'`; (b) taken from `--font`, the library accepts measures of a fallback font, and the error only if it is missing there too; proposal: (b). Text outside formulas prints an empty box for characters missing in the font (e.g. `→` in Roboto) without a notice today; proposal: a question of its own, not part of M12.5. (6) Weight: the strokes of the KaTeX fonts are thin; proposal: the same `--text-threshold` as text, decided after the prototype and a device test. (7) `\color`, `\colorbox`: (a) error `colors are not supported in formulas`; (b) ignored, everything black; proposal: (a). (8) Styles around a formula with `-m`: proposal: `++` and `~~` apply to the formula, bold and italic do not change it. (9) Size of the program: `\ce` enlarged a test program by 2.5 MB (1.9 to 4.4 MB), the fonts add 0.5 MB; the release binary has 7.2 MB today. Accepted? Answered (owner, 2026-12-20): (1) as proposed, but `-m` does not switch formulas on: they apply only with `--latex`, then in Markdown too; (2), (3), (5)–(8) as proposed; (9) `\ce` is left out for now; (4) as proposed: text and formulas have the same size, not a formula reduced on its own next to larger text. (6) decided by the owner (2026-12-20) after the prototype and a device test on 12 mm tape with 24 px lines: threshold of text (44 %) and strokes of at least 1 dot (FR-TEX-03). Of 10 symbols in 261 sizes (4–30 pt) a stroke was missing in 234 cases with 44 % (up to 11.7 pt), 107 with 36 % (up to 9.4 pt) and 9 with the minimum stroke (up to 4.8 pt, only in an index). | answered |
| Q-158 | 14, 18 | NFR-15, FR-PLT-06: `pt-print.exe` of the release v0.2.3 does not start on the owner's Windows PC (`0xC0000135`): it needs `VCRUNTIME140.dll` of the Visual C++ Redistributable, which does not come with Windows. Options: (a) link the C runtime statically; (b) document the Redistributable as a requirement; (c) ship the DLL in the ZIP; (d) build the release with MinGW. | answered: (a), with a check of the DLL imports in CI and in the release workflow (ADR 0020, 2026-12-20) |
| Q-159 | 2, 14 | FR-CLI-05, NFR-07: the options in `--help` and the functions under "Usage" in the README stand in the order in which they were added; "print commands" has grown to about 55 options, among them global ones, and related options stand apart (`--font-size` and `--max-font-size`). Regroup them along the way to the label, although the groups then differ from the C version? | answered (owner, 2026-12-20): yes, with the groups of FR-CLI-05; `--compress` belongs to "printer connection" |
| Q-160 | 18 | FR-PLT-06: `brew install --formula packaging/homebrew/pt-print.rb` of the README fails (owner, macOS, 2026-12-20): Homebrew takes the path for a formula of the tap `packaging/homebrew`. From a local tap the formula works. Options: (a) the repository is its own tap, the formula moves to `HomebrewFormula/`; (b) a separate repository `homebrew-pt-print`; (c) document the local tap. | answered: (a) (owner, 2026-12-20) |

---

## 17. Graphical user interface (later version, not version 1)

Priorities in this order: **low effort and good comprehensibility**, running on KDE (priority) and GNOME on **Wayland** (priority) or X11, native look last.

### FR-GUI-01 Scope
- Compose a label from jobs as in the CLI: text blocks (multi-line), images (`-i`/`-I`), cutmark, padding; change order via up/down or drag & drop; remove jobs.
- Global settings as in the CLI: font, font size, font margin, alignment, Markdown, middle mark, layout modes with their parameters, copies, `--chain`, `--auto-cut`.
- Choose target: USB (automatic), Bluetooth (MAC, channel, model), `lp` (dpi, width, options), or PNG only.
- **Live preview**: the image is re-rendered on every change (via `pt-print-core` with `pt-print-render`, thus identical to the CLI result) and shown in original pixels as well as zoomed; the length in mm is shown.
- Tape width: read from the printer (button "Query printer", shows the info from FR-INF-01) or choose manually (corresponds to `--force-tape-width`).
- Actions: print, cut (FR-CUT), save PNG, show supported printers.
- The **equivalent CLI command** is shown and can be copied (helps understanding and scripting).
- Validations and messages as in the CLI (FR-CLI-06, FR-STS-01); errors appear in the user interface, not only on stderr.
- Printing and printer communication run in the background; the user interface stays usable and shows the progress.
- Language English, without translation (as CLI, chapter 11).

### NFR-GUI-01 Technology
- Code exclusively in **Rust**: no C++, no QML, no HTML/JS/CSS. Native system libraries that the toolkit itself needs (e.g. graphics drivers, Wayland/X11) are allowed.
- MUST run on KDE Plasma and GNOME on **Wayland** (natively, without XWayland). X11 SHOULD work, but has lower priority; bugs only on X11 do not block a release.
- Wayland specifics are taken into account: HiDPI/scaling (sharp preview), clipboard for the CLI command, file dialogs via XDG Desktop Portal (needed under Flatpak).
- Selection of the toolkit via ADR according to NFR-11 and these criteria (weighted in descending order): low effort, comprehensibility of the code, native Wayland support, testability, maintenance and adoption, look.
- Candidates:

| Toolkit | Advantages | Disadvantages |
|---|---|---|
| **`egui` / `eframe`** (recommendation) | Very little code, "immediate mode" is easy to understand, images/preview simple, UI tests possible with `egui_kittest` | Own, non-native look; complex layouts less elegant |
| `iced` | Clear Elm architecture (state, message, update, view), well testable logic | More boilerplate than `egui` |
| Slint | Declarative user interface, Qt style possible on KDE | Own UI language (`.slint`) besides Rust; to be weighed against the "Rust only" goal (Q-24) |

### NFR-GUI-02 Architecture and tests
- Separate crate `pt-print-gui` (binary) in the workspace, in the same layer as the CLI (NFR-12); uses exclusively `pt-print-core` and contains no render, validation or protocol logic.
- State of the user interface as its own, toolkit-independent model (e.g. `LabelDocument` with jobs and options) based on `LabelRequest` from `pt-print-core`. The mapping model ↔ CLI arguments is a pure function and is tested (both directions).
- Same model and same validations for CLI and GUI (in the core, NFR-12), so that the two do not drift apart.
- Tests: unit tests for model and mapping, snapshot tests of the preview via the renderer, UI tests as far as the toolkit supports them; printing via the `MockTransport` (NFR-14).
- Desktop integration: `.desktop` file and icon; distribution according to Q-27.

---

## 18. Windows and macOS (CLI: M7; GUI: later with chapter 17)

From M7, the CLI also runs on Windows and macOS; the GUI follows later with chapter 17. Windows USB via the device interface of the Windows printer driver (Q-75 (a)).

M7 was implemented without device test (Q-76). On 2026-12-20 the owner tested USB on Windows 11 (x86_64) with the PT-P710BT; status responses via `usbprint.sys` work (Q-75 (a)). On the same day the owner tested USB and Bluetooth on macOS 27.3 (Apple Silicon). Bluetooth on Windows is not tested on a device yet; the README marks it so, `--help` is not affected. The checklist with the results is in `docs/device-tests.md`; the open tests will be caught up.

The platform is a parameter of the CLI definition and the rules (Q-78): `--help`, `--usage`, man page, hidden options and V25 are generated for each platform from the same definition and tested on Linux for all three platforms. The executable uses the platform it is built for.

Options that make no sense on a platform are hidden there (Q-32): they do not appear in `--help`, `--usage` and the man page of this platform. If they are given anyway → `pt-print: Option --<option> is not supported on this platform: Invalid argument`, exit 1 (V25, checked before V1). Corresponding keys of the configuration file are ignored without error (FR-CFG-04, same file on several platforms).

| Option | Linux | Windows | macOS |
|---|---|---|---|
| `-B`/`--bt-address`, `-N`/`--bt-channel` | yes | hidden | hidden |
| `-B`/`--bt-port` | hidden | yes | yes |
| `-L`, `--lp-dpi`, `--lp-width-px`, `--lp-options` | yes | hidden (Q-33) | yes |

| Platform | Architectures (Q-29) | Minimum version (Q-30) |
|---|---|---|
| Linux | x86_64, aarch64 | Fedora 45 (FR-INS-04) |
| Windows | x86_64, ARM64 | Windows 11 |
| macOS | Apple Silicon (arm64); Intel not supported | macOS 27.2 |

Scope, options, messages and results (images, protocol bytes) are the same on all platforms, except where explicitly defined differently here.

### FR-PLT-01 USB
- Same device search and same protocol as FR-USB-01; on Linux and macOS via `nusb`, on Windows via `usbprint` (below).
- "Detach kernel driver" exists only on Linux; on other platforms the step is skipped without error.
- Message on Windows: `<Name> found on USB, serial <s>` (Windows knows no bus and device number). The serial number is the instance ID in the path of the device interface (`\\?\usb#vid_04f9&pid_2061#<serial>#{…}`); an instance ID with `&` is generated by Windows for devices without a serial number (`serial -`). On Linux and macOS it comes from the enumeration (sysfs, IOKit) without opening the device. VID and PID come from the path of the device interface (`\\?\usb#vid_04f9&pid_2061#…`).
- Windows (Q-31): no driver change. The printer stays with the Windows printer driver (`usbprint.sys`); `pt-print` opens the device interface of this driver (`GUID_DEVINTERFACE_USBPRINT`) via the Windows API and reads and writes as on Linux, incl. status responses (Q-75 (a)). Confirmed by the device test on 2026-12-20, so the fallback through the Windows spooler (RAW, without status response) is not needed. For this, `unsafe` is allowed as the only exception from NFR-05: only in one Windows module of `pt-print-transport` (`cfg(windows)`), behind a safe interface (`Transport`, `DeviceDiscovery`), with ADR. All other modules and crates remain without `unsafe`; an architecture test checks that `unsafe` occurs only in this module. If access is not possible, `cannot open <Name>: <reason>` is followed by the line `the printer may be in use by another program; see section "Windows" in the README` (exit 5).
- macOS: access without additional driver; if the device is busy, `cannot open <Name>: <reason>` is followed by the line `the printer may be in use by another program or driver; see section "macOS" in the README` (exit 5).

### FR-PLT-02 Bluetooth
- Bluetooth MUST work on all platforms (Q-32).
- On Windows and macOS, a paired printer with Serial Port Profile appears as a serial port. There, `-B`/`--bt-port <port>` (e.g. `COM5`, `/dev/cu.PT-P710BT…`; configuration key `bt-port`, `transport = "bluetooth"` then requires `bt-port`) selects the printer. `--bt-address` and `-N` (incl. `-N auto`, FR-BT-03) are hidden there, so `-B` stands for `--bt-port` (Q-124), because the operating system manages address and channel. `--model` applies as FR-BT-02. On Linux, `--bt-port` is hidden.
- Implementation (ADR 0014, Q-89; replaces the corresponding part of ADR 0012): crate `serialport` without default features (no `libudev`), only on Windows and macOS. The port is opened exclusively in raw mode (8N1, without flow control); `COM5` and `\\.\COM5` are both valid. The duplicate crates that `serialport` 4.10 brings along (among others a second `windows-sys` and `nix` version) are allowed as an exception in `deny.toml`. The same code is tested on every Unix with a pseudo terminal.
- Message on stderr: `connecting to <port>`. Error when opening the port → `could not open bluetooth port <port>: <reason>`, exit 5.
- Port list (Q-90): after the error messages "port cannot be opened" and "no status response", the line `available serial ports: <port>, <port> (bluetooth), …` or `no serial ports found` follows; `(bluetooth)` is shown for ports that the operating system reports as Bluetooth. If the query fails, the line is omitted. On macOS only the `/dev/cu.*` ports are listed, not the corresponding `/dev/tty.*`.
- `--list-ports` (FR-CLI-05) prints the same list, one port per line (`COM5 (bluetooth)`), without ports the line `no serial ports found`; exit 0. If the query fails: `could not list serial ports: <reason>`, exit 5. Hidden on Linux (V25).
- No status response: after `ptouch_getstatus() failed` the hint `no status reply on bluetooth port <port>: the port may belong to another device or another program is connected to the printer`, exit 1.
- Messages of the rules on Windows and macOS: V7 `Options --usb, --bt-port and --lp are mutually exclusive` (Windows without `--lp`: `Options --usb and --bt-port are mutually exclusive`), V8 `Option --model requires --bt-port`, V11 `Option --force-tape-width can't be used with --usb, --bt-port or --lp` (Windows: `--usb or --bt-port`), V22 `Option --margin can only be used when printing via --usb or --bt-port`, FR-CFG-04 `transport 'bluetooth' requires 'bt-port'`.
- Waiting for the end of printing as with Bluetooth on Linux (FR-STS-02).
- macOS: whether newer versions still create `/dev/cu.*` ports for Bluetooth Classic devices is checked in the device test; if not, Bluetooth on macOS is challenged anew. Result (2026-12-20): macOS 27.3 creates the port, printing and status work.
- Protocol and status evaluation as FR-BT-01, FR-STS.

### FR-PLT-03 Fonts
- Font search via the system fonts of the respective platform (fontconfig, DirectWrite, Core Text); the syntax of `--font` (name, `Name:bold`, `Name:italic`, file path) remains the same.
- Roboto (Apache-2.0) and Roboto Mono (OFL-1.1), each Regular, Bold, Italic, BoldItalic, together approx. 2 MB, are embedded in the program on all platforms from M7 (Q-34; the same files as `tests/fonts`, licenses are included in the Windows ZIP). They are used if the font `Roboto` or `Roboto Mono` is not installed, even if it is explicitly chosen (`--font Roboto:bold`); an installed font takes precedence. `font config not available` remains a statement about the system's font search. Thus labels with the default look the same everywhere, and on Linux `google-roboto-fonts` and `google-roboto-mono-fonts` are no longer mandatory (FR-INS-04).
- If an explicitly chosen font (`--font`, `--code-font`, configuration file) is not available: `font '<name>' not found`, exit 1 (no silent substitution by the embedded font).

### FR-PLT-04 `lp`
- macOS: `-L` as on Linux (CUPS `lp` available).
- Windows: `-L` and the `--lp-*` options are hidden (Q-33); alternative `-w`. `transport = "lp"` in the configuration file is ignored there like the `lp-*` keys (the default USB applies).

### FR-PLT-05 Output and operation
- Preview (`-P`) opens the platform's default image viewer.
- Paths: native path syntax incl. drive letters and spaces; `-` for stdin remains. A font value with `\` counts as a file path on all platforms (FR-TXT-03, V4), like one with `/`.
- The check for a graphical environment (FR-PRV-01) exists only on Linux; on Windows and macOS it is skipped.
- The help epilog names the path of the configuration file of the respective platform.
- Exit codes as chapter 10 on all platforms.
- Configuration file (FR-CFG-01) in the platform's configuration directory: Windows `%APPDATA%\pt-print\config.toml`, macOS `~/Library/Application Support/pt-print/config.toml`. Format, keys and precedence are the same.
- Documentation of line breaks (FR-TXT-01a) additionally for PowerShell (`` "foo`nbar" ``) and `cmd.exe` (only `\n` in the text or `-n`).

### FR-PLT-06 Installation and distribution
- Linux: as chapter 12.
- M7 without signing (Q-35):
  - Windows: ZIP with `pt-print.exe` (release artifact of the CI) or `cargo install`; installation into a folder in the `PATH` according to the README; no further installation is needed (NFR-15). The SmartScreen warning on first start is explained in the README.
  - macOS: Homebrew formula that builds from source (incl. man page `man/macos/pt-print.1`), or `cargo install`; no notarization needed. The repository is its own Homebrew tap (Q-160): `brew tap scito/pt-print https://github.com/scito/pt-print`, then `brew install scito/pt-print/pt-print`. The formula is in `HomebrewFormula/pt-print.rb`, a directory Homebrew searches in a tap; the release workflow sets its source URL and the sha256 of the source archive and commits both to the default branch (`scripts/homebrew-formula.sh`), so they always belong together.
  - A release workflow builds the ZIP files for Windows x86_64 and ARM64 on a tag `v*` (Q-77), with one SBOM per ZIP (CycloneDX, `cargo-cyclonedx`) and the SHA-256 checksums of all files (`SHA256SUMS`), and creates a draft release that the owner publishes by hand.
  - The notes of the draft release are generated (`scripts/release-notes.sh`): one sentence on what `pt-print` is; "Changes" with the changelog entries of the release (annotation of the tag), the pull requests merged since the previous tag and, last, a link to the commit log between the two tags; "Installation" with the way for every system, the file names of the release and how to verify a download.
- Later with the GUI, after a new decision on signing (Authenticode, Apple notarization): installer (MSI via `cargo-wix`, `winget`), GUI in the start menu, `.app` bundle.

### NFR-PLT-01 Implementation and tests
- CI builds and tests the CLI (from M7) and later the GUI on Linux, Windows and macOS (GitHub Actions matrix) for all architectures of the table above (where no native runner is available, at least a cross build); all tests without hardware run on every platform. The workflows were written in M7 and run on GitHub since 2026-12-19 (Q-77); they pass on Linux, Windows and macOS.
- Locally, every Windows change is checked with `cargo clippy --target x86_64-pc-windows-gnu` (Fedora packages `rust-std-static-x86_64-pc-windows-gnu`, `mingw64-gcc`; Q-79). macOS cannot be built on Fedora; for it there is only the CI.
- Snapshot tests use the font shipped in the repo, so that images are the same independent of the platform.
- Dependencies are additionally checked for support of the target platforms (addition to NFR-11); platform-specific crates only via `cfg`.
- The GUI toolkit choice (Q-24) takes Windows and macOS into account (`egui`, `iced` and Slint support all three).
- README and architecture documentation describe installation, drivers and specifics per platform.
- Hardware tests per platform at least manually before the release (checklist in `docs/`).

### NFR-PLT-02 Metadata, icon and manifest of the Windows executable
- `pt-print.exe` carries a VERSIONINFO resource (Explorer → Properties → Details): numeric file and product version `major.minor.patch.0` from `Cargo.toml`; `FileVersion` the `Cargo.toml` version; `ProductVersion` the text of `--version` (`git describe`, NFR-03); `ProductName` and `InternalName` `pt-print`; `OriginalFilename` `pt-print.exe`; `FileDescription` `pt-print – print labels on Brother P-Touch printers`; `LegalCopyright` `The pt-print contributors, GPL-3.0-only`.
- Generated by the build script of `pt-print` with `winresource` (ADR 0015); a Windows build without resource compiler fails.
- Icon `packaging/windows/pt-print.ico` (generated by `packaging/windows/make_icon.py`): a long, curved label tape with the text "pt-print" and a cut mark; up to 32 px, where this text is not readable, a wider tape with "pt".
- Application manifest `packaging/windows/pt-print.manifest`: `asInvoker`, Windows 10/11, `activeCodePage` UTF-8, `longPathAware`.
- Checked in CI on the Windows runners with `(Get-Item pt-print.exe).VersionInfo`.

---

## 19. Further extensions (later version, not version 1)

Functions deferred during the challenge. They are challenged again before implementation (NFR-09).

### FR-EXT-01 Automatic model detection with Bluetooth (Q-04)
The model is determined from the Bluetooth device name (e.g. `PT-P710BTxxxx`, via BlueZ) if `--model` is missing. `--model` takes precedence. Open: further Bluetooth models and their protocol.

### FR-EXT-02 Selection among several USB printers (Q-19, Q-112; M9.7)
- `--usb-serial <serial>` (alias `--serial`, the C name; configuration key `usb-serial`) selects the USB printer with this serial number. Without the option, FR-USB-01 applies (first device).
- Search as C: every device of the table gets its line `<Name> found on USB bus <b>, device <d>, serial <s>` (FR-USB-01), also when its serial number does not match. The serial number is checked before the P-Lite and "unsupported" checks, so that another printer in the wrong mode does not end the search; a matching printer in P-Lite mode or unsupported is an error as in FR-USB-01. Comparison ignores ASCII case (Windows writes the instance ID in lower case into the path; C compares exactly).
- No printer with this serial number: `No P-Touch printer with serial <s> found`, exit 5.
- An empty value: `invalid value for --usb-serial: ''`, exit 1 (configuration file: `invalid value for 'usb-serial'`).
- With `-B`, `--bt-port`, `-L`, `--force-tape-width`: V28. `-w` with the tape width of the printer and `--info` use the selected printer.
- `--list-connected-usb` (alias `--list-connected`) lists the printers of the device table on USB, one line each on stdout, as C: `<Name>\tserial <s>\t(USB bus <b>, device <d>)`, on Windows `<Name>\tserial <s>\t(USB)`; P-Lite devices end with ` - in P-Lite mode, unsupported`, `FLAG_UNSUP_RASTER` devices with ` - unsupported`. Exit 0. Without a printer: `No P-Touch printer found on USB (remember to put switch to position E)` on stderr, exit 5; enumeration error: `cannot list USB devices: <reason>`, exit 5. Executed immediately like `--list-supported` (FR-CLI-05), reads no configuration file, on every platform.

### FR-EXT-03 Profiles in the configuration file (Q-43)
Several named profiles (e.g. `[profile.office]`) with selection via `--profile <name>`, e.g. for several printers. The format from FR-CFG-02 remains valid; keys outside a profile count as default. Until then, `--config <file>` serves.

### FR-EXT-04 Word wrap with Markdown (Q-15)
`-W` together with `-m` (today V20): wrap the parsed sections instead of the source line, so that a style keeps on every wrapped line (`**Server Rack 3**` stays bold on both lines), a word made of several sections (`**Ser**ver`) is not split, inline code and images are units (open: break inside code with spaces), a horizontal rule lies between the groups of wrapped lines of its source lines, and underline and strikethrough are drawn per wrapped line. Balanced line breaks as `-W` (Q-132) with runs of several faces (`measure_runs`).

---

## Appendix A: Device table

All devices: vendor ID `0x04f9`.

Flags: `PB` = RASTER_PACKBITS, `PC` = HAS_PRECUT, `P7` = P700_INIT, `IC` = USE_INFO_CMD, `DM` = D460BT_MAGIC, `PL` = PLITE (not supported), `UR` = UNSUP_RASTER (not supported); new in pt-print (not in C): `CA` = `ESC i A` (cut each n labels) according to the Brother reference (M9.4, FR-OUT-05), `HR` = high resolution according to the Brother reference (2.3.1, M9.8), `HL` = high resolution only on laminated tape (Ref-P900, Ref-E5 4 "ESC i z"; FR-PRN-07), `HC` = half cutter according to the Brother reference (`ESC i K` bit 2; M9.6, FR-PRN-09), `LC` = loses a raster line when it stops to cut with auto cut (measured, not in a Brother reference; M9.12, FR-PRN-10).

| PID | Name | max_px | dpi | Flags | pin_offset |
|---|---|---|---|---|---|
| 2001 | PT-9200DX | 384 | 360 | PB PC | 0 |
| 2002 | PT-9200DX | 384 | 360 | PB PC | 0 |
| 203c | PT-9700PC | 384 | 360 | PB PC P7 IC | 0 |
| 2004 | PT-2300 | 112 | 180 | PB PC | 0 |
| 2007 | PT-2420PC | 128 | 180 | PB | 0 |
| 2011 | PT-2450PC | 128 | 180 | PB | 0 |
| 2019 | PT-1950 | 112 | 180 | PB | 0 |
| 201f | PT-2700 | 128 | 180 | PC | 0 |
| 202c | PT-1230PC | 128 | 180 | – | 0 |
| 202d | PT-2430PC | 128 | 180 | PC | 0 |
| 2030 | PT-1230PC (PLite Mode) | 128 | 180 | PL | 0 |
| 2031 | PT-2430PC (PLite Mode) | 128 | 180 | PL | 0 |
| 2041 | PT-2730 | 128 | 180 | – | 0 |
| 205e | PT-H500 | 128 | 180 | PB PC | 0 |
| 205f | PT-E500 | 128 | 180 | PB | 0 |
| 2060 | PT-E550W | 128 | 180 | UR HR | 0 |
| 2061 | PT-P700 | 128 | 180 | PB P7 PC | 0 |
| 2062 | PT-P750W | 128 | 180 | PB P7 HR HC | 0 |
| 2064 | PT-P700 (PLite Mode) | 128 | 180 | PL | 0 |
| 2065 | PT-P750W (PLite Mode) | 128 | 180 | PL | 0 |
| 2073 | PT-D450 | 128 | 180 | IC | 0 |
| 2074 | PT-D600 | 128 | 180 | PB | 0 |
| 2083 | PT-P900 | 560 | 360 | PB P7 IC PC CA HR HL HC | −8 |
| 2085 | PT-P900Wc | 560 | 360 | PB P7 IC PC CA HR HL HC | −8 |
| 2086 | PT-P950NW | 560 | 360 | PB P7 IC PC CA HR HL HC | −8 |
| 20af | PT-P710BT | 128 | 180 | PB PC HR LC | 0 |
| 20c7 | PT-P910BT | 560 | 360 | PB P7 IC PC CA HC | −8 |
| 20df | PT-D410 | 128 | 180 | IC PC DM | 0 |
| 20e0 | PT-D460BT | 128 | 180 | P7 IC PC DM | 0 |
| 20e1 | PT-D610BT | 128 | 180 | P7 IC PC DM | 0 |
| 2201 | PT-E310BT | 128 | 180 | P7 IC DM CA HC | 0 |
| 2203 | PT-E560BT | 128 | 180 | P7 IC DM CA HR HL HC | 0 |

Order of the table = order in `--list-supported`.

**Addendum 2026-12-05: Brother references per model** (`docs/brother-references.md`; the values of the table above remain unchanged):

| PID | Name | Brother Raster Command Reference | Model code status byte 4 | Minimum tape length (Q-103) |
|---|---|---|---|---|
| 205e | PT-H500 | PT-H500/P700/E500, 1.11 | `64` | 24.5 mm |
| 205f | PT-E500 | PT-H500/P700/E500, 1.11 | `65` | 24.5 mm |
| 2060 | PT-E550W | PT-E550W/P750W/P710BT, 1.02 (appendix F) | `66` | 24.5 mm |
| 2061 | PT-P700 | PT-H500/P700/E500, 1.11 | `67` | 24.5 mm |
| 2062 | PT-P750W | PT-E550W/P750W/P710BT, 1.02 (appendix F) | `68` | 24.5 mm |
| 2083 | PT-P900 | PT-P900/P900W/P950NW/P910BT, 1.02 | `71` | 27 mm |
| 2085 | PT-P900Wc | PT-P900/P900W/P950NW/P910BT, 1.02 (as "PT-P900W") | `69` | 27 mm |
| 2086 | PT-P950NW | PT-P900/P900W/P950NW/P910BT, 1.02 | `70` | 27 mm |
| 20af | PT-P710BT | PT-E550W/P750W/P710BT, 1.02 (appendix F) | – | 24.5 mm |
| 20c7 | PT-P910BT | PT-P900/P900W/P950NW/P910BT, 1.02 | `78` | 27 mm |
| 2201 | PT-E310BT | PT-E310BT/E510/E560BT, 1.00 | `7D` | 24.7 mm |
| 2203 | PT-E560BT | PT-E310BT/E510/E560BT, 1.00 | `7F` | 24.7 mm |

The minimum tape length (ref. 2.3.4, position of the cutter) is in the code as `min_tape_cmm` in the device table; models without a value show no minimum length (FR-INF-01, FR-PRV-01, Q-103). The references confirm the USB PIDs `205e`, `205f`, `2061` and `2085` as well as, for the PT-P900Wc, 560 pins, 360 dpi, the tape table at 360 dpi (appendix B) and `pin_offset` −8 (left/right margins differ by 16 pins for every tape width). Only the Brother reference (appendix F) is normative; the other references are documentation (Q-100). For all remaining models of the table, Brother publishes no raster reference (for the PT-9700PC supported according to Brother, but not released).

**Minimum status timeout** (Q-110, `min_timeout` in the device table): PT-E560BT 10 s; it stays busy about 2.2 s after even a short label, so the default of 1 s fails for a job sent right after another one (`ptouch-print` upstream 41c4af0). All other models: none, the default of 1 s applies (FR-USB-03).

**Added according to Q-99** (2026-12-05): PT-P900, PT-P950NW and PT-P910BT with the values and flags of the PT-P900Wc (same family, same reference: 560 pins, 360 dpi, margins shifted by 8 pins); untested. The PT-P910BT is supported via Bluetooth like the other models with `--model` and warning (FR-BT-02).

**Candidate** (not yet in the table, Q-99): PT-E510, 128 pins, 180 dpi, flags like PT-E560BT (P7 IC DM), `pin_offset` 0, model code `7E` (reference PT-E310BT/E510/E560BT). The USB PID is neither in the reference nor in `usb.ids`; the entry follows as soon as it is known from a device (`lsusb`).

## Appendix B: Tape table

| Status mm | Tape | px @180 dpi | px @360 dpi | Margin mm |
|---|---|---|---|---|
| 4 | 3.5 mm | 24 | 48 | 0.5 |
| 6 | 6 mm | 32 | 64 | 1.0 |
| 9 | 9 mm | 52 | 106 | 1.0 |
| 12 | 12 mm | 76 | 150 | 2.0 |
| 18 | 18 mm | 120 | 234 | 3.0 |
| 21 | 21 mm | 124 | 248 | 3.0 |
| 24 | 24 mm | 128 | 320 | 3.0 |
| 36 | 36 mm | 192 | 454 | 4.5 |

## Appendix C: Status response (32 bytes)

| Byte | Field |
|---|---|
| 0 | Print head mark (`0x80`) |
| 1 | Size (`0x20`) |
| 2 | Brother code (`B`) |
| 3 | Series code |
| 4 | Model |
| 5 | Country |
| 6–7 | reserved |
| 8–9 | Error (uint16, little endian) |
| 10 | Tape width mm |
| 11 | Media type |
| 12 | ncol |
| 13 | Fonts |
| 14 | JP fonts |
| 15 | Mode |
| 16 | Density |
| 17 | Media length |
| 18 | Status type |
| 19 | Phase type |
| 20–21 | Phase number |
| 22 | Notification number |
| 23 | exp |
| 24 | Tape color |
| 25 | Text color |
| 26–29 | Hardware settings |
| 30–31 | reserved |

## Appendix D: Status texts

**Media type:** `00` No media, `01` Laminated tape, `03` Non-laminated tape, `04` Fabric tape, `11` Heat-shrink tube, `13` Flexi tape, `14` Flexible ID tape, `15` Satin tape, `17` Heat-shrink tube, `ff` Incompatible tape, otherwise `unknown`.

**Tape color:** `01` White, `02` Other, `03` Clear, `04` Red, `05` Blue, `06` Yellow, `07` Green, `08` Black, `09` Clear, `20` Matte White, `21` Matte Clear, `22` Matte Silver, `23` Satin Gold, `24` Satin Silver, `30` Blue (TZe-5[345]5), `31` Red (TZe-435), `40` Fluorescent Orange, `41` Fluorescent Yellow, `50` Berry Pink (TZe-MQP35), `51` Light Gray (TZe-MQL35), `52` Lime Green (TZe-MQG35), `60` Yellow, `61` Pink, `62` Blue, `70` Heat-shrink Tube, `71` Heat-shrink Tube white, `90` White(Flex. ID), `91` Yellow(Flex. ID), `f0` Cleaning, `f1` Stencil, `ff` Incompatible, otherwise `unknown`.

**Text color:** `01` White, `02` Other, `04` Red, `05` Blue, `08` Black, `0a` Gold, `62` Blue(F), `f0` Cleaning, `f1` Stencil, `ff` Incompatible, otherwise `unknown`.

## Appendix E: Options of the label maker

Mapping of the options from `pt-label-maker` / `pt-label-printer` / `pt-barcode-label`. Short options that are already taken in `ptouch-print` exist only in long form or with a different short option.

| Label maker | Here | Remark |
|---|---|---|
| `-v`, `--verbose` | `--debug` | |
| `-B`, `--bluetooth-address` | `-B`, `--bt-address` | Renamed (Q-124) |
| `-C`, `--bt-channel` | `-N`, `--bt-channel` | `-C` is `--cut` |
| `-U`, `--usb` | `-U`, `--usb` | Label maker PT-P710BT only; here all devices from appendix A |
| `-L`, `--lp` | `-L`, `--lp` | |
| `--lp-dpi`, `--lp-width-px`, `--lp-options` | same | |
| `-c`, `--copies` | `--copies` | `-c` is `--cutmark` |
| `-T`, `--tape-mm` | – | Tape width comes from the printer status; without printer `--force-tape-width` |
| `-s`, `--save-only` + `--filename` | `-w <file>` | No automatic file name |
| `-P`, `--preview` | `-P`, `--preview` | |
| `--maxlen-px`, `--maxlen-inches`, `--maxlen-mm` | same | |
| `--max-font-size` | same | |
| `--fixed-len-px` | same | |
| `-r`, `--rotate` | `-r`, `--rotate` | |
| `-R`, `--rotate-repeat` | `--rotate-repeat` | No short option (Q-134); angle with `--angle` |
| `-F`, `--flag` | `-F`, `--flag` | |
| `--cable-diameter-mm`, `--cable-diameter-inches` | `--cable-diameter <length>` | Q-130 |
| `--no-fold-marks` | same, and `--fold-marks` | Q-148 |
| `-W`, `--wrap` | `-W`, `--wrap` | |
| `-f`, `--font-filename`, environment `PT_FONT_FILE` | `--font` | `PT_FONT_FILE` is not evaluated |
| `-a`, `--align` (default `center`) | `-a`, `--align` (default `left`) | Default of `ptouch-print` remains; applies from its position up to the next `-a` (Q-91) |
| `-p`, `--patch-panel` | – | Not adopted (`-p` is `--pad`); if needed later as `--patch-panel` |
| Positional arguments (texts, images) | Positional arguments (text only), `-t`, `-n`, `-i`, `-I` | Version 1: positional arguments are always text, images with `-i`/`-I`; later positional arguments recognize images by the extension `.png` (FR-CLI-01, Q-44) |
| Barcode: `-S`, `-t`/`--no-text`, `-R`/`--barcode-ratio`, `-M`/`--max-text`, `--min-bar-height-mm`, `-F` | Chapter 15 (later) | Long forms with prefix `--barcode-…` |

## Appendix F: Excerpt Brother reference (PT-E550W/P750W/P710BT, version 1.02)

Own summary for navigation; the original is authoritative (NFR-13). Section numbers refer to the reference.

**Commands** (ref. 3, 4):

| Command | Bytes | Parameters / note | Ref. |
|---|---|---|---|
| Invalidate | `00` | 100 bytes at the start of the job; then Initialize | 2.1, 4 |
| Initialize | `1B 40` | resets mode settings, aborts printing | 4 |
| Status information request | `1B 69 53` | response 32 bytes; do not send during printing; according to the reference not PT-E550W/P750W | 4 |
| Switch dynamic command mode | `1B 69 61 n` | `01` = raster (always set); `00` ESC/P, `03` template (not PT-P710BT) | 4 |
| Switch automatic status notification | `1B 69 21 n` | `00` notify (default), `01` do not notify; PT-P710BT only | 4 |
| Print information | `1B 69 7A n1…n10` | n1 validity (`02` kind, `04` width, `08` length, `40` quality (unused), `80` recover); n2 media type; n3 width mm; n4 length mm (normally `00`); n5–n8 number of raster lines (LE); n9 `00` first page, `01` further; n10 `00` | 4 |
| Various mode settings | `1B 69 4D n` | bit 6 auto cut, bit 7 mirror, bits 0–5 unused | 4 |
| Cut each * labels | `1B 69 41 n` | n = 1…99 (default 1); not PT-P710BT | 4 |
| Advanced mode settings | `1B 69 4B n` | bit 2 half cut (not PT-P710BT), bit 3 no chain (1 = feed/cut after the last page), bit 4 special tape (no cut), bit 6 high resolution, bit 7 no buffer clearing | 4 |
| Specify margin amount | `1B 69 64 n1 n2` | margin in dots = n1 + n2·256 | 2.3.3, 4 |
| Select compression mode | `4D n` | `00` none, `02` TIFF (PackBits), `01` reserved | 4 |
| Raster graphics transfer | `47 n1 n2 d1…dk` | k = n1 + n2·256; without compression k = 16 | 2.3.5, 4 |
| Zero raster graphics | `5A` | empty line, only in TIFF mode | 2.1, 4 |
| Print command | `0C` | end of every page except the last | 4 |
| Print command with feeding | `1A` | end of the last page | 4 |

**Print area TZe tape, 128 pins, 16 bytes per raster line** (ref. 2.3.5; raster line MSB first):

| Tape | Status mm | Pins left margin | Pins print area | Pins right margin |
|---|---|---|---|---|
| 3.5 mm | 4 | 52 | 24 | 52 |
| 6 mm | 6 | 48 | 32 | 48 |
| 9 mm | 9 | 39 | 50 | 39 |
| 12 mm | 12 | 29 | 70 | 29 |
| 18 mm | 18 | 8 | 112 | 8 |
| 24 mm | 24 | 0 | 128 | 0 |

Heat shrink tube (ref. 2.3.5): HS 5.8 / 8.8 / 11.7 / 17.7 / 23.6 / 5.2 / 9.0 / 11.2 / 21.0 mm → 28 / 48 / 66 / 106 / 128 / 20 / 44 / 50 / 120 pins print area (margins symmetric in each case).

**Resolution, margin, length** (ref. 2.3.1, 2.3.3, 2.3.4):

| | 180 × 180 dpi | 180 × 360 dpi (high resolution) |
|---|---|---|
| Margin (min … max) | 14 … 900 dots (2 … 127 mm) | 28 … 1800 dots |
| Length TZe (min … max) | 31 … 7086 dots (4.4 … 1000 mm) | 60 … 14172 dots |
| Length heat shrink tube | 31 … 3543 dots (… 500 mm) | – |

For mechanical reasons, the shortest tape length output is 24.5 mm (ref. 2.3.4).

**Status** (ref. 4 "ESC i S"): fields as appendix C (byte 3 series code `30`, byte 4 model: PT-E550W `66`, PT-P750W `68`; byte 14 reserved). Status type `03` "Exit IF mode" is unused. Phase type `00` editing (phase `0000` ready to receive, `0001` feed), `01` printing (phase `0000` printing, `0014` cover open while receiving). Media types of the reference: `00`, `01`, `03`, `11` (HS 2:1), `17` (HS 3:1), `FF`.

**Flow** (ref. 1, 2.1, 5): invalidate → initialize → status query and check → per page control codes (raster mode, auto status, print info, various mode, cut each, advanced mode, margin, compression) → raster lines → `0C`/`1A` → wait for "Printing completed". Via USB, with uncompressed data the printer starts printing already during reception (concurrent printing), otherwise after receiving a page (buffered printing).
