// Fitur tambahan native: privacy dots, HUD volume, transfer file HP,
// MCP bridge. Server hanya jalan kalau toggle-nya nyala (default mati
// = nol beban). Kode ditulis sendiri, pola sama dengan versi WebView.
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub static PRIVASI_NYALA: AtomicBool = AtomicBool::new(true);
pub static HUD_NYALA: AtomicBool = AtomicBool::new(true);
static TRANSFER_NYALA: AtomicBool = AtomicBool::new(false);
static TRANSFER_JALAN: AtomicBool = AtomicBool::new(false);
static MCP_NYALA: AtomicBool = AtomicBool::new(false);
static MCP_JALAN: AtomicBool = AtomicBool::new(false);
static MCP_STATUS: Mutex<String> = Mutex::new(String::new());
pub const PORT_TRANSFER: u16 = 47821;
pub const PORT_MCP: u16 = 47822;
const MAKS_TRANSFER: u64 = 200 * 1024 * 1024;

#[derive(Default)]
pub struct StatusFitur {
    pub kamera: bool,
    pub mikrofon: bool,
    pub hud: Option<(String, Instant)>,
}

pub type StatusBersama = Arc<Mutex<StatusFitur>>;

// ---------- privacy dots + HUD volume ----------

fn perangkat_aktif(perangkat: &str) -> bool {
    use std::os::windows::process::CommandExt;
    let kunci = format!(
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\{perangkat}"
    );
    let Ok(keluaran) = std::process::Command::new("reg")
        .args(["query", &kunci, "/s"])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
    else {
        return false;
    };
    let teks = String::from_utf8_lossy(&keluaran.stdout);
    let mut mulai_aktif = false;
    for baris in teks.lines() {
        if baris.contains("LastUsedTimeStart") && !baris.trim_end().ends_with("0x0") {
            mulai_aktif = true;
        }
        if baris.contains("LastUsedTimeStop") && baris.trim_end().ends_with("0x0") && mulai_aktif {
            return true;
        }
        if baris.starts_with("HKEY") {
            mulai_aktif = false;
        }
    }
    false
}

fn baca_volume() -> Option<(u8, bool)> {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CoIncrementMTAUsage, CLSCTX_ALL};
    use std::sync::Once;
    static MTA: Once = Once::new();
    MTA.call_once(|| unsafe {
        let _ = CoIncrementMTAUsage();
    });
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let perangkat = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let endpoint: IAudioEndpointVolume = perangkat.Activate(CLSCTX_ALL, None).ok()?;
        let level = endpoint.GetMasterVolumeLevelScalar().ok()?;
        let bisu = endpoint.GetMute().ok()?.as_bool();
        Some(((level * 100.0).round().clamp(0.0, 100.0) as u8, bisu))
    }
}

/// Thread poll ringan: volume tiap 700ms (HUD), privasi tiap ~8 detik
/// (spawn reg.exe, makanya jarang). Keduanya cuma jalan kalau
/// toggle-nya nyala.
pub fn mulai_poll_fitur(status: StatusBersama) {
    std::thread::spawn(move || {
        let mut volume_terakhir: Option<i32> = None;
        let mut putaran: u64 = 0;
        loop {
            putaran += 1;
            if HUD_NYALA.load(Ordering::SeqCst) {
                if let Some((persen, bisu)) = baca_volume() {
                    let kunci = if bisu { -1 } else { persen as i32 };
                    if let Some(sebelum) = volume_terakhir {
                        if kunci != sebelum {
                            if let Ok(mut s) = status.lock() {
                                s.hud = Some((
                                    if bisu {
                                        "bisu".to_string()
                                    } else {
                                        format!("volume {persen}%")
                                    },
                                    Instant::now() + Duration::from_millis(1600),
                                ));
                            }
                        }
                    }
                    volume_terakhir = Some(kunci);
                }
            } else {
                volume_terakhir = None;
            }
            if putaran % 12 == 1 {
                let (kamera, mikrofon) = if PRIVASI_NYALA.load(Ordering::SeqCst) {
                    (perangkat_aktif("webcam"), perangkat_aktif("microphone"))
                } else {
                    (false, false)
                };
                if let Ok(mut s) = status.lock() {
                    s.kamera = kamera;
                    s.mikrofon = mikrofon;
                }
            }
            std::thread::sleep(Duration::from_millis(700));
        }
    });
}

// ---------- server lokal transfer + MCP ----------

pub fn ip_lokal() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("8.8.8.8:80")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".into())
}

fn mulai_server(
    port: u16,
    nyala: &'static AtomicBool,
    jalan: &'static AtomicBool,
    tangani: fn(TcpStream),
) -> bool {
    if jalan.swap(true, Ordering::SeqCst) {
        return true;
    }
    let listener = match TcpListener::bind(("0.0.0.0", port)) {
        Ok(l) => l,
        Err(_) => {
            jalan.store(false, Ordering::SeqCst);
            return false;
        }
    };
    let _ = listener.set_nonblocking(true);
    std::thread::spawn(move || {
        while nyala.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    std::thread::spawn(move || tangani(stream));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(200)),
            }
        }
        jalan.store(false, Ordering::SeqCst);
    });
    true
}

