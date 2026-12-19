# 0017 Text rasterization like libgd with `skrifa`

- Status: accepted
- Date: 2026-12-12
- Requirements: FR-TXT-06, FR-TXT-03, FR-PRN-07, NFR-01, NFR-04, NFR-11, NFR-15
- Amends: 0005 (rendering of glyphs)

## Context

Q-126: labels printed with `ptouch-print` are visibly heavier than those of `pt-print` with the same font and size. libgd 2.3.3 (`gdImageStringFTEx` with a negative colour) loads glyphs with FreeType `FT_LOAD_DEFAULT` (normal hinting: TrueType interpreter version 40, or the automatic hinter), renders them in grayscale at whole-pixel origins and sets a pixel from coverage level 4 of 8 (FreeType gray value ≥ 112). `pt-print` rendered unhinted with `swash` and a threshold of 128; `swash` 0.2.10 fixes its hinting to its smooth mode without a way to change it. Arial Nova 8, two lines: 1699 dots with `ptouch-print`, 1462 with `pt-print`.

## Options

1. Glyph outlines and hinting with `skrifa` (normal hinting, `Engine::AutoFallback`), rasterization with `zeno` (re-exported by `swash`), threshold 44 %; shaping stays with `swash`.
2. FreeType through bindings: the same library as libgd, but a native dependency (NFR-15), harder builds for Windows, macOS and the packages, and unsafe C code in the process.
3. Only a lower threshold without hinting: one line, but stems of uneven width.
4. A new option only, without changing the default.

## Decision

Option 1 plus the option `--text-threshold` (default 44, owner 2026-12-12).

- `skrifa` becomes a direct dependency of `pt-print-render` at 0.44, the version `swash` 0.2.10 allows, so the build keeps one `skrifa` (review in `docs/dependencies.md`).
- Outlines are drawn with y up as in the font, so `zeno`, a port of the FreeType gray rasterizer, gives the coverage of FreeType (with y flipped the winding inverts and the coverage is one lower: 111 instead of 112 for 7/16).
- TrueType fonts with hinting instructions and `head` flags bit 3 are scaled at the rounded pixel size, as FreeType does; fonts for the automatic hinter keep the exact size.
- Lines are shaped by `swash` with kerning and unrounded advances; only the origin of every glyph is rounded to a whole dot (line lengths stay, Q-126 (5)).
- In high resolution the default is 36 instead of 44 (device test T2, 2026-12-19; before provisionally 40); a value given by the user applies unchanged (owner, 2026-12-12).

## Consequences

- Prototype and tests against `ptouch-print` (2026-12-12, `-w`, 70 px): equal numbers of dots for Arial Nova, Arial Nova bold, Roboto, Roboto Mono, DejaVu Sans, Liberation Serif and Noto Sans at 7, 8, 9, 11 and 14 pt, except four cases with 1–4 dots difference; line widths within a few dots (kerning, unrounded advances).
- Measuring uses the drawn dots (inked bounding box), so the automatic font size depends on the threshold.
- All golden images with text changed.
- When `swash` follows newer `skrifa` versions, both are upgraded together. Done on 2026-12-19: `swash` 0.2.11 with `skrifa` 0.50, golden images unchanged.
