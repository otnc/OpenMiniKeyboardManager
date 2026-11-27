# /// script
# requires-python = ">=3.10"
# dependencies = ["pillow>=11"]
# ///
# Copyright (C) 2026 otoneko.
# SPDX-License-Identifier: MIT
"""Draws the app icon, a small macro pad with a knob and six keys, into assets/icon.png and assets/icon.ico.

    uv run scripts/gen-icon.py
"""

from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
CANVAS = 1024
ICO_SIZES = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]

BODY = (40, 46, 60, 255)
BODY_EDGE = (62, 70, 88, 255)
KEY = (226, 231, 240, 255)
KEY_SHADE = (178, 186, 200, 255)
KNOB = (79, 140, 255, 255)
KNOB_MARK = (232, 240, 255, 255)


CELL = 170
GAP = 40
COLS, ROWS = 4, 2
MARGIN = 72


def draw(size: int) -> Image.Image:
    """Draws the icon on a square canvas of `size` pixels: a body holding a grid of four by two cells, the top left one a knob and the rest keys."""
    image = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(image)
    s = size / CANVAS

    def box(x0, y0, x1, y1):
        return [round(x0 * s), round(y0 * s), round(x1 * s), round(y1 * s)]

    grid_w = COLS * CELL + (COLS - 1) * GAP
    grid_h = ROWS * CELL + (ROWS - 1) * GAP
    body_w = grid_w + 2 * MARGIN
    body_h = grid_h + 2 * MARGIN
    bx = (CANVAS - body_w) / 2
    by = (CANVAS - body_h) / 2
    d.rounded_rectangle(box(bx, by, bx + body_w, by + body_h), radius=round(110 * s), fill=BODY_EDGE)
    edge = 18
    d.rounded_rectangle(box(bx + edge, by + edge, bx + body_w - edge, by + body_h - edge), radius=round(94 * s), fill=BODY)

    for row in range(ROWS):
        for col in range(COLS):
            x0 = bx + MARGIN + col * (CELL + GAP)
            y0 = by + MARGIN + row * (CELL + GAP)
            if (row, col) == (0, 0):
                d.ellipse(box(x0 - 6, y0 - 6, x0 + CELL + 6, y0 + CELL + 6), fill=KNOB)
                center = x0 + CELL / 2
                d.rounded_rectangle(box(center - 11, y0 + 18, center + 11, y0 + 86), radius=round(11 * s), fill=KNOB_MARK)
                continue
            d.rounded_rectangle(box(x0, y0 + 14, x0 + CELL, y0 + CELL + 14), radius=round(30 * s), fill=KEY_SHADE)
            d.rounded_rectangle(box(x0, y0, x0 + CELL, y0 + CELL), radius=round(30 * s), fill=KEY)
    return image


def main() -> None:
    assets = ROOT / "assets"
    assets.mkdir(exist_ok=True)
    master = draw(CANVAS)
    master.resize((256, 256), Image.LANCZOS).save(assets / "icon.png", optimize=True)
    frames = [master.resize((n, n), Image.LANCZOS) for n in ICO_SIZES]
    frames[-1].save(assets / "icon.ico", sizes=[(n, n) for n in ICO_SIZES], append_images=frames[:-1])
    print("wrote assets/icon.png and assets/icon.ico")


if __name__ == "__main__":
    main()
