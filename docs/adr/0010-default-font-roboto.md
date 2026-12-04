# 0010 Default font Roboto

- Status: accepted
- Date: 2026-12-04
- Requirements: FA-TXT-03, FA-MD-07, NFA-02, Q-11, Q-45

## Context

The C version uses DejaVu Sans. Labels should be shorter without looking condensed (similar to Arial Nova). Tests need a font in the repository.

## Decision

`Roboto` as default font and `Roboto Mono` for inline code (Apache-2.0; Fedora packages `google-roboto-fonts`, `google-roboto-mono-fonts`). Both are shipped under `tests/fonts/` with their licence for system-independent golden images.

## Consequences

About 14 % shorter labels than DejaVu Sans at the same tape width. Deliberate deviation from the C version (NFA-01).
