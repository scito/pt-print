# Device tests PT-P710BT

These tests answer the open questions from chapter 16 of the specification that can only be answered on the device: Q-03 (print area, E13), Q-36 (cut and chain, E19/E20), Q-37 (validity flags of `ESC i z`, E18), Q-39 (margin, E25), Q-40 (minimum length, E26), Q-111 (high resolution), Q-115 (`ESC i A`, cut every n labels), Q-121 (one job per strip), Q-117 (mirror printing), Q-118 (chain printing according to the reference, E20), Q-119 (PackBits compression, E24) and Q-255 (control codes of `pt-print` against the reference).

The `pt-print` commands in the tables are those of the day of the test. Since M13.5 commands with `-C` between two labels, or with changing settings such as `--frame … --no-frame`, need `--multi-label` as well.

Tool: `tools/device-test/pt_devtest.py`. It builds the print jobs by hand according to the Brother reference (sections 2.1, 4) and is not part of `pt-print`. It needs Python 3 and Pillow (only for the captions).

## Preparation

1. Connect the printer via USB and switch it on. It appears as `/dev/usb/lp0` (kernel driver `usblp`).
2. Give your own user write access (valid until the printer is unplugged):

   ```sh
   sudo setfacl -m u:$USER:rw /dev/usb/lp0
   ```

3. Check the status:

   ```sh
   cd tools/device-test
   ./pt_devtest.py status
   ```

   Expected: `type=reply to status request, width=<mm>mm, …` without `errors`.

4. List the test cases: `./pt_devtest.py list`

Tape usage: about 20 labels of at least 24.5 mm each, so roughly 60 cm. Repeat tests W1 and W2 with every available tape width (available: 12 and 24 mm). Captions use a small fixed font (8 pt) to save tape. One tape width is enough for all other tests.

Device in an error state (e.g. after Z3): switch the printer off and on, then run `status` again. A new `ESC @` (initialize) does **not** clear the error (observed 2026-12-04).

Without a printer you can inspect the byte sequences: `./pt_devtest.py dump --tape 12 W1 C2 /tmp/jobs` writes `.bin` files (view them e.g. with `xxd`).

## Common job structure

Unless a test says otherwise (ref. 2.1):

| Step | Bytes |
|---|---|
| Invalidate, initialize | `00` × 100, `1B 40` |
| Raster mode | `1B 69 61 01` |
| Automatic status notification | `1B 69 21 00` |
| Print information | `1B 69 7A 84 <type> <mm> 00 <lines LE, 4 bytes> <page> 00` |
| Various mode | `1B 69 4D 40` (auto cut) |
| Advanced mode | `1B 69 4B 08` (no chain) |
| Margin | `1B 69 64 0E 00` (14 dots) |
| Compression | `4D 00` (none) |
| Raster lines | `47 10 00` + 16 bytes |
| End | `1A` |

As in the C version, the image is centered on the middle of the print head (pin 64). After sending, the tool waits for "Printing completed" and prints all status messages.

## Tests and results

Fill in the "Result" column after the test: observation and, where asked for, measured lengths. The tool's output (status messages) helps with the evaluation.

### W: Print area (Q-03, E13)

```sh
./pt_devtest.py run W1 W2
```

| Test | Content | What to look for | Result |
|---|---|---|---|
| W1 | Three black blocks: print area according to the reference (R, e.g. 70 pins at 12 mm), width of the C version (C, 76 pins), all 128 pins | Does R leave a narrow white margin? Are C and 128 as high as R (pins outside are lost), or higher, or do they smear onto the tape edge? || 12 mm: R has a white margin top and bottom; C has a smaller white margin; 128 has no margin, no smearing. Pins outside the reference area print on 12 mm tape. 24 mm: all three blocks equal (R = C = 128 pins), height about 18 mm, white margin about 3 mm top and bottom, symmetric. |
| W2 | Hairlines at the outermost pins of R, then of C | Are both R lines visible? Are the C lines visible (C prints into the margin) or missing? || 12 mm: both line pairs visible (R and C edges print). 24 mm: both pairs (pins 0 and 127) visible and equally strong. |

Repeat with: 9 mm ☐ 12 mm ☐ 18 mm ☐

### C: Cut and chain (Q-36, E19, E20)

```sh
./pt_devtest.py run C0
./pt_devtest.py run C1
./pt_devtest.py run C2
./pt_devtest.py run C3 C2
./pt_devtest.py run C4
./pt_devtest.py run C5 C2
```

| Test | Content | What to look for | Result |
|---|---|---|---|
| C0 | No `ESC i M` at all, no chain, end `1A` | Is the tape cut? (This is how C prints without `--precut`: printer default.) || 12 mm: cut after the label, not before it. Default without `ESC i M` is auto cut on. Caption 8 pt readable, not mirrored. |
| C1 | Auto cut off (`4D 00`), no chain, end `1A` | Is the tape cut? | 12 mm: not cut |
| C2 | Auto cut on (`4D 40`), no chain, end `1A` | Feed and cut as expected? || 12 mm: fed and cut (3 labels). |
| C3 + C2 | C3: chain (`4B 00`), end `1A`; then C2 | Does C3 stay in the printer (no feed, no cut) and come out with C2? Is the tape cut between C3 and C2? How much tape does this save compared to two C2? || 12 mm (repeated): after C3 the label stays in the printer (no feed, no cut) although "printing completed" is reported. With C2 it comes out: C3 and C2 as two separately cut labels, both 23 mm long. Without chain every label additionally feeds about 25 mm of tape (distance print head to cutter); chain printing saves these 25 mm per label. |
| C4 | Two pages in one job: `0C` after page 1, `1A` after page 2 | Cut between the pages? "Printing completed" twice? || 12 mm: cut between the pages; "printing completed" twice, with a phase change to "receiving" in between. |
| C5 + C2 | One page, ending with `0C` only (C with `--chain`); then C2 | Is C5 printed, fed, cut, or does the printer wait? || 12 mm, first run (large caption): C5 truncated (last character only ¾ printed). Repeated with 8 pt caption: after C5 only a blank, cut piece of 25 mm comes out; the printer stays in phase "printing" (no phase change back to "receiving"). With the following C2 job, C5 comes out complete (36 mm, trailing margin 12 mm instead of about 4 mm), then C2 (28 mm), cut separately. Conclusion: `0C` as end of the last page leaves the job open; the cut position does not match the label (first run cut through the text). |

### Z: Validity flags of `ESC i z` (Q-37, E18)

```sh
./pt_devtest.py run Z1 Z2 Z3
# after Z3 reset the error if necessary (see Preparation)
./pt_devtest.py run Z4
```

| Test | Content | What to look for | Result |
|---|---|---|---|
| Z1 | Flags `84` (width, recover), correct width | Prints normally || 12 mm: prints normally. |
| Z2 | Flags `86` (additionally media type), correct type and width | Prints normally, no false alarm || 12 mm: prints normally. |
| Z3 | Flags `86` with wrong width | Error "wrong media", no print (protection works) || 12 mm: error `wrong media` (error 2, bit 0), nothing printed. Error persists after a new `ESC @`; power cycle needed. |
| Z4 | Flags `80` (recover only) with wrong width | Prints anyway (no check without `PI_WIDTH`) || 12 mm: **deviates from the reference**: error `wrong media`, nothing printed or fed, although `PI_WIDTH` is not set. The PT-P710BT checks n3 (width) always. Power cycle needed. |

### M: Margin (Q-39, E25)

```sh
./pt_devtest.py run M1 M2 M3 M4
```

Each label has a caption followed by a black block of 200 dots (28.2 mm). Measure the tape before the caption, the block length and the tape after the block up to the cut.

| Test | Margin | Before the text (mm) | After the block (mm) | Total length (mm) | Remark |
|---|---|---|---|---|---|
| M1 | no `ESC i d` (like C) | ca. 3 | ca. 2 | 40 | 12 mm; block ca. 21 mm (target 21.2) |
| M2 | 14 dots (2 mm, minimum of the reference) | ca. 3 | ca. 2.8 | ca. 38 | 12 mm; slightly more tape after the block than M1 |
| M3 | 0 dots (like Label Maker, below the minimum) | ca. 1 | 0 | ca. 32 | 12 mm; no error status although below the minimum; block ends at the cut; about 0.5 mm of the block is printed onto the next piece of tape (visible on the following 25 mm leader). Margin 0 prints across the cut. |
| M4 | 60 dots (8.5 mm) | ca. 9.8 | ca. 8 | 51 | 12 mm; margin applied before and after the content |

### L: Minimum length (Q-40, E26)

```sh
./pt_devtest.py run L1 L2 L3 L4
```

| Test | Content | What to look for | Result |
|---|---|---|---|
| L1 | Black block, 10 raster lines (below the minimum of 31) | Error status or print? Tape length? || 12 mm (new tape): no error, one piece of about 25 mm with the 1.4 mm bar. The printer pads to its minimum tape length itself. (First run invalid: end-of-tape marking.) |
| L2 | Black block, 31 raster lines (minimum) | Prints, tape about 24.5 mm || 12 mm (new tape): one piece of about 25 mm with a clean 4.4 mm bar; same length as L1. |
| L3 | 1 empty raster line (how C cuts with `--cut`) | Error status, or feed and cut? || 12 mm: no error, one blank piece of about 25 mm, cut. The C behaviour of `--cut` works. |
| L4 | 31 empty raster lines (proposal for `--cut`) | Feed and cut without error || Skipped: not needed, L3 already works. |

### A: Cut every n labels (Q-115)

According to the reference (ref. 3, appendix F) the PT-P710BT does not support `ESC i A` (cut each n labels). A1 checks whether it works anyway; A2 checks the fallback without `ESC i A`: auto cut switched on and off per page. Both answer how `--cut-every` and `-C` cut (Q-114, Q-115). Tape usage: about 10 cm per test.

```sh
./pt_devtest.py run A1
./pt_devtest.py run A2
./pt_devtest.py run A3 A3
```

