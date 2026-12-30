# Arusin Island

Pill Dynamic Island untuk Windows, bagian dari ekosistem Arusin.
Versi Tauri v2 + Rust di folder ini terinspirasi konsep
[luna-land](https://github.com/fibzzyy/luna-land) dan Nusa Notch.
Versi native di `native/` adalah fork luna-land oleh Fibyo
Aezravarell (lisensi MIT, lihat `native/LICENSE` dan
`native/NOTICE.md`) yang diganti nama, warna aksen teal Arusin, dan
logo AIS; kode native-nya bukan kode original Arusin.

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

- Terjemahan lirik real-time (toggle di Setting > Music and lyrics,
  MyMemory gratis tanpa key, cache per baris).
- Transfer file dari HP lewat WiFi lokal (toggle di Setting > Shelf,
  server HTTP kecil bawaan Rust std, maks 200 MB, file masuk
  Downloads/ArusinIsland). Server hanya jalan kalau toggle nyala.
- MCP bridge lokal: server MCP Streamable HTTP di
  `http://127.0.0.1:47822/mcp` (URL lengkap siap copy di Setting >
  AI Agent, bukan IP mentah), plus stdio `--mcp` untuk client lama.
- Sadar fullscreen: notch sembunyi saat aplikasi fullscreen
  (toggle di Setting > General).

## Belum ada (tahap berikutnya)

- Voice type: whisper lokal butuh model 75-500 MB plus tangkap
  mikrofon, dan speech recognition bawaan Windows (SAPI) API COM-nya
  rumit tanpa crate tambahan. Dilewati biar tetap enteng.
- HUD kecerahan dan audio output switcher (IPolicyConfig API tidak
  resmi tanpa binding di windows crate, rawan gagal compile).

## Build

Build resmi lewat GitHub Actions (`.github/workflows/build.yml`):
exe portable + installer NSIS, diterbitkan sebagai prerelease
`v0.1.0-<nomor build>`. Butuh WebView2 Runtime di Windows 10/11.

Lokal: `npm install`, `python scripts/make_icon.py`, lalu
`npm run tauri build`.
