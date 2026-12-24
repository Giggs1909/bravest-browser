#!/usr/bin/env python3
"""Rebuilds the Bravest brand mark from vector geometry, deterministically.

Outputs (all rewritten next to this script):
  bravest-256.png  256x256 RGBA tile + mark, the master raster
  bravest.b64      base64 (single line) of the 128x128 RGBA PNG for inline HTML
  bravest.rgba     64x64 raw RGBA bytes, row-major top-down (16384 bytes)
  bravest.ico      16,24,32,48,64,128,256 PNG-compressed ICO frames

Run from the repo root:  python assets/make_brand.py
Needs Pillow; no other dependency.
"""
from __future__ import annotations

import base64
import io
import struct
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent

TILE_SIZE = 256
SS = 8  # supersample factor for the vector pass
TILE_RADIUS = 56
OUTLINE_RECT = (12, 12, 244, 244)
OUTLINE_RADIUS = 50
OUTLINE_WIDTH = 6

TILE = (5, 5, 5, 255)       # #050505
LIME = (200, 255, 61, 255)  # #C8FF3D
WHITE = (255, 255, 255, 255)

STROKE = 22  # B stroke width, round caps and joins
SPINE = (84, 68, 84, 188)  # x0, y0, x1, y1
# bowl: top y, bottom y, left x, arc centre x, arc centre y, arc radius
TOP_BOWL = (68, 124, 96, 138, 96, 28)
BOTTOM_BOWL = (132, 192, 96, 146, 162, 30)
DOT = (206, 206, 10)  # optional lime full stop: x, y, diameter

ICO_SIZES = (16, 24, 32, 48, 64, 128, 256)
B64_SIZE = 128
RGBA_SIZE = 64


def _scaled(points: list[tuple[float, float]]) -> list[tuple[float, float]]:
    return [(x * SS, y * SS) for x, y in points]


def _hl(draw: ImageDraw.ImageDraw, x0: float, x1: float, y: float, fill) -> None:
    draw.line([(x0 * SS, y * SS), (x1 * SS, y * SS)], fill=fill, width=STROKE * SS)


def _stroke(draw: ImageDraw.ImageDraw, pts: list[tuple[float, float]], fill, width: float) -> None:
    """Straight segment with round caps at both ends."""
    w = width * SS
    r = w / 2
    draw.line(_scaled(pts), fill=fill, width=w)
    for x, y in (pts[0], pts[-1]):
        cx, cy = x * SS, y * SS
        draw.ellipse((cx - r, cy - r, cx + r, cy + r), fill=fill)


def _cap(draw: ImageDraw.ImageDraw, x: float, y: float, fill) -> None:
    r = STROKE * SS / 2
    cx, cy = x * SS, y * SS
    draw.ellipse((cx - r, cy - r, cx + r, cy + r), fill=fill)


def _bowl(draw: ImageDraw.ImageDraw, spec, fill) -> None:
    """Two horizontal bars joined by a half-ring on the right, round left caps."""
    y0, y1, xl, cx, cy, r = spec
    outer = r + STROKE / 2
    # Ring drawn as an outer arc with stroke width, so its inner edge is r - STROKE/2;
    # the bars at y0 and y1 are tangent to the ring's flat ends at x = cx.
    draw.arc(
        tuple(v * SS for v in (cx - outer, cy - outer, cx + outer, cy + outer)),
        start=-90,
        end=90,
        fill=fill,
        width=STROKE * SS,
    )
    _hl(draw, xl, cx, y0, fill)
    _hl(draw, xl, cx, y1, fill)
    _cap(draw, xl, y0, fill)
    _cap(draw, xl, y1, fill)


def render_master() -> Image.Image:
    side = TILE_SIZE * SS
    img = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    d.rounded_rectangle((0, 0, side - 1, side - 1), radius=TILE_RADIUS * SS, fill=TILE)
    d.rounded_rectangle(
        tuple(v * SS for v in OUTLINE_RECT),
        radius=OUTLINE_RADIUS * SS,
        outline=LIME,
        width=OUTLINE_WIDTH * SS,
    )

    x0, y0, x1, y1 = SPINE
    _stroke(d, [(x0, y0), (x1, y1)], WHITE, STROKE)
    _bowl(d, TOP_BOWL, WHITE)
    _bowl(d, BOTTOM_BOWL, LIME)

    dx, dy, dia = DOT
    d.ellipse(
        ((dx - dia / 2) * SS, (dy - dia / 2) * SS, (dx + dia / 2) * SS, (dy + dia / 2) * SS),
        fill=LIME,
    )
    return img


def _resize(master: Image.Image, size: int) -> Image.Image:
    return master.resize((size, size), Image.Resampling.LANCZOS)


def _png_bytes(img: Image.Image) -> bytes:
    buf = io.BytesIO()
    img.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def _ico_bytes(frames: list[tuple[int, bytes]]) -> bytes:
    """ICO with PNG payloads: 6-byte header + 16-byte entries + blobs."""
    header = struct.pack("<HHH", 0, 1, len(frames))
    offset = 6 + 16 * len(frames)
    entries = []
    for size, blob in frames:
        dim = 0 if size >= 256 else size
        entries.append(struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(blob), offset))
        offset += len(blob)
    return header + b"".join(entries) + b"".join(blob for _, blob in frames)


def main() -> None:
    master = render_master()

    png256 = _png_bytes(_resize(master, TILE_SIZE))
    (HERE / "bravest-256.png").write_bytes(png256)

    png128 = _png_bytes(_resize(master, B64_SIZE))
    (HERE / "bravest.b64").write_bytes(base64.b64encode(png128))

    rgba64 = _resize(master, RGBA_SIZE).tobytes()
    assert len(rgba64) == RGBA_SIZE * RGBA_SIZE * 4, len(rgba64)
    (HERE / "bravest.rgba").write_bytes(rgba64)

    frames = [(s, _png_bytes(_resize(master, s))) for s in ICO_SIZES]
    ico = _ico_bytes(frames)
    (HERE / "bravest.ico").write_bytes(ico)

    for name in ("bravest-256.png", "bravest.b64", "bravest.rgba", "bravest.ico"):
        print(f"{name}: {(HERE / name).stat().st_size} bytes")


if __name__ == "__main__":
    main()