| Test | Content | What to look for | Result |
|---|---|---|---|
| A1 | Four pages in one job (`0C`, `0C`, `0C`, `1A`), each with `ESC i M 40` and `ESC i A 02` | Two strips of two labels (cut after pages 2 and 4) = supported; four cut labels = ignored; error status? "Printing completed" four times? | 2026-12-05: four separately cut labels: `ESC i A 02` is **ignored**, as ref. 3 says. |
| A2 | Four pages without `ESC i A`, `ESC i M` per page `00`, `40`, `00`, `40` | Two strips of two labels (the mode of each page decides about the cut after it)? Or does only the first page count (no cut until the end)? | 2026-12-05: **fails**. One cut at the first page, then the caption "A2" six times with large white gaps; the tape kept feeding (about 1 m) until the job was aborted by hand. Switching auto cut per page within one job is not usable. |
| A3 + A3 | Two jobs, each two pages without `ESC i M` (`0C`, `1A`), for Q-121 (a) | Each job one strip of two labels, cut only at its end? Blank pieces or extra feed? | 2026-12-05: **works**. Two strips, each with two labels "A3", not cut between the labels, cut at the end of each job. |

### H: High resolution (Q-111)

Ref. 2.3.1 gives 180 × 360 dpi (twice the resolution along the tape) with `ESC i K` bit 6. H2 sends the label of H1 with twice the raster lines, so it should have the same length but finer details. The reference does not say whether the margin of `ESC i d` counts dots at 180 or 360 dpi; measure it. Tape usage: about 10 cm.

```sh
./pt_devtest.py run H1 H2
```

| Test | Content | What to look for | Result |
|---|---|---|---|
| H1 | Normal: caption, black block of 100 dots (14.1 mm), 20 hairlines, margin 14 dots | Block length; margin before the caption and after the hairlines; total length | 2026-12-05, 12 mm: before the caption about 3 mm, after the hairlines about 2 mm. |
| H2 | `ESC i K 48` (no chain, high resolution), the same label with every length doubled in raster lines | Block as long as in H1 (14.1 mm)? Caption and hairlines finer than in H1? Margins as in H1 (2 mm) or half (1 mm)? Error status? | 2026-12-05, 12 mm: block as long as in H1; caption and hairlines finer; margins about half: before about 2 mm, after about 1 mm. In high resolution `ESC i d` counts dots at 360 dpi along the tape. |

### X: Mirror printing (Q-117)

Not needed: Q-117 chose mirroring in the rendering layer (a), not the printer bit. Tape usage: about 3 cm.

```sh
./pt_devtest.py run X1
```

| Test | Content | What to look for | Result |
|---|---|---|---|
| X1 | One page with `ESC i M C0` (auto cut and mirror), caption "X1 mirror M C0" | Caption mirrored along the tape (readable in a mirror or from the back of clear tape)? Cut, margins and length as C2? | |

### K: Chain printing according to the reference (Q-118, E20)

C3 (`ESC i K 00`, end `1A`) was tested once on 2026-12-04. K1 checks whether several chained labels in a row behave the same way. Tape usage: about 10 cm.

```sh
./pt_devtest.py run C3 C3 C2
```

| Test | Content | What to look for | Result |
|---|---|---|---|
| K1 | Two chained jobs (C3), then one job without chain (C2) | Three separately cut labels without blank pieces? Where are the cuts: between the labels, or only at the end? Does every job report "printing completed"? Lengths of the pieces? | 2026-12-13, 12 mm: three separately cut labels (C3, C3, C2), cut between the labels, no blank pieces. Every job reports "printing completed" (C3 after about 4.3 s, C2 after 7.0 s, the extra time is the feed to the cutter) and then the phase changes back to "receiving". Each label about 27 mm long, text about 21 mm, about 3 mm margin before and after the text on every label. So chained labels in a row behave as C3 + C2: no feed of about 25 mm per label, only the last job feeds. |

S1–S4 check `pt-print --chain` itself. They ran with `auto-cut = true` in the configuration file, i.e. as `--chain --auto-cut`: `ESC i M 40`, no `ESC i K` (with `-H`: `ESC i K 40`), end `0C`. C5 differs from it, because it sends `ESC i K 08` (no chain).

| Test | Commands | What to look for | Result |
|---|---|---|---|
| S1 | `pt-print --chain -t "S1 a"`, `pt-print --chain -t "S1 b"`, `pt-print -t "S1 c"`, 10 s between them | As K1: separately cut labels, no blank pieces? | 2026-12-19: as clean as K1. About 3 mm margin before the text, pieces of the minimum length of about 24 mm. |
| S2 | As S1, without pauses (`&&`) | As S1? Is it harmless that `--chain` does not wait (Q-55)? | 2026-12-19: fails. Bluetooth: `no status reply on any bluetooth channel (1-30): the printer may be busy or another program is connected to it`. USB: `timeout (1 sec) while waiting for status response`, `ptouch_getstatus() failed`. |
| S3 | `pt-print --chain --copies 2 -t "S3"`, 10 s later `pt-print -t "S3 c"` | Three separately cut labels; the second copy comes out with the next job? | 2026-12-19: as expected. |
| S4 | `pt-print --chain -H -t "S4 a"`, 10 s later `pt-print -H -t "S4 b"` | Two separately cut labels, no blank pieces? | 2026-12-19: as expected. About 2 mm margin before the text, pieces of the minimum length of about 24 mm. |

Since M9.9 `--chain` waits for the end of printing on reference models. S5 and S6 repeat S2 with the new version (tape usage: about 30 cm):

| Test | Commands | What to look for | Result |
|---|---|---|---|
| S5 | `pt-print --chain --auto-cut -t "S5 a" && pt-print --chain --auto-cut -t "S5 b" && pt-print -t "S5 c"` over USB, then over Bluetooth | No error, three separately cut labels each time? | 2026-12-19: as expected. |
| S6 | `pt-print --chain --no-auto-cut Eins && pt-print --chain --no-auto-cut Zwei && pt-print -C` (example of the README) | No error, one strip with both texts, cut at the end? | 2026-12-19: as expected. |

C6 sends the control codes of `pt-print --chain` without `--auto-cut` (no `ESC i M`) and shows the status messages after `0C`. Tape usage: about 10 cm.

```sh
./pt_devtest.py run C6 C6 C2
```

| Test | Content | What to look for | Result |
|---|---|---|---|
| C6 | Two jobs as `pt-print --chain`, then C2 | Does "printing completed" arrive after `0C`, and after how long? Does the phase change back to "receiving" follow? | 2026-12-19, 12 mm: "printing completed" arrives after `0C` (0.5 s and 1.5 s after sending), then the phase changes to "receiving" and soon after to "printing" again; the next status request is answered normally. Two pieces: both C6 labels on one strip without a cut between them, then C2, cut before and after. Estimated from a photo: strip about 79 mm, about 20 mm before the first text, about 12 mm between the texts and after the second. So without `--auto-cut` chained labels stay connected; with it (S1) each is cut. |

### P: PackBits compression (Q-119, E24)

The same label of about 56 mm (caption, 200 white raster lines, black block, thin stripes, caption) once without compression (as today) and once with TIFF PackBits and `Z` for empty lines. The tool prints the bytes sent and the time of every status message. Tape usage: about 15 cm.

```sh
./pt_devtest.py run P1 P2
```

| Test | Content | What to look for | Result |
|---|---|---|---|
| P1 | `4D 00`, every line `47 10 00` + 16 bytes (9069 bytes at 12 mm) | Time until "printing completed"; when does the tape start to move? | 2026-12-05, 24 mm: 9069 bytes sent in 0.04 s; phase change "printing" after 0.09 s, a second phase change after 7.67 s, "printing completed" after 9.27 s. |
| P2 | `4D 02`, PackBits lines and `5A` for empty lines (3115 bytes at 12 mm) | Looks exactly like P1? Error status? Time until "printing completed" compared with P1; does printing start only after the whole page was sent (buffered printing, Ref. 5)? | 2026-12-05, 24 mm: looks the same as P1, no error. 2515 bytes sent in 0.00 s; phase change "printing" after 0.05 s, "printing completed" after 9.77 s (0.5 s later than P1), no second phase change. Over USB the compression saves bytes but no time; the printing time is set by the mechanics. |

### J: Control codes of `pt-print` and of the reference (Q-255, E19, E20, E25)

Compares what `pt-print` sent before Q-255 (`N`, "now" in the tool) with the control codes of the reference (`R`) and with the reference without `ESC i M` (`H`). Every label has a caption and a black block of 18.3 mm, so the margins can be measured before the caption and after the block. The raster lines are sent as by `pt-print` in every case; only the control codes and the end of the page differ. Without a printer, `show` prints them in the notation of `crates/pt-print/tests/print_jobs.rs`:

```sh
./pt_devtest.py show --tape 12 J1N J1H J1R J1M J2N J3N J3H J3R J4N J4R J5N J5R J6S J7N J7R J8N J8R
```

Use 12 mm tape over USB. Before every line below, the printer must be empty: end the line before it with a cut. The lines 1–4 (about 45 cm of tape) are enough for the decision on the settings that stay and on `--chain`; 5–7 (about 40 cm) are for the normal label and the margin; 8–11 (about 55 cm) are optional.

