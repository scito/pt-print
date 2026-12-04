# Device tests PT-P710BT

These tests answer the open questions from chapter 16 of the specification that can only be answered on the device: Q-03 (print area, E13), Q-36 (cut and chain, E19/E20), Q-37 (validity flags of `ESC i z`, E18), Q-39 (margin, E25) and Q-40 (minimum length, E26).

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

Tape usage: about 20 labels of at least 24.5 mm each, so roughly 60 cm. Ideally repeat tests W1 and W2 with every available tape width (9, 12, 18 mm). One tape width is enough for all other tests.

Device in an error state (e.g. after Z3): open and close the cover or switch the printer off and on, then run `status` again.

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
| W1 | Three black blocks: print area according to the reference (R, e.g. 70 pins at 12 mm), width of the C version (C, 76 pins), all 128 pins | Does R leave a narrow white margin? Are C and 128 as high as R (pins outside are lost), or higher, or do they smear onto the tape edge? | |
| W2 | Hairlines at the outermost pins of R, then of C | Are both R lines visible? Are the C lines visible (C prints into the margin) or missing? | |

Repeat with: 9 mm ☐ 12 mm ☐ 18 mm ☐

### C: Cut and chain (Q-36, E19, E20)

```sh
./pt_devtest.py run C1
./pt_devtest.py run C2
./pt_devtest.py run C3 C2
./pt_devtest.py run C4
./pt_devtest.py run C5 C2
```

| Test | Content | What to look for | Result |
|---|---|---|---|
| C1 | Auto cut off (`4D 00`), no chain, end `1A` | Is the tape cut? (This is how C prints without `--precut`.) | |
| C2 | Auto cut on (`4D 40`), no chain, end `1A` | Feed and cut as expected? | |
| C3 + C2 | C3: chain (`4B 00`), end `1A`; then C2 | Does C3 stay in the printer (no feed, no cut) and come out with C2? Is the tape cut between C3 and C2? How much tape does this save compared to two C2? | |
| C4 | Two pages in one job: `0C` after page 1, `1A` after page 2 | Cut between the pages? "Printing completed" twice? | |
| C5 + C2 | One page, ending with `0C` only (C with `--chain`); then C2 | Is C5 printed, fed, cut, or does the printer wait? | |

### Z: Validity flags of `ESC i z` (Q-37, E18)

```sh
./pt_devtest.py run Z1 Z2 Z3
# after Z3 reset the error if necessary (see Preparation)
./pt_devtest.py run Z4
```

| Test | Content | What to look for | Result |
|---|---|---|---|
| Z1 | Flags `84` (width, recover), correct width | Prints normally | |
| Z2 | Flags `86` (additionally media type), correct type and width | Prints normally, no false alarm | |
| Z3 | Flags `86` with wrong width | Error "wrong media", no print (protection works) | |
| Z4 | Flags `80` (recover only) with wrong width | Prints anyway (no check without `PI_WIDTH`) | |

### M: Margin (Q-39, E25)

```sh
./pt_devtest.py run M1 M2 M3 M4
```

Each label has a caption followed by a black block of 200 dots (28.2 mm). Measure the tape before the caption, the block length and the tape after the block up to the cut.

| Test | Margin | Before the text (mm) | After the block (mm) | Total length (mm) | Remark |
|---|---|---|---|---|---|
| M1 | no `ESC i d` (like C) | | | | |
| M2 | 14 dots (2 mm, minimum of the reference) | | | | |
| M3 | 0 dots (like Label Maker, below the minimum) | | | | |
| M4 | 60 dots (8.5 mm) | | | | |

### L: Minimum length (Q-40, E26)

```sh
./pt_devtest.py run L1 L2 L3 L4
```

| Test | Content | What to look for | Result |
|---|---|---|---|
| L1 | Black block, 10 raster lines (below the minimum of 31) | Error status or print? Tape length? | |
| L2 | Black block, 31 raster lines (minimum) | Prints, tape about 24.5 mm | |
| L3 | 1 empty raster line (how C cuts with `--cut`) | Error status, or feed and cut? | |
| L4 | 31 empty raster lines (proposal for `--cut`) | Feed and cut without error | |

## Evaluation

The results feed into chapter 13 (E13, E18–E20, E25, E26 from "Vorschlag" (proposed) to "Entschieden" (decided)) and into questions Q-03, Q-36, Q-37, Q-39 and Q-40. Deviations from the reference are recorded there with the test date.
