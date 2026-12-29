// Penyimpanan lokal file teks sederhana + ambil lirik LRCLIB lewat
// WinInet bawaan Windows (tanpa crate HTTP, biar enteng).
use std::path::PathBuf;

#[derive(Clone)]
pub struct Settings {
    pub hover_buka: bool,
    pub lirik_notch: bool,
    pub tampil_baterai: bool,
    pub sembunyi_fullscreen: bool,
    pub pomo_menit: u32,
    pub target_minum: u32,
    pub terjemah_lirik: bool,
    pub tampil_privasi: bool,
    pub hud_volume: bool,
    pub cek_update: bool,
    pub transfer_hp: bool,
    pub mcp_bridge: bool,
    pub mascot: bool,
    pub monitor: usize,
    // Gaya luna-land: Dynamic Pill melayang vs Flush Notch nempel.
    pub flush_notch: bool,
    pub tanggal_idle: bool,
    pub pantau_unduhan: bool,
    pub mengecil_otomatis: bool,
    pub notifikasi_island: bool,
    pub bahasa_en: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hover_buka: true,
            lirik_notch: true,
            tampil_baterai: true,
            sembunyi_fullscreen: true,
            pomo_menit: 25,
            target_minum: 2000,
            // Server default mati biar RAM tetap kecil.
            terjemah_lirik: false,
            tampil_privasi: true,
            hud_volume: true,
            cek_update: true,
            transfer_hp: false,
            mcp_bridge: false,
            mascot: false,
            monitor: 0,
            flush_notch: false,
            tanggal_idle: false,
            pantau_unduhan: true,
            mengecil_otomatis: false,
            notifikasi_island: true,
            bahasa_en: false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Data {
    pub settings: Settings,
    pub todos: Vec<(String, bool)>,
    pub catatan: String,
    pub minum_ml: u32,
    pub minum_tanggal: String,
}

fn folder_data() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("ArusinIsland")
}

fn berkas() -> PathBuf {
    folder_data().join("native.txt")
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "")
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn muat() -> Data {
    let mut data = Data::default();
    let Ok(isi) = std::fs::read_to_string(berkas()) else {
        return data;
    };
    for baris in isi.lines() {
        let Some((kunci, nilai)) = baris.split_once('=') else {
            continue;
        };
        match kunci {
            "hover_buka" => data.settings.hover_buka = nilai == "1",
            "lirik_notch" => data.settings.lirik_notch = nilai == "1",
            "tampil_baterai" => data.settings.tampil_baterai = nilai == "1",
            "sembunyi_fullscreen" => data.settings.sembunyi_fullscreen = nilai == "1",
            "pomo_menit" => data.settings.pomo_menit = nilai.parse().unwrap_or(25),
            "target_minum" => data.settings.target_minum = nilai.parse().unwrap_or(2000),
            "terjemah_lirik" => data.settings.terjemah_lirik = nilai == "1",
            "tampil_privasi" => data.settings.tampil_privasi = nilai == "1",
            "hud_volume" => data.settings.hud_volume = nilai == "1",
            "cek_update" => data.settings.cek_update = nilai == "1",
            "transfer_hp" => data.settings.transfer_hp = nilai == "1",
            "mcp_bridge" => data.settings.mcp_bridge = nilai == "1",
            "mascot" => data.settings.mascot = nilai == "1",
            "monitor" => data.settings.monitor = nilai.parse().unwrap_or(0),
            "flush_notch" => data.settings.flush_notch = nilai == "1",
            "tanggal_idle" => data.settings.tanggal_idle = nilai == "1",
            "pantau_unduhan" => data.settings.pantau_unduhan = nilai == "1",
            "mengecil_otomatis" => data.settings.mengecil_otomatis = nilai == "1",
            "notifikasi_island" => data.settings.notifikasi_island = nilai == "1",
            "bahasa_en" => data.settings.bahasa_en = nilai == "1",
            "minum_ml" => data.minum_ml = nilai.parse().unwrap_or(0),
            "minum_tanggal" => data.minum_tanggal = nilai.to_string(),
            "catatan" => data.catatan = unescape(nilai),
            "todo" => {
                if let Some((selesai, teks)) = nilai.split_once('|') {
                    data.todos.push((unescape(teks), selesai == "1"));
                }
            }
            _ => {}
        }
    }
    data
}

