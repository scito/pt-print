# 0013 QR codes with `qrcode` (exception from NFA-11)

- Status: accepted
- Date: 2026-12-04
- Requirements: FA-QR-01, NFA-BC-01, NFA-11, Q-72, Q-86

## Context

M8.4 adds QR codes as a print command (`-Q`/`--qrcode`). NFA-11 requires a library before own code. Review of the candidates on 2026-12-04 (crates.io and GitHub API):

| Crate | Version | License | Stars | Downloads | Releases in 24 months | Last release | Last push | MSRV |
|---|---|---|---|---|---|---|---|---|
| `qrcode` | 0.15.0 | MIT OR Apache-2.0 | 565 | 29.4 M | 1 (0.15.0 on 2026-11-19; before: 0.14.1 on 2024-07-05) | 2026-11-19 | 2026-11-19 | 1.85 |

`qrcode` meets every criterion except "at least 2 releases in the last 24 months". It is the most used QR encoder for Rust, has no runtime dependencies without its default features (`image`, `svg`, `pic`, `eps` are not needed) and the release of 2026-11-19 shows that it is maintained. Own code (Reed-Solomon, masks, version and mode selection) would be far more code to maintain and test than the library.

To check the codes in tests, the decoder `rqrr` 0.11.0 is used as a dev dependency only: (MIT OR Apache-2.0) AND ISC, 85 stars, 6.1 M downloads, 6 releases in 24 months (last 2026-09-02), MSRV 1.85.1. It meets NFA-11 through the downloads.

## Options

1. `qrcode` with an exception from NFA-11 (releases).
2. Own encoder: rejected (NFA-11 "library before own code"; size and risk).
3. Wait until `qrcode` has a second release: delays M8.4 for an unclear time.

## Decision

Option 1 (Q-86 (b)). `qrcode` 0.15 without default features, used only in `pt-print-render` (`src/qr.rs`; the architecture test allows it nowhere else). `rqrr` only as a dev dependency of `pt-print-render`. Codes made by `qrcode` are decoded back with `rqrr` in the tests (NFA-BC-01).

## Consequences

- The exception is checked again at every dependency review: if `qrcode` gets no further release and no commit for 12 months, look for an alternative.
- The quiet zone across the tape is 1 module (Q-72) instead of the 4 of the standard; towards other print commands along the tape it is 4 modules (Q-88). The device test with a phone scanner (`docs/device-tests.md`, M8.4) confirmed on 2026-12-04 that the codes can be read.
