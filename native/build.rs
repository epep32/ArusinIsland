// Ikon exe Arusin Island Native lewat resource Windows.
//
// Logo digenerate di sini dari geometri yang sama dengan
// scripts/make_icon.py dan gambar_logo di src/main.rs: kotak
// membulat gelap #161a1e, kapsul pill outline teal #35c4b5,
// satu gelombang arus putih. ICO multi-ukuran (16..256) ditulis
// ke OUT_DIR, lalu di-compile rc.exe (bawaan Windows SDK di
// runner windows-latest) dan di-link ke exe. Tanpa crate
// tambahan dan tanpa file biner di repo.
//
// Di host non-Windows (mis. cargo check target windows dari
// Linux) langkah ini dilewati, exe hasil CI tetap berikon.
use std::path::PathBuf;

fn sd_kotak(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - r);
    let qy = (py - cy).abs() - (hy - r);
    let (ax, ay) = (qx.max(0.0), qy.max(0.0));
    (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - r
}

fn piksel_logo(x: f32, y: f32) -> Option<(u8, u8, u8)> {
    let mut warna = None;
    if sd_kotak(x, y, 0.5, 0.5, 0.5, 0.5, 0.24) <= 0.0 {
        warna = Some((22, 26, 30));
    }
    if sd_kotak(x, y, 0.5, 0.5, 0.37, 0.20, 0.20).abs() <= 0.038 {
        warna = Some((53, 196, 181));
    }
    if (0.29..=0.71).contains(&x) {
        let fx = (x - 0.29) / 0.42;
        let gy = 0.50 + 0.07 * (fx * std::f32::consts::TAU).sin();
        let slope =
            0.07 * std::f32::consts::TAU / 0.42 * (fx * std::f32::consts::TAU).cos();
        if (y - gy).abs() / (1.0 + slope * slope).sqrt() <= 0.042 {
            warna = Some((245, 245, 247));
        }
    }
    warna
}

