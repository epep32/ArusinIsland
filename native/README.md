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

## Pembeda dari luna-land

- Tab Fokus ditambah tracker minum harian khas Arusin: tombol
  +250 ml, 8 titik target gelas teal, reset otomatis tiap hari
  baru, tersimpan di config. Luna-land tidak punya ini.
- Pintasan ekosistem Arusin di tab Fokus: aruss.my.id, GitHub
  Arusin Island, dan salin config MCP.
- MCP Streamable HTTP `http://127.0.0.1:47822/mcp` dengan URL
  lengkap + tombol Salin URL/Config di setting (luna cuma stdio).
- Ring baterai buletan tengah + petir saat dicas, tanggal tampil
  default di pill, popup pembaruan formal ("Pembaruan Tersedia",
  tombol Nanti Saja/Unduh) dari repo Arusin Island sendiri.
- Aksen teal Arusin `#35c4b5` + logo AIS di pill, sidebar, tray,
  dan ikon exe. Link donasi/sociabuzz developer luna dihapus,
  diganti website Arusin; kredit fork MIT tetap di `LICENSE`,
  `NOTICE.md`, dan about setting.

## Lirik word-by-word (TTML)

Urutan sumber lirik: file TTML lokal word-by-word dulu, lalu
penyedia online word-by-word **Lastwave Lyrics**
([clashgram.org](https://clashgram.org), gratis tanpa API key,
katalognya sendiri), lalu NetEase YRC word-by-word. Kalau
word-by-word tidak ketemu, fallback ke lirik biasa per baris
LRCLIB/NetEase, jadi lirik tidak kosong. Timing per kata dibaca
dan sorotan karaoke di pill maupun panel mengikuti kata aktif.
Enhanced LRC dengan tag `<mm:ss.xx>` per kata juga didukung.

Cara pakai file lokal: taruh file `.ttml` (atau `.lrc`) di
`Documents\ArusinIsland\Lyrics` (atau `Music\ArusinIsland\Lyrics`,
`Downloads\ArusinIsland`) dengan nama file mengandung judul lagu,
misalnya `Hindia - Cincin.ttml`. File lokal dicari duluan sebelum
online. Atau impor manual lewat tombol lirik di panel musik,
filter file menerima `.lrc`, `.ttml`, dan `.txt`.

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

## MCP (AI Agent)

Saat Arusin Island jalan, server MCP Streamable HTTP ikut jalan di
localhost saja:

```text
http://127.0.0.1:47822/mcp
```

Itu URL lengkapnya: `http://` + `127.0.0.1` + port `47822` + path
`/mcp`. IP doang (misalnya `192.168.x.x`) bukan alamat MCP dan tidak
akan nyambung. Kalau port 47822 lagi dipakai aplikasi lain, Arusin
Island pindah ke port bebas dan URL aslinya tampil di setting.

Config siap tempel ke client MCP (juga ada tombol Salin Config dan
Salin URL MCP di Setting > AI Agent):

```json
{
  "mcpServers": {
    "arusin-island": {
      "url": "http://127.0.0.1:47822/mcp"
    }
  }
}
```

Cek cepat: buka `http://127.0.0.1:47822/mcp` di browser, harus jawab
JSON status. Client MCP POST JSON-RPC (`initialize`, `tools/list`,
`tools/call`) ke URL yang sama. Tool: `arusin_drop_file`,
`arusin_send_note`, `arusin_set_activity`, `arusin_clear_activity`.

Client yang hanya bisa stdio tetap bisa pakai
`Arusin-Island-Native.exe --mcp`. Server HTTP saja tanpa UI:
`Arusin-Island-Native.exe --mcp-http`.

Catatan rilis: build native diterbitkan ulang setelah release
native 19-22 terhapus tidak sengaja; kode tidak berubah.