| Line | Run | Compares | Question | Result |
|---|---|---|---|---|
| 1 | `run J6S J1N` | – | Are the settings of the job before reset by `ESC @`? J1N must have about 3 mm before the text, be fed out and be cut at its end. If it has margins of 8.5 mm, stays in the printer or is not cut, `pt-print` today inherits settings of other programs | 2026-12-31 (owner, photo): **reset**. J1N fed out and cut at its end; about 12 mm between the block of J6S and the text of J1N, calculated 11 mm with a reset margin (8.5 + 2 mm) and 17 mm without. J6S itself has its margin of 8.5 mm |
| 2 | `run J3N J3N J5N` | `--chain`, now | One strip of two labels, cut at the end (as S6) | 2026-12-31 (owner, photo): one strip. About 5 mm between block and text, 5.5 mm after the last block (margins of J3N and J5N). "Printing completed" after 2.3 s, then phase "receiving" |
| 3 | `run J3H J3H J5N` | `K 00`, `1A`, no `ESC i M` | One strip as in line 2, or cut between the labels? Length of the strip, distance between the labels, phase in the last status | 2026-12-31 (owner, photo): **one strip, as line 2**: the same distances, the same status messages, "printing completed" after 2.2 s |
| 4 | `run J3R J3R J5R` | `M 00`, `K 00`, `1A` | As line 3. Does J5R cut the strip off, and does it add a blank piece? | 2026-12-31 (owner, photo): **one strip, as line 2**. J5R cuts it off about 2 mm after the last block and adds a blank piece of about 25 mm; it takes 6.9 s instead of 3.7 s (J5N) |
| 5 | `run J1N J1H J1R J2N` | one label | J1H as J1N (blank tape at the start stays attached)? J2N as J1R (blank piece cut off)? Margins and lengths of the pieces | 2026-12-31 (owner, photo with ruler): **J1H as J1N**: one piece each with the blank tape at the start, cut at its end, "printing completed" after 4.99 s for both. **J2N as J1R**: a blank piece of about 25 mm cut off, then the label of about 30 mm (calculated 29.4 mm), 7.21 s for both. The same margins |
| 6 | `run J1M J5N` | auto cut off | Is J1M fed out far enough to cut it by hand before J5N is sent? (Run J1M alone first, look, then J5N) | |
| 7 | `run J7N J7R` | margin with `-H` | Margins of about 1 mm (J7N) and 2 mm (J7R)? | |
| 8 | `run J4R J4R J1R` | `--chain --auto-cut` | Three labels, cut from each other, no blank piece between them (as K1)? | |
| 9 | `run J8N J2N`, then `run J8R J1R` | `--chain --copies 2` | Three labels each, cut from each other? | 2026-12-31 (owner, photo with ruler), only `J8R J1R` (J8N see S3): **as expected**. A blank piece of about 25 mm, then three labels of about 29–30 mm, cut from each other, no blank piece between them; "printing completed" for each page |
| 10 | `run J3N`, printer off and on, `run J5N` | job left open by `0C` | Is the label complete up to the end of the block? | |
| 11 | `run J3R`, printer off and on, `run J5R` | job closed by `1A` | As line 10 | |

Evaluation for Q-255:

- Line 1 shows that settings stay: (a) is ruled out, `pt-print` has to send all settings itself.
- Lines 3 or 4 give the same strip as line 2: `--chain` can follow the reference without a visible change. If they are cut between the labels, `0C` stays for `--chain` without `--auto-cut`.
- Line 5, J1H differs from J1N: the default without `--auto-cut` cannot send `ESC i K` and `ESC i d` unchanged.
- Line 10 incomplete and line 11 complete: a reason against `0C` at the end of the job.

Result of the lines 1–4 (2026-12-31, 12 mm, USB): `ESC @` resets auto cut, chain printing and margin, so `pt-print` does not depend on the job before it, and (a) is not ruled out. `--chain` without `--auto-cut` gives the same strip with `K 00` and `1A` as with `0C`, both without `ESC i M` and with `M 00`. `-C` with `M 40` wastes a blank piece of about 25 mm, so it should stay without `ESC i M`.

Result of the lines 5 and 9 (2026-12-31): `ESC i K 08` and `ESC i d 0E 00` change nothing, neither without `ESC i M` nor with `M 40`. `--chain` with two copies works with `K 00` in both pages and `1A` at the end. So variant (c) gives the same labels as today in every case tested. Not tested yet: `--high-resolution --chain` with `1A`, and `-C` alone with `K 08` and `d 0E 00`.

## Evaluation

The results feed into chapter 13 (E13, E18–E20, E25, E26 from "Proposal" to "Decided") and into questions Q-03, Q-36, Q-37, Q-39 and Q-40. Deviations from the reference are recorded there with the test date.

## Further observations

- 2026-12-04, 12 mm: After "printing completed" (status type `01`) the printer sends one more status: phase change (`06`) back to phase type `00` "receiving". It arrives after the completion message and must be read (or skipped) before the next status request is answered; otherwise the next request appears to return a phase change instead of the reply (FR-STS-02, E22).
- 2026-12-04, 12 mm: Every page produces phase changes to "printing" (`01`) before "printing completed".
- 2026-12-04, 12 mm, margin (M1–M4): The margin from `ESC i d` is applied before and after the content (M4: 9.8 / 8 mm for 8.5 mm). Without `ESC i d` (M1) the result is about the same as with 14 dots (M2): about 3 mm before and 2–3 mm after. With 0 dots (M3) the content runs up to the cut and about 0.5 mm is printed onto the next piece of tape.

## Summary (2026-12-04, PT-P710BT, 12 mm and 24 mm laminated tape)

| Question | Result |
|---|---|
| Q-03 / E13 | Reference print area (70 pins at 12 mm, 128 at 24 mm) leaves a white rim (12 mm: about 1 mm, 24 mm: about 3 mm). The C width (76 pins at 12 mm) also prints on the tape, without smearing. |
| Q-36 / E19, E20 | Without `ESC i M` the printer cuts after the label (default auto cut on); `4D 00` disables the cut. Chain printing via `ESC i K` bit 3 = 0 works: the label stays in the printer and comes out cut with the next job; saves about 25 mm per label. Two pages with `0C`/`1A` in one job are cut apart. `0C` as end of the last page leaves the job open and produces a blank 25 mm piece; a long label is truncated. |
| Q-37 / E18 | Flags `84` and `86` print normally with the correct width. A wrong width in n3 gives `wrong media` **regardless of the flags** (also `80`). The error is only cleared by switching the printer off and on. |
| Q-39 / E25 | `ESC i d` applies before and after the content. Without the command the result equals 14 dots (2 mm). 0 dots prints across the cut. |
| Q-40 / E26 | Labels below 31 raster lines (10 lines, 1 blank line) print without error; the printer feeds at least about 25 mm itself. |
| E17, E22, E27 | `1B 69 61 01`, `1B 69 21 00` and waiting for "printing completed" work on USB. After "printing completed" one more phase change to "receiving" follows. |
- 2026-12-04, 12 mm, U9: With the tape cover open, the status before printing reports error bit "no media" instead of "cover open"; `pt-print` stops with `no media` before sending any page.
- 2026-12-04, 12 mm, E17 (test R1): Raster start `1B 69 52 01` (C version, not in the reference) instead of `1B 69 61 01` prints exactly like C2: caption readable, not mirrored, cut after the label, no error.

## M3 checklist: `pt-print` over USB (NFR-13)

Run with the release binary (`cargo build --release`). Unlike the Python tool, `pt-print` talks to the USB device node itself (`nusb`), detaching the `usblp` kernel driver. Give your user access to the device node first, either with the udev rule from the README (section "USB access") or once per device node (valid until the printer is unplugged or switched off; bus and device from `lsusb`):

```sh
lsusb -d 04f9:20af                       # e.g. "Bus 001 Device 007"
sudo setfacl -m u:$USER:rw /dev/bus/usb/001/007
```

Tape usage: about 8 labels. Record date, firmware (if known), tape and result.

| Test | Command | Expected | Result |
|---|---|---|---|
| U1 | `pt-print --info` | `PT-P710BT found on USB bus …`, dpi 180, max 128 px, tape width and colours match the tape; exit 0 | OK (2026-12-04) |
| U2 | `pt-print --info --debug` | additionally `debug:` lines for `00 × 100`, `ESC @`, `ESC i S`, the status, and 32 raw bytes | OK (2026-12-04) |
| U3 | `pt-print -t Hallo` | one label, cut; `image size (…px x 76px)` on 12 mm; returns after "printing completed" | OK (2026-12-04) |
| U4 | `pt-print --copies 2 -t "Copy"` | two labels, cut apart (Q-60 (c): `ESC i M 40` per page with copies); the second page sent only after the first completed | 2026-12-04: before Q-60 (c) no cut between the labels; with Q-60 (c) OK, cut apart |
| U5 | `pt-print --margin 8 -t M` | about 8 mm before and after the text | OK (2026-12-04) |
| U6 | `pt-print --precut -t P` | prints like U3 (auto cut is the default, E19) | OK (2026-12-04) |
| U7 | `pt-print --chain -t C1`, then `pt-print -t C2` | C1 stays in the printer, comes out with C2; the first command returns without waiting (Q-55; since M9.9 it waits, S5) | OK (2026-12-04) |
| U8 | `pt-print --cut` | blank piece of about 25 mm, cut (E26) | OK (2026-12-04) |
| U9 | Open the cover over the tape cassette, then run `pt-print -t X; echo $?` | the status before printing reports the open cover: `cover open` on stderr, `1` from `echo`, nothing printed or fed. Close the cover afterwards | 2026-12-04: error `no media`, nothing printed. With the cover open the PT-P710BT reports "no media" (error 1 bit 0), not "cover open" |
| U10 | `pt-print -w /tmp/label.png -t PNG` | PNG with the tape width of the inserted tape, nothing printed | OK (2026-12-04) |
| U12 | `pt-print --copies 3 --cut-every 2 -t Strip` (M9.4, FR-OUT-05) | two jobs: one strip of two labels "Strip" without a cut between them, then one label; cut after each strip, no blank pieces | 2026-12-19, 12 mm, font size 8: the strips are right (two connected labels, then one), no separate blank pieces, but **both** pieces start with about 23 mm of blank tape (strip about 40 mm, single label about 31 mm long, estimated from a photo). Q-149 |
| U13 | `pt-print --precut --copies 2 --cut-every 0 -t Strip` (M9.4, FR-OUT-05, Q-123 (2)) | first a blank piece (about 25 mm) is cut off, then one strip of two labels "Strip" without a cut between them, cut at the end | 2026-12-19, 12 mm, font size 8: a blank piece of about 25 mm is cut off, but the strip **again** starts with about 23 mm of blank tape (about 41 mm long). Q-149 |
| U15 | `pt-print --no-config --font-size 8 --copies 3 --cut-every 2 -t Strip` (Q-149, repeats U12) | a blank piece, one strip of two labels, one label; about 3 mm margin before the text on both | OK (2026-12-19) |
| U16 | `pt-print --no-config --font-size 8 --precut --copies 2 --cut-every 0 -t Strip` (Q-149, repeats U13) | a blank piece, then one strip of two labels with about 3 mm margin before the text | OK (2026-12-19) |
| U14 | `pt-print --list-connected`; then `pt-print --usb-serial <serial> --info` and `pt-print --usb-serial XYZ --info; echo $?` (M9.7, FR-EXT-02) | one line `PT-P710BT<TAB>serial <serial><TAB>(USB bus …, device …)`; `found on USB bus …, serial <serial>` and the status; `No P-Touch printer with serial XYZ found`, `5`. Note whether the serial matches the one on the printer's label | OK (2026-12-19) |
| U11 | Right after any test: `ls -l /dev/usb/lp0` | the file exists: `pt-print` detaches the kernel printer driver `usblp` only while it runs and hands the printer back when it exits (the Python device-test tool and CUPS use `/dev/usb/lp0`). Missing file = driver not reattached | OK (2026-12-04) |

