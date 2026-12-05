# Brother raster command references

Inventory and analysis of the Brother "Software Developer's Manual – Raster Command Reference" documents for P-touch tape printers, compared with the device table (spec appendix A) and the reference used so far (spec appendix F). Retrieved 2026-12-05.

The PDFs are stored in `docs/` with the suffix `_local.pdf` and are listed in `.gitignore`: Brother's conditions of use forbid redistribution (see ADR 0002), so they are never committed. Section numbers below refer to the respective PDF.

This document records findings only. Decisions (specification chapter 16, 2026-12-05):

- Q-99: PT-P900, PT-P950NW and PT-P910BT are in the device table with the values and flags of the PT-P900Wc (untested); PT-E510 follows once its USB PID is known.
- Q-100: only Ref-P710 is normative (NFR-13). The other references are documentation; their models keep the protocol by device flags.
- Q-101: the raster transfer stays `47`; `67` in Ref-P700 is treated as an error of the document.
- Q-102: the meaning of the `DM` bytes is recorded as E28 (chapter 13); the bytes stay as in the C version.
- Q-103: the minimum tape output of each reference (2.3.4) is stored per device (`min_tape_cmm`, spec appendix A) and used for the minimum label length of `--info`, the preview and printing.

## Documents

| Short name | Title | Version | URL | Local file | SHA-256 |
|---|---|---|---|---|---|
| Ref-P710 | Raster Command Reference PT-E550W/P750W/P710BT | 1.02 | <https://download.brother.com/welcome/docp100064/cv_pte550wp750wp710bt_eng_raster_102.pdf> | `cv_pte550wp750wp710bt_eng_raster_102_local.pdf` | `71524839e6a99c24bfa241fe9bab7d31ef1dffef9f1e32e1dc2ad7a2d5e62709` |
| Ref-P700 | Raster Command Reference PT-H500/P700/E500 | 1.11 | <https://download.brother.com/welcome/docp000771/cv_pth500p700e500_eng_raster_111.pdf> | `cv_pth500p700e500_eng_raster_111_local.pdf` | `cdcde44b2d7e21bc81f5c16a7f161b0c485326175107b0f4d9ac3e3429b08388` |
| Ref-P900 | Raster Command Reference PT-P900/P900W/P950NW/P910BT | 1.02 | <https://download.brother.com/welcome/docp100407/cv_ptp900_eng_raster_102.pdf> | `cv_ptp900_eng_raster_102_local.pdf` | `7e3ed949ae56a7771f20bd420a8eb39ce107da46eb17b5f773ec6c100411a6a1` |
| Ref-E5 | Raster Command Reference PT-E310BT/E510/E560BT | 1.00 (© 2026) | <https://download.brother.com/welcome/docp100901/cv_pte3e5_eng_raster_100.pdf> | `cv_pte3e5_eng_raster_100_local.pdf` | `34f15f8f4b6063dae70c03c1b24fb25d9eaed4dcb0e25f396c9497bf02e91aea` |

Ref-P710 is the existing "Brother-Referenz" of the specification. The other three are new.

How they were found: Brother's developer index <https://support.brother.com/g/s/es/dev/en/command/reference/index.html> lists raster references for PT-P950NW, PT-P910BT, PT-P900W/P900Wc, PT-P900/P900c, PT-P750W, PT-P700, PT-E550W and PT-E500; for PT-9700PC and PT-9800PCN raster commands are supported but the document is not released. The manual pages of each model (`support.brother.com/g/b/manualtop.aspx?...&prod=<model>`) link the PDFs above; Ref-E5 is only linked from the PT-E310BT/E560BT pages.

Other Brother documents for PT models, not downloaded: ESC/P Command Reference and P-touch Template Manual for PT-P900 series (`docp100186/cv_ptp900_eng_escp_103.pdf`, `docp100187/cv_ptp900_eng_ptemp_103.pdf`). `pt-print` uses raster mode only.

No raster reference was found for: PT-9200DX, PT-9700PC (not released), PT-2300, PT-2420PC, PT-2450PC, PT-1950, PT-2700, PT-1230PC, PT-2430PC, PT-2730, PT-D410, PT-D450, PT-D460BT, PT-D600, PT-D610BT, PT-D800W, PT-E800W, PT-P300BT.

## Coverage of the device table

| PID | Model (appendix A) | Reference | Model code (status byte 4) |
|---|---|---|---|
| 205e | PT-H500 | Ref-P700 | `64` "d" |
| 205f | PT-E500 | Ref-P700 | `65` "e" |
| 2060 | PT-E550W | Ref-P710 | `66` |
| 2061 | PT-P700 | Ref-P700 | `67` "g" |
| 2062 | PT-P750W | Ref-P710 | `68` |
| 2085 | PT-P900Wc | Ref-P900 (as "PT-P900W") | `69` (the reference also writes "o", which would be `6F`) |
| 20af | PT-P710BT | Ref-P710 | – |
| 2201 | PT-E310BT | Ref-E5 (no USB IDs in the document) | `7D` |
| 2203 | PT-E560BT | Ref-E5 (no USB IDs in the document) | `7F` |

