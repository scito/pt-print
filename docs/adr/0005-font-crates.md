# 0005 Fonts: `swash` for rendering, `fontique` for lookup

- Status: accepted
- Date: 2026-12-04
- Requirements: FA-TXT-03, NFA-04, NFA-11, NFA-15, Q-46

## Context

Text is rendered without antialiasing at the render dpi. Fonts are given as a file or as `<family>[:<style>]…`; the syntax must be the same on all platforms (chapter 18).

## Options

- Rendering: `ab_glyph`, `fontdue` (both depend on `ttf-parser`, reported unmaintained), `swash` (uses `skrifa`).
- Lookup: `fontconfig` (Linux only), `font-kit` (C dependencies, releases), `fontdb` (releases), `fontique` (fontconfig via dlopen, DirectWrite, Core Text).

## Decision

`swash` for rendering and measuring; `fontique` for finding a family. The style suffix is parsed by `pt-print` itself (weights thin…black, italic/oblique) and matched by CSS Fonts Level 4 rules.

## Consequences

- `swash` and `fontique` currently pull in two versions of `read-fonts`; allowed in `deny.toml` until `swash` catches up.
- `libfontconfig` is loaded with dlopen (NFA-15); without it only font files work, with a warning.