fn balas(stream: &mut TcpStream, status: &str, tipe: &str, isi: &[u8]) {
    let kepala = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {tipe}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        isi.len()
    );
    let _ = stream.write_all(kepala.as_bytes());
    let _ = stream.write_all(isi);
}

fn baca_kepala(stream: &mut TcpStream) -> Option<(String, String, Vec<u8>)> {
    let mut buf = Vec::new();
    let mut potong = [0u8; 4096];
    loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let kepala = String::from_utf8_lossy(&buf[..pos]).into_owned();
            let baris = kepala.lines().next().unwrap_or("").to_string();
            return Some((baris, kepala, buf[pos + 4..].to_vec()));
        }
        if buf.len() > 16384 {
            return None;
        }
        match stream.read(&mut potong) {
            Ok(0) | Err(_) => return None,
            Ok(n) => buf.extend_from_slice(&potong[..n]),
        }
    }
}

fn nilai_header<'a>(kepala: &'a str, nama: &str) -> Option<&'a str> {
    kepala.lines().skip(1).find_map(|l| {
        let (k, v) = l.split_once(':')?;
        if k.trim().eq_ignore_ascii_case(nama) {
            Some(v.trim())
        } else {
            None
        }
    })
}

const HALAMAN_UPLOAD: &str = "<!doctype html><meta name=viewport content='width=device-width,initial-scale=1'><title>Arusin Island</title><body style='font-family:system-ui;background:#111;color:#eee;text-align:center;padding:40px 20px'><h2>Kirim file ke PC</h2><form method=post action=/upload enctype=multipart/form-data><input type=file name=file required><br><br><button style='padding:12px 28px;border-radius:99px;border:0;font-size:16px'>Kirim</button></form><p style='color:#888'>maks 200 MB, WiFi yang sama</p>";

fn tangani_transfer(mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));
    let Some((baris, kepala, sisa)) = baca_kepala(&mut stream) else {
        return;
    };
    if baris.starts_with("GET ") {
        balas(&mut stream, "200 OK", "text/html; charset=utf-8", HALAMAN_UPLOAD.as_bytes());
        return;
    }
    if !baris.starts_with("POST /upload") {
        balas(&mut stream, "404 Not Found", "text/plain", b"tidak ada");
        return;
    }
    let total: u64 = nilai_header(&kepala, "content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if total == 0 || total > MAKS_TRANSFER + 65536 {
        balas(&mut stream, "413 Payload Too Large", "text/plain", b"file kegedean, maks 200 MB");
        return;
    }
    let boundary = nilai_header(&kepala, "content-type")
        .and_then(|v| v.split("boundary=").nth(1))
        .unwrap_or("")
        .trim()
        .to_string();
    if boundary.is_empty() {
        balas(&mut stream, "400 Bad Request", "text/plain", b"boundary kosong");
        return;
    }
    let mut buf = sisa;
    let mut potong = [0u8; 8192];
    let awal_isi = loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
        if buf.len() > 65536 {
            balas(&mut stream, "400 Bad Request", "text/plain", b"part tidak valid");
            return;
        }
        match stream.read(&mut potong) {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(&potong[..n]),
        }
    };
    let kepala_part = String::from_utf8_lossy(&buf[..awal_isi]).into_owned();
    let nama_mentah = kepala_part
        .split("filename=\"")
        .nth(1)
        .and_then(|v| v.split('"').next())
        .unwrap_or("file");
    let nama: String = nama_mentah
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("file")
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        .collect();
    let nama = if nama.trim().is_empty() {
        "file".to_string()
    } else {
        nama
    };
    let folder = std::env::var_os("USERPROFILE")
        .map(|h| std::path::PathBuf::from(h).join("Downloads").join("ArusinIsland"))
        .unwrap_or_else(std::env::temp_dir);
    if std::fs::create_dir_all(&folder).is_err() {
        balas(&mut stream, "500 Internal Server Error", "text/plain", b"folder gagal dibuat");
        return;
    }
    let mut tujuan = folder.join(&nama);
    let mut nomor = 1;
    while tujuan.exists() {
        let batang = std::path::Path::new(&nama)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".into());
        let ext = std::path::Path::new(&nama)
            .extension()
            .map(|s| format!(".{}", s.to_string_lossy()))
            .unwrap_or_default();
        tujuan = folder.join(format!("{batang} ({nomor}){ext}"));
        nomor += 1;
    }
    let Ok(mut berkas) = std::fs::File::create(&tujuan) else {
        balas(&mut stream, "500 Internal Server Error", "text/plain", b"file gagal dibuat");
        return;
    };
    // Stream isi file ke disk, berhenti di delimiter penutup multipart.
    let penutup = format!("\r\n--{boundary}").into_bytes();
    let mut sisa_buf = buf[awal_isi..].to_vec();
    let mut tertulis: u64 = 0;
    loop {
        if let Some(pos) = sisa_buf
            .windows(penutup.len())
            .position(|w| w == penutup.as_slice())
        {
            let _ = berkas.write_all(&sisa_buf[..pos]);
            tertulis += pos as u64;
            break;
        }
        if sisa_buf.len() > penutup.len() {
            let aman = sisa_buf.len() - penutup.len();
            if berkas.write_all(&sisa_buf[..aman]).is_err() {
                return;
            }
            tertulis += aman as u64;
            sisa_buf.drain(..aman);
            if tertulis > MAKS_TRANSFER {
                drop(berkas);
                let _ = std::fs::remove_file(&tujuan);
                balas(&mut stream, "413 Payload Too Large", "text/plain", b"file kegedean, maks 200 MB");
                return;
            }
        }
        match stream.read(&mut potong) {
            Ok(0) | Err(_) => break,
            Ok(n) => sisa_buf.extend_from_slice(&potong[..n]),
        }
    }
    let pesan = format!(
        "<!doctype html><meta name=viewport content='width=device-width,initial-scale=1'><body style='font-family:system-ui;background:#111;color:#eee;text-align:center;padding:40px 20px'><h2>Berhasil terkirim</h2><p>{} ({} KB) masuk Downloads/ArusinIsland</p><a href=/ style='color:#35c4b5'>kirim lagi</a>",
        nama,
        tertulis / 1024
    );
    balas(&mut stream, "200 OK", "text/html; charset=utf-8", pesan.as_bytes());
}

