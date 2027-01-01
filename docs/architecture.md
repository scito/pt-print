# Architecture

Compact arc42 description of `pt-print` (NFR-06). Requirements are in [`specification.md`](specification.md) (single source of truth); decisions in [`adr/`](adr/README.md).

Status: see the header of the specification. The graphical user interface (chapter 17 of the specification) and barcodes may follow later.

## 1. Goals and constraints

- Rust reimplementation of `ptouch-print` (C) with parts of `pt-p710bt-label-maker` (Python): same command line, plus Bluetooth, `lp`, configuration file, preview (chapters 1–12 of the specification).
- Fedora 45, MSRV = Rust of Fedora 45 (`rust-version` in `Cargo.toml`, NFR-03), GPL-3.0-only, no `unsafe`, few runtime libraries (NFR-15).
- Logic testable without hardware (NFR-14); the PT-P710BT is the only test device.
- Protocol of PT-P710BT/PT-P750W according to the Brother reference (NFR-13, ADR 0002).

## 2. Context

```mermaid
flowchart LR
    User -->|command line| CLI[pt-print]
    Shell -->|argv, stdin| CLI
    CLI -->|USB bulk| Printer[P-Touch printer]
    CLI -->|RFCOMM socket| Printer
    CLI -->|lp| CUPS
    CLI -->|dlopen| fontconfig
    CLI -->|xdg-open| Viewer[Image viewer]
    CLI -->|bluetoothctl| BlueZ
    CLI -->|read| Config[config.toml]
    CLI -->|write| PNG[PNG file]
```

## 3. Building blocks

```mermaid
flowchart TD
    CLI["pt-print (CLI)"] --> CORE["pt-print-core"]
    CORE --> RENDER["pt-print-render"]
    CORE --> PROTO["pt-print-protocol"]
    PROTO --> TRANS["pt-print-transport"]
```

Allowed edges are checked by `crates/architecture-tests` (ADR 0001). Dev-dependencies may use test doubles of lower layers.

