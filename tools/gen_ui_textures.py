#!/usr/bin/env python3
"""Generates the procedural UI textures (vignette, gradient strip and app icon)."""
from __future__ import annotations

import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "textures" / "ui"


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    # Vignette: transparent centre, dark edges (stretched full-screen by UI).
    w, h = 960, 540
    y, x = np.mgrid[0:h, 0:w]
    dx = (x - w / 2) / (w / 2)
    dy = (y - h / 2) / (h / 2)
    r = np.sqrt(dx * dx * 0.9 + dy * dy * 1.05)
    a = np.clip((r - 0.52) / 0.62, 0, 1) ** 1.7
    rgba = np.zeros((h, w, 4), dtype=np.uint8)
    rgba[..., 0:3] = (6, 12, 18)
    rgba[..., 3] = (a * 210).astype(np.uint8)
    Image.fromarray(rgba, "RGBA").save(OUT / "vignette.png")

    # Downward alpha gradient
    arr = np.zeros((256, 64, 4), dtype=np.uint8)
    arr[..., 0:3] = (5, 10, 16)
    arr[..., 3] = np.linspace(150, 0, 256)[:, None].astype(np.uint8)
    Image.fromarray(arr, "RGBA").save(OUT / "gradient_down.png")

    # App icon 256x256
    size = 256
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.ellipse((12, 12, 244, 244), fill=(19, 38, 52, 255), outline=(214, 168, 84, 255), width=10)
    for i, (yy, col) in enumerate(
        [(150, (64, 180, 170, 255)), (172, (46, 130, 150, 255)), (194, (27, 86, 110, 255))]
    ):
        pts = [(40 + t * (176 / 60), yy + math.sin(t * 0.55 + i * 1.2) * 8) for t in range(61)]
        d.line(pts, fill=col, width=8)
    d.polygon([(128, 50), (152, 108), (144, 138), (112, 138), (104, 108)], fill=(242, 150, 62, 255))
    d.polygon([(128, 82), (140, 116), (128, 132), (116, 116)], fill=(255, 224, 150, 255))
    d.ellipse((72, 132, 184, 156), fill=(92, 66, 36, 255))
    img.save(OUT / "icon.png")
    print("wrote UI textures to", OUT)


if __name__ == "__main__":
    main()
