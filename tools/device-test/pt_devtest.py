#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Device tests for the PT-P710BT (see docs/device-tests.md).

Sends hand-built raster jobs following the Brother reference
("Software Developer's Manual - Raster Command Reference
PT-E550W/P750W/P710BT", version 1.02) to answer the open questions
Q-03, Q-36, Q-37, Q-39, Q-40, Q-111, Q-115, Q-117, Q-118, Q-119, Q-121, Q-227 and Q-255 of the specification.

This is a throwaway test helper, not part of pt-print. It needs Python 3
and Pillow (only for the small text captions).

Usage:
    pt_devtest.py status                    # query and decode the status
    pt_devtest.py list                      # list all test cases
    pt_devtest.py run W1 C2 ...             # print test cases
    pt_devtest.py dump --tape 12 W1 OUTDIR  # write the jobs as .bin files
    pt_devtest.py show --tape 12 J1N J1R    # the control codes, without a printer
    pt_devtest.py --image FILE.png run G3   # an image with 180 x 360 dpi
"""

import argparse
import os
import select
import subprocess
import sys
import time

# Ref. 2.3.5: TZe print area per tape width (status mm -> pins)
REF_AREA = {4: 24, 6: 32, 9: 50, 12: 70, 18: 112, 24: 128}
# C version / spec appendix B: px @ 180 dpi
C_PX = {4: 24, 6: 32, 9: 52, 12: 76, 18: 120, 24: 128}
PINS = 128
LINE_BYTES = 16  # Ref. 4 "G": n = 16 without compression
CAPTION_PX = 20  # caption font: 8 pt at 180 dpi, to save tape

ERRORS = [
    (0, 0x01, "no media"), (0, 0x04, "cutter jam"), (0, 0x08, "weak batteries"),
    (0, 0x40, "high-voltage adapter"), (1, 0x01, "wrong media"),
    (1, 0x10, "cover open"), (1, 0x20, "overheating"),
]
STATUS_TYPES = {0x00: "reply to status request", 0x01: "printing completed",
                0x02: "error", 0x04: "turned off", 0x05: "notification",
                0x06: "phase change"}


# --------------------------------------------------------------------------
# Commands (Ref. 2.1, 4)
# --------------------------------------------------------------------------

def cmd_invalidate():
    return bytes(100)                                   # Ref. 4 "Invalidate"


def cmd_initialize():
    return b"\x1b\x40"                                  # Ref. 4 "ESC @"


def cmd_status_request():
    return b"\x1b\x69\x53"                              # Ref. 4 "ESC i S"


def cmd_raster_mode():
    return b"\x1b\x69\x61\x01"                          # Ref. 4 "ESC i a"


def cmd_auto_status(on=True):
    return b"\x1b\x69\x21" + (b"\x00" if on else b"\x01")  # Ref. 4 "ESC i !"


def cmd_print_info(flags, media_type, width_mm, lines, page):
    # Ref. 4 "ESC i z": n1 flags, n2 type, n3 width, n4 length, n5-n8 lines LE, n9 page, n10 0
    return (b"\x1b\x69\x7a" + bytes([flags, media_type, width_mm, 0])
            + lines.to_bytes(4, "little") + bytes([page, 0]))


def cmd_mode(n):
    return b"\x1b\x69\x4d" + bytes([n])                 # Ref. 4 "ESC i M"


def cmd_cut_each(n):
    return b"\x1b\x69\x41" + bytes([n])                 # Ref. 4 "ESC i A" (not PT-P710BT per ref. 3)


def cmd_advanced(n):
    return b"\x1b\x69\x4b" + bytes([n])                 # Ref. 4 "ESC i K"


def cmd_margin(dots):
    return b"\x1b\x69\x64" + dots.to_bytes(2, "little")  # Ref. 4 "ESC i d"


def cmd_no_compression():
    return b"\x4d\x00"                                  # Ref. 4 "M"


def cmd_tiff_compression():
    return b"\x4d\x02"                                  # Ref. 4 "M": TIFF (PackBits)


def packbits(data):
    """TIFF PackBits (Ref. 4 "M"): repeat count -(n-1), literal count n-1;
    more than 16 bytes of result -> one literal run of 17 bytes."""
    out = bytearray()
    i, n = 0, len(data)
    while i < n:
        j = i
        while j + 1 < n and data[j + 1] == data[i] and j - i < 127:
            j += 1
        if j > i:
            out += bytes([(257 - (j - i + 1)) & 0xFF, data[i]])
            i = j + 1
        else:
            start = i
            while i < n and i - start < 128 and not (i + 1 < n and data[i + 1] == data[i]):
                i += 1
            out += bytes([i - start - 1]) + data[start:i]
    if len(out) > LINE_BYTES:
        out = bytes([LINE_BYTES - 1]) + bytes(data)
    return bytes(out)


def line_bytes(pins):
    """pins: set of pin numbers 0..127 to switch on (Ref. 2.3.5, MSB first, pin 0 in last byte)."""
    buf = bytearray(LINE_BYTES)
    for p in pins:
        if 0 <= p < PINS:
            buf[LINE_BYTES - 1 - p // 8] |= 1 << (p % 8)
    return bytes(buf)


def cmd_raster_line(pins):
    return b"\x47" + LINE_BYTES.to_bytes(2, "little") + line_bytes(pins)  # Ref. 4 "G"


def cmd_raster_line_packbits(pins):
    """Compressed line (Ref. 4 "G", "M"); an empty line as "Z" (Ref. 4 "Z", TIFF mode only)."""
    if not pins:
        return b"\x5a"
    data = packbits(line_bytes(pins))
    return b"\x47" + len(data).to_bytes(2, "little") + data


def cmd_raster_line_literal(pins):
    """One uncompressed PackBits run, never "Z": as pt-print without --compress (E24)."""
    return b"\x47" + (LINE_BYTES + 1).to_bytes(2, "little") + bytes([LINE_BYTES - 1]) + line_bytes(pins)


# --------------------------------------------------------------------------
# Images: a label is a list of columns; each column is a set of pins.
# --------------------------------------------------------------------------

def centered(height):
    """Pins of a block `height` pins high, centered on the head like the C version."""
    start = PINS // 2 - height // 2
    return set(range(start, start + height))


def block(height, length):
    return [centered(height)] * length


def blank(length):
    return [set()] * length


def caption(text, height, along=1):
    """Render `text` into columns `height` pins high (centered on the head);
    along=2 renders it with twice the resolution along the tape (high resolution)."""
    from PIL import Image, ImageDraw, ImageFont
    font_file = subprocess.run(["fc-match", "-f", "%{file}", "DejaVu Sans"],
                               capture_output=True, text=True).stdout
    font = ImageFont.truetype(font_file, CAPTION_PX * along)
    box = font.getbbox(text)
    tall = height * along
    img = Image.new("1", (box[2] - box[0] + 4 * along, tall), 1)
    draw = ImageDraw.Draw(img)
    draw.fontmode = "1"
    draw.text((2 * along - box[0], (tall - (box[3] - box[1])) // 2 - box[1]), text, font=font, fill=0)
    if along != 1:
        img = img.resize((img.width, height), Image.NEAREST)
    start = PINS // 2 - height // 2
    cols = []
    for x in range(img.width):
        # bottom image row = lowest pin (spec FR-PRN-01)
        cols.append({start + (height - 1 - y) for y in range(height) if img.getpixel((x, y)) == 0})
    return cols


# --------------------------------------------------------------------------
# Test cases
# --------------------------------------------------------------------------

class Page:
    def __init__(self, columns, end=0x1A, mode=None):
        self.columns = columns
        self.end = end
        self.mode = mode  # None: the mode of the case


class Case:
    def __init__(self, cid, question, title, expect, build, mode=0x40, adv=0x08,
                 margin=14, flags=0x84, width_override=None, raster_start=None,
                 cut_each=None, compress=False, literal=False):
        self.cid, self.question, self.title, self.expect = cid, question, title, expect
        self.build, self.mode, self.adv, self.margin = build, mode, adv, margin
        self.flags, self.width_override = flags, width_override
        self.raster_start = raster_start  # None: reference "ESC i a 01"
        self.cut_each = cut_each  # None: no "ESC i A"
        self.compress = compress  # True: TIFF PackBits and "Z" for empty lines
        self.literal = literal  # True: 4D 02 with uncompressed runs, as pt-print


def edge_lines(first, last, length):
    return [{first, last}] * length


def build_w1(mm):
    a, c = REF_AREA[mm], C_PX[mm]
    gap = blank(10)
    return [Page(caption(f"W1 {mm}mm", a) + gap
                 + block(a, 30) + gap + block(c, 30) + gap + block(PINS, 30))]


def build_w2(mm):
    a, c = REF_AREA[mm], C_PX[mm]
    ra = sorted(centered(a))
    rc = sorted(centered(c))
    gap = blank(10)
    return [Page(caption(f"W2 {mm}mm", a) + gap
                 + edge_lines(ra[0], ra[-1], 40) + gap
                 + edge_lines(rc[0], rc[-1], 40))]


IMAGE = None  # --image: black and white PNG, one pixel per dot (180 x 360 dpi)


def image_label(text):
    """Caption and the image of --image, centered on the head, one raster line per column."""
    def build(mm):
        from PIL import Image
        if IMAGE is None:
            sys.exit("this case needs --image FILE.png (see docs/device-tests.md)")
        img = Image.open(IMAGE).convert("1")
        if img.height != C_PX[mm]:
            sys.exit(f"{IMAGE} is {img.height} px high, {mm} mm tape needs {C_PX[mm]} px")
        start = PINS // 2 - img.height // 2
        columns = [{start + img.height - 1 - y for y in range(img.height)
                    if img.getpixel((x, y)) == 0} for x in range(img.width)]
        return [Page(caption(text, REF_AREA[mm], 2) + blank(20) + columns)]
    return build


def text_label(text):
    return lambda mm: [Page(caption(text, REF_AREA[mm]) + blank(10))]


def block_label(text, length=150):
    return lambda mm: [Page(caption(text, REF_AREA[mm]) + blank(10) + block(REF_AREA[mm], length))]


def ruler(text, along=1):
    """Caption and a block of 18.3 mm (130 dots), longer than the minimum of 24.5 mm with its
    margins: the margins can be measured before the caption and after the block."""
    def build(mm):
        a = REF_AREA[mm]
        return caption(text, a, along) + blank(10 * along) + block(a, 130 * along)
    return build


def job_case(cid, title, expect, columns, mode, adv, margin, ends=(0x1A,)):
    """A case of Q-255: only the control codes and the end differ, the raster lines are always
    sent as pt-print does."""
    return Case(cid, "Q-255", title, expect,
                lambda mm: [Page(columns(mm), end=end) for end in ends],
                mode=mode, adv=adv, margin=margin, literal=True)


def two_pages(text):
    return lambda mm: [Page(caption(text + " page 1", REF_AREA[mm]), end=0x0C),
                       Page(caption(text + " page 2", REF_AREA[mm]), end=0x1A)]


def four_pages(text, modes=(None, None, None, None)):
    """Four pages in one job (0C, 0C, 0C, 1A), optionally with an own ESC i M per page."""
    ends = (0x0C, 0x0C, 0x0C, 0x1A)
    return lambda mm: [Page(caption(f"{text} {i + 1}/4", REF_AREA[mm]), end=e, mode=m)
                       for i, (e, m) in enumerate(zip(ends, modes))]


def speed_label(text):
    """About 56 mm: caption, 200 white lines, a 100-line block with hairlines, caption."""
    def build(mm):
        a = REF_AREA[mm]
        stripes = [set(p for p in centered(a) if p % 8 == 0)] * 50
        return [Page(caption(text, a) + blank(200) + block(a, 50) + stripes + caption(text, a))]
    return build


def hires_label(text, along):
    """Caption, a 100-dot (14.1 mm at 180 dpi) block and 20 hairlines, `along` times
    the resolution along the tape, so that the label keeps its length."""
    def build(mm):
        a = REF_AREA[mm]
        lines = []
        for _ in range(20):
            lines += [centered(a)] + blank(2 * along - 1)
        return [Page(caption(text, a, along) + blank(10 * along) + block(a, 100 * along)
                     + blank(10 * along) + lines)]
    return build


def wrong_width(mm):
    return 24 if mm != 24 else 12


CASES = [
    # Q-03 / E13: print area
    Case("W1", "Q-03", "Blocks: reference area, C width, all 128 pins",
         "Block R fills the tape up to a small white rim. If C and 128 look as high as R, "
         "the extra pins are lost; if they are higher or smear onto the edge, C prints into the margin.",
         build_w1),
    Case("W2", "Q-03", "Hairlines at the outer pins of the reference area and the C width",
         "Both lines of the first pair are visible. For the second pair: visible = C pins print, "
         "missing = cut off.",
         build_w2),
    # E17: raster start of the C version
    Case("R1", "E17", "Raster start 1B 69 52 01 (C version) instead of 1B 69 61 01",
         "Prints normally like C2 (caption readable, cut after the label)?",
         text_label("R1 1B6952"), raster_start=b"\x1b\x69\x52\x01"),
    # Q-36 / E19, E20: cut and chain
    Case("C0", "Q-36", "No ESC i M at all (like C without --precut), no chain (K 08), end 1A",
         "Does the printer cut? (printer default for auto cut)",
         text_label("C0 noM K08 1A"), mode=None),
    Case("C1", "Q-36", "Auto cut OFF (ESC i M 00), no chain (K 08), end 1A",
         "Does the printer cut? (C without --precut never sets bit 6)",
         text_label("C1 M00 K08 1A"), mode=0x00),
    Case("C2", "Q-36", "Auto cut ON (M 40), no chain (K 08), end 1A",
         "Label is fed and cut (reference behaviour).",
         text_label("C2 M40 K08 1A")),
    Case("C3", "Q-36", "Auto cut ON (M 40), chain (K 00), end 1A; run C2 right after",
         "C3 stays in the printer (no feed/cut); it comes out together with C2.",
         text_label("C3 M40 K00 1A"), adv=0x00),
    Case("C4", "Q-36", "Two pages in one job: 0C after page 1, 1A after page 2",
         "Is there a cut between the pages? Does the printer report 'printing completed' twice?",
         two_pages("C4")),
    Case("C5", "Q-36", "Single page ending with 0C only (C with --chain); run C2 right after",
         "What happens: is the label printed, fed, cut, or does the printer wait?",
         lambda mm: [Page(caption("C5 M40 K08 0C", REF_AREA[mm]), end=0x0C)]),
    # Q-118 (2) / E22, Q-55: the bytes of pt-print --chain; which status messages follow 0C?
    Case("C6", "Q-118", "As pt-print --chain: no ESC i M, no ESC i K, no ESC i d, end 0C; run 'C6 C6 C2'",
         "Does 'printing completed' arrive, after how long, and does the phase change back to "
         "'receiving' follow (late status, status before the next case)?",
         lambda mm: [Page(caption("C6 chain 0C", REF_AREA[mm]), end=0x0C)],
         mode=None, adv=None, margin=None),
    # Q-37 / E18: print information flags
    Case("Z1", "Q-37", "ESC i z flags 84 (width + recover), correct width",
         "Prints normally.", text_label("Z1 flags 84"), flags=0x84),
    Case("Z2", "Q-37", "ESC i z flags 86 (type + width + recover), correct type and width",
         "Prints normally.", text_label("Z2 flags 86"), flags=0x86),
    Case("Z3", "Q-37", "ESC i z flags 86 with a WRONG width",
         "Printer reports error 'wrong media' and prints nothing (protection works).",
         text_label("Z3 wrong width"), flags=0x86, width_override=wrong_width),
    Case("Z4", "Q-37", "ESC i z flags 80 (recover only) with a WRONG width",
         "Prints normally (no check without PI_WIDTH).",
         text_label("Z4 flags 80 wrong"), flags=0x80, width_override=wrong_width),
    # Q-39 / E25: margin
    Case("M1", "Q-39", "No ESC i d (like C), 150-dot block",
         "Measure: tape before the caption, block length (21.2 mm), tape after the block.",
         block_label("M1 none"), margin=None),
    Case("M2", "Q-39", "ESC i d 14 (2 mm, reference minimum)", "Measure as M1.",
         block_label("M2 d14"), margin=14),
    Case("M3", "Q-39", "ESC i d 0 (label maker, below minimum)", "Measure as M1; error?",
         block_label("M3 d0"), margin=0),
    Case("M4", "Q-39", "ESC i d 60 (8.5 mm)", "Measure as M1; margin clearly larger?",
         block_label("M4 d60"), margin=60),
    # Q-40 / E26: minimum length
    Case("L1", "Q-40", "10 raster lines (below the minimum of 31)",
         "Error status or printed? Tape length?",
         lambda mm: [Page(block(REF_AREA[mm], 10))]),
    Case("L2", "Q-40", "31 raster lines (minimum)", "Printed, tape about 24.5 mm.",
         lambda mm: [Page(block(REF_AREA[mm], 31))]),
    Case("L3", "Q-40", "1 empty raster line (C --cut)", "Error status or fed and cut?",
         lambda mm: [Page(blank(1))]),
    Case("L5", "Q-40", "31-line block at the start, padded with white to 174 lines (24.5 mm)",
         "One clean 4.4 mm bar at the start?",
         lambda mm: [Page(block(REF_AREA[mm], 31) + blank(143))]),
    Case("L6", "Q-40", "40 white lines, 31-line block, padded with white to 174 lines",
         "One clean 4.4 mm bar about 5.6 mm after the start?",
         lambda mm: [Page(blank(40) + block(REF_AREA[mm], 31) + blank(103))]),
    Case("L4", "Q-40", "31 empty raster lines (proposed --cut)", "Fed and cut, no error.",
         lambda mm: [Page(blank(31))]),
    # Q-115: cut every n labels (ESC i A), not supported on the PT-P710BT according to ref. 3
    Case("A1", "Q-115", "Four pages, auto cut on (M 40) and ESC i A 02 in every page",
         "Supported: two strips of two labels each (cut after pages 2 and 4). "
         "Ignored: four separately cut labels. Or an error status?",
         four_pages("A1 A02"), cut_each=2),
    Case("A2", "Q-115", "Four pages without ESC i A, auto cut per page: M 00, 40, 00, 40",
         "Fallback for --cut-every: two strips of two labels each (cut after pages 2 and 4)? "
         "Or does the printer use only the mode of the first page?",
         four_pages("A2 M00/40", modes=(0x00, 0x40, 0x00, 0x40))),
    # Q-121: one job per strip, pages without ESC i M (as device test U4); run "A3 A3"
    Case("A3", "Q-121", "Two pages without ESC i M (0C, 1A); run twice for two strips",
         "Each run: one strip of two labels, not cut between them, cut at the end. "
         "Blank pieces or extra feed between the two runs?",
         two_pages("A3 noM"), mode=None),
    # Q-111: high resolution (ESC i K bit 6, ref. 2.3.1: 180 x 360 dpi)
    Case("H1", "Q-111", "Normal resolution: caption, 100-dot block (14.1 mm), 20 hairlines",
         "Measure: block length, margin before the caption and after the hairlines.",
         hires_label("H1 normal", 1)),
    Case("H2", "Q-111", "High resolution (ESC i K 48): the same label with twice the raster lines",
         "Block as long as in H1 (14.1 mm) = 360 dpi along the tape; caption and hairlines finer? "
         "Margins (ESC i d 14) as in H1 (2 mm) or half (1 mm)? Error status?",
         hires_label("H2 hires", 2), adv=0x48),
    # Q-227: gray tones of images, every dot of the high resolution
    Case("G3", "Q-227", "High resolution (ESC i K 48): the image of --image, 180 x 360 dpi",
         "As long as G1 and G2; are the tones darker, is the image sharper?",
         image_label("G3"), adv=0x48, margin=28),
    # Q-117: mirror printing (ESC i M bit 7); not needed since Q-117 chose (a)
    Case("X1", "Q-117", "Auto cut and mirror printing (ESC i M C0)",
         "Caption mirrored (readable from the back of the tape or in a mirror), cut as C2? "
         "Margins and length as C2?",
         text_label("X1 mirror M C0"), mode=0xC0),
    # Q-119: TIFF PackBits compression
    Case("P1", "Q-119", "Speed label without compression (4D 00, as today)",
         "Note the bytes sent and the time until 'printing completed'.",
         speed_label("P1 none")),
    Case("P2", "Q-119", "Same label with TIFF PackBits (4D 02) and Z for empty lines",
         "Looks exactly like P1 (stripes, block, captions)? Fewer bytes; "
         "time until 'printing completed' compared with P1? When does the feed start?",
         speed_label("P2 PackBits"), compress=True),
    # Q-255: control codes of pt-print (N = now) against the reference (R), and the reference
    # without ESC i M (H), which keeps the result of today. Order and evaluation:
    # docs/device-tests.md, "J".
    job_case("J1N", "Now, one label: no ESC i M, K, d; end 1A",
             "One piece: about 22 mm blank tape, then the label, cut at its end.",
             ruler("J1N"), None, None, None),
    job_case("J1H", "One label: no ESC i M, but K 08, d 14; end 1A",
             "The same as J1N?", ruler("J1H"), None, 0x08, 14),
    job_case("J1R", "Reference, auto cut on: M 40, K 08, d 14; end 1A",
             "Blank piece cut off, then the label, cut at its end.",
             ruler("J1R"), 0x40, 0x08, 14),
    job_case("J1M", "Reference, auto cut off: M 00, K 08, d 14; end 1A",
             "Not cut at all? Is the label fed out far enough to cut it by hand?",
             ruler("J1M"), 0x00, 0x08, 14),
    job_case("J2N", "Now, --auto-cut: M 40, no ESC i K, d; end 1A",
             "The same as J1R?", ruler("J2N"), 0x40, None, None),
    job_case("J3N", "Now, --chain: no ESC i M, K, d; end 0C",
             "Stays in the printer; run 'J3N J3N J5N': one strip of two labels.",
             ruler("J3N"), None, None, None, (0x0C,)),
    job_case("J3H", "Chain without ESC i M: K 00, d 14; end 1A",
             "Run 'J3H J3H J5N': one strip as J3N, or cut between the labels?",
             ruler("J3H"), None, 0x00, 14),
    job_case("J3R", "Reference, chain, auto cut off: M 00, K 00, d 14; end 1A",
             "Run 'J3R J3R J5R': one strip as J3N, or cut between the labels?",
             ruler("J3R"), 0x00, 0x00, 14),
    job_case("J4N", "Now, --chain --auto-cut: M 40, no ESC i K, d; end 0C",
             "Run 'J4N J4N J2N': three labels, cut from each other.",
             ruler("J4N"), 0x40, None, None, (0x0C,)),
    job_case("J4R", "Reference, chain, auto cut on: M 40, K 00, d 14; end 1A",
             "Run 'J4R J4R J1R': three labels, cut from each other, as J4N?",
             ruler("J4R"), 0x40, 0x00, 14),
    job_case("J5N", "Now, -C alone: 1 white raster line, no ESC i M, K, d; end 1A",
             "Feeds and cuts what is in the printer.",
             lambda mm: blank(1), None, None, None),
    job_case("J5R", "Reference, -C alone: 31 white raster lines, M 40, K 08, d 14; end 1A",
             "As J5N, or an additional blank piece?",
             lambda mm: blank(31), 0x40, 0x08, 14),
    job_case("J6S", "Leaves settings behind: M 00, K 00, d 60; end 1A; run 'J6S J1N'",
             "Is J1N as always (about 3 mm before the text, fed out, cut at its end)? "
             "Then ESC @ resets the settings. Margins of 8.5 mm, no feed or no cut: they stay.",
             ruler("J6S"), 0x00, 0x00, 60),
    job_case("J7N", "Now, --high-resolution --auto-cut: M 40, K 48, no ESC i d; end 1A",
             "Margins of about 1 mm (device test S4: about 2 mm before the text).",
             ruler("J7N", 2), 0x40, 0x48, None),
    job_case("J7R", "Reference, high resolution: M 40, K 48, d 28; end 1A",
             "Margins of about 2 mm, label about 2 mm longer than J7N.",
             ruler("J7R", 2), 0x40, 0x48, 28),
    job_case("J8N", "Now, --chain --auto-cut --copies 2: M 40; ends 0C, 0C",
             "Run 'J8N J2N': three labels, cut from each other.",
             ruler("J8N"), 0x40, None, None, (0x0C, 0x0C)),
    job_case("J8R", "Reference, chain, two copies: M 40, K 00, d 14; ends 0C, 1A",
             "Run 'J8R J1R': three labels, cut from each other, as J8N?",
             ruler("J8R"), 0x40, 0x00, 14, (0x0C, 0x1A)),
]
CASE_BY_ID = {c.cid: c for c in CASES}


def build_job(case, mm, media_type):
    pages = case.build(mm)
    width = case.width_override(mm) if case.width_override else mm
    job = bytearray(cmd_invalidate() + cmd_initialize())
    for i, page in enumerate(pages):
        job += case.raster_start if case.raster_start else cmd_raster_mode()
        job += cmd_auto_status(True)
        job += cmd_print_info(case.flags, media_type, width, len(page.columns), 0 if i == 0 else 1)
        mode = page.mode if page.mode is not None else case.mode
        if mode is not None:
            job += cmd_mode(mode)
        if case.cut_each is not None:
            job += cmd_cut_each(case.cut_each)
        if case.adv is not None:
            job += cmd_advanced(case.adv)
        if case.margin is not None:
            job += cmd_margin(case.margin)
        job += cmd_tiff_compression() if case.compress or case.literal else cmd_no_compression()
        line = (cmd_raster_line_packbits if case.compress
                else cmd_raster_line_literal if case.literal else cmd_raster_line)
        for col in page.columns:
            job += line(col)
        job += bytes([page.end])
    return bytes(job), len(pages)


# Bytes after "ESC i x"
PARAMETERS = {"a": 1, "R": 1, "!": 1, "z": 10, "M": 1, "A": 1, "K": 1, "d": 2}


def show_job(job):
    """The commands of a job in the notation of crates/pt-print/tests/print_jobs.rs: "@" for
    invalidate and initialize, "M:40" for ESC i M 40, "×3" for three raster lines."""
    parts, pos, lines = [], 0, 0
    while pos < len(job):
        if job[pos] in (0x47, 0x5A):
            pos += 1 if job[pos] == 0x5A else 3 + int.from_bytes(job[pos + 1:pos + 3], "little")
            lines += 1
            continue
        if lines:
            parts.append(f"×{lines}")
            lines = 0
        if job[pos] == 0x00:
            pos += len(cmd_invalidate() + cmd_initialize())
            parts.append("@")
        elif job[pos] == 0x1B:
            name = chr(job[pos + 2])
            end = pos + 3 + PARAMETERS[name]
            parts.append(f"{name}:{job[pos + 3:end].hex().upper()}")
            pos = end
        elif job[pos] == 0x4D:
            parts.append(job[pos:pos + 2].hex().upper())
            pos += 2
        else:  # 0C or 1A
            parts.append(f"{job[pos]:02X}")
            pos += 1
    return " ".join(parts)


# --------------------------------------------------------------------------
# Device I/O
# --------------------------------------------------------------------------

def open_device(path):
    try:
        return os.open(path, os.O_RDWR | os.O_NONBLOCK)
    except PermissionError:
        sys.exit(f"no permission for {path}; see docs/device-tests.md (setfacl)")
    except FileNotFoundError:
        sys.exit(f"{path} not found; is the printer switched on and connected via USB?")


def write_all(fd, data):
    view = memoryview(data)
    while view:
        try:
            n = os.write(fd, view)
            view = view[n:]
        except BlockingIOError:
            select.select([], [fd], [], 1.0)


def read_status(fd, timeout):
    buf = bytearray()
    deadline = time.monotonic() + timeout
    while len(buf) < 32:
        left = deadline - time.monotonic()
        if left <= 0:
            return None
        ready, _, _ = select.select([fd], [], [], min(left, 0.1))
        if ready:
            try:
                chunk = os.read(fd, 32 - len(buf))
            except BlockingIOError:
                chunk = b""
            buf += chunk
        if not buf:
            time.sleep(0.05)
    return bytes(buf)


def decode(st):
    if len(st) != 32 or st[0] != 0x80 or st[1] != 0x20:
        return f"invalid status: {st.hex(' ')}"
    err = [t for (b, bit, t) in ERRORS if st[8 + b] & bit]
    stype = STATUS_TYPES.get(st[18], f"unknown 0x{st[18]:02x}")
    parts = [f"type={stype}", f"width={st[10]}mm", f"media=0x{st[11]:02x}",
             f"phase={st[19]:02x}/{st[20]:02x}{st[21]:02x}"]
    if st[22]:
        parts.append(f"notification=0x{st[22]:02x}")
    if err or st[8] or st[9]:
        parts.append(f"errors=0x{st[9]:02x}{st[8]:02x} {err}")
    return ", ".join(parts)


def query_status(fd):
    # Drain notifications left over from the previous job (e.g. the phase change
    # back to "receiving" that follows "printing completed").
    while (left := read_status(fd, 0.5)) is not None:
        print(f"  (late status: {decode(left)})")
    write_all(fd, cmd_invalidate() + cmd_initialize() + cmd_status_request())
    deadline = time.monotonic() + 2.0
    while True:
        st = read_status(fd, max(0.1, deadline - time.monotonic()))
        if st is None:
            sys.exit("no status reply within 2 s")
        if len(st) == 32 and st[18] in (0x00, 0x02):  # reply, or error state
            return st
        print(f"  (skipped status: {decode(st)})")


def run_case(fd, case):
    st = query_status(fd)
    print(f"  status before: {decode(st)}")
    if st[8] or st[9]:
        print("  printer reports an error; fix it first (see docs/device-tests.md)")
        return
    mm, media = st[10], st[11]
    if mm not in REF_AREA:
        print(f"  tape width {mm} mm not supported by this test")
        return
    job, pages = build_job(case, mm, media)
    print(f"  sending {len(job)} bytes, {pages} page(s)")
    started = time.monotonic()
    write_all(fd, job)
    print(f"  sent after {time.monotonic() - started:.2f} s")
    done = 0
    while done < pages:
        st = read_status(fd, 15.0)
        if st is None:
            print("  no further status within 15 s")
            break
        print(f"  status after {time.monotonic() - started:.2f} s: {decode(st)}")
        if st[18] == 0x01:
            done += 1
        elif st[18] in (0x02, 0x04):
            break


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--device", default="/dev/usb/lp0")
    ap.add_argument("--image", help="black and white PNG for G3, one pixel per dot")
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("status")
    sub.add_parser("list")
    r = sub.add_parser("run")
    r.add_argument("cases", nargs="+")
    d = sub.add_parser("dump")
    d.add_argument("--tape", type=int, required=True, choices=sorted(REF_AREA))
    d.add_argument("--media", type=lambda v: int(v, 16), default=0x01)
    d.add_argument("cases", nargs="+")
    d.add_argument("outdir")
    s = sub.add_parser("show")
    s.add_argument("--tape", type=int, required=True, choices=sorted(REF_AREA))
    s.add_argument("--media", type=lambda v: int(v, 16), default=0x01)
    s.add_argument("cases", nargs="+")
    args = ap.parse_args()
    global IMAGE
    IMAGE = args.image

    if args.cmd == "list":
        for c in CASES:
            print(f"{c.cid}  {c.question}  {c.title}\n      expect: {c.expect}")
        return
    unknown = [c for c in getattr(args, "cases", []) if c.upper() not in CASE_BY_ID]
    if unknown:
        sys.exit(f"unknown case(s): {' '.join(unknown)} (see 'list')")
    if args.cmd in ("dump", "show"):
        for cid in map(str.upper, args.cases):
            job, _ = build_job(CASE_BY_ID[cid], args.tape, args.media)
            if args.cmd == "show":
                print(f"{cid}  {show_job(job)}")
                continue
            os.makedirs(args.outdir, exist_ok=True)
            with open(os.path.join(args.outdir, f"{cid}-{args.tape}mm.bin"), "wb") as f:
                f.write(job)
        return
    fd = open_device(args.device)
    try:
        if args.cmd == "status":
            print(decode(query_status(fd)))
            return
        for cid in args.cases:
            case = CASE_BY_ID[cid.upper()]
            print(f"{case.cid} ({case.question}): {case.title}")
            print(f"  expect: {case.expect}")
            run_case(fd, case)
            time.sleep(1.0)
    finally:
        os.close(fd)


if __name__ == "__main__":
    main()
