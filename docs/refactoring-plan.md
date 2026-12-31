# Plan of M14 to M16: simplification of the code

Order of the refactorings from the code reviews of 2026-12-30 (NFR-05, NFR-10): M14, M15 and M16 (printing) are done; M16 is tested on the device (2026-12-31, N1–N6 in [`device-tests.md`](device-tests.md)). The goal is simpler and more robust code with the same functions: only the steps marked **behavior** change what the user sees. The findings with their evidence are in `.claude/skills/code-health/references/backlog.md` (IDs `E…`, `R…`), the design rules D1–D16 in [`code-style.md`](code-style.md), the decisions in chapter 16 of the [specification](specification.md) (Q-242–Q-253).

The status is kept in three places, updated in the commit of each step: the column "Status" below, the status line of `AGENTS.md` (last step done, next step, steps skipped) and, at the end of a phase, the header of the specification.

## Procedure of a step

The steps are implemented without questions to the owner, one commit each (Q-247; for M15 request of the owner, 2026-12-30). All questions on the steps of M15 are answered (NFR-09).

1. Working tree clean? Read the row below, the entries in the backlog and the sections of the specification it names. To resume after an interruption: the first step with the status "open" whose preconditions are done; `git log --oneline` shows what is committed.
2. For an error or **behavior**: specification first, then a failing test, then the code. For a refactoring: check that tests cover the places; if not, add the test first, so that it passes before and after.
3. Change the code. Only what the step says; further findings go into the backlog.
4. Check:
   - `cargo fmt --all`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features` with `INSTA_UPDATE=no`; with changes to `cfg` or transport also clippy for the Windows target (`AGENTS.md`, "Commands").
   - `git status --short tests man docs/symbols README.md` and `git diff --stat -- '*.snap'`: golden images, snapshots, man page and options tables are unchanged, unless the step names them.
   - `.claude/skills/code-health/scripts/compare.py` (since M15; about 30 s): runs about 1500 command lines with the program of the last commit and with that of the working tree, and compares messages, exit codes, PNG files and previews. A refactoring has no differences; with **behavior** each one is what the step says. Run it before the commit, as it compares with `HEAD`.
   - `.claude/skills/code-health/scripts/health.py`: nothing worse; if something is better, store it with `--clippy --update-baseline`.
5. Note every decision that the plan does not make, with its reason, in the section "Decisions" (request of the owner, 2026-12-30). Update the documents that the step touches (`docs/architecture.md` for modules, `CHANGELOG.md` only for **behavior**), remove the finding from the backlog, set the status here and in `AGENTS.md`.
6. Commit with the subject of the row plus the IDs, e.g. `refactor: one conversion between mm and px (NFR-05, D9, M14.7)`. No push.

At the end of a phase `scripts/check.sh` runs completely, and `compare.py --all --ref <last commit before the phase>`. A failure there is corrected in a commit of its own that names the step.

**Obstacle** (Q-247): an unexpected change of a golden image, a snapshot, the help or a message, a test that fails and cannot be explained, a difference of `compare.py` that the step does not name, or a step that turns out to be of high complexity. Then try once with a smaller scope. If that does not help, restore the files of this step (`git restore`), set the status "skipped: <reason>", commit that note and go on with the next step that does not need this one. Never update golden images or accept snapshots to get past an obstacle, never weaken a test or remove a command line from `compare.py`. A new question for the owner becomes `Q-nn` in chapter 16.

Not part of the run: printing, tests on a device, `git push`. The code for macOS is compiled only in the CI, i.e. after the owner has pushed.

## M16: steps (printing)

Phase 4 of the analysis of 2026-12-30: which pages a print job has, where they are cut and where the program waits. Prepared at the end of M15 (request of the owner, 2026-12-30). All questions are answered (NFR-09): all steps and then the test on the device (Q-252 (a)), but chain printing stays as it is (Q-253 (c)), so M16.5 is not done.

Complexity: high – by the rules of `AGENTS.md`, as a test on the device should follow; the changes themselves are low to medium (core, in M16.4 also protocol), and the main risk is another order of commands, which only a real printer shows. Simpler alternatives, from which the owner chose the first one (Q-252):

| Alternative | Complexity | What is lost |
|---|---|---|
| All steps, then the device test (**chosen**) | high | – |
| Only M16.2 and M16.3: the error of the preview and the plan of the pages | low: core | `precut`, `auto_cut` and `cut_each` stay three fields that depend on each other and on the profile. No device test needed, as nothing changes in the protocol crate and M16.1 compares what is sent |
| Only M16.2: the error of the preview | low: core | Also the plan: what is sent when stays inside the loop of `print_pages` and can only be tested through the bytes |

The procedure above applies, with one addition: `compare.py` never prints, so what is sent is compared by `crates/pt-print/tests/print_jobs.rs` (M16.1). Its snapshots stay unchanged in every step; one that changes is an obstacle.

| Step | Findings | Work | Done when | Complexity | After | Status |
|---|---|---|---|---|---|---|
| M16.1 | – | `test: what every print job sends` (NFR-02, NFR-14, FR-OUT-03, FR-OUT-05, FR-CUT, FR-EXT-19): `tests/print_jobs.rs` records commands, number of raster lines, end of every page and every message waited for, for 92 calls on 7 models (one of each kind) over USB and Bluetooth, and the lines of `-v` for 9 calls on 3 models | The snapshots also fit the code before M15 (398d7e1): checked, so M15 did not change what is sent | low: tests | – | done |
| M16.2 | E15 | **behavior** `fix: auto cut in the preview only where it is sent` (FR-PRV-01, FR-OUT-05, D15): `Cutting::cuts_at_the_start` counts several pages only for models with the reference profile, the only ones that get `ESC i M` for them | Test: the header for a PT-P700 with `--copies 2` and with two sections says `no auto cut`, with `--auto-cut` `auto cut`; for a PT-P710BT, a PT-P750W and with copies on a PT-P900 (`ESC i A`) as today | low: core; header of the preview of models without reference | – | done |
| M16.3 | R35 | `refactor: a plan of the pages to print` (FR-OUT-03, FR-OUT-05, FR-CUT, FR-STS-02, FR-EXT-19, D8, D13): `Cutting` and `JobPages` become a plan that is made from labels, device and settings, without session and reporter. For every page it gives image, section and copy, whether it starts a job, whether it is the first one, how it ends, whether the program waits after it, and what `-v` then reports. `print_pages` only goes through it: next job, send, report. Pages by index or as an iterator, never as a list, as `--copies` goes up to 4294967295. The connection is an argument of the function that gives the pages, as the preview has none. The cut of its own before the strips stays a property of the plan (its errors are `cut failed`, and it is always a full cut) | `print_pages` within 60 lines and without calculations on pages; tests of the plan without a printer: one label, sections, copies, both, strips in one page, strips too long for it, cut of its own, `--chain`, `-C` at the end, both profiles, USB and Bluetooth; for reference models the blank tape counted for the preview (`jobs()`) is the number of jobs in the plan | low: core; order of commands and messages | M16.1, M16.2 | done |
| M16.4 | R36 | `refactor: auto cut as one value` (FR-PRN-03, FR-OUT-05, D8, D12, D16): one enum in `PageSettings` instead of `precut`, `auto_cut` and `cut_each`: off, after every page (`ESC i M`), after each n pages (`ESC i M` and `ESC i A`). The plan of M16.3 decides, with `supports` for `--auto-cut`; the session sends the value the same way for both profiles and does not ask for flag `PC` any more. `cuts_at_the_start` and the condition of `--compensate-cut` become a comparison with it. `chain` stays a field of its own (Q-253). The comments and FR-OUT-05 say that `--auto-cut` works "in the first page"; it is sent in every page, as in C: correct them | No combination of the three fields left; `control_codes` within 60 lines; `fr_prn_03_precut_only_with_flag` and `q_60_auto_cut_per_page_only_with_reference_profile` check the same models in the tests of the plan | medium: protocol and core; a model gets auto cut or loses it | M16.3 | done |
| M16.5 | Q-253 | **behavior**, only with the answer (a): `fix: chain printing only after the last page` (FR-CUT, FR-OUT-05, FR-PRN-02, E11, E28; Ref-E5 and Ref-P900 4 "ESC i K"): on models without reference profile a page followed by a cut is sent as without `--chain`; the plan gives the value for each page | Specification first; only snapshots of these models with `--chain` and several pages change, the last page of each stays; entry in `CHANGELOG.md` | high: other commands for printers that nobody in the project can test | M16.4 | not done: Q-253 (c) |
| M16.6 | – | `docs: M16 finished`: skill `code-health` over the changed code, `docs/architecture.md`, status in specification and `AGENTS.md`, `compare.py --all --ref` with the commit before M16.2; ask the owner to run the "M16 checklist" in `docs/device-tests.md` | `scripts/check.sh` complete without errors; the only differences are those of M16.2 | low: documents | all | done |

Not part of M16, although found in the same analysis or during M15: E14 and R51 (both done afterwards, 2026-12-31); R24 and R31 (except the two functions above) stay in the backlog.

## M16: decisions

| Step | Decision | Reason |
|---|---|---|
| M16.2 | The error of the preview is corrected before the refactorings | Otherwise it would disappear with M16.4, and a refactoring would change a picture |
| M16.3 | An error while a further strip is printed names the record of the label also if labels before it are empty | The plan knows that a strip shows the first label; before, the number of the strip was taken for that of the label. Only with `--copies`, `--cut-every` and a series of which one label is left |
| M16.3 | The way to print strips that are too long for one page is not in the checklist for the device | It needs more than 1 m of tape; device test A3 and the recorded bytes cover it |
| M16.4 | FR-OUT-05 now says that models with `ESC i A` also get the cut of its own before one strip of all copies | The program has always done so, as it then sends no `ESC i A`; the text named all models with flag `CA` as an exception |

## M15: steps

From the analysis of all crates of 2026-12-30. The places were checked in the code when the plan was written; if one has changed since, the aim in "Work" counts, not the name. Complexity as in `AGENTS.md`; "after" names the steps that must be done before. No step is of high complexity, none needs a new dependency, a device or a change to the traits of transport.

### Phase 1: errors

| Step | Findings | Work | Done when | Complexity | After | Status |
|---|---|---|---|---|---|---|
| M15.1 | E8, R37 | **behavior** `fix: a formula without ink does not move the text` (FR-TXT-07, FR-TEX-03, D16): no ink is `Option<TextBox>` in `TextEngine::measure`, `measure_runs`, `Drawn::bounds` and `Lines::boxes`; `TextBox` has no `Default`, `union` joins real boxes only; each caller (`block.rs`, `upright.rs`, `wrap.rs`, `markdown/render.rs`, `overview.rs`) says what a line without ink means, which stays as today | Test: `'-$\,$'` has its ink in the same rows as `'-'` with `--latex` and with `-m --latex`, in a block of one line and of two; golden images and `compare.py` without differences | low: render | – | done |
| M15.2 | E7 | **behavior** `fix: vertical text without ink gets the smallest font size` (FR-LAY-09, Q-251): first the sentence in FR-LAY-09; the search in `upright.rs` asks whether a letter has ink, not whether `width == 0` | Tests: `--vertical --column-gap 1 ' ' -n ' '` ends at once without an image, with `--fixed-length 30` it is 30 mm of blank tape; also with `''`, `--angle 270`, `--max-length`, `-H` and `-s` | low: render | M15.1 | done |
| M15.3 | E10, R33 | **behavior** `fix: a text that is too long names the option given` (FR-LAY-04, FR-LAY-07): `Limit` keeps the option apart from whether the block is padded; `within_length` gets the `Limit` as a parameter, so that `half_turn` and `copy_style` pass it on instead of writing `max_len` and `fixed_len` into a copied style | Test: `--rotate-repeat --angle 180` with `--fixed-length` and with `--max-length` names the option given, with `-f` too; no layout mode writes `max_len` or `fixed_len` | low: render | – | done |
| M15.4 | Q-250 | **behavior** `fix: a word too long for a flag label names half of the flag` (FR-LAY-08, FR-LAY-05): first FR-LAY-08; the limit of a half is a source of its own next to the options, so that the messages come from it and `as_half` goes | Tests for a text and for a word, with `--max-length`, `--fixed-length`, `-r`, `-H` and `-f`; the text without `-W` is unchanged | low: render | M15.3 | done |
| M15.5 | E12 | **behavior** `fix: the preview of a series shows the first 5 records` (FR-EXT-08): `labels_shown` counts the labels the first 5 records really have, not 5 times the sections | Tests with an empty second section, with an empty record and without one, for a tape width given and for a printer; the second line of the header names the number shown | low: core | – | done |
| M15.6 | E11 | **behavior** `fix: message for an invalid status while printing` (FR-STS-02, FR-USB-03): first FR-STS-02: another length is `read error: got N instead of 32 bytes`, a wrong identifier `invalid status header`, both exit 2; `PrintError` holds the `StatusError` instead of a length of its own | Tests with `fixtures::invalid_header()` and `short_16()` in the middle of a print over USB and Bluetooth; the text of the length stands once per enum that reads a status, not in `PrintError` | low: protocol | – | done |
| M15.7 | E9 | **behavior** `fix: limits for tape widths in px and the resolution of lp` (FR-CLI-02, FR-LP-01, FR-CFG-02, Q-249, D2): first the specification; `--force-tape-width` 1–1000, `--lp-width-px` and `--lp-dpi` 1–2400, each range once and used by command line and configuration file | Tests with 0, the limit, one more and 4294967295 for command line and file: `invalid value for …` with the value as typed, exit 1 | medium: core and CLI | – | done |

### Phase 2: small steps

| Step | Findings | Work | Done when | Complexity | After | Status |
|---|---|---|---|---|---|---|
| M15.8 | R49 | `docs: comments agree with the code` (D14): module doc of `core/lib.rs` (V1–V13, M2, M3), the doc comment above `config.rs::ends` that belongs to `length`, `Parsed::Text`, three times "`None` for `normal`" in `render/settings.rs`; comments longer than the line length in `jobs.rs`, `show_config.rs`, `compose/mod.rs`, `rotate.rs`, `max_len.rs`, `job.rs`, `frame.rs` | The diff has only comments; `cargo doc` without warnings | low: comments | – | done |
| M15.9 | R48 | `refactor: tape widths in texts come from the tape table` (FR-OUT-02, D1): one function in core gives `3.5, 6, 9, 12, 18, 21, 24 or 36`, for `invalid_tape_width` and the help of `--tape-width` and `--require-tape` | The list stands nowhere else in `crates/*/src`; help, man page and README tables unchanged | low: core and CLI | – | done |
| M15.10 | R47 | `refactor: pieces of the preview with their positions` (FR-PRV-01): an iterator gives every piece with its start and index; replaces the sums `start += piece.length()` in `preview/mod.rs` and `captions.rs` | No such sum outside the iterator; preview images unchanged | low: render | – | done |
| M15.11 | R42 | `refactor: tape table with the dots per resolution` (FR-OUT-08, D3): `TapeInfo::at(dpi)` returns printable and whole width instead of four fields; used by `px`, `printable_180`, `edge` and `media.rs::full_width` without `_ => full_180`; `media_type_name` asks `is_heat_shrink` | No `match` on a resolution outside `at`; tests of the tape table and byte snapshots unchanged | medium: protocol and core | – | done |
| M15.12 | R50 | `refactor: the color table says which colors are plain` (FR-PRV-01, D5): the tables of appendix D in `status.rs` give name and, if it is a color, its short name; `core/preview.rs::colors` compares no texts | Test over all 256 values: the names of `--info` and the text of the header are the same as before | medium: protocol and core | – | done |

### Phase 3: rendering

| Step | Findings | Work | Done when | Complexity | After | Status |
|---|---|---|---|---|---|---|
| M15.13 | R38 | `refactor: one struct per line instead of parallel lists` (D8): `Block` in `markdown/render.rs` (lines, rule, font, measuring, regular face), `Block` in `upright.rs` (font, face, line, column), `Wrapper` in `wrap.rs` (words, font, face, direction, measuring); structs with names for the tuples `Parts` and `drawn` | No two lists of these blocks linked by an index; `type_complexity` no longer allowed there | low: render | M15.1 | done |
| M15.14 | R39 | `refactor: measures and ink of lines in one place` (FR-TXT-07, D1): one function for "measures of all lines with the same font and size, with their measuring texts" for `engine.rs`, `markdown/render.rs` and `wrap.rs`, and for `upright.rs` if it gets simpler; one constructor of `LineInk` from measures and settings for `block.rs` and `upright.rs` | `with_measuring_texts` called in at most two places | low: render | M15.13 | done |
| M15.15 | R32 | `refactor: face, size and resolution as one struct` (D13): for the functions of `text/engine.rs` and `upright.rs`; `context.face` takes the `FontSettings` where font, symbol fonts and ligatures come from the same one | Metric "clippy too_many_arguments" clearly lower than 15; no `allow` for it | low: render | M15.14 | done |
| M15.16 | R34 | `refactor: layout mode as an enum` (FR-LAY-05–FR-LAY-09, D3): one function derives the mode (normal, rotated with angle and repeat, vertical with angle, flag with or without rotation) from `JobSettings`; `text_job`, `for_job`, `text_sides`, `rotate.rs` and `flag.rs` match on it and pass it on, instead of resetting fields in a copied style. `JobSettings`, the options and the rules in `block_rules` stay | No code in render sets `flag`, `rotate` or `rotate_repeat` to `false`; no `_ =>` over the mode | low: render; which mode wins | M15.3, M15.4 | done |
| M15.17 | R41 | `refactor: elements of a label first, then drawing` (FR-OUT-10, FR-QR-01, D13): `render_with_margins` first makes a list of elements with settings in effect, invert, frame, members of an overlay and neighbours for a QR code; then it draws them. `overlay_group` and `qr_neighbours` look at this list instead of searching the jobs again for each element | `render_with_margins` within the limits of D13; order of messages and errors unchanged | low: render; order | M15.16 | done |
| M15.18 | E13, R40 | **behavior** `fix: no internal name as a font` (FR-TXT-03, FR-MD-07, D5): a font is parsed once into `FontSpec`, with bold and italic added as styles and the embedded Roboto Mono as a variant; the cache of faces has it as key; `AUTO_CODE_FONT`, `code_font`, `display_value` and joining `:bold` to a text go. Errors still appear at the same time and show the font as typed | Test: `--font 'auto code'` and `--code-font 'auto code'` give `font 'auto code' not found`, exit 1, as every unknown name; tests of messages on fonts unchanged | low: render | – | done |

### Phase 4: printing

Not part of this run (request of the owner, 2026-12-30): R35 and R36 are prepared as M16.

### Phase 5: core and command line

| Step | Findings | Work | Done when | Complexity | After | Status |
|---|---|---|---|---|---|---|
| M15.19 | R46 | `refactor: a known tape width and a printer are different types` (FR-OUT-02, D3): `WidthSource` is either a known width (forced, tape, `lp`) or the printer; `Action::Preview` and `write_png` take only what they can handle; `UseCaseError::NotImplemented` goes | No error for a state that cannot happen; messages unchanged | medium: core and CLI | M15.7 | done |
| M15.20 | R45 | `refactor: the lists of the program in one table` (FR-CLI-05, FR-EXT-19, V58, V25, D8): the options `--list-…` with what they show in one list, which `parse` goes through; one variant of `Parsed` with kind and `verbose` for those without words; one way to write result or error in `lib.rs` | Tests of the lists unchanged, also which of two options wins and which error comes first | low: CLI | – | done |
| M15.21 | R43 | `refactor: global switches as a set` (FR-CFG-03, D1): an enum of the switches, known by the table of the options, and one type for their values in `GlobalOptions` and `Settings`; `switch_mut`, the fields in both structs and their `unwrap_or(false)` go. Asking for an option that is no switch must not compile | A new switch needs its entry in the table, the variant and its definition for `clap`; test that every switch of the table has a variant; test that the command line wins for every switch | medium: core and CLI; precedence | M15.19 | done |
| M15.22 | – | `docs: M15 finished`: skill `code-health` over the changed code, baseline with `--clippy --update-baseline`; `docs/architecture.md`, status in specification and `AGENTS.md`; `compare.py --all --ref` with the commit before M15.1, every difference explained by a step marked **behavior**; report with skipped steps | `scripts/check.sh` complete without errors | low: documents | all | done |

## M15: decisions

Made when the plan was written or during the implementation, for the final report.

| Step | Decision | Reason |
|---|---|---|
| – | R44 (ID, text and strerror of `ValidationError` in one place) is not done | Checked again: `id()` is a complete `match`, so the compiler finds a missing rule, and only tests use it; the strerror depends on two variants. A new error would need as many places as before |
| – | The two ways to break lines in `wrap.rs` stay | Joining them would save little and endanger the rules for ties (Q-146) |
| M15.6 | The text is `invalid status header` | `StatusError` has it already for the same case |
| M15.5 | Records without any label do not count as one of the first 5 | With one label per record it was so before; otherwise a table with 5 empty rows at the start would have an empty preview |
| M15.18 | The settings keep the font as text; it is parsed where it is looked up. Messages still append `:bold` and `:italic` to the name | Errors in it appear only when a text is rendered, as before; FR-TXT-03 names the font with its style. Nothing parses this name again |

## M14: steps (done)

Complexity as in `AGENTS.md`; "after" names the steps that must be done before.

### Phase 1: errors and safety net

| Step | Findings | Work | Done when | Complexity | After | Status |
|---|---|---|---|---|---|---|
| M14.1 | E1, E2, R1 | **behavior** `fix: range of copies and timeout in the configuration file`: `copies` and `timeout` get the range of the command line when the file is read, and an unsigned type from there on (`ConfigValues`, `Arguments`, `Settings`); no `try_from(…).unwrap_or(1)` in `printer.rs` and `lp.rs`; product and sums in `image()` of `core/preview.rs` saturate in a wide enough type | Tests with 0, `u32::MAX` and one more for file and command line; `-P --copies 4000000000 --cut-every 0` does not panic; the error text is that of other values out of range (FR-CFG-02, FR-CFG-04) | medium: core and CLI; type of public fields | – | done |
| M14.2 | E3, part of R18 | **behavior** `fix: --debug --compress without empty raster lines`: `pt_print_protocol::command` tells whether bytes are a raster line (`47` and `5A`); `DebugSink` asks it | Test with `--debug --compress`; no command byte left in core (metric "protocol byte" 0) | medium: protocol and core | – | done |
| M14.3 | E4 | **behavior** `fix: --cut-every shows the value as given in the error`; look for the same mistake at the other callers of `strict_number` | Test with `0100` for every option with a number (D4) | low: CLI | – | done |
| M14.4 | E6 | **behavior** `feat: -v shows a line for every strip` (Q-243): `printed copies 1-2 of 4`, `sent …` as for copies; a strip of one copy as before; first FR-EXT-19 | Tests for `--cut-every` 1, 2 with a remainder, 0, and with a strip too long for one page | medium: core and CLI | – | done |
| M14.5 | R22 | `docs: comments and status agree with the specification`: V5 and V6 in `args.rs` and `validate.rs`, doc comment of `margin_dots`, duplicate doc comment of `Parsed::ListBluetooth`, module docs of `vertical.rs` and `length.rs`, milestones and V numbers in `docs/architecture.md` | Metric "stale documentation" 0 | low: comments | – | done |
| M14.6 | R23 | `chore: health.py in check.sh and the CI` (Q-246): without `--clippy`, a job of its own or a step of `lint` in `ci.yml`; architecture test that core and CLI contain no command bytes, if the metric is not enough | `scripts/check.sh --quick` runs it; a trial violation in a copy fails | low: scripts and CI | M14.2, M14.5 | done |

### Phase 2: helpers that later steps use

| Step | Findings | Work | Done when | Complexity | After | Status |
|---|---|---|---|---|---|---|
| M14.7 | R2 | `refactor: one conversion between mm and px`: next to `Length` in render, used by core and CLI: px to mm, mm to px, rounding, `format_mm` with the number of decimals; replaces the constants and literals 25.4 | Metric "inch literal" 1; "cast allowed" clearly lower; property test there and back | medium: render, core, CLI; rounding | – | done |
| M14.8 | R3 | `refactor: Bitmap draws, fills and crops`: `draw(&other, x, y)` with signed position and clipping, `fill_rect`, `crop`; replaces the loops outside `bitmap.rs`, and those inside it where it gets simpler | Metric "pixel loop" 0 or the rest justified in the baseline commit; tests for clipping at all sides | low: render; edge cases | – | done |
| M14.9 | R17 | `refactor: layout modes call the text renderer directly`: no type parameter `R` in `flag.rs` and `rotate.rs`; an alias for an `fn` pointer only if tests need another renderer | No `R: FnMut(&mut Context…` left | low: render | – | done |
| M14.10 | R21 | `refactor: hundredths, escapes and word wrap once each`: one helper for decimal numbers with two places (`FontSize`, `LineSpacing`, `Length`), one reader of `\u…` in `escape.rs`, `partitions` in `wrap.rs` with one table for all numbers of lines | Property tests for parsing and showing; the result of `partitions` is equal to the old one in a test over random ranges | low: render | – | done |

### Phase 3: printing, protocol, transport

| Step | Findings | Work | Done when | Complexity | After | Status |
|---|---|---|---|---|---|---|
| M14.11 | R13 | `refactor: split printer.rs by responsibility`: module directory with connecting and searching, print flow and cutting, margins and resolution, use for the preview; moves only, the public names stay | No file above 800 lines of production code; the diff contains no changed logic | low: core | M14.1, M14.2, M14.4 | done |
| M14.12 | R13 | `refactor: printing and preview share their steps`: common part of `print` and `show_inserted`; `Page`, `PageInput`, `Plan`, `Cutting`, `JobPages` reduced to what differs; debug lines without `RefCell` through eight functions; `search_channel` uses `open_bluetooth`; `Rendered::located` and `place` once; the common part of `lp.rs` and `output.rs` | Byte snapshots unchanged; no function of these modules above 5 parameters | medium by risk: core, order of messages | M14.11 | done |
| M14.13 | R14 | `refactor: one question for what a printer supports`: `supports(model, option)`, one event for an ignored option instead of six; also used by `--list-supported -v` | Messages unchanged (tests in `crates/pt-print/tests`) | medium: core and CLI | M14.11 | done |
| M14.14 | R18 | `refactor: protocol without names as text`: enum instead of comparing model names in `Profile::of`; one constant for `PT-P710BT`; tape name without fallback `36`; `supported_names`, `is_supported` and `find_by_name` agree; remove `PI_KIND`, `PI_LENGTH`, `Compression::None`, if nothing uses them; `packbits::decode` stays for tests only, `REFERENCE_PRINT_AREAS` as test data; `margin_tenth_mm` stays only if it documents the reference | Byte snapshots and `--list-supported` unchanged | medium: protocol and core | M14.2 | done |
| M14.15 | R30 | `refactor: status and time limit once in the session`: one evaluation of a status response instead of three, one mechanism for time limits, `PrintError` and `PrinterError` without overlap | Session tests unchanged | medium: protocol and core; time behavior | M14.14 | done |
| M14.16 | R19 | `refactor: transport without repetitions`: `io_error` and the filter for control characters once, vendor ID passed in by the caller instead of `0x04f9`, `StreamTransport` with `Clock`, one text for "not available in this build", `MockConnector::new`/`failing` once; without changing the traits | Clippy also for the Windows target | medium: transport, core | – | done |
| M14.17 | R20 | `refactor: remove the unused ByteStream of the Windows device` (Q-245) | Clippy for the Windows target; ADR 0012 still correct | high by rule (code of one platform), approved by the owner | – | done |

### Phase 4: options

With a table and a shared struct, the definitions for `clap` stay written by hand (Q-244 (a)); the generation of everything from one table (R24) is not done.

| Step | Findings | Work | Done when | Complexity | After | Status |
|---|---|---|---|---|---|---|
| M14.18 | R4 | `refactor: one table of the options`: `OptionId::ALL` with name, configuration key, default and whether it is order-dependent; `OPTION_IDS`, `ORDERED`, the list in `print_commands()` and `CONFIG_KEYS` come from it; defaults shown by `--show-config` come from the real defaults | Test: every option of the `clap` definition has an entry and the other way round; help, man page and README tables unchanged; metric "option name literal" clearly lower | medium: core and CLI | M14.1 | done |
| M14.19 | R26 | `refactor: options are named by OptionId`: in `ValidationError`, `ArgsError`, the events and what render reports, no `&'static str`; the number `V…` of an error in one place | Messages unchanged | medium: render, core, CLI. Render must not know `OptionId` of core: it keeps an enum of its own that core maps | M14.18 | done |
| M14.20 | R16 | `refactor: names of values in one table each`: `parse`, `name` and the words for abbreviation and completion from it (about 10 enums); case as in FR-CLI-10 (Q-242) | Test per enum: all names there and back; completion tests unchanged | medium: render, core, CLI | – | done |
| M14.21 | R5 | `refactor: one struct for the options of command line and file`: shared fields of `Arguments` and `ConfigValues` with one `or()`; `config::set()` and `set_vertical()` without a second list of keys and without `_ => false` | Metric "option merge by hand" 0; test that the command line wins for every option | medium: core and CLI; precedence (FR-CFG-03) | M14.18 | done |
| M14.22 | R8 | `refactor: resolve in two parts`: settings and action, then texts and checks of the blocks; `Action::renders()`; tape width and model checked once | The order of the checks in its doc comment and the tests on it unchanged | low: core; order of errors | M14.21 | done |

### Phase 5: rendering

| Step | Findings | Work | Done when | Complexity | After | Status |
|---|---|---|---|---|---|---|
| M14.23 | R15 | `refactor: split text.rs and compose.rs`: faces, engine, messages, layout; one `Vec<Part>` instead of images, inverted and margins | No file above 800 lines of production code; golden images unchanged | low: render | M14.7–M14.10 | done |
| M14.24 | R25 | `refactor: size limits by label and job as a map`: `BTreeMap` for `LabelStyle::size_limits` and `Label::font_sizes` instead of lists searched from the start; index calculation in `series()` in one place | Tests of `--sequence` and `--data` unchanged | low: render and core | M14.23 | done |
| M14.25 | R9 | `refactor: rendering returns the chosen size`: result type with bitmap and size; `chosen_size`, `size_since`, `drop_size_events` and swapping the event list go | Metric "result from events" 0; the messages and their order unchanged | low: render | M14.23 | done |
| M14.26 | R11 | `refactor: one limit and one search for the font size`: `Limit` with option, length, fixed or maximum; `find_size`, `max_len::fit`, `upright::search` and `rotate::search` on one search grid | Golden images unchanged; property test: the size found fits, the next one does not | low: render; rounding | M14.25 | done |
| M14.27 | R10 | `refactor: one way for errors that -f tolerates`: helper next to `Problems` for all errors of render, one event with the error | Metric "force by hand" at most 1 (`MAX_RECORDS` in core); warnings and their number unchanged | medium: render, core, CLI | M14.25 | done |

### Phase 6: settings and print commands

| Step | Findings | Work | Done when | Complexity | After | Status |
|---|---|---|---|---|---|---|
| M14.28 | R6 | `refactor: JobSettings instead of Vertical`: all order-dependent settings, also font, sizes and alignment, in one struct and one enum `Setting`, applied at one place; `fold_marks` stored positively; no two types `Frame`; first the renaming, then the merging, in two commits | Golden images unchanged; one `match` per setting for applying it | medium: render, core, CLI; order (FR-CLI-03) | M14.19, M14.25 | done |
| M14.29 | R27 | `refactor: rules on combinations of options in core`: V15–V18, V30–V32, V36 move from render to `core::validate`; render keeps only what protects itself | Tests on these rules unchanged | medium: render and core | M14.28 | done |
| M14.30 | R7 | `refactor: print commands, cuts and text files in one list`: no `cuts: Vec<usize>` and `text_files` with job index, no correction of indexes in `one_or_more_labels`, `replace_with_image`, `sections`, `check_overlays`, `open_block` | Tests on `-C`, `--multi-label`, `--overlay`, `--text-file` unchanged | medium: core and CLI | M14.28 | done |

### Phase 7: layout flow, rest, end

| Step | Findings | Work | Done when | Complexity | After | Status |
|---|---|---|---|---|---|---|
| M14.31 | R12 | `refactor: one layout flow for text and Markdown`: shrinking, `-f`, frame height, alignment and overlap once; measuring and drawing a line behind a trait; before it a reference program from the commit before, to compare the PNG files of about 100 command lines | Golden images and all comparisons identical | medium by the rules, highest risk of the plan: pixels | M14.26, M14.27 | done |
| M14.32 | R28 | `refactor: smaller functions in the command line`: `try_run`, `event()`, reading numbers with one helper, one way to define switches whose order counts, temporary directory and `label.png` of preview and `lp` once | Help, man page and messages unchanged; no function above the limits of D13 in `lib.rs` and `messages.rs` | low: CLI | M14.21 | done |
| M14.33 | R29 | `refactor: remaining repetitions in core and render`: 3.5 mm tape at one place, `find_by_px_180` once, no `Cell` in `records.rs`, `config_given()` only for `--show-config`; `FontData` with one constructor, lookup of the hinting cache once, `math::scaled` and `drawing::map_points` once, font settings applied once, fewer copies of `LabelStyle` | Golden images unchanged | low to medium: core and render | M14.23, M14.28 | done |
| M14.34 | – | `docs: M14 finished`: skill `code-health` over the whole code, new baseline, functions still above D13 in the backlog; `docs/architecture.md`, status in specification and `AGENTS.md`; list for a test on the device in `docs/device-tests.md` (USB, Bluetooth, `--cut-every`, `--compress`, `-v`) for the owner; report with skipped steps | `scripts/check.sh` complete without errors | low: documents | all | done |

## M14: decisions

Made during the implementation, for the final report.

| Step | Decision | Reason |
|---|---|---|
| M14.1 | Plain `u32` for `copies` instead of `NonZeroU32` | 0 is refused when the value is read, and `Strips::new` protects itself; a type of its own would need conversions at every place |
| M14.4 | If the copies of a strip are printed as separate pages, `-v` keeps one line per copy | the printer reports every copy there; the answer to Q-243 was meant for strips that are one page |
| M14.5 | The status in `docs/architecture.md` refers to the header of the specification instead of repeating it | a second copy had become stale before; `health.py` compares it only if it is given |
| M14.6 | No additional architecture test for command bytes | the metric "protocol byte" is 0 and is now checked in the CI |
| M14.7 | The length in `requires … mm of tape` keeps its own order of calculation | FR-OUT-02 specifies it, and it rounds ties differently (135 px at 180 dpi: 19.0 instead of 19.1 mm); messages must not change |
| M14.7 | The rounding helpers are in a module `numeric.rs` of their own | `length.rs` is about lengths with units; casts of positions and font sizes have none |
| M14.11 | `models.rs`, `events.rs` and `error.rs` are modules of their own as well | Without them `mod.rs` would still have had 750 lines; the old and the new lines are the same except for visibility and imports (compared by a script) |
| M14.12 | `Session` owns its observer (type parameter, `NoObserver` by default) and gives access to it | This way the lines of `--debug` need no `RefCell` next to the session; the traits of transport stay as they are |
| M14.12 | The settings that all pages of a job share are a struct of their own in the protocol (`PageSettings` in `Page`) | `PageInput`, `Plan` and `Page` listed the same switches three times |
| M14.14 | The margin of the tape table (`margin_tenth_mm`) is gone from the code | Nothing used it, and it is no value of the Brother reference; appendix B of the specification still has it |
| M14.14 | `listed()` instead of `supported_names()` | The list of `--list-supported` also has models that cannot print, so the old name contradicted `is_supported()`; the output is unchanged |
| M14.15 | The limit for the status is measured on the clock, no longer by counting attempts | One mechanism for both limits (`read_until`); the time is the same (21 attempts of 100 ms with 2 s, test unchanged), FR-USB-03 says so now |
| M14.15 | `StopReason` replaces the three variants that `PrintError` and `PrinterError` both had | Two tests name the new type, texts and exit codes are the same |
| M14.16 | `io_error` is shared, but the serial port keeps three cases of its own | Timeout and "not found" have another text with Bluetooth on Linux; joining them would have changed messages |
| M14.18 | The key `transport`, which is no option, is an entry of the table with `is_option()` = false | One table for the order of `--show-config` and the README; a second list only for this key would be the repetition the step removes |
| M14.18 | `PrintCommand` is removed; the CLI goes through the options of the table by their position (`Scope`) | The enum repeated the options a further time; the list of the step was its only source |
| M14.19 | `LayoutOption` in render has only the four options its errors name; which setting belongs to which option is known by core | Render then needs no list of all options, and core no table that maps one enum to the other |
| M14.19 | `OptionId` shows itself as `--name`; `--feed` is an entry of its own that counts as `--margin` | The dashes were written at every message; an invalid value of `--feed` keeps its message |
| M14.20 | The tables are macros (`words!`, `named!`), `FontGroup` and `TransportKind` keep their `match` | A macro keeps the compiler check that every value has a word; these two have only one list already and no words on the command line |
| M14.21 | `auto` is a value (`Auto<T>`) in the shared options | Merging is then the same for every option; before, four options needed to know whether they were given |
| M14.21 | The settings of the file are read with the same function as those of the command line (`core::setting`); the file only checks the TOML type before | Range and words of an option exist once (D2); 80 configuration files behave as before |
| M14.22 | `resolve` is five steps (given options, call, settings, text blocks, action), not two; the texts stay in `labels` | V43 comes after the rules of the text blocks, so settings and action cannot be one part without changing the first message. The doc comment named V43 at a wrong place and left out rules; it now lists the order in effect |
| M14.23 | `text` has the modules `face`, `glyph`, `engine`, `message` and the layout in `mod.rs`; `compose` has `style`, `context`, `parts`, `message` and the jobs in `mod.rs`; the tests stay in `mod.rs` | The tests use items of several modules, and moving them as well would hide the comparison that lines only moved. The limit of 800 lines counts production code |
| M14.25 | Attempts have events of their own (`Context::attempt`, `keep`, `replace`, `probe`), and `Rendered` holds image and size; events are not part of `Rendered` | This keeps the order of the messages exactly. Returning the events would report the fonts of Markdown sections before the font size instead of after it |
| M14.26 | Module `size_search` with one grid and one second stage, but three ways to search the whole points: upwards, by bisection, downwards | Upwards is specified (FR-TXT-04, as the C version). Bisection and downwards save measuring large sizes and whole renders. A property test shows that all three find the same size |
| M14.27 | The one event is `RenderEvent::Forced(RenderError)`; whether the CLI adds `, clipped` comes from `RenderError::is_clipped()` | The events for images, margins, QR codes and drawings held errors as well. `Problems` stays for text layout, where a problem at one size is not reported if a smaller size fits |
| M14.28 | `JobSettings` has a hand-written `Default` with all defaults, `fold_marks: bool` is `true` there | `Option<bool>` would have had two representations of the same state (not given, given as the default) |
| M14.28 | The options of the font are a group of their own, `FontSettings`, with one `apply` | Between a text block and its `-n` only they are allowed (Q-214), and every line has its own; one function applies them in both places |
| M14.28 | `Setting` and `JobSettings` are no longer `Copy` | They hold names of fonts now; the price are some `clone()` in tests and where a style is changed |
| M14.28 | `vertical::Frame` is called `LineSpace` | `Frame` is the border of `--frame` |
| M14.28 | `FontSize::from_number` and `LineSpacing::from_number` are removed | The configuration file reads numbers through the same function as the command line; the test of all hundredths now checks this way |
| M14.29 | The rules on text blocks are a module of their own, `core::block_rules`, with one list in the order in effect | `validate.rs` is the longest file of the core; as a list the order (first violation wins) is visible |
| M14.29 | The unit test `fr_lay_03_limits` moved with the rules and checks the violated rule instead of the single methods | The methods are gone; the same cases are checked. In addition 900 random combinations of options gave the same message and image as before |
| M14.30 | The list holds `Entry` (`Job`, `File` or `Cut`) of the core; `Job` of render gets no variants for them | Render knows neither files nor cuts (layers); `Arguments::jobs()` gives the rules the list without cuts |
| M14.30 | A `TextFile` holds the lines of the file and those of the following `-n` separately | No empty line as a placeholder that has to be removed and counted, and no shifted line numbers of the fonts |
| M14.31 | The shared layout is `render::block` with a trait `Lines`; plain text (`Rows`) and Markdown or formulas (`Block`) implement it | Only measuring, laying out and drawing a line and the rules between the lines differ; everything else (size search, `-f`, frame, alignment, overlap) exists once |
| M14.31 | Plain text also checks the placement once before the lines are laid out, as Markdown does | Only Markdown needs it (fail before images are loaded), but a special case would cost more than the check |
| M14.31 | Compared with the program of the commit before: 1132 random layouts besides the usual lists | The step with the highest risk for pixels; no image, message or exit code differs |
| M14.32 | The definition of the options in `args.rs` (`definition`) stays one long function | It is a list without branches in the order of `--help`, and Q-244 (a) keeps `clap` hand-written; splitting it would only hide the order |
| M14.32 | Preview and `lp` share the function that writes `label.png`, but keep their own names of the directory | The preview deletes its old directories by their name; it must not find those of `lp`, which may still be printing |
| M14.33 | Whether a series has a placeholder at all is asked once, by filling the texts with a record without values, instead of a `Cell` that remembers it | The answer is the same for every record; a changeable record would have had to pass through all closures that split the texts |
| M14.33 | Nothing was left to do for "font settings applied once" | Since M14.28 `FontSettings::apply` is the only place; `JobSettings::apply` and the lines of a block both use it |
| M14.33 | The copies of `LabelStyle` stay copies, but come from `with_settings` and `with_max_size` | Sharing the parts by reference would have added a lifetime to most functions of the layout, without a measurable gain |
| M14.34 | What a rotated text without ink prints is the question Q-248 and not changed in M14 | The specification does not say it, and it is older than M14; found by the comparison of random command lines |
| M14.34 | Eleven functions stay above the 60 lines of D13, listed as R31 in the backlog | Each does one thing in a fixed order; splitting them only for the number would hide the flow. They are split when they are changed anyway |

## M14: where the findings on data structures and asymmetries are

| Finding | Step |
|---|---|
| Three lists linked by index: print commands, cuts, text files | M14.30 |
| Three parallel lists of the parts of a label | M14.23 |
| Table by `OptionId` instead of `match` on text | M14.18 |
| Map for size limits per label and job | M14.24 |
| Options as `OptionId` in one place, as text in another | M14.19 |
| Rules on combinations in render instead of core | M14.29 |
| `font` and `align` are print commands of their own, `frame` a field of `Vertical` | M14.28 |
| `no_fold_marks` stored negated | M14.28 |
| Range checked for the command line, not for the file | M14.1 |
| Supported models: three functions with two meanings | M14.14 |