| Crate | Responsibility | Public API |
|---|---|---|
| `pt-print-transport` | Byte stream to the printer; no Brother knowledge | `Transport`, `DeviceDiscovery`, `UsbDeviceInfo` (with the serial number, FR-EXT-02, and on Linux the access to the device node with `access(2)` of `nix`, FR-EXT-19), `UsbDiscovery` (`nusb`; Windows: `usbprint`), `BluetoothConnector` (`connect`, `open_port`, `ports`, `paired`: the paired devices from `bluetoothctl`, FR-EXT-14, ADR 0024; `paired_state`: their state from `bluetoothctl info`, FR-EXT-19), `bluetooth_connector`, `RfcommConnector` (`bluer`, feature `bluetooth`, Linux), `SerialConnector` (`serialport`, Windows and macOS), `SerialPortInfo` (with `UsbPortDetails` of a USB port and, on Windows, the address of the paired device of an outgoing Bluetooth port, FR-EXT-19), `SerialPortKind`, `PairedDevice`, `PairedState`, `NoBluetooth`, `stream::{ByteStream, StreamTransport}`, `TransportError`, `Clock`, `SystemClock`; feature `testing`: `mock::{MockTransport, MockDiscovery, MockConnector, Exchange}`, `MockClock` |
| `pt-print-protocol` | Brother raster protocol, device and tape tables, status | `device::{DEVICES, find_by_usb_id, find_by_name, model_of_bluetooth_name, listed}`, `tape::{TAPES, find_by_mm}`, `status::{Status, StatusKind, error_text, …}`, `command::{Command, annotate_write, annotate_read}`, `packbits`, `raster::{RasterImage, line}`, `session::{Session, Printing, Page, PageSettings, Observer}`; feature `testing`: `StatusBuilder`, `fixtures`, `scenario`, `annotated`, `parse_hex_capture` |
| `pt-print-render` | Jobs → 1-bit image | `render_label`, `render_with_margins` (→ `Label` with its `Margins` and `Contents`), `LabelStyle`, `RenderEvent`, `RenderError`, `join`, `Job`, `Bitmap` (PNG in/out, ASCII, `rotate_clockwise`, `rotate_counterclockwise`, `rotate_half`), `FontProvider` / `SystemFonts` (fontique, embedded Roboto and Roboto Mono for `auto`, the default, and if they are not installed: compressed by `build.rs`, only the needed face is decompressed, ADR 0021; Noto fonts for symbols and emoji missing in the chosen font, Roboto for Roboto Mono, ADR 0022, ADR 0023; `find_symbols` and `symbol_groups` search the overview of the built-in symbols, `data/symbols.tsv`, FR-INF-03; `SymbolFonts` is the list of `--symbol-fonts` that replaces them; `find_fonts` searches the names of the families, `FontProvider::families`, with their `FontDetails` (`font_details`: widths, group and scripts from the font file), which `FontQuery` of `pt-print-core` filters, FR-EXT-13; `overview` draws the pictures of both lists and of `docs/symbols.md`: `symbol_overview`, `symbol_group_overview`, `font_overview`, `symbol_grid`, FR-EXT-15), `ImageSource` / `FileImageSource`, `FontSize` (points in hundredths, FR-TXT-04), `text` (swash: measuring, drawing, font size search in whole points, then tenths), `escape` (`unescape_unicode`: `\u` in texts, FR-TXT-01b), `line` (the lines of a text block with their fonts and sizes, Q-214), `block` (the one layout of a text block: size search, smaller sizes until the ink fits, `-f`, place of the lines; plain text and sections implement its trait `Lines`), `settings` (all order-dependent settings of FR-CLI-03: `JobSettings` with the `FontSettings`, changed by one `Setting` after the other), `vertical` (line placement of FR-TXT-07: `VBox`, `Measures`, `LineSpace`, `place`), `max_len` (`--max-length` and `--fixed-length` of FR-LAY-02, FR-LAY-04: font size reduced by renders with `--max-font-size`, padding by `-a`, clipping with `-f`), `wrap` (`-W` of FR-LAY-05: balanced line breaks by dynamic programming, a size search per number of lines), `rotate` (`-r`, `--rotate-repeat` of FR-LAY-06/07: the unrotated block compact on a "tape" along the label, a size search across the tape, turned; copies by repeating the lines), `upright` (`--vertical` of FR-LAY-09: rows of letters placed by `vertical::place_with` along the label, a size search by bisection, turned), `flag` (`-F` of FR-LAY-08: geometry of halves, wrap area and fold marks, the copies via `max_len` or `rotate`), `marks`, `Align`, `markdown` (`parse_line`, `Section`, `Style`, `is_rule`, `MarkdownError`), `math` (LaTeX formulas of FR-TEX: `split_lines`, `MathError`; only `math/ratex.rs` knows the library), `drawing` (`--draw-svg-path` of FR-EXT-06: `ViewBox`, `DrawError`), `preview` (the color image of FR-PRV-01, in original size and magnified: `TapePreview` with one `Piece` per label; `preview/canvas.rs` draws areas, hatching and text); feature `testing`: `assert_golden`, `assert_golden_color` |
| `pt-print-core` | Use cases and all rules | `Platform` (option set and messages per platform), `Arguments` and `ConfigValues` with the same `GlobalOptions`, `Switches` (the values of every `Switch` for the whole call, as given and in `Settings`), `OptionId` (the table of all options and keys), `setting` (value of an order-dependent option → `Setting`, for both), `JobListBuilder` → one list of `Entry` (print command, setting, file or cut in their order), `parse_config` → `ConfigValues` / `ConfigError`, `resolve` → `LabelRequest` / `ValidationError`; `prepare` = `resolve` plus reading the text files and stdin of the positional `-` (FR-TXT-08, FR-CLI-01) → `Prepared` (the request and a PNG image read from stdin) / `PrepareError`; `execute` (print, `lp`, cut, info, PNG) with `Ports` (fonts, images, `Preview`, `Spooler`), `Devices`, `Reporter` / `Event` → `Outcome` / `UseCaseError` (`PreviewError`, `SpoolError`); `write_png`, `render`, `raster_image` |
| `pt-print` | CLI adapter | `run(args, &mut Env) -> u8` (`Env`: stdout, stderr, stdin, fonts, USB discovery, Bluetooth connector, clock, platform, default config path, terminal flag, environment variables, image viewer, spooler), `args::{parse, command, command_for}`, `lp::LpCommand`, `preview::{ImageViewer, SystemViewer}`; reads the configuration file (path from `etcetera`) |