USB product IDs confirmed by the references (appendix "USB Specifications"): Ref-P700: PT-H500 `205E`, PT-E500 `205F`, PT-P700 `2061`. Ref-P900: PT-P900 `2083`, PT-P900W `2085`, PT-P950NW `2086`, PT-P910BT `20C7`. All with bulk IN endpoint 1 and bulk OUT endpoint 2, 64-byte packets, full speed, printer class.

## Models added from the references (Q-99)

| Model | PID | Reference | Print head | dpi | Notes |
|---|---|---|---|---|---|
| PT-P900 | 2083 | Ref-P900 | 560 pins, 70 bytes/line | 360 (high resolution 360 × 720) | same family as PT-P900Wc; ESC/P is the default mode |
| PT-P950NW | 2086 | Ref-P900 | 560 pins | 360 (360 × 720) | same family as PT-P900Wc |
| PT-P910BT | 20c7 | Ref-P900 | 560 pins | 360 only | raster mode is the default; no heat-shrink tube, no draft or high resolution, no "ESC i K" bit 7; status notification off by default |
| PT-E510 (not yet in the table) | unknown | Ref-E5 | 128 pins, 16 bytes/line | 180 (180 × 360) | model code `7E`; the USB PID is not in the reference nor in `usb.ids` and must come from `lsusb` on a device |

For the PT-P900 family, Ref-P900 2.3.5 gives the same print area as appendix B (360 dpi: 48 / 64 / 106 / 150 / 234 / 320 / 454 pins for 3.5 … 36 mm) and asymmetric margins (e.g. 24 mm: 112 left, 128 right; 36 mm: 45 left, 61 right). The difference is always 16 pins, i.e. the print area is shifted by 8 pins: this confirms `pin_offset = −8` of the PT-P900Wc and would apply unchanged to PT-P900, PT-P950NW and PT-P910BT.

## Findings per reference

### Ref-P700 (PT-H500/P700/E500, 1.11)

- 180 dpi, 128 pins, 16 bytes per raster line; tape print areas identical to Ref-P710 (24 / 32 / 50 / 70 / 112 / 128 pins, 2.3.5).
- Job: 100-byte invalidate, `ESC @`; per page `ESC i a 01`, `ESC i z`, `ESC i M`, `ESC i K`, `ESC i d`, `M 02`; raster data; `0C` / `1A` (2.1).
- Command list (3) has no `ESC i A` (cut each) and no `ESC i !` (status notification).
- `ESC i z` n9: `00` first page, `01` other pages (no "last page" value).
- `ESC i K`: bit 3 no chain, bit 4 special tape, bit 7 no buffer clearing; no half cut, no high resolution.
- Margin 14 … 900 dots (2 … 127 mm); with no precut 172 dots (24.3 mm) (2.3.3). Length 31 … 7086 dots (4.4 … 1000 mm), heat-shrink tube 3543; minimum tape output 24.5 mm (2.3.4).
- Status: byte 6 and 7 reserved (`00`), bytes 26–29 "hardware settings"; error 1 bit 4 not used; error 2 only bits 0, 4, 5; status type `04` "Turned off"; notification `01`/`02` cover open/closed.
- Raster transfer is listed as **`g` = `67`** (3, 4 "g"), while Ref-P710, Ref-P900 (4 "G") and Ref-E5 use `G` = `47`. Ref-P900's command list also shows "G 67", but its command details say `47`. The C version and `pt-print` send `47` for all models. The documents do not settle it; `47` stays (Q-101).
- C flags compared: PT-P700 has `P7` (`ESC i a 01`, as the reference); PT-H500 and PT-E500 do not (C sends `1B 69 52 01`, not in the reference, but works on the PT-P710BT, device test R1). None of the three has `IC`, although the reference sends `ESC i z` per page. PT-E500 has no `PC`.

### Ref-P900 (PT-P900/P900W/P950NW/P910BT, 1.02)

- 360 dpi, 560 pins, 70 bytes per raster line (2.3.5, 4 "G"); PT-P900/P900W/P950NW also 360 × 720 dpi (high resolution, laminated tape only, media type `09`).
- Job: **200-byte** invalidate (2.1), `ESC @`; per page `ESC i a 01`, `ESC i !` (PT-P910BT only), `ESC i z`, `ESC i M`, `ESC i A`, `ESC i K`, `ESC i d`, `M 02`.
- `ESC i a`: PT-P900/P900W/P950NW default is ESC/P (`00`), `01` must be sent; PT-P910BT default raster.
- `ESC i z` n1 bit `80` (recover) also enables status notification on PT-P900/P900W/P950NW, not on PT-P910BT; n9: `00` first, `01` other, **`02` last page; a single-page job uses `02`**.
- `ESC i !` default is `01` (do not notify), unlike Ref-P710 where `00` is the default.
- `ESC i K`: bit 0 draft, bit 2 half cut, bit 3 no chain, bit 4 special tape, bit 6 high resolution, bit 7 no buffer clearing (not PT-P910BT).
- Margin at 360 dpi 14 … 1800 dots (1 … 127 mm); with no precut 382 dots (27 mm). Length 57 … 14173 dots (4 … 1000 mm); minimum tape output **27 mm**.
- PackBits: more than 70 bytes compressed → literal run of 71 bytes.
- Status: byte 6 battery level, byte 7 extended error (`10` FLe tape end, `1D` high resolution/draft error, `1E` adapter pull/insert, `21` incompatible media); error bits partly model-specific (table (1), (2)); 36 mm media width `24h`; media types add `04` fabric, `13` FLe, `14` flexible ID, `15` satin; notification `03`/`04` cooling started/finished.
- C flags of PT-P900Wc (`PB P7 IC PC`, `pin_offset −8`) match the reference in raster start, print information, 70-byte lines and print area. The C version sends 100 invalidate bytes and n9 = `00`.

