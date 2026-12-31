# Open findings

State of 2026-12-31, after M17. IDs are stable: E = error, R = refactoring; the next free ones are E16 and R55. Remove an entry when it is done. What M14 to M16 did, with the decisions: `docs/refactoring-plan.md`. Line numbers move, the names stay.

## Errors

None open.

## Refactorings

Benefit / risk: 1 low, 2 medium, 3 high. Complexity as in AGENTS.md.

| ID | Rule | What | Benefit | Risk | Complexity |
|---|---|---|---|---|---|
| R24 | D1 | Full option table from which clap definitions, configuration and completion are generated | 3 | 3 | high (ADR); R4 with R5 is the simpler way (Q-244) |
| R31 | D13 | Functions above 60 lines: `Formula::new` (89), `block::render_at` (77), `math::ratex::translate` (77), `config::set` (71), `drawing::render_path` (71), `run_session` (64), `new` in `preview/captions.rs` (61). Split one when it is changed anyway | 1 | 2 | low each |
| R51 | D3 | `between_margins` in `compose/mod.rs` ends its `match` over `Job` with `_ =>` and an empty image, for the jobs that never get there (`Cutmark`, `Pad`, `Setting`, `Overlay`, since M17.2 also `Below`, which the compiler did not point out there); a new kind of job that `elements` takes as a print command would print nothing without a message. Name these jobs, or give it a type of its own for the elements that are drawn | 1 | 1 | low: render |
| R52 | D1, D13 | Which print command `--overlay` or `--below` joins is worked out in three places: `check_joints` (`core/joints.rs`), `joint` (`render/job.rs`, public, used only by `core/block_rules.rs`) and `elements` (`compose/elements.rs`). Move `joint` with `is_joint` and its test to `core/joints.rs`, so that all rules of the check stand together; `elements` stays, render does not check | 1 | 1 | low: core, render |
| R53 | D8 | The preview sorts the sizes of an element by their first column (`notes` in `core/preview.rs`), so with `--below` a centered shorter row comes after a longer one below it: `A --below=30% 'long text here'` shows `8.4 pt, 19.6 pt`, with `-a left` `19.6 pt, 8.4 pt`; with `--overlay` the same. FR-PRV-01 does not name an order: a question for chapter 16 first. Keep the sizes of an element together in the order of its print commands | 2 | 1 | medium: core, render, perhaps golden images of the preview |
| R54 | D14 | `docs/architecture.md`, "Job model", does not list `Overlay`, `Below` and `Setting`; the comment of `notes` in `core/preview.rs` names only FR-OUT-10, not FR-OUT-11 | 1 | 1 | low: documents and a comment |

Not a finding, although above D13: `args.rs::definition` (list of the options for `clap`, Q-244), `command::describe` (92 lines, one entry per command), the cognitive complexity 17 of the parser in `markdown/inline.rs`, and ID and strerror of `ValidationError` (R44: `id()` is a complete `match` that only tests use).

Checked and no error: px at the dpi across the tape with `-H` and `-r` (FR-LAY-06), lengths with `--margin` in `-w` and in the preview (FR-OUT-02, Q-191), `-N 256` (FR-BT-03 allows every number from 1).

Checked after M17 and no error: a row of `--below` against the same print command between `--vmargin` margins with `--overlay` (15 layouts with 14 options each), module and place of QR codes in a row for 440 heights and gaps, `row-gap` against `--row-gap`, print over USB and Bluetooth, with copies and `--cut-every`, and `lp` against `-w`.