/// Satu entri ICO format DIB 32bpp (BGRA + mask), supersample 4x.
fn dib_ikon(ukuran: i32) -> Vec<u8> {
    let mut out = Vec::new();
    // BITMAPINFOHEADER, tinggi dobel (warna + mask).
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&ukuran.to_le_bytes());
    out.extend_from_slice(&(ukuran * 2).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bit count
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&0u32.to_le_bytes()); // size image
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    let ss = 4;
    // Baris DIB dari bawah ke atas.
    for j in (0..ukuran).rev() {
        for i in 0..ukuran {
            let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
            for dj in 0..ss {
                for di in 0..ss {
                    let x = (i * ss + di) as f32 / (ukuran * ss) as f32;
                    let y = (j * ss + dj) as f32 / (ukuran * ss) as f32;
                    if let Some((pr, pg, pb)) = piksel_logo(x, y) {
                        r += pr as u32;
                        g += pg as u32;
                        b += pb as u32;
                        a += 1;
                    }
                }
            }
            if a > 0 {
                out.push((b / a) as u8);
                out.push((g / a) as u8);
                out.push((r / a) as u8);
                out.push((a * 255 / (ss * ss) as u32) as u8);
            } else {
                out.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    // Mask AND 1bpp, semua nol (alpha yang dipakai), baris
    // dipadatkan ke kelipatan 4 byte.
    let baris_mask = ((ukuran + 31) / 32 * 4) as usize;
    out.resize(out.len() + baris_mask * ukuran as usize, 0);
    out
}

// Entri besar ICO format PNG, digenerate scripts/make_icon.py
// (geometri sama) lalu di-embed base64 di sini, biar resource
// exe tidak bengkak DIB mentah. Kalau logo berubah, generate
// ulang konstanta ini dari make_icon.py.
const PNG_128: &str = concat!(
    "iVBORw0KGgoAAAANSUhEUgAAAIAAAACACAYAAADDPmHLAAAEDElEQVR42u2dO44UMRCGfQoCJMgI",
    "CYk7gBSJgEsQcYSOEBIJMQchhCHgSivCWSxtr0YIzbS7Hi67vpYqWCR2Z/x/9Zft9qMU4+fJ0+fr",
    "RZyJXfHYZmW05++HXhDbDIolsvCI7ggDwhN9QXiwekSIEYu3+CcaPVycyHrCzg0QPzEEdPQSdxAR",
    "PzEE2H7icoD4ySGg0eYKxvnECesnFqyfUsCQj6Eh2Y8LkP24ANmPC9DzZ0SA/VMGaIzkZYDGSAwA",
    "9p+8DAAAAABAcgBoiMz9ABoBAGgIACAAgAAAAgDCxLM3r88vPn6YIup3AYAdYr/89vX86vf3qaN+",
    "x0hQdAWgNsTsgt+K2gapAKjkZ8j0I87QwxVcAUD4fSBMBwBWH7c0FLI+txsUy1qPiDph2TcoiJ8b",
    "goL4uSEoUcWfZRZwi6gQlCjibzNks8+9a8x4akKgBsBoEyARpr8lIIQC4MgXySq8FghaQ8TSw/q9",
    "Z7tGiCMQaCRQ8bb+DHXec8a0KwCtH3h0y3/77v350+cvj1F/7j2MliZU8cr+ETO/ivzj56/z3d2f",
    "m6EJRGtidQGg5UOOVvOrkHtE/19UYDRAaOkTSJKreGT/SOLvzfg9IHj2r1wBaMn+Ueq+JOut3KCl",
    "P3DUBYqlPY1i/RbiX4YEAuu2LpbWNEL2W4svhaDFBVwAsP5Amygzib+FdV/gSMIVq/ov6ZlKbTOi",
    "+BIALNu8WNUkif1r1M5o4ksA2Ou6R/oBxcqOJAJpdaCsh3peAFi2e3gANMbTWuLX/3s5Fdz6u9IA",
    "IJ32tZhUkYh/bTzfUk48poenBEADAon4Wr8fAAQASCCwFn/v3wEAIQAWonjCBgAKAGjbsme5AQAl",
    "AG4NEeu/9xL/GgRpANAcBloPzTyHnMwDGACg+erWesZxCgA8p4I9w2PaeYqpYK+XQTOI/y8EU7wM",
    "8ngdPJP4Gq+4Q70O9lgQEn2RhvfOoVALQryWhEVephVxx5DrkjCvRaGS8fwM4oddFOq9LDzSUm3P",
    "CLssvMfGEKkbjJL1w2wM6bU1bNuf1zJLOPsm0dSbQz02bEat+903h7I9PPn2cA6I4IAIjojJfkQM",
    "h0RxSBTHxHFMHAdFpj8okqNiOSoWCDgsGgg4Lp4LI7gwgitjuDIGN+DSKK6N49o4SgMXR+51Ba6O",
    "TQzANSi4PDopAAQAEABAAAABAAQAEIYArDRE2lgBAAAAIDUA9aEhktb/7aExAIAykNX+HwBYaJB0",
    "sZTLhwZJav+UgeT2jwuQ/bgA2Y8LpM9+RgQJe/5XIDjRWNPFqbQ8NFgy66cUYP1AgPgMDVMN+YAA",
    "8SkH2D4QIH47CMwTjD7Oxw3IejqIdPQAAeFtSgMwGIje1eqFzrACRbPYq0em3wObJIQAIR2WMQAA",
    "AABJRU5ErkJggg==",
);
const PNG_256: &str = concat!(
    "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",
);

fn decode_base64(s: &str) -> Vec<u8> {
    fn nilai(c: u8) -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        if c == b'=' { break; }
        if let Some(v) = nilai(c) {
            acc = (acc << 6) | v;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((acc >> bits) as u8);
            }
        }
    }
    out
}

