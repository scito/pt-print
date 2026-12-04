# Architecture

Compact arc42 description of `pt-print` (NFA-06). Requirements are in [`spezifikation.md`](spezifikation.md) (German, single source of truth); decisions in [`adr/`](adr/README.md).

Status: milestone **M2** (skeleton, rules, test infrastructure; rendering and PNG output). Sections marked *(planned)* describe the design for later milestones.

## 1. Goals and constraints

- Rust reimplementation of `ptouch-print` (C) with parts of `pt-p710bt-label-maker` (Python): same command line, plus Bluetooth, `lp`, configuration file, preview (chapters 1–12 of the specification).
- Fedora 45, Rust 1.100 (MSRV), GPL-3.0-only, no `unsafe`, few runtime libraries (NFA-15).
- Logic testable without hardware (NFA-14); the PT-P710BT is the only test device.
- Protocol of PT-P710BT/PT-P750W according to the Brother reference (NFA-13, ADR 0002).

## 2. Context

```mermaid
flowchart LR
    User -->|command line| CLI[pt-print]
    Shell -->|argv, stdin| CLI
    CLI -->|USB bulk| Printer[P-Touch printer]
    CLI -->|RFCOMM via BlueZ/D-Bus| Printer
    CLI -->|lp| CUPS
    CLI -->|dlopen| fontconfig
    CLI -->|xdg-open| Viewer[Image viewer]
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

| Crate | Responsibility | Public API (M2) |
|---|---|---|
| `pt-print-transport` | Byte stream to the printer; no Brother knowledge | `Transport`, `DeviceDiscovery`, `UsbDeviceInfo`, `TransportError`, `Clock`, `SystemClock`; feature `testing`: `mock::{MockTransport, MockDiscovery}`, `MockClock` |
| `pt-print-protocol` | Brother raster protocol, device and tape tables, status | `device::{DEVICES, find_by_usb_id, find_by_name, supported_names}`, `tape::{TAPES, find_by_mm}`, `status::{Status, offsets, constants}`; feature `testing`: `StatusBuilder`, `fixtures`, `scenario`, `parse_hex_capture` |
| `pt-print-render` | Jobs → 1-bit image | `render_label`, `LabelStyle`, `RenderEvent`, `RenderError`, `join`, `Job`, `Bitmap` (PNG in/out, ASCII), `FontProvider` / `SystemFonts` (fontique), `ImageSource` / `FileImageSource`, `text` (swash: measuring, drawing, font size search), `marks`, `Align`, `markdown::is_rule`; feature `testing`: `assert_golden` |
| `pt-print-core` | Use cases and all rules | `Arguments`, `OptionId`, `JobListBuilder`, `ConfigValues`, `resolve` → `LabelRequest` / `ValidationError`; `write_png`, `render`, `Ports`, `UseCaseError` |
| `pt-print` | CLI adapter | `run(args, &mut Env) -> u8` (`Env`: stdout, stderr, stdin, fonts), `args::parse` |

Modules follow NFA-05, e.g. `protocol::{device, tape, status, command, raster, packbits, session}`; modules not listed in the table arrive with later milestones.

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
    core-->>cli: LabelRequest or ValidationError (V1–V13, V21, V22)
    cli-->>main: exit code (0, 1, 64)
```

### PNG output (M2)

```mermaid
sequenceDiagram
    participant cli as pt-print::run
    participant core as core::write_png
    participant render as render::render_label
    cli->>core: LabelRequest, Ports (fonts, images)
    core->>core: print width and dpi (--force-tape-width: 180 dpi, -L: --lp-*)
    core->>render: jobs, LabelStyle
    render->>render: per job: text (font loaded on first text job), image, cutmark, padding; join top-aligned; middle mark
    render-->>core: Bitmap or nothing to render, RenderEvents
    core->>core: 1-bit PNG with pHYs
    core-->>cli: PngWritten (length in mm) or UseCaseError
    cli->>cli: events and result → stdout / stderr, exit 0 or 1 (Q-52, Q-54)
```

### Printing, `--cut`, `--info` *(planned, M3/M5)*

Render all jobs to one bitmap as for PNG; for a printer: open the transport (USB discovery or Bluetooth), invalidate + initialize, query status, send each page per protocol profile, finalize, wait for "printing completed" where required (FA-STS-02, E22).

## 5. Cross-cutting concepts

- **Coordinates and render dpi**: bitmap x runs along the tape (label length), y across (`print_width`). Render dpi = printer dpi (E1), `--lp-dpi` for `lp`.
- **Job model**: `Job::{Text, Image, Cutmark, Pad}` in command-line order; `-n` appends to the last text job. Up to 7 entries per text block (4 lines + 3 Markdown rules, V6), 4 text lines (V5).
- **Validation**: syntax (unknown option, missing value, number format of new options) in the CLI; combination rules in `core::resolve`, checked in a fixed order (first violation wins). Messages are the `Display` texts of `ValidationError`; the CLI adds `pt-print:` and the `strerror` text.
- **Transport trait**: write, read with timeout, close. All hardware access goes through it and `DeviceDiscovery` (NFA-14).
- **Protocol profiles**: reference profile (PT-P710BT, PT-P750W) vs. device flags (other models) *(planned, M3)*.
- **Status evaluation**: 32-byte reply, status types, error bits, phases (spec appendix C, FA-STS-01).
- **Configuration**: defaults < file < command line (FA-CFG-03), parsed in the core *(planned, M6)*.
- **Errors and exit codes**: typed errors in libraries (`thiserror`); exit codes 0, 1, 2, 5, 64 mapped in the CLI (`messages::exit`).
- **Output vs. logging**: libraries never print; the CLI writes the specified messages to the streams of `Env`; `log` for debug output *(planned)*.
- **Testing**: unit tests per module; `MockTransport` with scripted, trigger-based replies and fault injection; status fixtures and real captures (`tests/fixtures/status/`); golden images (`tests/golden/render/`, `UPDATE_GOLDEN=1`, diffs in `target/golden-diff/`); `CliRunner` for in-process CLI tests; a few `assert_cmd` end-to-end tests; architecture test; requirement coverage script.

## 6. Architecture decisions

See [`adr/README.md`](adr/README.md).

## 7. Risks and technical debt

| Risk / debt | Mitigation |
|---|---|
| `bluer` fails the release criteria of NFA-11 | ADR 0006, reviewed at every milestone |
| `png` pulls two `miniz_oxide` versions; `swash`/`fontique` two `read-fonts` versions | `deny.toml` exceptions, ADR 0005/0011 |
| PT-P750W and other models are not tested on hardware | documented as untested; reference profile only verified on PT-P710BT |
| The phase number byte order (status bytes 20–21) is read high byte first | verify against the reference in M3 |
| `clap` error texts differ from argp | exit codes are the contract (NFA-01) |
