# Open findings

State of 2026-12-30, after M14. IDs are stable: E = error, R = refactoring. Remove an entry when it is done. What M14 did, with the decisions: `docs/refactoring-plan.md`. Line numbers move, the names stay.

## Errors

| ID | What happens | Demanded | Place |
|---|---|---|---|

## Refactorings

Benefit / risk: 1 low, 2 medium, 3 high. Complexity as in AGENTS.md.

| ID | Rule | What | Benefit | Risk | Complexity |
|---|---|---|---|---|---|
| R24 | D1 | Full option table from which clap definitions, configuration and completion are generated | 3 | 3 | high (ADR); R4 with R5 is the simpler way (Q-244) |
| R31 | D13 | Functions above 60 lines: `block::render_at` (89), `Formula::new` (89), `render_with_margins` (84) and `between_margins` (64) in `compose`, `math::ratex::translate` (77), `control_codes` in `session.rs` (73), `drawing::render_path` (71), `print_pages` (70), `new` in `preview/captions.rs` (68), `config::set` (67), `run_session` (63). Split one when it is changed anyway | 1 | 2 | low each |
| R32 | D13 | More than 5 parameters, mostly face, size and resolution side by side: 5 functions in `text/engine.rs` and 2 in `upright.rs`; a struct for the three would also shorten the calls. The other 8 places are single functions | 2 | 1 | low: render, golden images unchanged |

Not a finding, although above D13: `args.rs::definition` (list of the options for `clap`, Q-244), `command::describe` (92 lines, one entry per command), and the cognitive complexity 17 of the parser in `markdown/inline.rs`.
