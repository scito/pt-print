# 0002 Protocol according to the Brother raster command reference

- Status: accepted
- Date: 2026-12-04
- Requirements: NFA-13, chapter 13 (E13, E17–E27)

## Context

The C version and the Python label maker implement the raster protocol differently, partly beyond what Brother documents. For PT-E550W/P750W/P710BT Brother publishes the "Software Developer's Manual – Raster Command Reference", version 1.02 (<https://download.brother.com/welcome/docp100064/cv_pte550wp750wp710bt_eng_raster_102.pdf>, SHA-256 `71524839e6a99c24bfa241fe9bab7d31ef1dffef9f1e32e1dc2ad7a2d5e62709`, retrieved 2026-12-04). Its terms forbid redistribution; the PDF is not committed.

## Options

1. Copy the C behaviour for all models.
2. Follow the reference for the covered models; use the C behaviour (device flags) for all others.

## Decision

Option 2. The reference is normative for PT-P710BT and PT-P750W. Every command builder and protocol test cites its section (e.g. `Ref. 4 "ESC i z"`). Models without a reference use the protocol by device flags (FA-PRN-02) and are documented as not covered by the reference. Deviations of the old behaviour from the reference are decided individually (ADR 0003).

## Consequences

- Protocol code must be checked against the PDF, not memory or predecessor code.
- Two protocol profiles in `pt-print-protocol` (reference, device flags).
