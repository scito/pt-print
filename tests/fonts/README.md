# Test fonts

Fonts for system-independent rendering tests and golden images (NFR-02, ADR 0010). Since M7 the same files are embedded in `pt-print` and used when Roboto or Roboto Mono is not installed (FR-PLT-03); the Windows ZIP ships the license files.

| File | Font | Source | License |
|---|---|---|---|
| `Roboto-Regular.ttf`, `Roboto-Bold.ttf`, `Roboto-Italic.ttf`, `Roboto-BoldItalic.ttf` | Roboto 2.138 | Fedora 45 package `google-roboto-fonts` 2.138-22 | Apache-2.0, see `LICENSE-Roboto.txt` |
| `RobotoMono-Regular.ttf`, `RobotoMono-Bold.ttf`, `RobotoMono-Italic.ttf`, `RobotoMono-BoldItalic.ttf` | Roboto Mono 3.001 (inline code, FR-MD-07) | Fedora 45 package `google-roboto-mono-fonts` 3.001-3 | OFL-1.1, see `LICENSE-RobotoMono.txt` |

The fonts for LaTeX formulas (KaTeX fonts, OFL-1.1, FR-TEX-03) come from the crate `ratex-katex-fonts` and are not stored here; only their license `LICENSE-KaTeX.txt` is, because the packages ship it.
