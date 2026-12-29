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
- Lirik sinkron dari SMTC Windows + LRCLIB, kontrol play/pause/next/prev,
  klik bar progres untuk seek.
- 9 tab ikon gambar sendiri: musik, lirik, fokus, minum, todo, shelf,
  catatan, notif, setting.
- Pomodoro ring merah, pengingat minum, todo dan catatan ketik langsung,
  semua tersimpan di `%APPDATA%\ArusinIsland\native.txt`.
- Shelf menampilkan file di `Downloads\ArusinIsland`, klik membuka file.
- Notifikasi aplikasi sendiri: fokus selesai, target minum, baterai rendah.
- Setting toggle tersimpan: hover, lirik notch, baterai, sembunyi saat
  fullscreen, autostart, durasi fokus, target minum.
- Tray icon: tampil/sembunyi dan keluar.

## Belum masuk versi native

- Cover album asli (placeholder ikon nada).
- Terjemahan lirik, transfer file HP, MCP bridge, privacy dots,
  HUD volume, multi-monitor, mascot, installer (baru exe portable).

## Build

Butuh workflow `.github/workflows/native.yml` di repo. Isinya disiapkan
di `build.yml.txt` pada folder ini untuk ditempel manual, karena Muse
tidak bisa push file workflow.

Lokal di Windows:

```powershell
cargo build --release --manifest-path native/Cargo.toml
```
