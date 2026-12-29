#!/usr/bin/env python3
"""Generate ikon Arusin Island (PNG + ICO) hanya dengan stdlib.

Logo AIS satu keluarga Arusin, disederhanakan biar tajam di
ukuran kecil: kotak membulat gelap #161a1e, kapsul pill outline
teal #35c4b5 tebal, satu gelombang arus putih tebal di tengah.
Tiga bentuk saja, tanpa panel/titik/detail kecil yang hilang
di 16px. Render jarak (signed distance) + supersample, tepinya
halus di semua ukuran. Geometri yang sama digambar ulang di
native/src/main.rs (GDI supersample) dan native/build.rs
(ikon exe), jadi semua tempat logonya sama.

Dipakai lokal dan di GitHub Actions, makanya ikon biner tidak
wajib ikut di-commit.
"""
import math
import struct
import zlib
from pathlib import Path

BG = (0x16, 0x1A, 0x1E)
TEAL = (0x35, 0xC4, 0xB5)
PUTIH = (0xF5, 0xF5, 0xF7)

# Geometri dalam satuan 0..1, dipakai bareng versi native.
RADIUS_KOTAK = 0.24
KAPSUL = (0.50, 0.50, 0.37, 0.20, 0.20)  # cx, cy, hx, hy, radius
KAPSUL_TEBAL = 0.038  # setengah tebal outline
GELOMBANG = (0.29, 0.71, 0.50, 0.07, 0.042)  # x0, x1, cy, amp, setengah tebal


def sd_kotak_bulat(px, py, cx, cy, hx, hy, r):
    qx = abs(px - cx) - (hx - r)
    qy = abs(py - cy) - (hy - r)
    ax, ay = max(qx, 0.0), max(qy, 0.0)
    return math.hypot(ax, ay) + min(max(qx, qy), 0.0) - r


def warna_piksel(x, y, gelombang_y, gelombang_slope):
    """Warna di titik ternormalisasi (x, y), None = transparan."""
    warna = None
    if sd_kotak_bulat(x, y, 0.5, 0.5, 0.5, 0.5, RADIUS_KOTAK) <= 0:
        warna = BG
    cx, cy, hx, hy, r = KAPSUL
    if abs(sd_kotak_bulat(x, y, cx, cy, hx, hy, r)) <= KAPSUL_TEBAL:
        warna = TEAL
    x0, x1, _, _, setengah = GELOMBANG
    if x0 <= x <= x1:
        # Jarak tegak lurus ke kurva sinus di kolom ini. Ujung
        # dipotong rata di x0/x1, lingkaran ujung bikin benjolan.
        jarak = abs(y - gelombang_y) / math.sqrt(1.0 + gelombang_slope ** 2)
        if jarak <= setengah:
            warna = PUTIH
    return warna


def render(size):
    """RGBA bytes size x size, supersample buat tepi halus."""
    ss = 4 if size <= 64 else 2
    s = size * ss
    x0, x1, cy, amp, _ = GELOMBANG
    # Kurva gelombang per kolom, hitung sekali.
    kolom = []
    for i in range(s):
        x = (i + 0.5) / s
        fx = min(max((x - x0) / (x1 - x0), 0.0), 1.0)
        kolom.append((
            cy + amp * math.sin(fx * math.tau),
            amp * math.tau / (x1 - x0) * math.cos(fx * math.tau),
        ))
    besar = []
    for j in range(s):
        y = (j + 0.5) / s
        baris = []
        for i in range(s):
            gy, slope = kolom[i]
            baris.append(warna_piksel((i + 0.5) / s, y, gy, slope))
        besar.append(baris)
    # Rata-ratakan blok ss x ss (premultiplied biar tepi bersih).
    pixels = bytearray()
    for j in range(size):
        for i in range(size):
            r = g = b = a = 0
            for dj in range(ss):
                for di in range(ss):
                    warna = besar[j * ss + dj][i * ss + di]
                    if warna is not None:
                        r += warna[0]
                        g += warna[1]
                        b += warna[2]
                        a += 1
            n = ss * ss
            if a == 0:
                pixels += b"\x00\x00\x00\x00"
            else:
                pixels += bytes((r // a, g // a, b // a, a * 255 // n))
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


def ico_bytes(ukuran_list=(16, 24, 32, 48, 64, 128, 256)):
    """ICO multi-ukuran berisi PNG (Vista+), tajam di tray/taskbar."""
    gambar = [(u, png_bytes(u, render(u))) for u in ukuran_list]
    header = struct.pack("<HHH", 0, 1, len(gambar))
    offset = len(header) + 16 * len(gambar)
    entries = b""
    for ukuran, png in gambar:
        entries += struct.pack(
            "<BBBBHHII", ukuran % 256, ukuran % 256, 0, 0, 1, 32,
            len(png), offset)
        offset += len(png)
    return header + entries + b"".join(png for _, png in gambar)


def main():
    icons = Path(__file__).resolve().parent.parent / "src-tauri" / "icons"
    icons.mkdir(parents=True, exist_ok=True)
    (icons / "icon.png").write_bytes(png_bytes(512, render(512)))
    (icons / "icon.ico").write_bytes(ico_bytes())
    print(f"ikon ditulis ke {icons}")


if __name__ == "__main__":
    main()