### Ref-E5 (PT-E310BT/E510/E560BT, 1.00)

- 180 dpi, 128 pins, 16 bytes per raster line; PT-E510/E560BT also 180 × 360 dpi (high resolution, laminated tape, media type `09`); PT-E310BT only 180 dpi. Print areas as Ref-P710, plus heat-shrink tube and self-laminating 24 mm (128 pins) (2.3.5).
- Job: **200-byte** invalidate, `ESC @`; per page `ESC i a 01`, `ESC i ! 00`, `ESC i z`, `ESC i M`, `ESC i A`, `ESC i K`, `ESC i p` (concurrent printing on/off), `ESC i L` (print line control, `00 01 01` monochrome), `ESC i C` (color, `01 FF FF FF` black), `ESC i d`, `M 02` (2.1). `ESC i L`, `ESC i C` and `ESC i p` are new; red/black printing is not supported by these models.
- `ESC i a`: only `01` raster (default) and `FF`.
- `ESC i z` n1: only `02`/`04`/`08` defined, `40` and `80` "not used" (Ref-P710's example uses `84`); n9 `00` first, `01` other, **`02` last page; a single-page job uses `02`**.
- `ESC i !` default `01` (do not notify).
- `ESC i A` n = 1 … 255, `00` = no cut.
- Margin 14 … 900 dots (2 … 127 mm, high resolution 28 … 1800); with no precut 175 dots (24.7 mm). Length 34 … 7087 dots (**4.8** … 1000 mm), heat-shrink tube 3543; minimum tape output **24.7 mm**.
- Status: byte 4 model code `7D`/`7E`/`7F`; byte 6 battery level (`20`–`24` without, `30`–`34` with AC adapter, `37` no battery); byte 7 extended error (`21` incompatible media, `27` unsupported USB power source); error 1 bit 4 "printer in use"; error 2 bit 2 communication error, bit 3 buffer full, bit 4 cover open (PT-E510/E560BT only), bit 7 system error; media width of SL 24 mm is `24h`, HS 11.2 `11h`, HS 21.0 `21h` (values as printed in 3.2.3); media types add `04`, `14`, `15`, `16` self-laminating; notification `0B`/`0C` cut wait (PT-E310BT).
- C flags of PT-E310BT/E560BT (`P7 IC DM`): `P7` = `ESC i a 01` and `IC` = `ESC i z` as the reference. The `DM` specifics are explained by the reference:
  - n9 = `02` in `ESC i z` is "last page" (single-page job), not a magic value.
  - The "magic" `1B 69 64 01 00 4D 00` is `ESC i d 01 00` (margin 1 dot, below the documented minimum of 14 dots) followed by `4D 00` (compression mode "none"); that is why the C comment says "n3 must be 0x4D".
  - The chain command `1B 69 4B 00` is `ESC i K` with all bits 0 (chain printing on, half cut off).
  - The C version sends 100 invalidate bytes and no `ESC i !`.

## Differences between the references (summary)

| Topic | Ref-P710 | Ref-P700 | Ref-P900 | Ref-E5 |
|---|---|---|---|---|
| Invalidate bytes | 100 | 100 | 200 | 200 |
| `ESC i !` | PT-P710BT, default `00` | – | PT-P910BT, default `01` | all, default `01` |
| `ESC i z` n9 | 0 / 1 | 0 / 1 | 0 / 1 / 2 (last) | 0 / 1 / 2 (last) |
| `ESC i A` | not PT-P710BT | – | yes | yes |
| Half cut (`ESC i K` bit 2) | not PT-P710BT | – | yes | yes |
| High resolution | 180 × 360 | – | 360 × 720 (not PT-P910BT) | 180 × 360 (not PT-E310BT) |
| Raster transfer | `47` | `67` (sic) | `47` | `47` |
| Minimum tape output | 24.5 mm | 24.5 mm | 27 mm | 24.7 mm |
| Minimum print data | 4.4 mm | 4.4 mm | 4 mm | 4.8 mm |
| Battery level in status | – | – | byte 6 | byte 6 |

## Other findings

- `usb.ids` (hwdata) names `2064` "PT-P700 … RemovableDisk" (consistent with P-Lite mode) and `2065` "PT-P750W P-Touch Label Writer" (appendix A: P-Lite mode); no entries for `2083`, `2086`, `20c7`.