## M5 checklist: `pt-print` over Bluetooth (FR-BT-01, FR-BT-02, FR-STS-02)

Run with the release binary (`cargo build --release`). Pair the printer first (README, section "Bluetooth"); `<MAC>` is its address from `bluetoothctl devices`. Unplug the USB cable, so the printer is only reachable over Bluetooth.

Tape usage: about 5 labels. Record date, firmware (if known), tape and result.

| Test | Command | Expected | Result |
|---|---|---|---|
| B1 | `pt-print -B <MAC> --info` | `connecting to <MAC> on channel 1` on stderr; dpi 180, max 128 px, tape width and colours as in U1; exit 0 | 2026-12-04: the owner's PT-P710BT is on channel 2. On channel 1 the connection succeeds, but no status comes: `ptouch_getstatus() failed`. Since then a hint names `-N`/`--bt-channel` (FR-BT-01); default channel stays 1 (Q-63 (a)). With `-N 2` OK |
| B2 | `pt-print -B <MAC> --info --debug` | additionally `debug:` lines for `00 × 100`, `ESC @`, `ESC i S` and the status (FR-BT-01: the 32 bytes arrive complete although RFCOMM has no packets) | OK (2026-12-04, channel 2) |
| B3 | `pt-print -B <MAC> -t Hallo` | one label, cut; returns only after the label is out ("printing completed", FR-STS-02) | OK (2026-12-04, channel 2) |
| B4 | `pt-print -B <MAC> --copies 2 -t Copy` | two labels, cut apart (Q-60), as U4 | OK (2026-12-04, channel 2) |
| B5 | `pt-print -B <MAC> --cut` | blank piece, cut, as U8 | OK (2026-12-04, channel 2) |
| B6 | Printer switched off: `pt-print -B <MAC> --info; echo $?` | `could not connect to bluetooth device <MAC> on channel 1: <reason>`, `5`; note how long it takes and the reason | OK (2026-12-04): `could not connect to bluetooth device B4:22:00:EB:CF:83 on channel 2: Host is down (os error 112)` |
| B7 | `pt-print -B <MAC> -N 5 --info; echo $?` | connection refused or similar on a wrong channel, `5` | 2026-12-04: as B1, the connection succeeds and the status times out (exit 1); now with the channel hint |
| B8 | Open the cover, then `pt-print -B <MAC> -t X; echo $?` | as U9: error from the status before printing, `1`, nothing printed | OK (2026-12-04): `no media`, as U9 (the PT-P710BT reports an open cover as "no media") |
| B9 | `pt-print -B <MAC> -w /tmp/label.png -t PNG` | PNG with the tape width of the inserted tape, nothing printed | OK (2026-12-04, channel 2) |
| B10 | While B3 prints, run `pt-print -B <MAC> --info` in a second terminal | note what happens (second RFCOMM connection refused or waiting) | 2026-12-04: the second connection succeeds, but no status comes: `timeout (1 sec) while waiting for status response`, `ptouch_getstatus() failed`; now with the hint (FR-BT-01) |
| B11 | `time pt-print -B <MAC> -t Hallo --pad 40mm --debug`, then the same with `--compress` (M9.5, FR-PRN-08, Q-119) | both labels look the same; with `--compress` `5A` lines and shorter `47` lines in the debug output; note both times and whether printing starts later | |

## M7 checklist: Windows and macOS (FR-PLT-01, FR-PLT-02, Q-75, Q-76)

Windows: USB, preview, fonts and metadata tested by the owner on 2026-12-20 with v0.2.4 (Windows 11 Pro, 10.0.26300, x86_64); Bluetooth tested by the owner on 2026-12-20; P4 and P6 are open. macOS: USB and Bluetooth tested by the owner on 2026-12-20 with v0.2.4 from the Homebrew tap (macOS 27.3, build 26C62, arm64, Homebrew 7.0.21); P13 and P16 are open. Run with the release binary of the platform (Windows: ZIP from the release or `cargo build --release`; macOS: Homebrew formula or `cargo build --release`). Printer PT-P710BT; Bluetooth paired as described in the README sections "Windows" and "macOS". Tape usage: about 6 labels per platform. Record date, OS version, architecture and result.

| Test | Platform | Command | Expected | Result |
|---|---|---|---|---|
| P1 | Windows | `pt-print --info` (USB) | `PT-P710BT found on USB, serial <serial>`; dpi 180, tape width and colours as U1; exit 0. **Q-75**: proves that `usbprint` delivers status replies | OK (2026-12-20); Q-75 (a) confirmed |
| P1b | Windows | `pt-print --list-connected`; then `pt-print --usb-serial <serial> --info` (FR-EXT-02, FR-PLT-01) | the serial number from the device path (lower case is fine; the comparison ignores case), or `serial -` if Windows generated the instance ID; the second command finds the printer | OK (2026-12-20) |
| P2 | Windows | `pt-print --info --debug` | `debug:` lines with the 32 status bytes as on Linux | OK (2026-12-20) |
| P3 | Windows | `pt-print -t Hallo` | one label, cut, as U3 | OK (2026-12-20) |
| P4 | Windows | `pt-print --copies 2 -t Copy`; then `pt-print --cut` | as U4 and U8 | skipped (2026-12-20) |
| P5 | Windows | Printer off: `pt-print --info; echo $LASTEXITCODE` | `No P-Touch printer found on USB …`, `5` | OK (2026-12-20) |
| P6 | Windows | P-touch Editor (or a print job of the Windows queue) uses the printer: `pt-print --info` | `cannot open PT-P710BT: …` plus the README hint, `5`; note the reason | skipped (2026-12-20) |
| P7 | Windows | `pt-print --bt-port COM5 --info` (USB unplugged; port from "More Bluetooth settings → COM Ports", outgoing) | `connecting to COM5`; status as P1; exit 0 | OK (2026-12-20, outgoing port COM3) |
| P8 | Windows | `pt-print --bt-port COM5 -t Hallo` | one label; returns after "printing completed" (FR-STS-02) | OK (2026-12-20) |
| P9 | Windows | `pt-print --bt-port COM5 --info` with the printer off; then with the incoming port | `could not open bluetooth port …` (5) or the no-status hint (1); note which and how long it takes | Printer off: OK (2026-12-20), `could not open bluetooth port COM3: Das Zeitlimit für die Semaphore wurde erreicht.` (semaphore timeout, text of Windows) and the port list after 12.9 s, `5`. Incoming port COM4: `ptouch_init() failed`, `read error: failed to write whole buffer`, `ptouch_getstatus() failed` after 120 s, `1`, without the port list (Q-164) |
| P9b | Windows | `pt-print --list-ports`; then `pt-print --bt-port COM99 --info` | the printer's ports with `(bluetooth)`; `could not open bluetooth port COM99: …` followed by `available serial ports: …`, `5` (Q-90) | Port that does not exist: OK (2026-12-20, COM5), `device not found` at once, port list, `5`. `--list-ports`: COM3 and COM4 **without** `(bluetooth)` (Q-163) |
| P9c | Windows | With the change of Q-163: `pt-print --list-ports` | `COM3 (bluetooth, outgoing)` and `COM4 (bluetooth, incoming)` as in "More Bluetooth settings → COM Ports" | OK (2026-12-20) |
| P9d | Windows | With the change of Q-164: `pt-print --bt-port COM4 --info` with the incoming port | at once `could not open bluetooth port COM4: incoming port, use the outgoing port` and the port list, `5` | OK (2026-12-20); the outgoing port COM3 still works, `0` |
| P9e | Windows | Printer paired, a USB serial adapter plugged in if there is one: `pt-print --list-ports -v` (FR-EXT-19, no tape) | `COM3 (bluetooth, outgoing)` followed by a tab and the address of the printer as in `--list-bluetooth` on Linux or the Bluetooth settings; `COM4 (bluetooth, incoming)` without an address; a USB adapter with `usb <vid>:<pid>`, manufacturer and product | open |
| P10 | Windows | `pt-print -P Hallo`; `pt-print --font "C:\Windows\Fonts\arial.ttf" -w x.png --force-tape-width 76 x` | the image viewer opens, question as on Linux; PNG with Arial | OK (2026-12-20) |
| P10b | Windows | Explorer: Properties → Details of `pt-print.exe`; `mkdir C:\Temp\Bücher; pt-print -w C:\Temp\Bücher\ä.png --force-tape-width 76 Grüße` (NFR-PLT-02) | icon shown; product name, version and description filled in; PNG written under the non-ASCII path, text correct | OK (2026-12-20) |
| P11 | macOS | `pt-print --info` (USB) | `PT-P710BT found on USB bus …`; status as U1; exit 0 | OK (2026-12-20) |
| P12 | macOS | `pt-print -t Hallo`; `pt-print --cut` | as U3 and U8 | OK (2026-12-20) |
| P13 | macOS | Printer with a CUPS queue for it in Printers & Scanners: `pt-print --info` | works, or `cannot open …` plus the README hint; note which | skipped (2026-12-20) |
| P14 | macOS | `ls /dev/cu.*` after pairing | a port of the printer exists (chapter 18: newer macOS versions may not create it) | OK (2026-12-20): macOS 27.3 creates the port |
| P15 | macOS | `pt-print --bt-port /dev/cu.<printer> --info`; then `-t Hallo` | `connecting to /dev/cu.…`; status; one label | OK (2026-12-20). In between the printer could not be paired again in System Settings; `blueutil` helped (README, "macOS") |
| P15b | macOS | `pt-print --list-ports` | `/dev/cu.<printer> (bluetooth)` (or without the mark), no `/dev/tty.*` entries (Q-90) | OK (2026-12-20) |
| P15c | macOS | A USB serial adapter plugged in if there is one: `pt-print --list-ports -v` (FR-EXT-19, no tape) | `/dev/cu.<printer> (bluetooth)` without details; the adapter with `usb <vid>:<pid>`, manufacturer and product | open |
| P16 | macOS | `pt-print -P Hallo`; `pt-print -L 'Layout test'` | Preview opens; `lp` prints on a CUPS printer | skipped (2026-12-20) |
| P17 | macOS | Tarball of the release (FR-PLT-06, Q-161): download with `curl`, unpack, `./pt-print --version`; then the same with a browser download | `curl`: starts; browser: blocked until `xattr -d com.apple.quarantine pt-print`; note the message | OK (2026-12-20, v0.2.5): `curl` starts; browser: blocked with "pt-print" Not Opened, Apple could not verify that it is free of malware (shown in German; buttons: move to trash, done), starts after `xattr` |

