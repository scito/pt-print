# 0011 PNG input and output with `image`

- Status: accepted
- Date: 2026-12-04
- Requirements: FA-IMG-03, FA-IMG-04, FA-OUT-02, NFA-15

## Context

Images are read as PNG (any colour type), scaled with good resampling and converted to 1 bit; output is a PNG.

## Decision

`image` with `default-features = false` and only the `png` feature, in `pt-print-render` (and `pt-print-core` for PNG output if needed). Pure Rust, no `libpng`/`zlib` at runtime.

## Consequences

- `png` 0.18.1 depends on two versions of `miniz_oxide` (0.8 directly, 0.9 via `flate2`). `deny.toml` allows the duplicate with `skip`; remove it once `png` is updated.
- Decoding uses `image`; since M2 the output is written with `png` directly (1-bit palette with a `pHYs` chunk for the render dpi, FA-OUT-02), because `image` cannot write 1-bit PNGs. `png` is already a dependency of `image`, so this adds no crate.
