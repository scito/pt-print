# 0004 Own inline Markdown parser

- Status: accepted
- Date: 2026-12-04
- Requirements: FR-MD-01…08, NFR-11, Q-48, Q-69, Q-70, Q-83, Q-84, Q-105

## Context

`-m` interprets each line of a text block as inline Markdown: bold, italic, `~~` (strikethrough), `++` (underline), code, images and escapes; plus the horizontal rule as a whole line. Lines are parsed one by one. Since M8.2 (FR-MD-08) there is no block syntax, and links, autolinks, entities and inline HTML are text; markers follow a word-boundary rule that deliberately deviates from CommonMark.

## Options

1. `comrak`: full CommonMark/GFM; large for the need, no `++`.
2. `pulldown-cmark`: no `++` (insert); block parsing must be suppressed.
3. Own parser for exactly the specified scope.

## Decision

Option 3, in `pt-print-render::markdown`. NFR-11 normally requires a library; this is the documented exception: the scope is small and fixed, both libraries would need workarounds for `++` and line-by-line parsing, and since M8.2 neither implements the word-boundary rule (Q-70); both would also bring block syntax, links, HTML and entities that have to be suppressed again.

## Consequences

- Tests: table-driven cases from FR-MD and the single-line examples of the CommonMark spec, property tests (no panic on any UTF-8, idempotent escapes).
- M1 contains only `is_rule` (FR-MD-04); the parser follows in M4.
- M4: the parser followed the algorithm of the CommonMark appendix (delimiter stack, bracket stack) with links, autolinks, inline HTML and the HTML5 entity table (2,125 names, generated from the crate `entities`).
- M8.2 (FR-MD-08): one pass into text nodes and a delimiter stack; images are recognised in place, there is no bracket stack. Pairing keeps "process emphasis" of CommonMark (runs are split, rule of 3; Q-83, Q-105), but whether a run can open or close follows the word-boundary rule (Q-70). Because the result is a flat list of sections with style bits, a matched pair adds its style to the nodes between opener and closer instead of building a tree. The entity table and the neutralizing of block syntax are removed; parser and table shrink from about 2,900 to about 400 lines.
- Punctuation for the word-boundary rule is every character that is neither alphanumeric nor whitespace (Q-84), so no Unicode-table dependency is needed.