pub fn simpan(data: &Data) {
    let _ = std::fs::create_dir_all(folder_data());
    let s = &data.settings;
    let mut isi = String::new();
    isi += &format!("hover_buka={}\n", s.hover_buka as u8);
    isi += &format!("lirik_notch={}\n", s.lirik_notch as u8);
    isi += &format!("tampil_baterai={}\n", s.tampil_baterai as u8);
    isi += &format!("sembunyi_fullscreen={}\n", s.sembunyi_fullscreen as u8);
    isi += &format!("pomo_menit={}\n", s.pomo_menit);
    isi += &format!("target_minum={}\n", s.target_minum);
    isi += &format!("terjemah_lirik={}\n", s.terjemah_lirik as u8);
    isi += &format!("tampil_privasi={}\n", s.tampil_privasi as u8);
    isi += &format!("hud_volume={}\n", s.hud_volume as u8);
    isi += &format!("cek_update={}\n", s.cek_update as u8);
    isi += &format!("transfer_hp={}\n", s.transfer_hp as u8);
    isi += &format!("mcp_bridge={}\n", s.mcp_bridge as u8);
    isi += &format!("mascot={}\n", s.mascot as u8);
    isi += &format!("monitor={}\n", s.monitor);
    isi += &format!("flush_notch={}\n", s.flush_notch as u8);
    isi += &format!("tanggal_idle={}\n", s.tanggal_idle as u8);
    isi += &format!("pantau_unduhan={}\n", s.pantau_unduhan as u8);
    isi += &format!("mengecil_otomatis={}\n", s.mengecil_otomatis as u8);
    isi += &format!("notifikasi_island={}\n", s.notifikasi_island as u8);
    isi += &format!("bahasa_en={}\n", s.bahasa_en as u8);
    isi += &format!("minum_ml={}\n", data.minum_ml);
    isi += &format!("minum_tanggal={}\n", data.minum_tanggal);
    isi += &format!("catatan={}\n", escape(&data.catatan));
    for (teks, selesai) in &data.todos {
        isi += &format!("todo={}|{}\n", *selesai as u8, escape(teks));
    }
    let _ = std::fs::write(berkas(), isi);
}

pub fn autostart_aktif() -> bool {
    std::process::Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "ArusinIslandNative",
        ])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn autostart_atur(aktif: bool) {
    if aktif {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "ArusinIslandNative",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &exe.to_string_lossy(),
                    "/f",
                ])
                .output();
        }
    } else {
        let _ = std::process::Command::new("reg")
            .args([
                "delete",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "ArusinIslandNative",
                "/f",
            ])
            .output();
    }
}

// ---------- Lirik LRCLIB ----------

#[derive(Default, Clone)]
pub struct Lirik {
    pub kunci: String,
    pub baris: Vec<(f64, String)>,
}

impl Lirik {
    pub fn aktif(&self, posisi: f64) -> Option<usize> {
        let mut hasil = None;
        for (i, (waktu, _)) in self.baris.iter().enumerate() {
            if *waktu <= posisi {
                hasil = Some(i);
            } else {
                break;
            }
        }
        hasil
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out += &format!("%{b:02X}"),
        }
    }
    out
}

fn ambil_url(url: &str) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::Networking::WinInet::{
        InternetCloseHandle, InternetOpenUrlW, InternetOpenW, InternetReadFile,
        INTERNET_FLAG_RELOAD, INTERNET_FLAG_SECURE, INTERNET_OPEN_TYPE_PRECONFIG,
    };
    let agent: Vec<u16> = "ArusinIslandNative/0.1\0".encode_utf16().collect();
    let url_w: Vec<u16> = format!("{url}\0").encode_utf16().collect();
    unsafe {
        let sesi = InternetOpenW(
            PCWSTR(agent.as_ptr()),
            INTERNET_OPEN_TYPE_PRECONFIG.0,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if sesi.is_null() {
            return None;
        }
        let koneksi = InternetOpenUrlW(
            sesi,
            PCWSTR(url_w.as_ptr()),
            None,
            INTERNET_FLAG_RELOAD | INTERNET_FLAG_SECURE,
            0,
        );
        if koneksi.is_null() {
            let _ = InternetCloseHandle(sesi);
            return None;
        }
        let mut isi = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let mut terbaca: u32 = 0;
            let ok = InternetReadFile(
                koneksi,
                buf.as_mut_ptr() as *mut core::ffi::c_void,
                buf.len() as u32,
                &mut terbaca,
            );
            if ok.is_err() || terbaca == 0 {
                break;
            }
            isi.extend_from_slice(&buf[..terbaca as usize]);
            if isi.len() > 512_000 {
                break;
            }
        }
        let _ = InternetCloseHandle(koneksi);
        let _ = InternetCloseHandle(sesi);
        String::from_utf8(isi).ok()
    }
}

