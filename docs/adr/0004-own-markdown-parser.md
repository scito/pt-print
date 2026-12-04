# 0004 Own inline Markdown parser

- Status: accepted
- Date: 2026-12-04
- Requirements: FA-MD-01…07, NFA-11, Q-48

## Context

`-m` interprets each line of a text block as inline Markdown (CommonMark 0.31 inline elements plus `~~` and `++`). Lines are parsed one by one; block syntax is neutralised.

## Options

1. `comrak`: full CommonMark/GFM; large for the need, no `++`.
2. `pulldown-cmark`: no `++` (insert); block parsing must be suppressed.
3. Own parser for exactly the specified scope.

## Decision

Option 3, in `pt-print-render::markdown`. NFA-11 normally requires a library; this is the documented exception: the scope is small and fixed, both libraries would need workarounds for `++` and line-by-line parsing.

## Consequences

- Tests: table-driven cases from FA-MD and the single-line examples of the CommonMark spec, property tests (no panic on any UTF-8, idempotent escapes).
- M1 contains only `is_rule` (FA-MD-04); the parser follows in M4.