pub fn transfer_atur(aktif: bool) -> Option<String> {
    TRANSFER_NYALA.store(aktif, Ordering::SeqCst);
    if !aktif {
        return None;
    }
    if mulai_server(PORT_TRANSFER, &TRANSFER_NYALA, &TRANSFER_JALAN, tangani_transfer) {
        Some(format!("http://{}:{}", ip_lokal(), PORT_TRANSFER))
    } else {
        None
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn tangani_mcp(mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let Some((baris, kepala, mut sisa)) = baca_kepala(&mut stream) else {
        return;
    };
    let status = MCP_STATUS
        .lock()
        .map(|s| if s.is_empty() { "{}".to_string() } else { s.clone() })
        .unwrap_or_else(|_| "{}".into());
    if baris.starts_with("GET /status") {
        balas(&mut stream, "200 OK", "application/json", status.as_bytes());
        return;
    }
    if baris.starts_with("POST ") {
        let total: usize = nilai_header(&kepala, "content-length")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
            .min(65536);
        let mut potong = [0u8; 4096];
        while sisa.len() < total {
            match stream.read(&mut potong) {
                Ok(0) | Err(_) => break,
                Ok(n) => sisa.extend_from_slice(&potong[..n]),
            }
        }
        let isi = String::from_utf8_lossy(&sisa);
        // MCP sederhana lewat HTTP JSON: initialize, tools/list, tools/call.
        let jawaban = if isi.contains("tools/list") {
            r#"{"jsonrpc":"2.0","id":1,"result":{"tools":[{"name":"status_arusin","description":"Status musik, pomodoro, todo, minum Arusin Island","inputSchema":{"type":"object","properties":{}}}]}}"#.to_string()
        } else if isi.contains("tools/call") {
            format!(
                r#"{{"jsonrpc":"2.0","id":1,"result":{{"content":[{{"type":"text","text":"{}"}}]}}}}"#,
                json_escape(&status)
            )
        } else {
            r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2024-11-05","serverInfo":{"name":"arusin-island-native","version":"0.1.0"},"capabilities":{"tools":{}}}}"#.to_string()
        };
        balas(&mut stream, "200 OK", "application/json", jawaban.as_bytes());
        return;
    }
    let info = format!(
        "{{\"nama\":\"arusin-island-native\",\"status\":\"http://{}:{}/status\"}}",
        ip_lokal(),
        PORT_MCP
    );
    balas(&mut stream, "200 OK", "application/json", info.as_bytes());
}

pub fn mcp_atur(aktif: bool) -> Option<String> {
    MCP_NYALA.store(aktif, Ordering::SeqCst);
    if !aktif {
        return None;
    }
    if mulai_server(PORT_MCP, &MCP_NYALA, &MCP_JALAN, tangani_mcp) {
        Some(format!("http://{}:{}", ip_lokal(), PORT_MCP))
    } else {
        None
    }
}

pub fn mcp_status_atur(status: String) {
    if let Ok(mut s) = MCP_STATUS.lock() {
        *s = status;
    }
}

pub fn json_teks(s: &str) -> String {
    format!("\"{}\"", json_escape(s))
}
