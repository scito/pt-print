# 0026 Text from right to left ordered with `unicode-bidi`

- Status: accepted
- Date: 2026-12-30
- Requirements: FR-EXT-18, NFR-11, Q-237

## Context

Text such as Farsi was printed from left to right in unjoined letters. `swash` shapes a part of a line correctly if it gets its script and direction (compared with HarfBuzz, Q-237), but it does not order the parts of mixed lines; that takes the Unicode bidirectional algorithm (UAX #9).

## Options

1. `unicode-bidi` 0.3.18 (Servo; MIT OR Apache-2.0; 676 million downloads; no dependencies with the chosen features). Its last release is from 2024-12-16; NFR-11 asks for one within 12 months and two within 24; the repository is active (commits in September 2026).
2. An own simple reversal without a library: wrong for mixed lines, against "library before own build".
3. `harfrust` instead of `swash` for shaping: a second shaper, and it does not order lines either.

## Decision

Option 1 (owner, Q-237 (6)), as an exception from the criterion "regular updates" of NFR-11: the algorithm is a stable standard, the crate is widely used and small, and its repository is maintained.

- `crates/pt-print-render/src/bidi.rs` is the only module that uses it. It returns the parts of a line in their order on the label, one direction and script each, with mirrored brackets.
- A line without characters from right to left and without `--direction rtl` does not go through it, so existing labels do not change.

## Consequences

- Check at every review whether there is a new release; without maintenance the module can be replaced on its own.
- The order follows the standard also where it surprises, e.g. groups of digits after Arabic letters.
- Markdown and formulas set their parts from left to right and refuse such text (Q-237 (7)).
