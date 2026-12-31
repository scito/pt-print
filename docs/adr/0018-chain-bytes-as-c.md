# 0018 `--chain` keeps the bytes of the C version and waits

- Status: accepted; the bytes on reference models are superseded by 0027
- Date: 2026-12-19
- Requirements: FR-PRN-04, FR-PRN-07, FR-STS-02, FR-OUT-03, NFR-01, NFR-13
- Amends: 0002, 0003 (E20, E22)

## Context

Q-118: on reference models `--chain` could follow the Brother reference (Ref. 2.1, 4 "ESC i K", "FF", "Control-Z") instead of `ptouch-print`. Device tests on the PT-P710BT with 12 mm tape (K1, S1–S4, C6 in `docs/device-tests.md`, 2026-12-13 and 2026-12-19) compare both. They also show that a command right after `--chain` fails (S2), because `pt-print` returned before the label was printed.

## Options

| | (a) As the C version | (b) As the reference |
|---|---|---|
| Switch on chain printing | Nothing is sent | `ESC i K 00` (bit 3 "No chain printing" = 0) |
| End of the last page | `0C` (end of page, the job goes on) | `1A` (end of the job) |
| Without `--chain` | No `ESC i K`, end `1A` | `ESC i K 08`, end `1A` |
| `--chain --auto-cut` | Every label cut (S1) | Every label cut (K1) |
| `--chain` alone | One connected strip (C6) | Not tested |
| Phase afterwards | "receiving", soon after "printing" again (C6) | "receiving" (K1) |

(a) As the C version:

- Pro: tested on the PT-P710BT with `--copies`, `--high-resolution`, with and without `--auto-cut`; same behaviour as `ptouch-print`, whose command line `pt-print` keeps (NFR-01); `--chain` alone gives a strip, as its help text says; no change of the bytes.
- Con: deviates from the reference, where `0C` is only for pages followed by another one; the job formally stays open. The behaviour is undocumented, so other models (the PT-P750W is not tested) or a new firmware may differ.

(b) As the reference:

- Pro: documented, the job is closed; more likely to work on other reference models.
- Con: `--chain` alone might cut every label, because auto cut is on without `ESC i M` (device test C0); a strip would probably need `ESC i M 00` as well. `--chain` alone, with `--copies` and with `--high-resolution` would have to be tested again. The bytes of a normal print without `--chain` change too.

The failure of S2 does not decide between them: both have to wait for the end of printing.

## Decision

Option (a) (owner, 2026-12-19), plus waiting: reference models wait for "printing completed" after the last page with `--chain` too (FR-STS-02, E22; replaces Q-55). Device test C6 shows that the message and the phase change to "receiving" also arrive after `0C`. Models without reference stay as C and do not wait with `--chain`.

## Consequences

- Commands with `--chain` can follow each other without a pause; each takes until its label is printed.
- Errors while a chained label is printed are reported (exit 2) instead of being lost.
- Option (b) is the way to go if `--chain` causes problems on another reference model, e.g. the PT-P750W.
- Device tests S5 and S6 (2026-12-19) with the new version: commands without a pause print as expected, with and without `--auto-cut`.
