#!/usr/bin/env python3
"""Generate ikon Arusin Island (PNG + ICO) hanya dengan stdlib.
Satu keluarga Arusin: kotak membulat gelap #161a1e, panel #20242a,
gelombang arus teal #35c4b5 + teal gelap #0f766e di dalam pill,
titik teal Arusin. Dipakai lokal dan di GitHub Actions,
makanya ikon biner tidak wajib ikut di-commit.
"""
import struct
import zlib
from pathlib import Path

SIZE = 512
BG = (0x16, 0x1A, 0x1E, 255)
PANEL = (0x20, 0x24, 0x2A, 255)
TEAL = (0x35, 0xC4, 0xB5, 255)
TEAL_GELAP = (0x0F, 0x76, 0x6E, 255)


def in_rounded_rect(x, y, x0, y0, x1, y1, r):
    if x < x0 or x >= x1 or y < y0 or y >= y1:
        return False
    cx = min(max(x, x0 + r), x1 - r - 1)
    cy = min(max(y, y0 + r), y1 - r - 1)
    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r


def render(size=SIZE):
    import math
    s = size / 512.0
    pixels = bytearray()
    for y in range(size):
        for x in range(size):
            color = (0, 0, 0, 0)
            if in_rounded_rect(x, y, 36 * s, 36 * s, 476 * s, 476 * s, 110 * s):
                color = BG
            # pill panel di tengah, ciri Island
            if in_rounded_rect(x, y, 76 * s, 176 * s, 436 * s, 336 * s, 80 * s):
                color = PANEL
                # dua gelombang arus di dalam pill
                for i, (base, warna, tebal) in enumerate(
                        [(0.47, TEAL, 13), (0.58, TEAL_GELAP, 11)]):
                    pusat = 512 * base + 26 * math.sin(
                        ((x / s - 76) / 360) * math.pi * 2 + i * 0.9)
                    if 100 * s <= x < 412 * s and abs(y / s - pusat) < tebal:
                        color = warna
            # titik teal keluarga Arusin di kanan atas pill
            if (x - 412 * s) ** 2 + (y - 196 * s) ** 2 <= (20 * s) ** 2:
                color = TEAL
            pixels += bytes(color)
    return pixels


def png_bytes(size, pixels):
    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data
                + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF))
    raw = b"".join(
        b"\x00" + bytes(pixels[y * size * 4:(y + 1) * size * 4])
        for y in range(size)
    )
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9))
            + chunk(b"IEND", b""))


def ico_bytes(png256):
    header = struct.pack("<HHH", 0, 1, 1)
    entry = struct.pack("<BBBBHHII", 0, 0, 0, 0, 1, 32,
                        len(png256), len(header) + 16)
    return header + entry + png256


def main():
    icons = Path(__file__).resolve().parent.parent / "src-tauri" / "icons"
    icons.mkdir(parents=True, exist_ok=True)
    (icons / "icon.png").write_bytes(png_bytes(SIZE, render(SIZE)))
    (icons / "icon.ico").write_bytes(ico_bytes(png_bytes(256, render(256))))
    print(f"ikon ditulis ke {icons}")


if __name__ == "__main__":
    main()
