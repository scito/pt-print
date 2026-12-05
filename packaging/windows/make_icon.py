#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Draws packaging/windows/pt-print.ico (NFR-PLT-02, ADR 0015): a printer body with a label
tape coming out of it, "pt" in Roboto Bold (tests/fonts) on the tape and a cut mark.

Needs Pillow. Run from anywhere: python3 packaging/windows/make_icon.py
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SIZE = 256
SIZES = [16, 24, 32, 48, 64, 128, 256]

BODY = (44, 62, 80, 255)  # printer body
SLOT = (20, 28, 36, 255)  # tape exit
TAPE = (255, 255, 255, 255)
INK = (0, 0, 0, 255)


def draw(size: int) -> Image.Image:
    """The icon at `size` px, drawn at 4x and scaled down for smooth edges."""
    scale = 4 * size / SIZE
    big = int(SIZE * scale)
    image = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    d = ImageDraw.Draw(image)

    def box(x0, y0, x1, y1):
        return [round(v * scale) for v in (x0, y0, x1, y1)]

    # printer body (left) and tape exit slot
    d.rounded_rectangle(box(8, 40, 150, 216), radius=round(28 * scale), fill=BODY)
    d.rectangle(box(132, 92, 150, 164), fill=SLOT)
    # tape from the slot to the right edge
    d.rounded_rectangle(box(126, 96, 250, 160), radius=round(8 * scale), fill=TAPE,
                        outline=INK, width=max(1, round(4 * scale)))
    # "pt" on the tape (Roboto Bold, embedded in pt-print as well)
    font = ImageFont.truetype(str(ROOT / "tests/fonts/Roboto-Bold.ttf"), round(64 * scale))
    d.text((round(188 * scale), round(126 * scale)), "pt", font=font, fill=INK, anchor="mm")
    # cut mark: dashed line across the tape near its end
    for y in range(100, 158, 12):
        d.rectangle(box(232, y, 236, y + 6), fill=INK)

    return image.resize((size, size), Image.LANCZOS)


def main() -> None:
    images = [draw(size) for size in SIZES]
    images[-1].save(HERE / "pt-print.ico", sizes=[(s, s) for s in SIZES],
                    append_images=images[:-1])


if __name__ == "__main__":
    main()
