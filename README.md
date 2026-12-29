# Arusin Island

Pill Dynamic Island untuk Windows, bagian dari ekosistem Arus.
Terinspirasi konsep [luna-land](https://github.com/fibzzyy/luna-land)
oleh fibzzyy; kode di sini ditulis sendiri dari nol dengan
Tauri v2 + Rust, bukan salinan repo tersebut.

## Fitur

- Pill hitam melayang selalu di atas, tengah atas layar, tanpa frame,
  tidak muncul di taskbar.
- Keadaan kecil menampilkan jam (plus sisa pomodoro kalau sedang jalan).
- Klik pill untuk mengembang jadi panel: jam + tanggal, timer pomodoro
  25 menit (mulai/jeda/reset), catatan cepat yang tersimpan lokal
  otomatis, tombol kecilkan dan sembunyi.
- Animasi ukuran halus, titik tengah-atas jadi jangkar.
- Drag pill atau kepala panel untuk menggeser posisi.
- Tray icon: klik kiri tampil/sembunyi, menu kanan tampil/sembunyi
  dan keluar.
- Lirik sinkron: membaca lagu yang sedang diputar dari sesi media
  Windows (SMTC, mis. Spotify atau browser), mengambil lirik
  berstempel waktu dari LRCLIB, pill kecil menampilkan baris lirik
  aktif, panel menampilkan judul, artis, baris aktif dan berikutnya,
  plus tombol sebelumnya / putar-jeda / berikutnya. Kalau lirik tidak
  ketemu, yang tampil judul lagunya saja.

## Belum ada (tahap berikutnya)

- Transfer file dari HP secara offline.
- Voice type (whisper), HUD sistem, MCP bridge.

## Build

Build resmi lewat GitHub Actions (`.github/workflows/build.yml`):
exe portable + installer NSIS, diterbitkan sebagai prerelease
`v0.1.0-<nomor build>`. Butuh WebView2 Runtime di Windows 10/11.

Lokal: `npm install`, `python scripts/make_icon.py`, lalu
`npm run tauri build`.