## M8.1 checklist: `-N auto` (FR-BT-03, Q-80, Q-81)

Run on 2026-12-04 with a PT-P710BT on Bluetooth (USB unplugged), paired as for M5; the owner's printer is on channel 2. Tape usage: 1 label.

| Test | Command | Expected | Result |
|---|---|---|---|
| A1 | `pt-print -B <MAC> -N auto --info` | `connecting … on channel 1`, `… channel 2`, `found printer on channel 2`; status as B1; exit 0. Note how long channel 1 takes (connects, no reply: about 1 s) | OK (2026-12-04): channel 1 about 1 s, then `found printer on channel 2` |
| A2 | `pt-print -B <MAC> -N auto --info --debug` | probe of channel 1 without reply, probe of channel 2 with the status, then the normal run | OK (2026-12-04) |
| A3 | `pt-print -B <MAC> -N auto -t Hallo` | one label, as B3 | OK (2026-12-04) |
| A4 | Printer off: `pt-print -B <MAC> -N auto --info; echo $?` | stops at channel 1 with `could not connect … Host is down`, `5` (Q-81) | OK (2026-12-04): `could not connect …`, exit 5, as expected |
| A5 | While A3 prints, `pt-print -B <MAC> -N auto --info` in a second terminal | note the error of channels without service (expected `Connection refused`, so the search goes on, Q-81) and the result: `no status reply on any bluetooth channel (1-30): …` after about 30 s, `1` | OK (2026-12-04): `no status reply on any bluetooth channel (1-30): …` as expected; channels without service did not stop the search (Q-81 confirmed) |

## M8.4 checklist: QR codes (FR-QR-01, Q-72)

Run on 2026-12-04 with a PT-P710BT on USB and a phone camera or QR scanner app. Checks that a quiet zone of 1 module (instead of 4) and the module sizes on narrow tape can be read. Tape usage: 5 labels.

| Test | Tape | Command | Expected | Result |
|---|---|---|---|---|
| Q1 | 12 mm | `pt-print -Q https://example.ch` | the phone reads `https://example.ch` from about 10–20 cm | OK (2026-12-04) |
| Q2 | 12 mm | `pt-print -Q https://example.ch -t example.ch` | as Q1; the text follows the code | OK (2026-12-04) after Q-88; before, with 1 module, the code was read but too close to the text |
| Q2b | 12 mm | `pt-print -Q https://example.ch -t example.ch -Q https://example.ch` (after Q-88) | 4 modules (about 1.1 mm) between code and text on each side; both codes read | OK (2026-12-04) |
| Q3 | 12 mm | `pt-print --qr-ecc H -Q 'https://example.ch/a/longer/path?with=query'` | smaller modules; note whether the phone still reads it | OK (2026-12-04) |
| Q4 | 24 mm | `pt-print -Q https://example.ch` | as Q1, larger modules | OK (2026-12-04) |
| Q5 | 24 mm | `pt-print -p 20 -Q 'WIFI:T:WPA;S:test;P:secret;;'` | the phone offers to join the network `test` (do not join) | OK (2026-12-04) |

## Q-92 checklist: `-C` between print commands (FR-CUT)

Run with a PT-P710BT on USB, then T3 also on Bluetooth (`-B <MAC>`). Tape usage: about 8 labels.

| Test | Command | Expected | Result |
|---|---|---|---|
| T1 | `pt-print Eins -C Zwei` | two labels, cut between them and after the last; one feed at the start only | OK (2026-12-19) |
| T2 | `pt-print --copies 2 A -C B` | four labels A, B, A, B, each cut | OK (2026-12-19) |
| T3 | `pt-print --chain Eins -C Zwei`; then `pt-print -C` | cut between Eins and Zwei, Zwei not cut (chain); then the cut | OK (2026-12-19) |
| T4 | `pt-print --chain -C Eins -C` | cut before Eins (like `--precut`) and after it despite `--chain` | OK (2026-12-19) |
| T5 | `pt-print -M -a c $'Lang\nx' -C -t y` | two labels, each with its own middle mark; the first centred | OK (2026-12-19) |

## Q-94 checklist: lengths in mm or px (FR-CLI-13)

Run with a PT-P710BT on USB, 12 mm tape. Tape usage: about 12 cm. Corrected 2026-12-19: `M` is shorter than the minimum length, so the printer adds blank tape after it, and without auto cut the leader tape is attached before the text; so a longer text and `--auto-cut`. `--chain` saves the leader tape between the tests; 60 px instead of 20 px can be told apart from L1.

| Test | Command | Expected | Result |
|---|---|---|---|
| L1 | `pt-print --auto-cut --chain --margin 2,5 -t Hallo` | about 2.5 mm before and after the text | 2026-12-19: correct; before 3.1 mm, after 2.5 mm, label 27.3 mm (calculated 27.4) |
| L2 | `pt-print --auto-cut --chain --margin 60px -t Hallo` | about 8.5 mm before and after the text (60 dots at 180 dpi) | 2026-12-19: correct; before 8.9 mm, after 8.5 mm, label 39.5 mm (calculated 39.4) |
| L3 | `pt-print --auto-cut A -p 10 B` | about 10 mm blank tape between A and B | 2026-12-19: correct; 10.4 mm between A and B |

## Q-95 checklist: error names with `--info` (FR-INF-01)

Run with a PT-P710BT on USB or Bluetooth, no tape used.

| Test | Command | Expected | Result |
|---|---|---|---|
| I1 | Battery almost empty, no AC adapter: `pt-print --info` | note whether the printer sets the bit: `error = 0x0008 (weak batteries)`, or `error = 0x0000` | |
| I2 | Cover open: `pt-print --info` | `error = 0x1000 (cover open)` | 2026-12-19: differs: only `no media`, no information. The printer reports the open cover as "no media", as in U9 and B8, and answers with status type `02` (error), on which `--info` stops (FR-STS-01): Q-151 |
| I3 | As I2 after Q-151 (2026-12-19): cover open, `pt-print --info; echo $?`; then `pt-print -t X; echo $?` | all information with `error = 0x0001 (no media)`, `0`; then `no media (no tape or cover open)`, `1`, nothing printed | 2026-12-19: both as expected. The printer reports media type `00` and width 0 mm, so `--info` also prints `unknown tape width of 0mm, please report this.` (Q-151 (4)) |

## Q-97 checklist: label lengths in the preview and `--info` (FR-PRV-01, FR-INF-01)

Run with a PT-P710BT on USB, 12 mm tape. Answer `n` to every preview question, no tape used.

| Test | Command | Expected | Result |
|---|---|---|---|
| M1 | `pt-print --info` | `minimum label length = 20.6 mm (146 px) (…)` after the tape width | 2026-12-19: correct (owner) |
| M2 | `pt-print -P Hi` | `label length: 8.3 mm (59 px)` and the note `shorter than the minimum of 20.6 mm (146 px)`, then the question | 2026-12-19: correct (owner) |
| M3 | `pt-print -P -p 25 Hi -C Hi` | `label 1 length: 33.3 mm (236 px)` without a note, `label 2 length: 8.3 mm (59 px)` with the note (corrected 2026-12-19: `Hallo` is 22.4 mm long and gets no note) | 2026-12-19: correct (owner) |
| M4 | `pt-print Hi` (uses about 25 mm of tape) | before `image size …`: `label length: …` and the note, as in M2 | 2026-12-19: correct, run with `--auto-cut`; `label length: 8.3 mm (59 px)` and the note before `image size`, label about 24 mm |

## M9.10 checklist: text weight (FR-TXT-06, Q-126)

Run with the release binary (`cargo build --release`) and the installed `ptouch-print` (C version) for comparison. Use the same font for both programs; the examples use Arial Nova (the font of Q-126), any other installed font works as well. Lay the labels side by side and compare them with a magnifier.

Tape usage: about 7 labels. Record date, tape and result.

| Test | Command | Expected | Result |
|---|---|---|---|
| T1 | `ptouch-print --font "Arial Nova" --fontsize 8 --text 'label.maker@example.com' --newline '+41 00 000 00 00'`, then `pt-print --font "Arial Nova" --font-size 8 -t 'label.maker@example.com\n+41 00 000 00 00'` | both labels equally heavy: stems 2 dots wide, no thin 1-dot stems on the `pt-print` label; the `pt-print` label at most about 3 % longer (kerning and unrounded advances, FR-TXT-06) | OK (2026-12-19, 12 mm): equally heavy; the same number of black dots (1923) in the images |
| T2 | the `pt-print` command of T1 with `-H` (default 40 in high resolution at the time of the test); if its weight differs from T1, repeat it with `--text-threshold 36` and `--text-threshold 44` (a given value applies unchanged) | as heavy as T1, with finer curves and diagonals (`@`, `8`, `7`); the same length as T1. Record the value that matches T1 best: it sets the high-resolution default of FR-TXT-06 (provisional 40 until then) | 2026-12-19, 12 mm: **36** matches T1 best (compared with 40 and 44); it is the default now (FR-TXT-06) |
| T3 | the `pt-print` command of T1 with `--text-threshold 30`, then with `--text-threshold 60` | 30 clearly heavier than T1, counters of `e`, `a`, `@` still open; 60 clearly thinner, still readable | OK (2026-12-19, 12 mm) |

