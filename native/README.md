# Arusin Island Native

Versi native Arusin Island: Rust + Win32 murni, digambar pakai GDI,
tanpa Tauri dan tanpa WebView2. Target RAM idle di bawah 10 MB
(versi Tauri terukur WebView2-nya sekitar 92 MB, aplikasinya sendiri 4,4 MB).

Versi Tauri di folder induk tetap dipertahankan sebagai cadangan.

Terinspirasi konsep luna-land dan tampilan Nusa Notch; kode ditulis
sendiri dari nol, tidak menyalin kode keduanya.

## Fitur tahap pertama

- Pill hitam nempel tengah atas layar, sudut atas siku, bawah membulat
  besar, selalu di atas, tidak bisa digeser. Isi pill di tengah:
  eq/titik teal, lirik atau jam, sisa fokus, baterai ring.
- Hover membuka panel 380x230, klik mengunci (pin), keluar area
  menutup lagi. Panel sama rasa dengan versi WebView: header
  jam + tanggal sebaris, wadah tab pill ikon dengan tab aktif putih,
  kartu gelap, tombol pill, setting sidebar kategori.
- Animasi membesar fluid 380ms sekitar 60fps, lebar pill mengikuti
  lirik, font Segoe UI tajam di scaling Windows (DPI-aware).
- Jam + tanggal Indonesia, baterai ring persen dengan petir saat dicas.
- Lirik sinkron dari SMTC Windows + LRCLIB, terjemahan lirik opsional
  (MyMemory, default mati), cover album asli dari thumbnail SMTC
  didecode WIC jadi 68x68, kontrol play/pause/next/prev, klik bar
  progres untuk seek.
- 9 tab ikon gambar sendiri: musik, lirik, fokus, minum, todo, shelf,
  catatan, notif, setting.
- Pomodoro ring merah, pengingat minum, todo dan catatan ketik langsung,
  semua tersimpan di `%APPDATA%\ArusinIsland\native.txt`.
- Shelf menampilkan file di `Downloads\ArusinIsland`, klik membuka file.
- Notifikasi aplikasi sendiri: fokus selesai, target minum, baterai rendah.
- Privacy dots kamera/mikrofon, HUD volume, sadar fullscreen,
  multi-monitor (pilih monitor di setting), mode mascot/minimal,
  pengingat update rilis native.
- Transfer file HP lewat WiFi lokal (port 47821, maks 200 MB) dan
  MCP bridge HTTP JSON (port 47822, tool status_arusin); keduanya
  default mati, server hanya jalan kalau toggle-nya nyala.
- Setting jendela terpisah gaya luna-land: sidebar Dynamic Island /
  Transfer HP / AI Agent / Pembaruan / Panduan, kartu toggle bahasa
  Indonesia (ID/EN), pilihan Dynamic Pill melayang vs Flush Notch
  nempel tepi atas yang benar-benar berfungsi, HUD Island, lirik
  sinkron, terjemahan, tanggal di jam idle, pantau unduhan di pill,
  mengecil otomatis (klik 2x / jendela penuh jadi tipis), sembunyi
  saat fullscreen, notifikasi island, jalankan saat Windows nyala,
  layar tampilan multi-monitor, durasi fokus 15/25/45/50, tombol
  Buka Island. Semua tersimpan.
- Tray icon: tampil/sembunyi, setting, keluar.

## Belum masuk versi native

- Voice type whisper: model lokal 75-500 MB, terlalu berat buat
  aplikasi sekecil ini; speech recognition bawaan Windows API-nya
  rumit dan belum teruji.
- Audio output switcher: API IPolicyConfig tidak resmi, tidak ada
  binding di windows crate, rawan crash tanpa tes lokal.
- Installer (baru exe portable).

## Build

Butuh workflow `.github/workflows/native.yml` di repo. Isinya disiapkan
di `build.yml.txt` pada folder ini untuk ditempel manual, karena Muse
tidak bisa push file workflow.

Lokal di Windows:

```powershell
cargo build --release --manifest-path native/Cargo.toml
```


## Font

Font utama Poppins Regular/Medium/SemiBold dari Google Fonts, lisensi
SIL Open Font License 1.1 (teks lengkap `fonts/OFL.txt`), di-embed ke
exe dan dimuat dari memori saat runtime. Kalau gagal dimuat, fallback
Segoe UI Variable Text/Display, Segoe UI, lalu Inter kalau terpasang.

## Logo

Logo AIS: kotak membulat gelap, kapsul pill outline teal, satu
gelombang arus putih tebal. Tiga bentuk saja biar tajam di 16px
sampai 256px. Geometri yang sama di `scripts/make_icon.py`
(ikon Tauri), `gambar_logo` di `src/main.rs` (pill, sidebar
setting, tray, ikon jendela, digambar supersample 4x biar
anti-alias), dan `build.rs` (ikon file exe lewat resource
Windows, ICO multi-ukuran 16..256 digenerate saat build).