Modules follow NFR-05, e.g. `protocol::{device, tape, status, command, raster, packbits, session}`; modules not listed in the table arrive with later milestones.

## 4. Runtime view

### Command line to request (M1)

```mermaid
sequenceDiagram
    participant main
    participant cli as pt-print::run
    participant args as args::parse (clap)
    participant core as core::resolve
    main->>cli: argv, Env (stdout, stderr)
    cli->>args: argv
    args-->>cli: help/usage/version/list-supported, or Arguments (jobs in order)
    cli->>core: Arguments, ConfigValues
    core-->>cli: LabelRequest or ValidationError (V…)
    cli-->>main: exit code (0, 1, 64)
```

### PNG output (M2)

```mermaid
sequenceDiagram
    participant cli as pt-print::run
    participant core as core::write_png
    participant render as render::render_label
    cli->>core: LabelRequest, Ports (fonts, images)
    core->>core: print width and dpi (--force-tape-width: 180 dpi, --tape-width: as if inserted in --model, -L: --lp-*)
    core->>render: jobs, LabelStyle
    render->>render: per job: text, Markdown or text with formulas (fonts loaded on first use, cached per label), image, cutmark, padding, vertical line; join top-aligned; middle mark
    render-->>core: Bitmap or nothing to render, RenderEvents
    core->>core: --margin as white columns
    core->>core: 1-bit PNG with pHYs
    core-->>cli: PngWritten (length in mm) or UseCaseError
    cli->>cli: events and result → stdout / stderr, exit 0 or 1 (Q-52, Q-54)
```

`-P` with a tape width but without `-w` is `Action::Preview`: the image of the preview goes to `Preview::show`, which returns at once. The temporary file stays for the viewer; `ConsolePreview` deletes files older than a day at the next preview. Only the question needs a terminal (`Preview::check_question`), showing does not (`Preview::check`); nothing is written (FR-PRV-01, Q-190, Q-238).

### Printing, `--cut`, `--info`, `-w` with a printer (M3; Bluetooth M5)

The printer is opened either by USB discovery (first device of the device table) or, with `-B`, by the `BluetoothConnector` (RFCOMM to the paired address, device profile from `--model`, FR-BT-02). Everything after opening is the same for both. The modules of `core::printer` follow these steps: `connect` finds and opens the printer, `media` takes the width and the resolution from the status, `margins` the margins and the minimum length, `pages` sends the pages and cuts, `show` prepares the labels for printing and draws their preview; `events` and `error` are what the CLI gets to see.

```mermaid
sequenceDiagram
    participant core as core::execute
    participant usb as DeviceDiscovery
    participant s as protocol::Session
    participant p as Printer
    core->>usb: devices(); first entry of the device table
    usb-->>core: Transport (interface 0 claimed)
    core->>s: Session::start
    s->>p: 00 × 100, ESC @
    core->>s: request_status(timeout)
    s->>p: ESC i S
    p-->>s: status (notifications skipped)
    s-->>core: Status → tape width px, checks (FR-STS-01, Q-56)
    Note over core: --info / -w end here
    core->>core: render at printer dpi (E1), Bitmap → RasterImage
    loop each copy (page)
        core->>s: print_page → Printing (session borrowed)
        s->>p: control codes per profile, raster lines, 0C / 1A
        p-->>s: phase "printing", "printing completed", phase "receiving"
        Note over s: reference profile: wait_completed (E22); flags profile: without_waiting (E12)
    end
    core->>s: close
```

Over Bluetooth, `transport::stream::StreamTransport` turns the RFCOMM byte stream into whole 32-byte status replies, and the program waits for "printing completed" after every page (FR-STS-02), except after the last one with `--chain` on models without reference, and on models that send no status by themselves (flag `SI`) only after the last one; reference models wait after every page as over USB, also with `--chain`, whose last page ends with `1A` as every job (ADR 0018, ADR 0027).

### `lp` and preview (M6)

