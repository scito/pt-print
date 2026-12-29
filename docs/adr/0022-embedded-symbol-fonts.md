# 0022 Embedded Noto fonts for symbols, used for single missing characters

- Status: accepted
- Date: 2026-12-29
- Requirements: FR-TXT-03, FR-PLT-03, FR-TEX-03, NFR-11, NFR-15, Q-213

## Context

Useful characters for labels such as `→`, `✓`, `⚠` or `🔒` are missing in the default font Roboto and in many others; they printed the placeholder box. Of the characters the README shows, Roboto lacks 60. Q-34 excludes the silent substitution of a chosen font.

## Options

1. Nothing embedded, only a message for missing characters.
2. Fallback to installed fonts: no larger program, but labels differ between computers.
3. The 60 characters of the README, cut out of the Noto fonts (15 kB compressed).
4. The symbol blocks of Unicode, cut out of the Noto fonts (353 kB).
5. Noto Sans Symbols 2, Noto Sans Symbols and Noto Sans Math in full (888 kB).
6. DejaVu Sans (384 kB): one font, but its license Bitstream-Vera is not OSI-approved (NFR-11), and it has 55 of the 60.

## Decision

Option 5 (owner, Q-213): unchanged files, no tool that cuts fonts, and nearly every symbol works.

- A character that the font of its text lacks comes from the first of Noto Sans Symbols 2, Noto Sans Math and Noto Sans Symbols that has it. Math comes before Symbols because its arrows are larger and heavier and include `⇄` and `↻`.
- Always the embedded files, never installed fonts, so that labels look the same everywhere.
- ASCII characters are not replaced: a font without them is meant for something else, and the measuring text of the font size (FR-TXT-04) consists of them.
- The substitution takes place in `TextEngine`, which splits a line into parts of one face each. Measuring and drawing therefore agree, and Markdown, `-W`, `--vertical` and `-r` need nothing of their own. Formulas use the same choice of the face.
- The files are embedded like Roboto (ADR 0021); each is decompressed on first use.

## Consequences

- Linux x86_64: 6.65 MB instead of 5.73 MB. A label with symbols takes about 0.01–0.02 s longer.
- Texts without missing characters print as before.
- The symbols have one weight only; bold and italic do not change them.
- A symbol can be higher than the letters. With `--vbox ink` and `measure` the automatic font size takes this into account.
- The packages ship one more license file, `LICENSE-NotoSymbols.txt`.