## Q-150 checklist: lost raster line with auto cut

On the labels of T1–T3 one raster line is missing about 21 mm after the start of the text. Y1 and Y2 check whether the cut during printing is the cause. 12 mm tape, about 13 cm; `T='label.maker@example.com\n+41 00 000 00 00'`.

| Test | Command | Expected if the cut is the cause | Result |
|---|---|---|---|
| Y1 | `pt-print --no-config --font "Arial Nova" --font-size 8 -t "$T"` (no auto cut) | about 23 mm of blank tape before the text, all `0` equally wide | 2026-12-19: as expected |
| Y2 | the same with `--auto-cut --margin 5.5` | the last `0` is as wide as the others; the second `0` of the group before it is one dot narrower, as the place moves by 3.5 mm | 2026-12-19: as expected |

Z1–Z5 measure the exact place with `tools/device-test/lost_line_pattern.py CAPTION OUT.png` (Q-150 (2) (b)): stairs of one-dot white gaps in a black band; where a line is lost, two steps are missing. Line = 84 + 12 · number below the stairs + row of the upper missing step (0 = top). 12 mm tape, about 30 cm in all; every command but the last with `--chain`, so the labels follow each other.

| Test | Command (`pt-print --no-config --auto-cut …`) | Question | Result |
|---|---|---|---|
| Z1 | `--chain --copies 3 -i z1.png` | Is it the same line on all three labels, also after the blank tape (first label) and after a label (the others)? | 2026-12-19: always line **147**; lost: 0.75, 0.45 and 1.0 dots (measured on a photo) |
| Z2 | `--chain -i z2.png` | The same line in another job? | 2026-12-19: 147; 0.4 dots |
| Z3 | `--chain --margin 5.5 -i z3.png` | Does the place move by exactly 25 lines (margin 39 instead of 14 dots)? | 2026-12-19: yes, line 122; 0.75 dots |
| Z4 | `--chain -H -i z4.png` | Where is it in high resolution, and is one line of 1/360 inch lost or two? | 2026-12-19: line 154 counted at 180 dpi, i.e. 1 mm later, as the default margin is 1 mm shorter; 1.3 dots of 1/180 inch |
| Z5 | `-i z5.png` (last label, not chained) | The same line as Z2? | 2026-12-19: yes, 147; 1.15 dots |

Result: the place is always the same, 161 dots (1/180 inch, 22.7 mm) after the cut, i.e. line 161 minus the margin. The amount varies between 0.4 and 1.3 dots, on average 0.8. Sending the line twice would leave an error of at most about 0.6 instead of 1.3 dots.

Z6–Z8 try this compensation with line 147 doubled in the image (`--double 147`). 12 mm tape, about 25 cm.

| Test | Content | What to look for | Result |
|---|---|---|---|
| Z6 | The pattern with line 147 doubled, three copies | No step missing any more; the step next to the `5` at most slightly narrower or wider? | 2026-12-19: no step missing on any of the three; remaining error 0.4 (blurred part of the photo, inaccurate), 0.0 and 0.2 dots |
| Z7 | The text of T1 as it is, caption `A` | For comparison: the last `0` is narrower | 2026-12-19: as expected |
| Z8 | The text of T1 with line 147 doubled, caption `B`, two copies | Is the last `0` as wide as the others? | 2026-12-19: yes, on both |

Z9 and Z10 check high resolution, Z11 the software of Brother. 12 mm tape, about 20 cm for Z9 and Z10.

| Test | Content | What to look for | Result |
|---|---|---|---|
| Z9 | `-H`, the pattern as it is (caption `H0`), two copies | Again line 154? How much is lost? | 2026-12-19: lines 153 and 154 (in 1/180 inch), both missing on the first label (1.4 dots lost), both thinner on the second (about 1.0) |
| Z10 | `-H`, the pattern with line 154 doubled (caption `H2`, two lines of 1/360 inch), three copies | No step missing any more? | 2026-12-19: not solved: the total length is right (remaining error −0.5, 0.3 and 0.1 dots), but the step of line 153 is missing or thinner on all three and line 154 is wide: doubled one line too late |
| Z11 | Optional: `0000000000000000` (longer than 25 mm) with P-touch Editor or Design&Print and automatic cutting | Is the `0` about 22.7 mm after the cut narrower as well? | 2026-12-19, Design&Print 2 2.8.1 (624), 32 zeros: the effect is there too. The gap between the 12th and 13th `0` is about 0.7 dots narrower than all others, the only such place. The distance from the cut was not measured (the edge of the label is not certain in the photo) |
| Z12 | `-H`, the pattern with line 153 doubled (caption `H3`), three copies | No step missing any more? | 2026-12-19: no step missing on any of the three; on the second label the steps at the place are at most slightly thinner |

Z13 and Z14 check the option `--compensate-cut` (FR-PRN-10, M9.12) itself, 12 mm tape, the normal pattern and real text.

| Test | Content | What to look for | Result |
|---|---|---|---|
| Z13 | `--auto-cut --compensate-cut`, the pattern without a doubled line and a text of `0`, one label each | No step missing, all `0` equally wide? | 2026-12-19: correct (owner) |
| Z14 | As Z13 with `-H` | No step missing, all `0` equally wide? | 2026-12-19: correct (owner) |

## M12.1 checklist: vertical line (FR-MRK-04, Q-152)

| Test | Command | Expected | Result |
|---|---|---|---|
| V1 | `pt-print --vmargin 0 A -p 1 --vline=0.5mm -p 1 B` | a line over the printable height between A and B | 2026-12-19, 12 mm: the line is printed; it ends before both edges of the tape (about 90 % of the tape width in the photo, 76 of 84 dots), leads to Q-154 |
| V2 | `pt-print A -p 1 --vline -p 1 B` | a line of 1 px, visible over the whole printable height | 2026-12-19: correct (owner) |

## M12.2 and M12.3 checklist: `--invert`, `--full-width` (FR-OUT-07, FR-OUT-08, Q-153, Q-154)

12 mm tape, about 15 cm.

| Test | Command | Expected | Result |
|---|---|---|---|
| V3 | `pt-print --invert -p 2 A -p 1 --vline=0.5mm -p 1 B -p 2` | white text and a white line in a black field, narrow white edges of the tape | 2026-12-19: correct; white edges of about 4 dots at the top and 5 at the bottom (photo), so the tape runs nearly centered |
| V4 | `pt-print --full-width --vmargin 0.5 A --vmargin 0 -p 1 --vline=0.5mm -p 1 --vmargin 0.5 B` | the line reaches both edges of the tape, no smearing | 2026-12-19: reaches the top edge; at the bottom about 0.3 mm (2 dots) stay white; no smearing visible in the photo; repeated with 2 dots of overlap (2026-12-19): OK (owner) |
| V5 | `pt-print --full-width --invert --vmargin 1 -p 2 AB -p 2` | a black field without a white edge at the top and bottom; are 4 dots of overlap enough? | 2026-12-19: black up to the top edge; at the bottom about 0.3 mm (2 dots) stay white, as with V4; repeated with 2 dots of overlap (2026-12-19): OK (owner) |

V3–V5 were printed with `font-size = 8` from the configuration file. Evaluation of V4 and V5 (photo, about ±0.5 dots): as the tape runs nearly centered (V3), the overlap should reach about 3 dots beyond the bottom edge, but the print ends 2 dots before it. At the same height a faint line runs along the unprinted tape, also in the photo of V1. Probable cause (not confirmed): the clear film, which is printed, and the white base tape are laminated with an offset of about 0.3 mm, and the strip without film cannot be printed. More overlap would not help, so it was not enlarged; later reduced to 2 dots (owner, 2026-12-19), so that less is printed beside the tape; V4 and V5 repeated with 2 dots are OK (owner, 2026-12-19). To confirm the cause: a step at the bottom edge (magnifier, fingernail), and the same strip on the label of W1 with all 128 pins.

## Checklist: `--vmargin` from the edge of the tape (FR-OUT-06, Q-167)

12 mm tape, about 5 cm per label.

| Test | Command | Expected | Result |
|---|---|---|---|
| V9 | `pt-print --vmargin 2 --vline=2mm` and `pt-print --full-width --vmargin 2 --vline=2mm` | the same bar on both labels, about 2 mm white at the top and bottom (0.3 mm tolerance, see V4) | 2026-12-22: correct (owner) |

## M12.4 checklist: vertical text (FR-LAY-09, Q-155)

12 mm tape, about 10 cm. The images are covered by tests; this only compares the label with the photo of Q-155.

| Test | Command | Expected | Result |
|---|---|---|---|
| V6 | `pt-print --vertical --font-size 9 --line-spacing 1.2 Vertikal -n 01234567890` | two columns of upright letters, `V` next to `0`, `Vertikal` on the left, centered across the tape | 2026-12-19: correct (owner) |

## M12.5 checklist: LaTeX formulas (FR-TEX-03, Q-157)

12 mm tape, Bluetooth, about 10 cm in total.

| Test | Command | Expected | Result |
|---|---|---|---|
| V7 | a PNG of the prototype (`-i`) with three rows of formulas of 24 px, one per way of drawing, the bottom row with the threshold of text (44 %) and strokes of at least 1 dot | which row loses no stroke and fits the text? | 2026-12-20: the top row prints `±` without its bar; the bottom row is correct and was chosen (owner, photo), Q-157 (6) |
| V8 | `pt-print --latex -t 'Wert $R_{ges} = 10\,\mathrm{k}\Omega \pm 5\,\%$'` | `±` and `=` with both bars, index `ges` readable, text and formula on the same baseline | 2026-12-20: correct (owner) |

V8 was printed with `font-size = 8` from the configuration file (label 29.9 mm).

## M12.6 checklist: drawings from SVG path data (FR-EXT-06, Q-173 (1))

12 and 24 mm tape, about 8 cm each. The images are covered by tests; this checks the default thickness of the lines (2 px, 0.28 mm).

