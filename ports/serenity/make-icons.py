#!/usr/bin/env python3
"""make-icons.py — the SerenityOS launcher icons, drawn in code (original art, MIT OR Apache-2.0).

    ports/serenity/make-icons.py        # writes appicons/app-draftcraft-16.png and -32.png

The egui frontend draws every icon in code; the launcher needs real PNG files, so this script is the one place the
port's launcher art is defined. It needs Pillow (`pip install pillow`) and nothing else. The checked-in PNGs are this
script's output; `DraftCraft.af` points the launcher at the 32 px one.
"""
import pathlib

from PIL import Image, ImageDraw


def icon(size: int) -> Image.Image:
    im = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    # a dark blueprint tile with a folded corner and a drafting compass arc over a measured line
    radius = max(2, size // 8)
    d.rounded_rectangle([0, 0, size - 1, size - 1], radius=radius, fill=(14, 44, 86, 255))
    fx = int(size * 0.68)
    d.polygon(
        [(fx, int(size * 0.18)), (int(size * 0.82), int(size * 0.18)), (int(size * 0.82), int(size * 0.32)), (fx, int(size * 0.32))],
        fill=(46, 99, 184, 255),
    )
    ink = (246, 232, 255, 255)
    width = max(1, size // 16)
    d.line([(int(size * 0.18), int(size * 0.80)), (int(size * 0.50), int(size * 0.26))], fill=ink, width=width)
    d.line([(int(size * 0.50), int(size * 0.26)), (int(size * 0.82), int(size * 0.80))], fill=ink, width=width)
    d.line([(int(size * 0.30), int(size * 0.66)), (int(size * 0.70), int(size * 0.66))], fill=(255, 194, 78, 255), width=width)
    d.ellipse([int(size * 0.44), int(size * 0.20), int(size * 0.56), int(size * 0.32)], fill=(255, 194, 78, 255))
    return im


def main() -> None:
    here = pathlib.Path(__file__).resolve().parent
    for size in (16, 32):
        icon(size).save(here / "appicons" / f"app-draftcraft-{size}.png")
        print(f"wrote appicons/app-draftcraft-{size}.png")


if __name__ == "__main__":
    main()
