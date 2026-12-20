# 0019 LaTeX formulas with RaTeX, drawn by `pt-print`

- Status: accepted
- Date: 2026-12-20
- Requirements: FR-TEX-01…04, NFR-04, NFR-11, NFR-12

## Context

Texts shall contain LaTeX formulas (`$…$` with `--latex`, M12.5, Q-156, Q-157). Parsing and setting math is too large for own code, so a library is used. The output is a 1-bit image of few dots: text is hinted and rasterized with a threshold (ADR 0017), and formulas must look the same next to it.

## Options

| | RaTeX 0.1.16 | `latex-rust` 3.0.3 | `pulldown-latex` | `unicodeit` |
|---|---|---|---|---|
| NFR-11 | met: 1,629 stars, 745,129 downloads of `ratex-layout`, 24 releases since 2026-03 | not met: 8 stars, 67,000 downloads, since 2026-09 | archived | license LPPL |
| Output | display list (glyphs, lines, paths) | own layout, image | MathML | Unicode text |
| Fonts | KaTeX fonts (OFL-1.1) only | any font with a MATH table | – | – |
| Duplicate crates | `thiserror` 1 | `skrifa` 0.39 and its crates | – | – |
| Result in the test | clean | `\vec` and fractions set less well | – | fractions and roots impossible |

## Decision

RaTeX (owner, 2026-12-20): `ratex-parser`, `ratex-layout`, `ratex-types` and `ratex-katex-fonts`.

- **Without `ratex-render`**: it depends on the unmaintained `ttf-parser` (RUSTSEC-2026-0192) and returns an antialiased PNG. `pt-print` draws the display list with the code for text (hinting, threshold, high resolution).
- **Without `mhchem`** (`\ce`): it would add about 2.5 MB to the program (Q-157 (9)).
- **Minimum stroke of 1 dot** (FR-TEX-03): the strokes of the KaTeX fonts are thinner than those of Roboto and got lost with the threshold of text; chosen after a device test on the PT-P710BT (2026-12-20).
- **One file** (`crates/pt-print-render/src/math/ratex.rs`) knows the library; a test checks it. Everything else uses the types of `pt-print`.

## Consequences

- `deny.toml` allows `thiserror` 1 next to 2 until RaTeX updates.
- The KaTeX fonts are embedded (about 0.5 MB); their license is shipped with every package.
- Formulas are set in a serif font that does not follow `--font`.
- RaTeX is young (0.1): commands outside the list of FR-TEX-02 may change with an update. Golden images show changes of the layout.
- A change of the library means a new adapter and new golden images; labels then change their look and length.
