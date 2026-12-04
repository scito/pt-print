# 0003 Decisions on the known quirks E1–E27

- Status: accepted
- Date: 2026-12-04
- Requirements: chapter 13 of the specification, Q-02, Q-03, Q-07, Q-36–Q-40

## Context

Chapter 13 of the specification lists 27 quirks of the C version and the label maker, and contradictions with the Brother reference. Each needed a decision: keep ("Ü") or correct ("K"). Several were verified on a PT-P710BT (`docs/device-tests.md`).

## Decision

The decisions are recorded per row in chapter 13 of `docs/spezifikation.md` (status "Entschieden") and are not repeated here. In short:

| Topic | Decision |
|---|---|
| Rendering dpi, debug output, error handling (E1–E5, E9, E10) | corrected |
| Exit 64, global `-a`, D460BT chain bytes (E7, E8, E11) | kept |
| Tape table (E13) | C table for all models (device test: fine on 12/24 mm) |
| Raster start `ESC i a 01`, print information, auto status (E17, E18, E27) | per reference for covered models |
| `--precut`, `--chain` (E19, E20) | as in C |
| Wait for "printing completed" (E12, E22) | Bluetooth always; USB for reference models |
| Margin (E25) | printer default, new option `--margin` |
| Minimum length (E26), PackBits literal runs (E24), 128-byte packets (E21) | as in C |

## Consequences

Changing one of these decisions means changing chapter 13 first (NFA-09), then tests and code.
