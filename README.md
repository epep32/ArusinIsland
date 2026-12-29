# Arusin Island

Pill Dynamic Island untuk Windows, bagian dari ekosistem Arus.
Terinspirasi konsep [luna-land](https://github.com/fibzzyy/luna-land)
oleh fibzzyy dan Nusa Notch; kode di sini ditulis sendiri dari nol
dengan Tauri v2 + Rust, bukan salinan keduanya.

## Fitur

- Pill hitam melayang selalu di atas, tengah atas layar, tanpa frame,
  tidak muncul di taskbar.
- Keadaan kecil menampilkan jam (plus sisa pomodoro kalau sedang jalan).
- Hover atau klik pill untuk mengembang jadi panel tab widget:
  Musik, Lirik sinkron (klik baris buat seek kalau pemutar mendukung),
  Fokus pomodoro dengan ring, Minum (tracker gelas +250 ml, target
  harian, reset harian), Todo checklist, Shelf titip file lewat
  drag-drop (klik buat buka), Catatan cepat, dan Setting.
- Setting ala jendela pengaturan: sidebar kategori General, Display,
  Appearance, Music and lyrics, To-do, Pomodoro, Water, Shelf, About,
  dengan toggle yang benar-benar berfungsi (hover expand, autostart
  Windows, mode mascot mata berkedip, baterai, lirik di notch, eq
  bars, seek, durasi pomodoro, target minum, warna aksen, opacity,
  ukuran panel). Semua tersimpan lokal dan langsung berlaku.
- Animasi ukuran halus, titik tengah-atas jadi jangkar.
- Posisi terkunci di tengah atas layar, tidak bisa digeser. Arahkan kursor ke notch (tengah atas) atau klik untuk membuka panel.
- Indikator baterai (persen + tanda cas) di notch dan panel.
- Tab Notif: notifikasi aplikasi sendiri (pomodoro selesai, target
  minum tercapai, baterai rendah) plus banner pengingat update dari
  rilis GitHub terbaru.
- Privacy dots kamera/mikrofon aktif, HUD volume saat volume berubah,
  dan pilihan monitor di Setting (Display).
- Animasi spring buka/tutup, lirik fade/slide, eq bars dan mascot
  berkedip, semua CSS transform/opacity saja biar hemat RAM, dan
  menghormati prefers-reduced-motion.
- Tray icon: klik kiri tampil/sembunyi, menu kanan tampil/sembunyi,
  ganti mode Minimal/Mascot, buka Setting, dan keluar.
- Lirik sinkron: membaca lagu yang sedang diputar dari sesi media
  Windows (SMTC, mis. Spotify atau browser), mengambil lirik
  berstempel waktu dari LRCLIB, pill kecil menampilkan baris lirik
  aktif, panel menampilkan judul, artis, baris aktif dan berikutnya,
  plus tombol sebelumnya / putar-jeda / berikutnya. Kalau lirik tidak
  ketemu, yang tampil judul lagunya saja.

## Belum ada (tahap berikutnya)

- Transfer file dari HP secara offline (butuh server lokal + aplikasi
  HP, terlalu besar buat sekarang).
- Voice type (whisper lokal butuh model ratusan MB) dan MCP bridge.
- HUD kecerahan dan audio output switcher (API Windows-nya tidak
  resmi/rumit, rawan gagal).

## Build

Build resmi lewat GitHub Actions (`.github/workflows/build.yml`):
exe portable + installer NSIS, diterbitkan sebagai prerelease
`v0.1.0-<nomor build>`. Butuh WebView2 Runtime di Windows 10/11.

Lokal: `npm install`, `python scripts/make_icon.py`, lalu
`npm run tauri build`.
