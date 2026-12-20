#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Draws packaging/windows/pt-print.ico (NFR-PLT-02, ADR 0015): a long, curved label tape with
"pt-print" in Roboto Bold (tests/fonts) along the curve and a cut mark. Up to 32 px, where
"pt-print" is not readable, the tape is wider and shows "pt".

Needs Pillow. Run from anywhere: python3 packaging/windows/make_icon.py
"""

import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SIZE = 256
SIZES = [16, 24, 32, 48, 64, 128, 256]
SMALL = 32  # up to this size: short text, wider tape

TAPE = (255, 255, 255, 255)
INK = (0, 0, 0, 255)


class Curve:
    """Centre line of the tape, an S-shaped wave rising to the right, by arc length."""

    STEPS = 2000

    def __init__(self, x0: float, x1: float, wave: float, rise: float):
        self.points = []
        for i in range(self.STEPS + 1):
            t = i / self.STEPS
            y = SIZE / 2 + rise * (0.5 - t) + wave * math.sin(2 * math.pi * t)
            self.points.append((x0 + (x1 - x0) * t, y))
        self.lengths = [0.0]
        for a, b in zip(self.points, self.points[1:]):
            self.lengths.append(self.lengths[-1] + math.dist(a, b))
        self.length = self.lengths[-1]

    def at(self, s: float) -> tuple[float, float, float]:
        """Point and direction (radians) at arc length `s`."""
        i = next((i for i, v in enumerate(self.lengths) if v >= s), self.STEPS)
        i = min(max(i, 1), self.STEPS)
        (ax, ay), (bx, by) = self.points[i - 1], self.points[i]
        return bx, by, math.atan2(by - ay, bx - ax)

    def offset(self, s: float, across: float) -> tuple[float, float]:
        """Point at arc length `s`, `across` px below the centre line."""
        x, y, angle = self.at(s)
        return x - across * math.sin(angle), y + across * math.cos(angle)


def draw(size: int) -> Image.Image:
    """The icon at `size` px, drawn larger and scaled down for smooth edges."""
    small = size <= SMALL
    text = "pt" if small else "pt-print"
    half = 74 if small else 39  # half the tape width
    font_size = 150 if small else 53
    border = 14 if small else 6
    curve = Curve(12, 244, 14, 24) if small else Curve(18, 238, 25, 60)

    scale = 4 * max(1, 256 // size) * size / SIZE
    big = round(SIZE * scale)
    image = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    d = ImageDraw.Draw(image)

    def band(start: float, end: float, width: float, fill) -> None:
        steps = [start + (end - start) * i / 200 for i in range(201)]
        outline = [curve.offset(s, -width) for s in steps]
        outline += [curve.offset(s, width) for s in reversed(steps)]
        d.polygon([(x * scale, y * scale) for x, y in outline], fill=fill)

    band(0, curve.length, half, INK)
    band(border, curve.length - border, half - border, TAPE)

    # cut mark: dashed line across the tape near its end
    text_end = curve.length
    if not small:
        cut = curve.length - 22
        text_end = cut
        dash = 2 * (half - border) / 9
        for i in range(1, 9, 2):
            top = -(half - border) + i * dash
            d.line([tuple(v * scale for v in curve.offset(cut, y)) for y in (top, top + dash)],
                   fill=INK, width=round(4 * scale))

    # the text: every glyph turned to the direction of the curve at its centre
    font = ImageFont.truetype(str(ROOT / "tests/fonts/Roboto-Bold.ttf"), round(font_size * scale))
    start = (text_end - font.getlength(text) / scale) / 2
    x_height = -font.getbbox("x", anchor="ls")[1]
    cell = round(3 * font_size * scale)
    for i, char in enumerate(text):
        before = font.getlength(text[:i + 1]) - font.getlength(char)
        centre = start + (before + font.getlength(char) / 2) / scale
        x, y, angle = curve.at(centre)
        glyph = Image.new("L", (cell, cell), 0)
        ImageDraw.Draw(glyph).text((cell / 2, cell / 2 + x_height / 2), char, font=font,
                                   fill=255, anchor="ms")
        glyph = glyph.rotate(-math.degrees(angle), Image.BICUBIC)
        corner = (round(x * scale - cell / 2), round(y * scale - cell / 2))
        image.paste(INK, (*corner, corner[0] + cell, corner[1] + cell), glyph)

    return image.resize((size, size), Image.LANCZOS)


def main() -> None:
    images = [draw(size) for size in SIZES]
    images[-1].save(HERE / "pt-print.ico", sizes=[(s, s) for s in SIZES],
                    append_images=images[:-1])


if __name__ == "__main__":
    main()
