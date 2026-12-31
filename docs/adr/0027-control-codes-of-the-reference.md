# 0027 Reference models get all control codes of the reference

- Status: accepted
- Date: 2026-12-31
- Requirements: FR-PRN-02, FR-PRN-04, FR-PRN-05, FR-OUT-05, FR-CUT, NFR-01, NFR-13, Q-255
- Supersedes: 0018 for the bytes of `--chain` on reference models (they still wait, FR-STS-02)

## Context

Ref. 2.1 lists `ESC i M`, `ESC i K` and `ESC i d` for every page and `1A` for the last one, and the Brother driver sends them (Ref. 2.2.3). On the PT-P710BT and PT-P750W `pt-print` left out what `ptouch-print` leaves out, and ended with `0C` with `--chain`. This worked, but relied on defaults of the printer that Brother does not document. The device tests J (`docs/device-tests.md`, 2026-12-31) compare both.

## Options

1. As before: the bytes of `ptouch-print`.
2. All control codes, with auto cut (`ESC i M 40`) as the default: as the Brother driver, but every print cuts the blank tape at its start off, longer labels lose a raster line (Q-150), and `--no-auto-cut` (`ESC i M 00`) does not cut at all.
3. All control codes wherever the label stays the same: without auto cut still no `ESC i M`.

## Decision

Option 3 (owner, 2026-12-31):

| Call | `ESC i M` | `ESC i K` | `ESC i d` | End |
|---|---|---|---|---|
| One label | – | `08` | `0E 00` | `1A` |
| `--auto-cut`, copies, `-C` between labels | `40` | `08` | `0E 00` | `1A` |
| `--chain` | `00` | `00` | `0E 00` | `1A` |
| `--chain --auto-cut` | `40` | `00` | `0E 00` | `1A` |
| `-C` alone, also with `--chain` | – | `08` | `0E 00` | `1A` |

- `--high-resolution` adds bit 6 to `ESC i K` and sends no `ESC i d` without `--margin`: the default of the printer (1 mm) is below the minimum of the reference (28 dots, 2 mm).
- Strips that are too long for one page (FR-OUT-05) still have no `ESC i M`: `40` would cut every copy, `00` would not cut the strip. With `--chain` only their last job has `ESC i K 00`.
- `-C` alone has no `ESC i M 40`, which cuts off an additional blank piece of about 25 mm (J5R).

## Consequences

- The labels are the same as before in every case tested on the PT-P710BT. The PT-P750W gets the same codes, untested.
- `ESC @` resets the settings (J6S), so a job does not depend on the one before it, neither before nor after this change.
- One undocumented behaviour is left: without `ESC i M` the printer cuts at the end of the job only.
- Models without reference profile keep the bytes of `ptouch-print` (Q-118 (4)).
