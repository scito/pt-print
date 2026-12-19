#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Test pattern for the raster line the printer loses at an automatic cut (Q-150).

Writes a PNG for 12 mm tape (76 px): a black band with one-dot white gaps that go down like
stairs, one row of 4 dots per raster line. Below every staircase of 12 lines stands its number
(0-9). Where the printer loses a raster line, the gap of that row is missing or narrower:

    raster line = FIRST + 12 * number + row      (row 0 = top)

This is a throwaway test helper, not part of pt-print. It needs Python 3 and Pillow.

Usage:
    lost_line_pattern.py CAPTION OUT.png             # the pattern
    lost_line_pattern.py CAPTION OUT.png --lose 148  # simulate the loss of line 148
    lost_line_pattern.py CAPTION OUT.png --double 147   # line 147 twice, to compensate the loss
    lost_line_pattern.py "" OUT.png --double 147 --image IN.png   # the same with another image
"""

import argparse
import subprocess

from PIL import Image, ImageDraw, ImageFont

HEIGHT = 76  # print width of 12 mm tape at 180 dpi
TOP = 6  # inside the print area of the reference (70 dots)
ROWS, ROW_HEIGHT = 12, 4
FIRST, STAIRS = 84, 10
LENGTH = FIRST + ROWS * STAIRS + 4


def font(size):
    path = subprocess.run(["fc-match", "-f", "%{file}", "DejaVu Sans:bold"],
                          capture_output=True, text=True, check=True).stdout
    return ImageFont.truetype(path, size)


def pattern(caption):
    image = Image.new("1", (LENGTH, HEIGHT), 1)
    draw = ImageDraw.Draw(image)
    draw.fontmode = "1"
    draw.text((2, 26), caption, font=font(20), fill=0)
    bottom = TOP + ROWS * ROW_HEIGHT
    draw.rectangle((FIRST - 4, TOP, LENGTH - 1, bottom - 1), fill=0)
    for line in range(ROWS * STAIRS):
        x, y = FIRST + line, TOP + line % ROWS * ROW_HEIGHT
        draw.line((x, y, x, y + ROW_HEIGHT - 1), fill=1)
    for number in range(STAIRS):
        draw.text((FIRST + number * ROWS + 1, bottom + 1), str(number), font=font(13), fill=0)
    return image


def lose(image, line):
    """The line falls onto its successor: both are printed at the same place."""
    out = Image.new("1", (image.width - 1, image.height), 1)
    for x in range(image.width):
        to = x if x <= line else x - 1
        for y in range(image.height):
            if image.getpixel((x, y)) == 0:
                out.putpixel((to, y), 0)
    return out


def double(image, line):
    out = Image.new("1", (image.width + 1, image.height), 1)
    out.paste(image.crop((0, 0, line + 1, image.height)), (0, 0))
    out.paste(image.crop((line, 0, image.width, image.height)), (line + 1, 0))
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("caption")
    parser.add_argument("out")
    parser.add_argument("--lose", type=int)
    parser.add_argument("--double", type=int)
    parser.add_argument("--image")
    args = parser.parse_args()
    image = Image.open(args.image).convert("1") if args.image else pattern(args.caption)
    if args.double is not None:
        image = double(image, args.double)
    if args.lose is not None:
        image = lose(image, args.lose)
    image.save(args.out)


if __name__ == "__main__":
    main()
