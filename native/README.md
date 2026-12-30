# Arusin Island Native

Fork dari [luna-land](https://github.com/fibzzyy/luna-land) oleh
Fibyo Aezravarell, lisensi MIT (lihat `LICENSE`). Kode native ini
bukan kode original Arusin: basisnya kode luna-land, yang diganti
nama jadi Arusin Island, warna aksen jadi teal Arusin `#35c4b5`,
logo jadi AIS, plus perbaikan kecil: tanggal tampil default, ring
baterai (buletan tengah + petir saat dicas) di pill dan header
panel, header mode musik lengkap (logo, baris ikon tab, tanggal,
baterai) tanpa ikon setting ketimpa baterai, dan updater diarahkan
ke repo Arusin Island sendiri.

Dynamic Island native Windows (Rust + Win32, tiny-skia, fontdue):
pill melayang tengah atas, hover mengembang jadi panel musik/lirik
sinkron, notifikasi, transfer file HP offline, fokus, capture,
controls, dan setting. Animasi spring di jendela ukuran tetap
dengan vsync, layer digambar sekali lalu di-cache.

Versi Tauri di folder induk tetap dipertahankan sebagai cadangan.

## Build

```text
cargo build --release --manifest-path native/Cargo.toml
```

Hasilnya `Arusin-Island-Native.exe`. Aset biner (font Inter/Geist,
logo PNG) disimpan sebagai teks base64 di `src/assets/*.b64` dan
di-decode `build.rs` ke `OUT_DIR`, karena jalur push repo ini hanya
menerima file teks UTF-8. Ikon exe (logo AIS) digenerate `build.rs`
juga. Nomor build CI (`GITHUB_RUN_NUMBER`) tampil di setting sebagai
`v0.1.0 · native <build>`.

## Kredit

- luna-land © 2026 Fibyo Aezravarell — MIT License, teks lengkap di
  `LICENSE`, atribusi di `NOTICE.md`.
- Font Inter dan Geist mengikuti lisensi masing-masing (SIL OFL).
