#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Compares methods to print the gray tones of images (FR-EXT-11, Q-227 (1), (3)).

Writes into OUTDIR, without printing anything:

    dots/<image>-<mm>mm-<method>.png   1-bit image, one pixel per dot (180 x 180 dpi)
    dots/<image>-<mm>mm-<method>-H-{full,pairs}.png   the same for --high-resolution (180 x 360)
    compare-<image>-<mm>mm.png         all methods, enlarged; right: with a simulated dot gain
    brightness-<image>-<mm>mm.png      --image-threshold as a shift of the brightness
    highres-<image>-<mm>mm.png         --high-resolution: every dot, or pairs of dots
    label-<mm>mm.png                   test label of the first image: Floyd-Steinberg (F), Atkinson (A)
    label-<mm>mm-H.png                 the same with 360 dpi along the tape (docs/device-tests.md, G3)
    tones.tsv                          printed area in percent per gray value and method

The dot gain is an ASSUMPTION (round dots with GAIN times the diameter of the dot pitch), not a
measurement: only a print shows the real one.

This is a throwaway test helper, not part of pt-print. It needs Python 3, Pillow and NumPy.

Usage:
    dither_prototype.py OUTDIR [IMAGE.png ...]
"""

import argparse
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

HEIGHTS = {12: 76, 24: 128}  # print width in dots at 180 dpi
GAIN = 1.4  # diameter of a printed dot in dot pitches; 1.0 leaves gaps, 1.41 covers the square
SUB = 8  # subpixels per dot of the simulation
FONT = Path(__file__).resolve().parents[2] / "tests/fonts/Roboto-Regular.ttf"


def luminance(image):
    """Luminance on white as in FR-IMG-04 (without the 7-bit alpha of libgd)."""
    image = image.convert("RGBA")
    white = Image.new("RGBA", image.size, "white")
    rgb = np.asarray(Image.alpha_composite(white, image).convert("RGB")).astype(int)
    return (299 * rgb[..., 0] + 587 * rgb[..., 1] + 114 * rgb[..., 2]) // 1000


def threshold(gray):
    return gray < 128


def diffuse(gray, weights, divisor, clamp):
    """Error diffusion from left to right; `clamp` as `imageops::dither` of the crate `image`."""
    height, width = gray.shape
    work = [[int(v) for v in row] for row in gray]
    black = np.zeros(gray.shape, bool)
    for y in range(height):
        for x in range(width):
            old = work[y][x]
            black[y, x] = old < 128
            error = old if old < 128 else old - 255
            for dx, dy, weight in weights:
                if 0 <= x + dx < width and y + dy < height:
                    # integer division towards zero, as in Rust
                    part = int(error * weight / divisor)
                    value = work[y + dy][x + dx] + part
                    work[y + dy][x + dx] = min(255, max(0, value)) if clamp else value
    return black


def floyd_steinberg(gray):
    return diffuse(gray, [(1, 0, 7), (-1, 1, 3), (0, 1, 5), (1, 1, 1)], 16, True)


def atkinson(gray):
    near = [(1, 0), (2, 0), (-1, 1), (0, 1), (1, 1), (0, 2)]
    return diffuse(gray, [(dx, dy, 1) for dx, dy in near], 8, False)


def ordered(gray, matrix):
    size = len(matrix)
    limits = (np.array(matrix) + 0.5) * 255 / size**2
    height, width = gray.shape
    return gray < np.tile(limits, (height // size + 1, width // size + 1))[:height, :width]


def bayer(gray):
    matrix = np.array([[0]])
    for _ in range(3):
        matrix = np.block([[4 * matrix, 4 * matrix + 2], [4 * matrix + 3, 4 * matrix + 1]])
    return ordered(gray, matrix)


def halftone(gray):
    """Ordered with one dot per 4 x 4 cell that grows from its center (clustered), 17 tones."""
    return ordered(gray, [[12, 5, 6, 13], [4, 0, 1, 7], [11, 3, 2, 8], [15, 10, 9, 14]])


METHODS = {
    "threshold": (threshold, "Threshold 50 % (today)"),
    "floyd-steinberg": (floyd_steinberg, "Floyd-Steinberg (as crate image)"),
    "atkinson": (atkinson, "Atkinson"),
    "bayer": (bayer, "Bayer 8 x 8"),
    "halftone": (halftone, "Halftone 4 x 4 (clustered)"),
}


def ramp(height):
    """Above a smooth ramp from black to white, below 11 steps of 10 %."""
    width = 3 * height
    x = np.arange(width)
    smooth = np.tile(x * 255 // (width - 1), (height // 2, 1))
    steps = np.tile((x * 11 // width) * 255 // 10, (height - height // 2, 1))
    return np.vstack([smooth, steps])


def scaled(image, height, stretch=1):
    width = max(1, round(image.width * height / image.height))
    return luminance(image.convert("RGBA").resize((width * stretch, height), Image.LANCZOS))


def shift(gray, percent):
    """--image-threshold with --dither: larger is darker, 50 changes nothing."""
    return np.clip(gray + (50 - percent) * 255 // 100, 0, 255)


def printed(black, stretch=1):
    """Coverage 0-1 in SUB subpixels per dot across the tape, with round dots of GAIN."""
    # with --high-resolution the pitch along the label is half as long, the dot stays as large
    sub_x = SUB // stretch
    height, width = black.shape
    radius = GAIN * SUB / 2
    reach = int(radius) + SUB
    canvas = np.zeros((height * SUB + 2 * reach, width * sub_x + 2 * reach), bool)
    yy, xx = np.mgrid[0 : 2 * reach, 0 : 2 * reach]
    # center of the dot at the center of its cell
    stamp = (yy + 0.5 - reach) ** 2 + (xx + 0.5 - reach) ** 2 <= radius**2
    for y, x in zip(*np.nonzero(black)):
        top = y * SUB + SUB // 2
        left = x * sub_x + sub_x // 2
        canvas[top : top + 2 * reach, left : left + 2 * reach] |= stamp
    return canvas[reach:-reach, reach:-reach]


def enlarge(black, scale, stretch=1):
    image = Image.fromarray(np.where(black, 0, 255).astype(np.uint8))
    size = (black.shape[1] * scale // stretch, black.shape[0] * scale)
    return image.resize(size, Image.NEAREST)


def simulated(black, scale, stretch=1):
    image = Image.fromarray(np.where(printed(black, stretch), 0, 255).astype(np.uint8))
    size = (black.shape[1] * scale // stretch, black.shape[0] * scale)
    return image.resize(size, Image.BOX)


def sheet(file, rows, columns):
    """`rows`: (caption, images); `columns`: headings."""
    font = ImageFont.truetype(str(FONT), 22)
    gap, line = 24, 32
    widths = [max(row[1][i].width for row in rows) for i in range(len(columns))]
    width = sum(widths) + gap * (len(widths) + 1)
    height = line + gap + sum(row[1][0].height + line + gap for row in rows)
    page = Image.new("L", (width, height), 225)
    draw = ImageDraw.Draw(page)
    left = gap
    for heading, column in zip(columns, widths):
        draw.text((left, 10), heading, fill=0, font=font)
        left += column + gap
    top = line + gap
    for caption, images in rows:
        draw.text((gap, top), caption, fill=0, font=font)
        left = gap
        for image, column in zip(images, widths):
            page.paste(image, (left, top + line))
            left += column + gap
        top += images[0].height + line + gap
    page.save(file)


def save_dots(file, black):
    Image.fromarray(np.where(black, 0, 255).astype(np.uint8)).convert("1").save(file)


def test_label(image, height, stretch):
    """Floyd-Steinberg (F) and Atkinson (A): 10-50 % and 60-100 % black, and the image."""
    font = ImageFont.truetype(str(FONT), 18)
    patch = 16 * stretch
    rows = [np.repeat([255 - 255 * p // 100 for p in row], patch)
            for row in ((10, 20, 30, 40, 50), (60, 70, 80, 90, 100))]
    patches = np.vstack([np.tile(row, (height // 2, 1)) for row in rows])
    photo = scaled(image, height, stretch)
    width = min(photo.shape[1], height * 3 // 2 * stretch)
    left = (photo.shape[1] - width) // 2
    photo = photo[:, left : left + width]
    gap = np.zeros((height, 6 * stretch), bool)
    parts = []
    for letter, convert in (("F", floyd_steinberg), ("A", atkinson)):
        name = Image.new("1", (14, height), 1)
        draw = ImageDraw.Draw(name)
        draw.fontmode = "1"
        draw.text((1, height // 2), letter, fill=0, font=font, anchor="lm")
        name = np.repeat(~np.asarray(name), stretch, axis=1)
        parts += [name, convert(patches), gap, convert(photo), gap]
    return np.hstack(parts[:-1])


def tones(file):
    """Printed area of even gray areas, exact dots and with the simulated dot gain."""
    names = list(METHODS)
    head = ["gray_black_percent"] + [f"{n}{s}" for s in ("", "+gain") for n in names]
    lines = ["\t".join(head)]
    for percent in range(0, 101, 10):
        area = np.full((48, 96), round(255 * (100 - percent) / 100))
        dots = [METHODS[name][0](area) for name in names]
        inner = np.s_[8:-8, 8:-8]
        exact = [100 * d[inner].mean() for d in dots]
        inner = np.s_[8 * SUB : -8 * SUB, 8 * SUB : -8 * SUB]
        gain = [100 * printed(d)[inner].mean() for d in dots]
        lines.append("\t".join([str(percent)] + [f"{v:.0f}" for v in exact + gain]))
    file.write_text("\n".join(lines) + "\n")


def main():
    parser = argparse.ArgumentParser(description="Compare dithering methods, nothing is printed")
    parser.add_argument("outdir", type=Path)
    parser.add_argument("images", nargs="*", type=Path)
    args = parser.parse_args()
    dots = args.outdir / "dots"
    dots.mkdir(parents=True, exist_ok=True)
    tones(args.outdir / "tones.tsv")
    images = {path.stem: Image.open(path) for path in args.images}
    for mm, height in HEIGHTS.items():
        scale = 512 // height
        if images:
            first = next(iter(images.values()))
            save_dots(args.outdir / f"label-{mm}mm.png", test_label(first, height, 1))
            save_dots(args.outdir / f"label-{mm}mm-H.png", test_label(first, height, 2))
        ramp_image = Image.fromarray(ramp(height).astype(np.uint8))
        for name, image in {"ramp": ramp_image, **images}.items():
            label = f"{name}-{mm}mm"
            gray, wide = scaled(image, height), scaled(image, height, 2)
            original = Image.fromarray(gray.astype(np.uint8))
            original = original.resize((gray.shape[1] * scale, height * scale), Image.NEAREST)
            compare, highres = [("Gray tones of the image", [original, original])], []
            for method, (convert, title) in METHODS.items():
                black = convert(gray)
                save_dots(dots / f"{label}-{method}.png", black)
                compare.append((title, [enlarge(black, scale), simulated(black, scale)]))
                if method == "threshold":
                    continue
                full, pairs = convert(wide), np.repeat(black, 2, axis=1)
                for kind, result in (("full", full), ("pairs", pairs)):
                    save_dots(dots / f"{label}-{method}-H-{kind}.png", result)
                highres.append((title, [simulated(full, scale, 2), simulated(pairs, scale, 2)]))
            sheet(
                args.outdir / f"compare-{label}.png",
                compare,
                ["Dots as sent", f"Simulated: dot gain {GAIN} (assumption)"],
            )
            sheet(
                args.outdir / f"highres-{label}.png",
                highres,
                ["-H, every dot (simulated)", "-H, pairs of dots (simulated)"],
            )
            shifted = []
            for percent in (25, 35, 50, 65, 75):
                black = floyd_steinberg(shift(gray, percent))
                caption = f"Floyd-Steinberg, --image-threshold {percent}"
                shifted.append((caption, [enlarge(black, scale), simulated(black, scale)]))
            sheet(
                args.outdir / f"brightness-{label}.png",
                shifted,
                ["Dots as sent", f"Simulated: dot gain {GAIN} (assumption)"],
            )


if __name__ == "__main__":
    main()
