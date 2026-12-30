# Open findings

State of 2026-12-30, commit db26092, from reading all production code. IDs are stable: E = error, R = refactoring. Remove an entry when it is done. Line numbers move, the names stay.

## Errors

| ID | What happens | Demanded | Place |
|---|---|---|---|
| E1 | `copies` above `u32::MAX` in the configuration file is accepted and prints 1 label; the command line rejects the value | FR-CFG-02, FR-CLI-10 | `printer.rs` and `lp.rs` in core, `try_from(copies).unwrap_or(1)`; `timeout` is accepted as well |
| E2 | `-P --copies 4000000000 --cut-every 0`: multiplication overflow in the preview; panic in the dev profile, the release profile has no overflow check and calculates a wrong length | FR-PRV-01, NFR-03 | `image()` in `core/preview.rs` |
| E3 | `--debug --compress` prints a line for each empty raster line (`5A`) | Q-59: without raster lines | `DebugSink::sent` in `core/printer.rs` |
| E4 | `--cut-every 0100` reports `'100'` | FR-OUT-05: `'<value>'` | `cli/args.rs` |
| E5 | `--symbol-fonts Auto` is taken as font name, then symbols have no glyph; `--font AUTO` works | FR-CLI-10: case matters except for `--qr-ecc`; but `auto` of `--font` and `--code-font` works in any case: which rule applies is a `Q-nn` | `from_list` in `render/symbol_fonts.rs` |
| E6 | `-v` with strips (`--cut-every` other than 1) prints no progress line | FR-EXT-19 says one line per copy, nothing on strips: needs a `Q-nn` | `done_label` in `core/printer.rs` |

## Refactorings

Benefit / risk: 1 low, 2 medium, 3 high. Complexity as in AGENTS.md.

| ID | Rule | What | Benefit | Risk | Complexity |
|---|---|---|---|---|---|
| R1 | D2 | `copies` and `timeout` with their range from reading on; solves E1, E2 with a bounded product | 3 | 1 | medium |
| R2 | D9 | One helper for mm, px, dpi, rounding and formatting | 2 | 1 | medium |
| R3 | D10 | `Bitmap::draw`, `fill_rect`, `crop` instead of the loops outside `bitmap.rs` | 2 | 1 | low |
| R4 | D1 | `OptionId::ALL`; derive `OPTION_IDS`, `ORDERED`, the configuration keys and the defaults shown from one table | 3 | 2 | medium |
| R5 | D1 | One struct for the fields that `Arguments` and `ConfigValues` share, with one `or()` | 3 | 2 | medium |
| R6 | D1, D8 | `Vertical`/`VerticalSetting` and the separate `Job` variants become `JobSettings` with one `Setting`; the name `Vertical` is wrong since frame, image and drawing settings are in it | 3 | 2 | medium |
| R7 | D8 | Jobs, cuts and text files in one ordered list instead of three with indexes | 2 | 2 | medium |
| R8 | – | Split `resolve`: settings and action first, then the texts; `Action::renders()` instead of two opposite conditions | 2 | 2 | low |
| R9 | D6 | Rendering returns the chosen size; no reading, cutting or swapping of the event list | 3 | 2 | low |
| R10 | D7 | One helper for errors that `-f` tolerates, one event `Forced(error)` | 2 | 2 | medium |
| R11 | D15 | One `Limit` (option, length, fixed or maximum) and one search for the font size instead of 3–4 | 3 | 2 | low |
| R12 | D15 | One layout flow for text and Markdown; drawing and measuring a line stays different | 3 | 3 | medium |
| R13 | D13 | Split `core/printer.rs`: connecting, printing and cutting, margins and resolution, preview adapter; `print` and `show_inserted` share their steps | 3 | 1 | low |
| R14 | D12 | `supports(model, option)` and one event for ignored options | 2 | 1 | medium |
| R15 | D13 | Split `render/text.rs` (faces, engine, messages, layout) and `compose.rs`; one list of parts instead of images, inverted and margins | 2 | 1 | low |
| R16 | D5 | One table of names per value enum (about 10) for parsing, output and completion; solves E5 | 2 | 1 | medium |
| R17 | – | Direct call or `fn` pointer instead of the closure type `R` in `flag.rs` and `rotate.rs`, always `text_block` | 1 | 1 | low |
| R18 | D3, D11 | Protocol: enum instead of model names as text, tape name without fallback `36`, "is a raster line" as a function (solves E3), remove `PI_KIND`, `PI_LENGTH`; check whether `Compression::None`, `packbits::decode`, `margin_tenth_mm` are still wanted, production code does not use them | 2 | 1 | medium |
| R19 | – | Transport: `io_error` and the filter for control characters once; vendor ID passed in instead of `0x04f9` | 1 | 1 | medium |
| R20 | – | Remove `impl ByteStream for Device` in `windows.rs`, unused since Bluetooth ports go through `serialport` | 1 | 1 | high (platform code) |
| R21 | – | Small: hundredths parsed and shown once (`FontSize`, `LineSpacing`, `Length`); escape rules once in `escape.rs`; `partitions` in `wrap.rs` calculates its table once instead of per number of lines | 1 | 1 | low |
| R22 | D14 | Correct comments: V5, V6 in `args.rs` and `validate.rs`; doc comment of `margin_dots` stands above `with_margin_lines`; M12 and V43 in `docs/architecture.md` | 1 | 1 | low |
| R23 | – | Run `health.py` in `scripts/check.sh` and CI, so that the numbers cannot grow | 2 | 1 | low |
| R24 | D1 | Full option table from which clap definitions, configuration and completion are generated | 3 | 3 | high (ADR); R4 with R5 is the simpler way |
