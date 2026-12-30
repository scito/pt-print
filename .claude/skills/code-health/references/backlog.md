# Open findings

State of 2026-12-30, after M15. IDs are stable: E = error, R = refactoring; the next free ones are E16 and R52. E15, R35 and R36 are planned as M16 (`docs/refactoring-plan.md`; Q-252). Remove an entry when it is done. What M14 and M15 did, with the decisions: `docs/refactoring-plan.md`. Line numbers move, the names stay.

## Errors

| ID | What happens | Demanded | Place |
|---|---|---|---|
| E14 | `--multi-label --frame -p 5 -Q x --overlay --no-frame -p 1 -p 5`: the frame ends directly behind the QR code, but the code has a quiet zone of 1 module, not 4; with `--no-frame` behind the overlay it has 4. Only if a white `-p` stands inside the frame before the code | The line of the frame is a neighbour (FR-OUT-09, Q-88) | `compose/elements.rs::neighbours`: `frame_given` of the next element, without `changes_frame` of the own one |
| E15 | The header of the preview says `auto cut` for models without reference profile and without `ESC i A` (e.g. `-P --model PT-P700 --tape-width 12 --copies 2 A`, also with two sections of `-C`); no `ESC i M` is sent, every page ends with `1A` | `auto cut` or `no auto cut` as they apply (FR-PRV-01, FR-OUT-05) | `printer/pages.rs::cuts_at_the_start`: `job.auto_cut()` without the profile |

## Refactorings

Benefit / risk: 1 low, 2 medium, 3 high. Complexity as in AGENTS.md.

| ID | Rule | What | Benefit | Risk | Complexity |
|---|---|---|---|---|---|
| R24 | D1 | Full option table from which clap definitions, configuration and completion are generated | 3 | 3 | high (ADR); R4 with R5 is the simpler way (Q-244) |
| R31 | D13 | Functions above 60 lines: `Formula::new` (89), `block::render_at` (81), `math::ratex::translate` (77), `control_codes` in `session.rs` (73), `config::set` (71), `drawing::render_path` (71), `print_pages` (70), `run_session` (66), `between_margins` (65) in `compose`, `new` in `preview/captions.rs` (61). Split one when it is changed anyway | 1 | 2 | low each |
| R35 | D8 | Print plan: a pure list of the planned pages (first, continued, wait, cut after) that `print_pages` only sends; now computed inside its loop and testable only through the bytes | 3 | 2 | low: core, byte stream unchanged |
| R36 | D8 | `chain`, `precut`, `auto_cut`, `cut_each` in `PageSettings` as one enum; after R35 | 2 | 2 | medium: protocol and core |
| R51 | D3 | `between_margins` in `compose/mod.rs` ends its `match` over `Job` with `_ =>` and an empty image, for the jobs that never get there (`Cutmark`, `Pad`, `Setting`, `Overlay`); a new kind of job would print nothing without a message. Name these jobs, or give it a type of its own for the elements that are drawn; together with R31 | 1 | 1 | low: render |

Not a finding, although above D13: `args.rs::definition` (list of the options for `clap`, Q-244), `command::describe` (92 lines, one entry per command), the cognitive complexity 17 of the parser in `markdown/inline.rs`, and ID and strerror of `ValidationError` (R44: `id()` is a complete `match` that only tests use).

Checked and no error: px at the dpi across the tape with `-H` and `-r` (FR-LAY-06), lengths with `--margin` in `-w` and in the preview (FR-OUT-02, Q-191), `-N 256` (FR-BT-03 allows every number from 1).
