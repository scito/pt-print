# Open findings

State of 2026-12-30, after M14 and the full analysis of all crates. The entries are planned as M15 in `docs/refactoring-plan.md`, except R24, R31, R35 and R36. IDs are stable: E = error, R = refactoring. Remove an entry when it is done. What M14 did, with the decisions: `docs/refactoring-plan.md`. Line numbers move, the names stay.

## Errors

| ID | What happens | Demanded | Place |
|---|---|---|---|
| E7 | `--vertical --column-gap 1 ' ' -n ' '` (automatic size, also with `--fixed-length`) runs on: stopped after 15 s in the release build, overflow panic in `zeno` after 27 s in the debug build. The guard asks for `width == 0`, but the width is the gap | Nothing is printed, the smallest size (Q-251) | `upright.rs`, guard `smallest.width == 0` and `Block::search` |
| E8 | A formula without ink moves the text: `--latex -s 30 -t '-$\,$'` has its ink in rows 25-30, `-t '-'` in rows 35-40. The empty box (0, 0, 0, 0) joins the ink box | Placement by the ink (FR-TXT-07, FR-TEX-03) | `TextBox::union`, `Measuring::bounds` in `markdown/render.rs` |
| E9 | `--force-tape-width`, `--lp-width-px` and `--lp-dpi` up to 4294967295: `memory allocation of ... bytes failed`, exit 134 | `invalid value for …`, exit 1; limits 1000, 2400 and 2400 (Q-249) | `Bitmap::new`, `args.rs`, `config.rs` |
| E10 | `--rotate-repeat --angle 180 --fixed-length 10 -s 30 LANGERTEXT`: the message names `--max-length` | The option given (FR-LAY-04, FR-LAY-07) | `rotate.rs::half_turn` |
| E11 | A status with a wrong header while waiting for the end of printing: `read error: got 32 instead of 32 bytes` | A text that names the cause (FR-USB-03, FR-STS-02) | `PrintError::BadStatus` in `session.rs` |
| E12 | The preview of a series shows 10 records instead of 5 if one of its two labels is empty (`--sequence 11:30 -t 'N{n}' -C -t ' '`) | The first 5 records (FR-EXT-08) | `core/preview.rs::labels_shown` |
| E13 | `--font 'auto code' A` prints in Roboto Mono: an internal name of the renderer is accepted from outside | `font 'auto code' not found`, exit 1 (FR-TXT-03) | `font.rs::AUTO_CODE_FONT` |

## Refactorings

Benefit / risk: 1 low, 2 medium, 3 high. Complexity as in AGENTS.md.

| ID | Rule | What | Benefit | Risk | Complexity |
|---|---|---|---|---|---|
| R24 | D1 | Full option table from which clap definitions, configuration and completion are generated | 3 | 3 | high (ADR); R4 with R5 is the simpler way (Q-244) |
| R31 | D13 | Functions above 60 lines: `block::render_at` (89), `Formula::new` (89), `render_with_margins` (84) and `between_margins` (64) in `compose`, `math::ratex::translate` (77), `control_codes` in `session.rs` (73), `drawing::render_path` (71), `print_pages` (70), `new` in `preview/captions.rs` (68), `config::set` (67), `run_session` (63). Split one when it is changed anyway | 1 | 2 | low each |
| R32 | D13 | More than 5 parameters, mostly face, size and resolution side by side: 5 functions in `text/engine.rs` and 2 in `upright.rs`; a struct for the three would also shorten the calls. The other 8 places are single functions | 2 | 1 | low: render, golden images unchanged |
| R33 | D1 | `Limit` as a parameter of `within_length` that the layout modes pass on, with its option apart from whether the block is padded; now `half_turn` and `copy_style` write `max_len` and `fixed_len` into a copied style. Solves E10 | 3 | 1 | low: render |
| R34 | D3 | Layout mode as an enum (normal, rotated, upright, flag) instead of independent fields that `text_job`, `for_job`, `half_turn`, `quarter_turn` and `copy_style` reset one by one; after R33 | 3 | 2 | low: render, golden images unchanged |
| R35 | D8 | Print plan: a pure list of the planned pages (first, continued, wait, cut after) that `print_pages` only sends; now computed inside its loop and testable only through the bytes | 3 | 2 | low: core, byte stream unchanged |
| R36 | D8 | `chain`, `precut`, `auto_cut`, `cut_each` in `PageSettings` as one enum; after R35 | 2 | 2 | medium: protocol and core |
| R37 | D3 | No ink as `Option<TextBox>` instead of a box of zeros; solves E7 and E8, same cause as Q-248 | 3 | 1 | low: render |
| R38 | D8 | One struct per line instead of parallel vectors: `Block` in `markdown/render.rs` and `upright.rs`, `Wrapper` in `wrap.rs`; structs for the tuples `Parts` and `drawn` | 3 | 1 | low: render |
| R39 | D1 | Measures of the lines and `LineInk` computed in one place (`engine.rs`, `markdown/render.rs`, `wrap.rs`, `upright.rs`, `block.rs`) | 2 | 1 | low: render |
| R40 | D5 | Fonts parsed once into `FontSpec` instead of strings such as `base:bold:italic` that are put together and parsed again | 2 | 2 | low: render |
| R41 | D13 | `render_with_margins`: first a list of elements with their settings, overlays and neighbours, then drawing; after R34 | 2 | 2 | low: render, golden images unchanged |
| R42 | D3 | `TapeInfo` with the dots per resolution instead of four fields and a silent `_ => full_180` in `media.rs::full_width` | 2 | 1 | medium: protocol and core |
| R43 | D1 | Global switches as a set by `OptionId` instead of fields in `GlobalOptions`, `switch_mut` and `Settings` | 2 | 2 | medium: core and CLI |
| R45 | D8 | Lists and information options (`--list-...`) as one table with kind and `verbose` in `args.rs::parse` and `lib.rs` | 2 | 1 | low: CLI |
| R46 | D3 | `WidthSource` split into a known width and a printer, so that `UseCaseError::NotImplemented` is not needed | 2 | 1 | medium: core and CLI |
| R47 | D8 | Iterator over the pieces of the preview with their positions instead of a running `start` | 1 | 1 | low: render |
| R48 | D1 | Tape widths in `invalid_tape_width` and the help texts from `tape_widths()` | 1 | 1 | low: CLI |
| R49 | D14 | Outdated comments: `core/lib.rs` (V1-V13, M2), `config.rs::ends`, `args.rs::Parsed::Text`, three times `None` for `normal` in `render/settings.rs` | 1 | 1 | low: comments only |
| R50 | D5 | The color tables of appendix D say which colors are plain; now `core/preview.rs::colors` filters names as text (`Other`, `Heat-shrink Tube`, `Stencil`) | 2 | 1 | medium: protocol and core |

Not a finding, although above D13: `args.rs::definition` (list of the options for `clap`, Q-244), `command::describe` (92 lines, one entry per command), the cognitive complexity 17 of the parser in `markdown/inline.rs`, and ID and strerror of `ValidationError` (R44: `id()` is a complete `match` that only tests use).

Checked and no error: px at the dpi across the tape with `-H` and `-r` (FR-LAY-06), lengths with `--margin` in `-w` and in the preview (FR-OUT-02, Q-191), `-N 256` (FR-BT-03 allows every number from 1).