| Test | Command | Expected | Result |
|---|---|---|---|
| D1 | 12 mm: `pt-print --draw-viewbox '0 0 32 24' --draw-svg-path 'M2 12H8L10 6L14 18L18 6L22 18L24 12H30' --draw-stroke 1px --draw-svg-path 'M2 12H8L10 6L14 18L18 6L22 18L24 12H30' --draw-stroke 3px --draw-svg-path 'M2 12H8L10 6L14 18L18 6L22 18L24 12H30' -p 2 R1` | three resistors with lines of 2, 1 and 3 px without gaps; the first one fits the text best | 2026-12-24: correct (owner) |
| D2 | 24 mm: as D1 | is 2 px still thick enough for the larger drawing? | 2026-12-24: correct (owner) |
| D3 | 12 mm: `pt-print --draw-viewbox '0 0 24 24' --draw-svg-path 'M0 0H24V24H0ZM4 12A8 8 0 0 1 20 12A8 8 0 0 1 4 12Z'` | the frame is complete and equally thick at all four edges, the circle is round | 2026-12-24: correct (owner) |

## M12.7 and M12.8 checklist: frames (FR-OUT-09, Q-179, Q-183)

12 mm tape, about 27 cm in total. The images are covered by tests; this checks the thickness of the lines and the edges of the tape. F1–F4 were run on Linux with v0.3.1-144-g65be243 and the updated dependencies of 888aef8.

| Test | Command | Expected | Result |
|---|---|---|---|
| F1 | `pt-print --no-config -U --multi-label -s 12 --frame Cellar --no-frame -p 2 --frame=round Cellar --no-frame -p 2 --frame=double Cellar --no-frame -p 2 --frame=dashed Cellar` | all lines are complete and equally thick on all four sides, narrow white edges of the tape outside | OK (2026-12-31, owner) |
| F2 | `pt-print --no-config -U --full-width --frame Cellar` | are the lines at the top and bottom complete, or is a part missing at one edge (see V4)? | OK (2026-12-31, owner) |
| F3 | `pt-print --no-config -U -A --frame Cellar` | with auto cut the lines before and after the text are both there | OK (2026-12-31, owner) |
| F4 | `pt-print --no-config -U --multi-label -s 12 --frame=thick-thin Cellar --no-frame -p 2 --frame=thin-thick Cellar --no-frame -p 2 --frame=thick-thin-round Cellar --no-frame -p 2 --frame=thin-thick-round Cellar` | the thick and the thin line can be told apart, the space between them stays open | OK (2026-12-31, owner) |

## Q-181 checklist: larger QR codes, quiet zone up to the edge of the tape (FR-QR-01)

12 mm tape, about 10 cm in total. Scan with a phone, if possible with two different ones, also with the label stuck on a dark surface: the code now reaches almost to the edge of the print area, and the strip at the edge of the tape is its quiet zone.

| Test | Command | Expected | Result |
|---|---|---|---|
| QM1 | `pt-print -Q https://example.ch` | code of about 10.6 mm (before 7 mm), white above and below it, complete; the phone reads it | OK (2026-12-25) |
| QM2 | the label of QM1 on a dark surface | the phone reads it | OK (2026-12-25) |
| QM3 | `pt-print --frame -Q HELLO` | code of about 8.9 mm, about 0.6 mm between it and the lines at the top and bottom; the phone reads it | OK (2026-12-25) |
| QM4 | `pt-print -f --vmargin 3 -Q https://example.ch` | warning about modules of 1 px; note whether the phone reads it | OK, read (2026-12-25) |

## Q-227 checklist: gray tones of images (FR-EXT-11)

12 mm tape, three labels of about 6.5 cm, about 25 cm in total with the margins; with 24 mm tape (`label-24mm.png`, `label-24mm-H.png`) labels of about 9 cm. The prints decided the method of `--dither` (Floyd–Steinberg) and that it uses pairs of dots with `--high-resolution` by default; the pattern of G3 is `--dither=fine` since 2026-12-30 (Q-234). Every label shows Floyd–Steinberg (`F`) and then Atkinson (`A`), each with areas of 10–50 % (top) and 60–100 % black (bottom) and an image.

Create the images first, with any photo; this prints nothing:

```sh
python3 tools/device-test/dither_prototype.py target/dither photo.png
```

G3 needs USB and the preparation above, because `pt-print` prints every column of an image twice with `-H`.

| Test | Command | What to look for | Result |
|---|---|---|---|
| G1 | `pt-print --no-high-resolution -s 8 G1 -p 1 -i target/dither/label-12mm.png` | Are single dots clean (10 %)? From which area on do the white dots close up? Which method shows the image better? | 2026-12-29, photo: single dots clean and even; the white dots stay open in all areas (`F` up to 90 %, `A` up to 80 %, 90 % is black by design). The owner prefers `F` |
| G2 | `pt-print -H -s 8 G2 -p 1 -i target/dither/label-12mm.png` | Pairs of dots: as G1, or darker? | 2026-12-29, photo: about as G1, slightly darker, no area closes up; correct (owner) |
| G3 | `tools/device-test/pt_devtest.py --image target/dither/label-12mm-H.png run G3` | Every dot: sharper than G2, or do the tones close up? | 2026-12-29, photo: finer than G2, but the dark tones close up: `F` almost at 60 % and completely from 70 % on, `A` mostly from 70 % on; not the default |

## Checklist: series, tables, gray tones and paired printers (FR-EXT-08 to FR-EXT-11, FR-EXT-14, FR-EXT-16)

12 mm tape, about 45 cm in total. The images, the bytes sent and the messages are covered by tests; this checks what only the printer shows. BT1–BT3 and RT1 print nothing. BT1–BT4 need Linux, a paired printer and no other program connected to it; for the other tests over USB use `-U` instead of `-B auto`. `--no-config` keeps the font size and the resolution of the configuration file out of the tests.

Create a table and use any photo as `photo.png`:

```sh
printf 'name\tip\turl\nweb*1\t10.0.0.1\thttps://example.com/w\ndb $2\t10.0.0.2\thttps://example.com/d\n' > devices.tsv
printf 'transport = "bluetooth"\n' > bluetooth.toml
magick -size 160x320 gradient:white-black -rotate 270 target/ramp.png   # only for DI3
```

| Test | Command | Expected | Result |
|---|---|---|---|
| BT1 | `pt-print --list-bluetooth` | one line with address and name of the PT-P710BT, no phones or headphones | OK (2026-12-29): one line, the PT-P710BT |
| BT2 | `pt-print --no-config -B auto --info` | connects without an address, status with the tape in the printer, no warning about a missing model | OK (2026-12-29): found on channel 2, 12 mm tape, no warning |
| BT3 | `pt-print --config bluetooth.toml --info` | as BT2; `transport = "bluetooth"` without `bt-address` is no error | OK (2026-12-29): the same output as BT2 |
| BT4 | `pt-print --no-config -B auto --data devices.tsv '{name}\n{ip}' -p 1 -Q '{url}'` | two labels of about 3 cm, cut from each other, with `web*1` and `db $2` as in the table and the same font size; the phone reads both QR codes | OK (2026-12-29, owner, photo): `web*1` and `db $2` as in the table, same size, cut from each other, both QR codes read |
| SQ1 | `pt-print --no-config -B auto --sequence 9:10 'Port {n}' -p 1 -Q 'https://example.com/{n}'` | two labels, `Port 9` and `Port 10`, cut from each other, with the same font size; the phone reads both QR codes with the right number | OK (2026-12-29, owner): both labels at 29.2 pt; also with a fixed size of 8 pt and `-H` (photo, QR codes read) |
| SQ2 | `pt-print --no-config -B auto -s 12 --sequence 1:3 'Stop {n}'`, open the cover while the second label is printed | an error and `stopped at {n} = …`; is it the number that is missing or incomplete? Note the number and the labels that came out | 2026-12-29, two attempts (owner, `--debug` for the second). (1) Cover opened during the first label: `Stop 1` incomplete; no message from the printer reached `pt-print` for 30 s, then `timeout while waiting for printing to complete` and `stopped at {n} = 1 (1 of 3)`: right number. (2) Cover opened during the second label, as seen from outside: the printer had already reported `Stop 2` as completed, although it was printed but not cut yet; the error came during the third: `no media (no tape or cover open)` at once and `stopped at {n} = 3 (3 of 3)`. The number is the first label that is not printed, the label before it can still be uncut in the printer. After (1) the printer reported `no media` with the cover closed again too, until it was switched off and on: Q-233 |
| SQ3 | after SQ2 (2), cover closed, printer switched off and on: `pt-print --no-config -B auto -s 12 --sequence 3:3 'Stop {n}'` | does `Stop 2`, still in the printer, come out complete, and is it cut from `Stop 3`? | 2026-12-29 (owner): `Stop 2` complete; not cut from `Stop 3`, as a single label is printed without auto cut. `Stop 3` is on the tape twice, from the stopped series and from this command |
| RT1 | with 12 mm tape: `pt-print --no-config -B auto --require-tape 24 Wrong` | `wrong tape: 12 mm in the printer, 24 mm required`, exit 1; the printer does not move the tape | OK (2026-12-29, over Bluetooth): message and exit code correct, the tape stood still (owner) |
| DI1 | `pt-print --no-config -B auto --multi-label -I photo.png -p 2 --dither -I photo.png -p 2 --image-threshold 35 -I photo.png` | the photo three times: without gray tones, with a pattern of dots, and the pattern lighter; the white areas have no dots | OK (2026-12-29, owner, photo), printed with `-H`; the pattern without `-H` see G1. The photo had no white areas, those are covered by tests |
| DI2 | `pt-print --no-config -B auto -H --dither -I photo.png` | as the second photo of DI1 and as long as it, dark areas do not close up | OK (2026-12-29, owner, photo) |
| DI3 | `pt-print --no-config -B auto -H --multi-label --dither -I logo.png -p 2 -I target/ramp.png -p 2 --dither=fine -I logo.png -p 2 -I target/ramp.png`, any logo with a gray tone as `logo.png` | the second half (`fine`) as long as the first one (as DI2) and finer; dark areas close up as in G3 (Q-234) | OK (2026-12-31, owner, photo), with the Fedora logo: both logos equally long, the second one finer. The ramp of the first half keeps its white dots almost up to black, that of `fine` closes up from about 60 % on, as G3 |

For the test of `--require-tape` with the right tape see G1 and G2 above, which were printed with `--require-tape 12` (2026-12-29).

