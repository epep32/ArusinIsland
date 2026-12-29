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
- Setting sidebar kategori tersimpan: hover, autostart, baterai,
  fullscreen, privasi, HUD, cek update, MCP, monitor, mascot, lirik,
  terjemahan, durasi fokus, target minum, transfer HP.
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