```mermaid
sequenceDiagram
    participant cli as pt-print::run
    participant core as core::execute
    participant pv as Preview (CLI: ConsolePreview)
    participant sp as Spooler (CLI: LpCommand)
    cli->>core: LabelRequest, Ports
    core->>pv: check (with -P): stdin a terminal, DISPLAY or WAYLAND_DISPLAY
    Note over core: before anything is opened, written or printed
    core->>core: render (-L: --lp-width-px at --lp-dpi; printer: its tape width)
    core->>core: core::preview::image: margins, blank tape, header → render::TapePreview (color PNG)
    core->>pv: confirm(PNG of the piece of tape, unrotated)
    pv->>pv: temporary PNG, xdg-open (opener), "Print this image? [Y|n]" on stdout, answer from stdin
    pv-->>core: confirmed, else PreviewError::Aborted ("aborted", exit 1)
    core->>core: -L: turn by 90° clockwise, 1-bit PNG
    core->>sp: print(PNG, [--lp-options split with shlex, -n copies])
    sp->>sp: temporary directory, lp <args> <file>, directory removed
    sp-->>core: stdout of lp, or "lp command not found" / "lp command exited <n>: <output>"
    core-->>cli: Event::Spooled per call → lp output unchanged on stdout (Q-65)
```

What lies around the label is decided in `core`: `PrinterLabels` in `printer::show` renders the labels and holds margins and the plan of the pages for both the preview and the print job, so that the two do not diverge. `printer::plan::PrintPlan` decides, without a printer, which pages a job has, where the tape is cut and after which pages the program waits (FR-OUT-03, FR-OUT-05, FR-CUT); `print_pages` only sends them. Whether the printer cuts by itself is one value of the plan, `AutoCut` in `protocol::session`, checked against the device there; the session sends it the same way for both profiles. The pages are an iterator, as there can be 4294967295 copies. `render::preview` only draws lengths in dots and knows no printer (FR-PRV-01, Q-192). What the preview says about a label besides its lengths comes with its image as `Contents`: `render::contents` takes the sizes with their columns and the errors that `-f` turned into warnings from the `RenderEvent`s of each job, and finds the black dots at the sides that were cut. `preview::captions` finds places for the sizes above the label before the image is created, as the rest goes to its header. The tape used is computed in `core::preview` from the strips of the same plan.

The preview shares stdout and stdin with the rest of the CLI (`RefCell` in `run_request`), because `main` locks both streams once.

Two protocol profiles (`device::Profile`, a column of the device table): the **reference profile** for PT-P710BT and PT-P750W sends the control codes in the order of Ref. 2.1 (`ESC i a`, `ESC i !` on the PT-P710BT, `ESC i z` with flags `84`, `ESC i M` if the printer cuts by itself, `ESC i K`, `ESC i d`, `M 02`; ADR 0027) and waits for "printing completed" after every page, with `--chain` after the last one too; the **flags profile** sends what the C version sends for the device flags of appendix A and does not wait over USB. Raster lines are the C version's PackBits literal runs (E24) for both; with `--compress` the reference profile sends compressed lines (`packbits::compress_line`) and `5A` for empty ones (FR-PRN-08). With `--compensate-cut` the core sends the raster line twice that models with flag `LC` (PT-P710BT) lose when they stop to cut with auto cut; it changes the page images after the length check and before printing (`PrintPlan::compensate`, FR-PRN-10). `--cut` prints one white raster line and ends with `1A` (E26).

## 5. Cross-cutting concepts