## M14 checklist: printing after the simplification of the code (FR-USB, FR-BT, FR-OUT-05, FR-PRN-08, FR-EXT-19)

12 mm tape, about 50 cm in total. M14 changed how the code for the connection, the session with the printer, the pages and the strips is arranged, not the bytes sent, which tests with a simulated printer compare. This checks that a real printer still agrees. `--no-config` keeps the configuration file out of the tests. S1 and S2 print nothing. First check with `pt-print --version` that the new version runs, not an installed older one. S1–S6 were run on Linux with v0.3.1-110-g55dd4f3.

| Test | Command | Expected | Result |
|---|---|---|---|
| S1 | `pt-print --no-config -U --info` | status with the tape in the printer | OK (2026-12-30): 12 mm laminated tape, `error = 0x0000` |
| S2 | `pt-print --no-config -B auto --info` | as S1, over Bluetooth | OK (2026-12-30): found on channel 2, the same status as S1 |
| S3 | `pt-print --no-config -U -v -s 12 --copies 2 M14` | two labels, cut from each other; `printed copy 1 of 2` and `printed copy 2 of 2`, each when its label is done | OK (2026-12-30, owner): both labels and both lines |
| S4 | `pt-print --no-config -B auto -v -s 12 --copies 3 --cut-every 2 M14` | a strip of two labels that are not cut from each other, then a single label; `printed copies 1-2 of 3` and `printed copy 3 of 3` | OK (2026-12-30, owner): strip and single label, both lines |
| S5 | `pt-print --no-config -B auto --debug --compress -s 12 --frame M14` | a complete label with a frame, no white or shifted columns; no error in the lines of `--debug` | OK (2026-12-30, owner): complete label; no error in the status replies |
| S6 | `pt-print --no-config -B auto -s 12 M14`, with the cover open | `no media (no tape or cover open)` with the advice, exit 1; the tape stands still | OK (2026-12-30, owner) with a deviation at the first try: the status before printing did not report the open cover yet, so the label was sent, and the message came after `image size …`. At the second try it came before anything was sent. Opened while printing: the same message. After closing the cover the printer had to be switched off and on (Q-233), then it printed. In a run before with the version before M14 (db26092) the message came at the first try, and closing the cover was enough |
| S7 | on Windows: `pt-print --no-config -U -s 12 M14` | one label; an unused part of the USB code of Windows was removed (Q-245) | open |

## M16 checklist: pages, copies and cuts after the simplification of printing (FR-OUT-03, FR-OUT-05, FR-CUT, FR-PRN-04, FR-EXT-19)

12 mm tape, about 40 cm in total (`docs/refactoring-plan.md`, Q-252). M16 changes how the program decides which pages it sends and where the tape is cut, not the bytes, which `crates/pt-print/tests/print_jobs.rs` compares. This checks that a real printer still agrees. First check with `pt-print --version` that the new version runs, not an installed older one. If a result differs from the expectation, run the same command with the version before M16 before looking for the error. N1–N6 were run on Linux with v0.3.1-144-g65be243 and the updated dependencies of 888aef8.

The first piece of every command but N6 is the blank tape between cutter and print head (about 22 mm, E19). Strips that are too long for one page (FR-PRN-06) would need more than 1 m of tape; they are covered only by the comparison of the bytes and by device test A3.

| Test | Command | Expected | Result |
|---|---|---|---|
| N1 | `pt-print --no-config -U -v -s 12 --copies 2 M16` | blank piece, two labels cut from each other; `printed copy 1 of 2` and `printed copy 2 of 2`, each when its label is done | OK (2026-12-31, owner): both labels and both lines |
| N2 | `pt-print --no-config -B auto -v -s 12 --copies 3 --cut-every 2 M16` | blank piece, a strip of two labels that are not cut from each other, a single label; `printed copies 1-2 of 3` and `printed copy 3 of 3` | OK (2026-12-31, owner): found on channel 2, strip and single label, both lines |
| N3 | `pt-print --no-config -U --chain --multi-label -s 12 One -C Two -C` | blank piece, two labels cut from each other; the second one is cut too and comes out, in spite of `--chain` (`-C` at the end) | OK (2026-12-31, owner) |
| N4 | `pt-print --no-config -U --auto-cut -s 12 --copies 2 --cut-every 0 M16` | blank piece, then one strip of two labels, about 3 mm before the text (as U16) | OK (2026-12-31, owner): one strip, `1 strip of 2 labels` |
| N5 | `pt-print --no-config -U --chain --auto-cut -s 12 A`, 10 s later `pt-print --no-config -U --auto-cut -s 12 B` | after the first command the label stays in the printer; after the second one two labels, cut from each other, no blank piece between them | OK (2026-12-31, owner) |
| N6 | `pt-print --no-config -U -C` | a blank piece of about 25 mm is cut off | OK (2026-12-31, owner) |

## Q-255 checklist: control codes of the reference (FR-PRN-02, FR-PRN-04, FR-PRN-05, FR-CUT, ADR 0027)

12 mm tape, about 70 cm in total. Since Q-255 the PT-P710BT gets `ESC i K` and `ESC i d` in every page and `1A` at the end of `--chain`. The labels must look as before. R3 and R5 send commands that no earlier test covers: `-C` alone with `ESC i K 08`, and `--high-resolution --chain` with `1A`. First check with `pt-print --version` that the new version runs. The printer must be empty before R1; every test ends with a cut. R3 and R5 were run on Linux with v0.3.1-155-gfc47c97-dirty.

| Test | Command | Expected | Result |
|---|---|---|---|
| R1 | `pt-print --no-config -U -s 12 One` | one piece: about 22 mm blank tape, then the label, cut at its end (as J1N) | open |
| R2 | `pt-print --no-config -U --auto-cut -s 12 --copies 2 Two` | blank piece, two labels cut from each other (as N1) | open |
| R3 | `pt-print --no-config -U --chain -s 12 Eins && pt-print --no-config -U --chain -s 12 Zwei && pt-print --no-config -U -C --chain` | one strip with both texts, cut at the end, no additional blank piece (as S6); `-C` cuts in spite of `--chain` | OK (2026-12-31, owner, photo): one strip of about 51 mm with both texts, about 4 mm between them and 5.5 mm after the second one, cut at the end, no additional blank piece |
| R4 | the same over Bluetooth with `-B auto` and `--chain --auto-cut`, then `pt-print --no-config -B auto --auto-cut -s 12 Drei` instead of `-C` | blank piece, three labels cut from each other (as S5) | open |
| R5 | `pt-print --no-config -U --chain --auto-cut -H -s 12 HiA`, then `pt-print --no-config -U --auto-cut -H -s 12 HiB` | blank piece, two labels cut from each other, no blank piece between them, about 2 mm before the text (as S4) | OK (2026-12-31, owner, photo): blank piece and two labels of about 24.5 mm each (the minimum), cut from each other, no blank piece between them; about 1.6 mm before the text |

## Checklist: corrections after the code review of 2026-12-31 (FR-STS-02, FR-CUT, FR-PLT-02, FR-MD-05, Q-256)

What the automatic tests cannot show: how long the printer is silent while it prints, and what other printers and systems do. First check with `pt-print --version` that the version is v0.3.1-169 or newer. RF1 and RF2 use about 35 cm of 12 mm tape each, RF3 more than 1 m, RF4 a short piece, RF5 to RF8 none, except for one label in RF6.

| Test | System, printer | Command | Expected | Result |
|---|---|---|---|---|
| RF1 | Linux, PT-P710BT | `time pt-print --no-config -U --debug --fixed-length 300 -s 12 RF1` | one label of 300 mm, exit 0, no timeout. Note the time (`real`) and which status messages come when | open |
| RF2 | Linux, PT-P710BT | `time pt-print --no-config -U --debug --compress --fixed-length 300 -s 12 RF2` | as RF1; printing starts only when the whole page has arrived. Note the time | open |
| RF3 | Linux, PT-P710BT | only if RF1 or RF2 leaves doubt: `time pt-print --no-config -U --debug --compress --fixed-length 1000 -s 12 RF3` | one label of 1000 mm without the error `label is too long` (FR-LAY-01), exit 0, no timeout. Note the time | open |
| RF4 | PT-D410, PT-D460BT, PT-D610BT, PT-E310BT or PT-E560BT (none in the project) | `pt-print --no-config -U --chain -s 12 A`, then `pt-print --no-config -U -C --chain` | the second command feeds and cuts, in spite of `--chain` (FR-CUT, Q-256) | open |
| RF5 | Windows, PT-P710BT paired | in PowerShell `$p = New-Object System.IO.Ports.SerialPort COM5; $p.Open()` with the outgoing port of the printer; in a second window `pt-print --no-config --bt-port COM5 --info`; then `$p.Close()` and the same command again | first `could not open bluetooth port COM5: <text of Windows>`, e.g. `Access is denied.`, not `device not found`, then the list of the ports, exit 5; after `Close()` the information | open |
| RF6 | macOS, PT-P710BT paired | while `pt-print --no-config --bt-port /dev/cu.<printer> -s 12 A` prints, in a second terminal `pt-print --no-config --bt-port /dev/cu.<printer> --info` | the second command: `could not open bluetooth port …: <text of macOS>`, not `device not found`, exit 5; the label comes out as usual | open |
| RF7 | Windows | `pt-print --no-config --bt-port COM99 --info` | the text of Windows for a missing port instead of `device not found` (P9b), then the list of the ports, exit 5 | open |
| RF8 | Windows | in PowerShell `pt-print --no-config -m '![logo](file:///C:/labels/logo.png)' --tape-width 12 -w a.png` with a PNG file at this place | `a.png` shows the image, exit 0 (FR-MD-05) | open |

Evaluation of RF1 to RF3 (FR-STS-02): the program waits 30 s plus 1 s per 10 mm for each message, i.e. 60 s with 300 mm and 130 s with 1000 mm. The 10 mm/s are an assumption. If RF1 and RF2 take less than 30 s, 1000 mm take less than about 100 s and the assumption is low enough; otherwise run RF3. A timeout there, or a time close to 130 s, means that `SLOWEST_MM_PER_S` in `crates/pt-print-protocol/src/session.rs` must be lower.
