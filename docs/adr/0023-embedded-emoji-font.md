# 0023 Embedded Noto Emoji for emoji, Roboto for Roboto Mono

- Status: accepted
- Date: 2026-12-29
- Requirements: FR-TXT-03, FR-PLT-03, NFR-11, NFR-15, Q-215, Q-216, Q-217

## Context

The embedded fonts for symbols (ADR 0022) lack most emoji, e.g. `🔋 💡 🔧 🚫 ✅`. Characters such as `₂`, `℃` or `⅓` print in Roboto, but are missing in Roboto Mono and in the fonts for symbols.

## Options

1. Noto Emoji (one color, OFL-1.1), Regular generated from the variable font with `fontTools`: 0.6 MB in the program, a modified file.
2. Noto Emoji, the variable file of Google Fonts unchanged: 1.2 MB in the program.
3. Only the missing emoji, cut out of the font: 0.4 MB, needs a tool that cuts fonts.
4. Nothing embedded; `--font` with a font file.

## Decision

Option 2 (owner, Q-215): an unchanged file from its source, as for the other fonts. It is set in the weight 400.

- Order for a missing character: the fonts for symbols of ADR 0022, for Roboto Mono the embedded Roboto in the weight and slant of the text (Q-217), Noto Emoji. Noto Emoji comes last so that labels that printed before do not change.
- Sequences with joiners or tags (`👨‍👩‍👧`, `🏴󠁧󠁢󠁷󠁬󠁳󠁿`) go to Noto Emoji as a whole, also if another font has some of their characters; its ligatures make them one glyph. A chosen font that has all characters of the sequence keeps it.
- Skin tones after an emoji are left out without a message, as a font of one color cannot show them (Q-216).

## Consequences

- Linux x86_64: 7.91 MB instead of 6.65 MB. The font is only decompressed for texts that need it.
- Emoji have one weight only, although the font has more.
- In formulas every character stands alone: composed emoji fall apart and a skin tone is a hatched box.
- The packages ship one more license file, `LICENSE-NotoEmoji.txt`.

## Addition 2026-12-29 (Q-218)

`--symbol-fonts` replaces the embedded fonts by a list of fonts; `auto` in it stands for the embedded ones and is the default. With installed fonts in the list, a label may look different on another computer; that is the choice of the user. Without the option nothing changes.
