# 0004 Own inline Markdown parser

- Status: accepted
- Date: 2026-12-04
- Requirements: FR-MD-01…07, NFR-11, Q-48

## Context

`-m` interprets each line of a text block as inline Markdown (CommonMark 0.31 inline elements plus `~~` and `++`). Lines are parsed one by one; block syntax is neutralised.

## Options

1. `comrak`: full CommonMark/GFM; large for the need, no `++`.
2. `pulldown-cmark`: no `++` (insert); block parsing must be suppressed.
3. Own parser for exactly the specified scope.

## Decision

Option 3, in `pt-print-render::markdown`. NFR-11 normally requires a library; this is the documented exception: the scope is small and fixed, both libraries would need workarounds for `++` and line-by-line parsing.

## Consequences

- Tests: table-driven cases from FR-MD and the single-line examples of the CommonMark spec, property tests (no panic on any UTF-8, idempotent escapes).
- M1 contains only `is_rule` (FR-MD-04); the parser follows in M4.
- M4: the parser follows the algorithm of the CommonMark appendix (delimiter stack, bracket stack). Because the result is a flat list of sections with style bits, a matched emphasis pair adds its style to the nodes between opener and closer instead of building a tree.
- Named entities need the HTML5 table (2,125 names). The crate `entities` holds that data but fails NFR-11 (no release in 12 months), so the table is generated from its data into `markdown/entities.rs` with its MIT notice.
- Unicode punctuation (CommonMark: categories P and S) is approximated outside ASCII as "not alphanumeric, not whitespace, not control" to avoid a Unicode-table dependency.