/// Ambil string JSON sederhana: cari "kunci":"..." lalu unescape.
fn json_string(json: &str, kunci: &str) -> Option<String> {
    let pola = format!("\"{kunci}\":\"");
    let mulai = json.find(&pola)? + pola.len();
    let sisa = &json[mulai..];
    let mut out = String::new();
    let mut chars = sisa.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => {}
                Some('t') => out.push('\t'),
                Some('/') => out.push('/'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Some(ch) =
                        u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
                    {
                        out.push(ch);
                    }
                }
                Some(other) => out.push(other),
                None => return None,
            },
            _ => out.push(c),
        }
    }
    None
}

fn parse_lrc(lrc: &str) -> Vec<(f64, String)> {
    let mut hasil = Vec::new();
    for baris in lrc.lines() {
        let baris = baris.trim();
        if !baris.starts_with('[') {
            continue;
        }
        let Some(tutup) = baris.find(']') else { continue };
        let cap = &baris[1..tutup];
        let teks = baris[tutup + 1..].trim().to_string();
        let mut bagian = cap.split(':');
        let (Some(menit), Some(detik)) = (bagian.next(), bagian.next()) else {
            continue;
        };
        let (Ok(menit), Ok(detik)) = (menit.parse::<f64>(), detik.parse::<f64>()) else {
            continue;
        };
        if !teks.is_empty() {
            hasil.push((menit * 60.0 + detik, teks));
        }
    }
    hasil.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    hasil
}

pub fn ambil_lirik(judul: &str, artis: &str, album: &str, durasi: f64) -> Vec<(f64, String)> {
    let url = format!(
        "https://lrclib.net/api/get?artist_name={}&track_name={}&album_name={}&duration={}",
        url_encode(artis),
        url_encode(judul),
        url_encode(album),
        durasi.round() as i64
    );
    let Some(json) = ambil_url(&url) else {
        return Vec::new();
    };
    match json_string(&json, "syncedLyrics") {
        Some(lrc) => parse_lrc(&lrc),
        None => Vec::new(),
    }
}

// ---------- Terjemahan lirik + pengingat update ----------

/// Terjemahan baris lirik lewat MyMemory gratis tanpa key (en -> id),
/// sama seperti versi WebView. Kosong kalau gagal/sama dengan aslinya.
pub fn terjemah(teks: &str) -> String {
    let potong: String = teks.chars().take(450).collect();
    let url = format!(
        "https://api.mymemory.translated.net/get?q={}&langpair=en%7Cid",
        url_encode(&potong)
    );
    let Some(json) = ambil_url(&url) else {
        return String::new();
    };
    let hasil = json_string(&json, "translatedText").unwrap_or_default();
    if hasil.eq_ignore_ascii_case(teks) {
        String::new()
    } else {
        hasil
    }
}

/// Build native terbaru di GitHub Releases, None kalau offline.
pub fn build_native_terbaru() -> Option<u32> {
    let json = ambil_url(
        "https://api.github.com/repos/epep32/ArusinIsland/releases?per_page=10",
    )?;
    let mut terbaik: Option<u32> = None;
    for bagian in json.split("native-v0.1.0-").skip(1) {
        let angka: String = bagian.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = angka.parse::<u32>() {
            terbaik = Some(terbaik.map_or(n, |t: u32| t.max(n)));
        }
    }
    terbaik
}
