# Test fonts

Fonts for system-independent rendering tests and golden images (NFR-02, ADR 0010). Since M7 the same files are embedded in `pt-print` and used when Roboto or Roboto Mono is not installed (FR-PLT-03), the Noto fonts for characters missing in the chosen font; the packages ship the license files.

| File | Font | Source | License |
|---|---|---|---|
| `Roboto-Regular.ttf`, `Roboto-Bold.ttf`, `Roboto-Italic.ttf`, `Roboto-BoldItalic.ttf` | Roboto 3.016, without hinting instructions (ADR 0010) | [Release 3.016](https://github.com/googlefonts/roboto-3-classic/releases/tag/v3.016), `unhinted/static/` in `Roboto_v3.016.zip`, SHA-256 of the ZIP `1653dbe12f248da8fb0b9920db7b9496cd677ed3981154f6f15285c8bd4e334f` | OFL-1.1, see `LICENSE-Roboto.txt` |
| `RobotoMono-Regular.ttf`, `RobotoMono-Bold.ttf`, `RobotoMono-Italic.ttf`, `RobotoMono-BoldItalic.ttf` | Roboto Mono 3.001 (inline code, FR-MD-07) | Fedora 45 package `google-roboto-mono-fonts` 3.001-3 | OFL-1.1, see `LICENSE-RobotoMono.txt` |
| `NotoSansSymbols2-Regular.ttf` | Noto Sans Symbols 2 2.008 (characters missing in the chosen font, Q-213) | Fedora 45 package `google-noto-sans-symbols-2-fonts` 20260601-3 | OFL-1.1, see `LICENSE-NotoSymbols.txt` |
| `NotoSansMath-Regular.ttf` | Noto Sans Math 3.000 (as above) | Fedora 45 package `google-noto-sans-math-fonts` 20260601-3 | OFL-1.1, see `LICENSE-NotoSymbols.txt` |
| `NotoSansSymbols-Regular.ttf` | Noto Sans Symbols 2.003 (as above) | Fedora 45 package `google-noto-sans-symbols-fonts` 20260601-3 | OFL-1.1, see `LICENSE-NotoSymbols.txt` |
| `NotoEmoji.ttf` | Noto Emoji 3.002, variable (weights 300–700), used in weight 400 (emoji missing in the chosen font, Q-215) | [Google Fonts](https://github.com/google/fonts/tree/main/ofl/notoemoji) `NotoEmoji[wght].ttf`, retrieved 2026-12-29, unchanged, SHA-256 `de6c18832938afc99caf132b39d6a30a19bac7f2e812e28db2535b4608d27551` | OFL-1.1, see `LICENSE-NotoEmoji.txt` |

The fonts for LaTeX formulas (KaTeX fonts, OFL-1.1, FR-TEX-03) come from the crate `ratex-katex-fonts` and are not stored here; only their license `LICENSE-KaTeX.txt` is, because the packages ship it.

## Updating

`scripts/deps.sh status` compares the versions in the table with the newest releases. For a new version:

1. Replace the files with the static ones of the release, unchanged; Roboto from `unhinted/static/`. Note the version, source and SHA-256 in the table (`deps.sh` reads the version from it) and update the license file, if it changed.
2. `UPDATE_GOLDEN=1 cargo test --workspace --all-features` regenerates the golden images and `docs/symbols/`; review them.
3. Run `tools/symbols/make_symbols.py` if the font has new symbols (NFR-07).