fn ico_bytes() -> Vec<u8> {
    let mut gambar: Vec<(i32, Vec<u8>)> = [16, 24, 32, 48, 64]
        .iter()
        .map(|u| (*u, dib_ikon(*u)))
        .collect();
    gambar.push((128, decode_base64(PNG_128)));
    gambar.push((256, decode_base64(PNG_256)));
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(gambar.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * gambar.len();
    for (ukuran, dib) in &gambar {
        out.push((ukuran % 256) as u8);
        out.push((ukuran % 256) as u8);
        out.push(0);
        out.push(0);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(dib.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += dib.len();
    }
    for (_, dib) in &gambar {
        out.extend_from_slice(dib);
    }
    out
}

fn cari_rc_exe() -> PathBuf {
    let mut kandidat: Vec<PathBuf> = Vec::new();
    for akar in [
        r"C:\Program Files (x86)\Windows Kits\10\bin",
        r"C:\Program Files\Windows Kits\10\bin",
    ] {
        if let Ok(entri) = std::fs::read_dir(akar) {
            for e in entri.flatten() {
                let rc = e.path().join("x64").join("rc.exe");
                if rc.exists() {
                    kandidat.push(rc);
                }
            }
        }
    }
    // Versi SDK tertinggi = path terbesar secara leksikografis.
    kandidat.sort();
    kandidat.pop().unwrap_or_else(|| PathBuf::from("rc.exe"))
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=GITHUB_RUN_NUMBER");
    let build_no = std::env::var("GITHUB_RUN_NUMBER").unwrap_or_else(|_| "dev".into());
    println!("cargo:rustc-env=ARUSIN_BUILD={build_no}");
    // Aset biner (font/logo) disimpan base64 teks di repo karena
    // snapshot-push hanya UTF-8; decode ke OUT_DIR di sini.
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let aset_out = out_dir.join("assets");
    std::fs::create_dir_all(&aset_out).expect("mkdir assets");
    if let Ok(entri) = std::fs::read_dir(manifest_dir.join("src/assets")) {
        for e in entri.flatten() {
            let path = e.path();
            if path.extension().is_some_and(|x| x == "b64") {
                println!("cargo:rerun-if-changed={}", path.display());
                let nama = path.file_stem().unwrap().to_string_lossy().to_string();
                let teks = std::fs::read_to_string(&path).expect("baca b64");
                std::fs::write(aset_out.join(&nama), decode_base64(&teks)).expect("tulis aset");
            }
        }
    }
    // Hanya host Windows yang punya rc.exe; target juga harus
    // Windows biar resource-nya relevan.
    if !cfg!(windows) {
        return;
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let ico = out_dir.join("arusin-island.ico");
    std::fs::write(&ico, ico_bytes()).expect("tulis ikon");
    let rc = out_dir.join("arusin-island.rc");
    let manifest = out_dir.join("arusin-island.manifest");
    std::fs::write(&manifest, MANIFEST).expect("tulis manifest");
    std::fs::write(&rc, RC_TEKS).expect("tulis rc");
    let res = out_dir.join("arusin-island.res");
    // rc.exe ada di Windows SDK, tapi tidak selalu di PATH
    // (runner GitHub jalan cargo tanpa VS dev environment),
    // jadi cari manual di folder Windows Kits.
    let rc_exe = cari_rc_exe();
    let status = std::process::Command::new(&rc_exe)
        .arg("/nologo")
        .arg(format!("/fo{}", res.display()))
        .arg(&rc)
        .current_dir(&out_dir)
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg={}", res.display());
        }
        // Ikon gagal bukan alasan build gagal total; exe tetap
        // jalan dengan ikon default, tapi jangan diam-diam.
        lain => {
            println!("cargo:warning=rc.exe ({}) gagal ({lain:?}), exe tanpa ikon resource", rc_exe.display());
        }
    }
}

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="0.1.0.0" processorArchitecture="amd64" name="ArusinIsland.App" type="win32"/>
  <description>Arusin Island</description>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>
"#;
const RC_TEKS: &str = r#"1 ICON "arusin-island.ico"
1 24 "arusin-island.manifest"

1 VERSIONINFO
FILEVERSION 0,1,0,0
PRODUCTVERSION 0,1,0,0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Arusin"
      VALUE "FileDescription", "Arusin Island (fork of luna-land, MIT)"
      VALUE "FileVersion", "0.1.0"
      VALUE "InternalName", "arusin-island-native"
      VALUE "LegalCopyright", "MIT License - fork of luna-land by Fibyo Aezravarell"
      VALUE "OriginalFilename", "Arusin-Island-Native.exe"
      VALUE "ProductName", "Arusin Island"
      VALUE "ProductVersion", "0.1.0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#;