- **Coordinates and render dpi**: bitmap x runs along the tape (label length), y across (`print_width`). Render dpi = printer dpi (E1), `--lp-dpi` for `lp`. With `--high-resolution` the render resolution (`Resolution`) has twice the dpi along the tape (x): texts are rasterized with their outlines scaled by 2 in x, images, QR codes and cut marks are stretched column by column, lengths in mm count at the dpi along the tape; the printer flow decides after the status whether the model and the tape allow it (FR-PRN-07).
- **Text rasterization** (FR-TXT-06, ADR 0017): `render::text::TextEngine` shapes a line with `swash` (ligatures of `--ligatures`, carried by the `Face`, so that measuring and drawing agree), rounds every glyph origin to a whole dot, draws the outline from `skrifa` with normal hinting (cached `HintingInstance` per face, weight and pixel size; y up as in the font) stretched along the tape, rasterizes it with `zeno` and sets a dot from the coverage of `--text-threshold` (`None` = default: 44 %, in high resolution 36 %; a given value applies unchanged). `measure` returns the box of the drawn dots, so layout and drawing agree.
- **Text from right to left** (`render::bidi`, FR-EXT-18, ADR 0026): `TextEngine` orders the parts of a line with `unicode-bidi`, before it splits them into fonts, and gives `swash` the direction and script of each; the clusters of a part from right to left are placed in reverse. The base direction (`--direction`) is carried by the `Face` as the ligatures are; wrapped lines get the one of their hard line. Lines without such characters skip all of this. The default alignment follows the text (`LabelStyle::for_job`).
- **Drawings** (`render::drawing`, FR-EXT-06): `zeno` checks and reads the SVG path data; the path is scaled to the height of the tape and turned into short lines. A stroke is drawn from the distance of each dot to these lines (round joins and caps), because the stroke of `zeno` has holes where lines lie on top of each other. An area is filled row by row (non-zero rule), because the 32-bit products of the rasterizer of `zeno` overflow with long lines. The bounding box comes from points on the curves; the one of `zeno` includes the control points.
- **Frames** (`render::frame`, FR-OUT-09): `compose::Parts` collects the images of the jobs and opens a frame before the first job after `--frame`; the jobs inside are rendered with larger margins, and white or black columns stand in for the lines before and after them. The lines are drawn onto the joined label, in the opposite color of the ground of each column. `Frame` decides for the middle of each dot, in dots across the tape, whether it lies on a line, so high resolution keeps the thickness; `FrameStyle::bands` lists the lines of a style from the outside inwards, and their total thickness gives the space for the content. A flag label draws a frame in each half itself (`render::flag`).
- **Job model**: the print commands `Job::{Text, Image, Cutmark, Pad, VLine, QrCode, SvgPath}` in command-line order, between them `Job::{Overlay, Below}`, which join two print commands (see Overlays, Stacks), and `Job::Setting`, an order-dependent option that applies from its position on (FR-CLI-03); `-n` appends to the last text job. A text block has any number of lines (M11.1, Q-135; V5 and V6 dropped); the tape width limits them through the font size.
- **Markdown** (`render::markdown`, ADR 0004): each line of a text block is parsed on its own (`parse_line`: trim, inline parser; no block syntax, FR-MD-08) into sections (text with `Style` bits, image). The parser makes one pass into text nodes and a delimiter stack and pairs the markers like CommonMark "process emphasis" with the word-boundary rule of FR-MD-02. Rules (`is_rule`) take no line space. Rendering uses the faces `<font>[:bold][:italic]` and `<code-font>[:bold][:italic]`, measures runs of different faces one after the other (`TextEngine::measure_runs`, `advance`) and follows the C layout (font size from the plain text, bold if the line has bold; `max_height` from the regular faces).
- **LaTeX formulas** (`render::math`, ADR 0019): `math::delimiters` finds `$…$` and splits the literal `\n` outside formulas; because the configuration file can switch `latex` on, `core::resolve` does this splitting, not the job list builder. `math/ratex.rs` is the adapter to RaTeX and returns glyphs, lines and outlines in em. `Formula` (laid out once per label) draws them in dots for a font size with the outlines, hinting and threshold of text and widens strokes thinner than 1 dot. A formula is a section like text and images, so blocks with formulas use the renderer of Markdown, without `-m` with a parser that knows only formulas; blocks without formulas take the path of plain text.
- **Overlays** (FR-OUT-10): `Job::Overlay` stands between two print commands. `compose::elements` first makes the list of the elements of a label, before anything is drawn: the print commands that belong together with the settings in effect. What depends on the elements around, such as the quiet zone of a QR code, comes from this list. `Drawn::joined` joins the images of an element, black on white, the shorter ones at the place `-a` gives them, and only the finished element is inverted and handed to `Parts`. A single print command is an element as well, so there is one path for both.
- **Stacks** (FR-OUT-11): `Job::Below` joins print commands as `Job::Overlay` does. `compose::rows` gives every print command of an element its `Place` across the tape: the space between the margins, or for a stack a row of it, with the white around it that counts for the quiet zone of a QR code. So a row is rendered as between larger margins, and `Drawn::joined` joins the rows like an overlay.
- **One label or several** (FR-CLI-03, Q-194): the CLI hands over print commands and settings in the order of the command line. Without `--multi-label`, `core::resolve` moves the settings before the print commands and rejects contradictory ones and cuts between print commands; everything after it, also the rendering, only knows settings that apply from their position.
- **Series** (`core::records`, FR-EXT-08, FR-EXT-09): `core::resolve` turns the print commands into the sections of every record, one after the other: the numbers of `--sequence` or the rows of `--data`, which `core::prepare` reads like the text files (`core::table`). Values must not be read as Markdown, a formula or `\u`, so in a line they are `render::literal`s, noncharacters that no parser knows, until the line is parsed; everything after it sees sections as with `-C`. `render::special_part` tells where braces are no placeholders. `LabelRequest::records` says to which record a section belongs, for messages (`UseCaseError::AtRecord`), the preview and the common font size: `core::output::series` renders with `LabelStyle::size_limits`, the smallest automatic size so far per text block, and renders again those labels that came out larger. `Label::font_sizes` returns the sizes.
- **Validation**: syntax (unknown option, missing value, number format of new options) in the CLI; combination rules in `core::resolve`, checked in a fixed order (first violation wins); the rules on the settings that apply for a text block are one list in `core::block_rules`. Render does not check combinations; it only makes sure that a violated rule cannot crash it. Messages are the `Display` texts of `ValidationError`; the CLI adds `pt-print:` and the `strerror` text.
- **Transport trait**: write, read with timeout, close. All hardware access goes through it, `DeviceDiscovery` (USB) and `BluetoothConnector` (RFCOMM, `bluer` with a single-threaded `tokio` runtime per connection; ADR 0006) (NFR-14).
- **Paired printer** (`-B auto`, FR-EXT-16): `BtAddress::Auto` in the request; `bluetooth_printer` in `core::printer::connect` finds address and model with `list_paired` just before the connection.
- **Shell completion** (FR-EXT-12, ADR 0025): `pt_print::completion::answer` runs first in `main` and only acts if the shell set `COMPLETE`. It copies the visible options of the `clap` definition and adds the values: words of `args::words`, tables of the core, and at run time `FontProvider::names`, `list_paired_within`, `list_connected` and `ports`, each in a thread for at most 0.5 s. The adapters for Zsh and Fish are those of `clap_complete`, those for Bash and PowerShell are our own, as they quote the values and, in PowerShell, run nothing of the command line.
- **Bluetooth channel search** (`-N auto`, FR-BT-03): `search_channel` in `core::printer::connect` connects to channels 1–30 and runs init and a status request on each (at least 1 s); the first valid reply wins and its connection is used for the run. Only `TransportError::Refused` (no service on the channel) and a missing or invalid reply go on; other connection errors stop the search.
- **Protocol profiles**: reference profile (PT-P710BT, PT-P750W) vs. device flags (other models), see the runtime view. Command bytes only in `protocol::command`; each command names its reference section (NFR-13).
- **Typestate**: `Session::print_page` returns `Printing`, which borrows the session mutably until the page is finished, so no command (not even a status request) can be sent while printing (NFR-13, Ref. 1).
- **Status evaluation**: 32-byte reply, status types, error bits, phases (spec appendix C, FR-STS-01). `--require-tape` compares the width of this first status in `core::printer`, before rendering and the preview (FR-EXT-10).
- **Configuration** (ADR 0009): the CLI finds the file (`--config`, `--no-config`, `etcetera` default path) and reads it; `core::parse_config` checks every key and value on a `toml::Table` and returns `ConfigValues`; `resolve` merges defaults < file < command line (FR-CFG-03). The generated documentation (man page from `clap_mangen` and `man/sections.roff`, udev rule from the device table, options in the README from `--help`) is checked by tests and rewritten with `UPDATE_GOLDEN=1`.
- **Platforms** (chapter 18, ADR 0012): `core::Platform` is a parameter, not a `cfg`: it decides which options exist (`supports`, V25), the texts of V7, V8, V11 and FR-CFG-04, the help epilog and whether `-P` checks for a graphical session. The CLI hides unsupported options with `command_for(platform)`; config keys of hidden options are ignored. The binary passes `Platform::current()`; tests run every platform on Linux, and the man pages `man/pt-print.1` and `man/macos/pt-print.1` are generated from the same definition (platform blocks in `man/sections.roff`). Only the transports are `cfg`-dependent: Linux and macOS USB with `nusb`, Windows USB through `usbprint` in `transport/src/windows.rs`, the only module with `unsafe`; Bluetooth with `bluer` (Linux) or a serial port with `serialport` (Windows and macOS, ADR 0014), chosen by `bluetooth_connector()`.
- **Errors and exit codes**: typed errors in libraries (`thiserror`); exit codes 0, 1, 2, 5, 64 mapped in the CLI (`messages::exit`).
- **Output vs. logging**: libraries never print; use cases report `Event`s to a `Reporter`, the CLI writes them as they happen (notes on stdout, errors on stderr, Q-54). `--debug` shows every command (except raster lines) and status annotated by the protocol decoder (Q-59). `--quiet` (FR-CLI-12) is only a matter of the CLI: `Switch::Quiet` makes the reporter drop every event and suppresses the PNG note and the `lp` output; `core::debug_and_quiet` merges both switches with the configuration (Q-85).
- **Distribution** (FR-INS-05, FR-PLT-06, ADR 0016): the release workflow builds the Windows ZIPs, the Linux tarballs and `.deb` packages from the same release binary and a source RPM from which COPR builds the RPMs for Fedora (started by `copr.yml` when a release is published, Q-165; it also adds the chroots of new Fedora versions, Q-166); `scripts/package-linux.sh` holds the Linux packaging, `scripts/package-macos.sh` the macOS tarball (arm64, not notarized, Q-161), `packaging/` the spec file, the Debian maintainer scripts and the Windows resources. The Homebrew formulas `pt-print` (finished program) and `pt-print-source` are in `HomebrewFormula/`, so that the repository is its own tap; `homebrew.yml` updates them when a release is published (Q-162), `homebrew-tap.yml` installs both on macOS to check them (Q-203). `.cargo/config.toml` links the C runtime of the Windows MSVC builds statically (ADR 0020); `scripts/check-runtime-deps.sh` checks the linked libraries of the Linux, Windows and macOS binaries (NFR-15).
- **Testing**: unit tests per module; `MockTransport` with scripted, trigger-based replies, fault injection and a transcript of writes and reads; annotated byte stream snapshots with `insta` (`tests/snapshots/`, `cargo insta review`); PackBits property tests with `proptest`; status fixtures and real captures (`tests/fixtures/status/`); golden images (`tests/golden/render/`, `UPDATE_GOLDEN=1`, diffs in `target/golden-diff/`); `CliRunner` for in-process CLI tests; a few `assert_cmd` end-to-end tests; architecture test; requirement coverage script.

## Protocol reference (NFR-13)

| | |
|---|---|
| Document | Brother "Software Developer's Manual – Raster Command Reference PT-E550W/P750W/P710BT" |
| Version | 1.02 |
| URL | <https://download.brother.com/welcome/docp100064/cv_pte550wp750wp710bt_eng_raster_102.pdf> |
| SHA-256 | `71524839e6a99c24bfa241fe9bab7d31ef1dffef9f1e32e1dc2ad7a2d5e62709` |
| Checked | 2026-12-04 (M3: sections 1, 2.1, 2.3.5, 4, 5.1) |

The PDF is not part of the repository (terms of use). Status bytes 20–21 (phase number) are high byte first (Ref. 4 "ESC i S", table (6)).

## 6. Architecture decisions

See [`adr/README.md`](adr/README.md).

## 7. Risks and technical debt

| Risk / debt | Mitigation |
|---|---|
| `bluer` fails the release criteria of NFR-11 | ADR 0006, reviewed at every milestone |
| `png` pulls two `miniz_oxide` versions | `deny.toml` exception, ADR 0011 |
| PT-P750W and other models are not tested on hardware | documented as untested; reference profile only verified on PT-P710BT |
| The USB transport (`UsbDiscovery`) has no automatic tests | hardware checklist in `docs/device-tests.md` |
| Windows on ARM64 is not tested on a device; on Windows x86_64 and macOS USB and Bluetooth are confirmed (Q-75, Q-76, 2026-12-20) | M7 checklist in `docs/device-tests.md`; CI runs all tests without hardware on Windows (x86_64, ARM64) and macOS (`macos.yml`); README marks ARM64 untested |
| `unsafe` in the Windows module (exception from NFR-05) | ADR 0012; one file, `// SAFETY:` on every block (clippy), architecture test |
| `clap` error texts differ from argp | exit codes are the contract (NFR-01) |
