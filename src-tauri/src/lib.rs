use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, LogicalPosition, LogicalSize, Manager, Window,
};

// Ubah ukuran jendela sambil menjaga titik tengah-atas tetap di tempat,
// jadi pill mengembang ke bawah seperti Dynamic Island, bukan geser miring.
#[tauri::command]
fn atur_ukuran(window: Window, lebar: f64, tinggi: f64, monitor: Option<usize>) -> Result<(), String> {
    // Posisi terkunci: selalu tengah atas monitor utama (y=0),
    // jadi notch tidak bisa digeser ke mana pun.
    let skala = window.scale_factor().map_err(|e| e.to_string())?;
    // Cache titik tengah monitor 5 detik: enumerasi monitor tiap resize
    // bikin animasi lebar patah-patah.
    use std::sync::Mutex;
    static CACHE_MONITOR: Mutex<Option<(Option<usize>, std::time::Instant, f64)>> = Mutex::new(None);
    if let Ok(cache) = CACHE_MONITOR.lock() {
        if let Some((m, kapan, tengah)) = *cache {
            if m == monitor && kapan.elapsed() < std::time::Duration::from_secs(5) {
                window.set_size(LogicalSize::new(lebar, tinggi)).map_err(|e| e.to_string())?;
                return window.set_position(LogicalPosition::new(tengah - lebar / 2.0, 0.0)).map_err(|e| e.to_string());
            }
        }
    }
    let terpilih = monitor
        .and_then(|i| window.available_monitors().ok()?.into_iter().nth(i));
    let tengah_x = match terpilih.or(window.primary_monitor().map_err(|e| e.to_string())?) {
        Some(monitor) => {
            monitor.position().x as f64 / skala + monitor.size().width as f64 / skala / 2.0
        }
        None => {
            let pos = window.outer_position().map_err(|e| e.to_string())?;
            let lama = window.outer_size().map_err(|e| e.to_string())?;
            pos.x as f64 / skala + lama.width as f64 / skala / 2.0
        }
    };
    if let Ok(mut cache) = CACHE_MONITOR.lock() {
        *cache = Some((monitor, std::time::Instant::now(), tengah_x));
    }
    window
        .set_size(LogicalSize::new(lebar, tinggi))
        .map_err(|e| e.to_string())?;
    window
        .set_position(LogicalPosition::new(tengah_x - lebar / 2.0, 0.0))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn sembunyi(window: Window) -> Result<(), String> {
    window.hide().map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
struct MediaInfo {
    judul: String,
    artis: String,
    album: String,
    durasi: f64,
    posisi: f64,
    main: bool,
    bisa_toggle: bool,
    bisa_next: bool,
    bisa_prev: bool,
    bisa_seek: bool,
    cover: Option<String>,
    cover_kunci: String,
}

#[cfg(windows)]
fn sesi_media(
) -> Option<windows::Media::Control::GlobalSystemMediaTransportControlsSession> {
    use std::sync::Once;
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;
    static MTA: Once = Once::new();
    MTA.call_once(|| unsafe {
        let _ = windows::Win32::System::Com::CoIncrementMTAUsage();
    });
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .get()
        .ok()?;
    manager.GetCurrentSession().ok()
}


// Cover album asli dari thumbnail SMTC, dibaca jadi data URL base64.
// Hanya dibaca saat lagu berganti (frontend pegang salinannya), jadi
// tidak perlu cache di Rust yang menduplikasi string base64 di RAM.
#[cfg(windows)]
fn baca_cover(
    props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<String> {
    use windows::Security::Cryptography::CryptographicBuffer;
    use windows::Storage::Streams::{Buffer, InputStreamOptions};
    let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?;
    // Panel cover cuma 34px; thumbnail di atas 600 KB tidak sepadan RAM-nya,
    // fallback ikon nada saja.
    let ukuran = stream.Size().ok()?;
    if ukuran == 0 || ukuran > 600_000 {
        return None;
    }
    let tipe = stream
        .ContentType()
        .map(|t| t.to_string_lossy())
        .unwrap_or_else(|_| "image/jpeg".into());
    let buffer = Buffer::Create(ukuran as u32).ok()?;
    let terisi = stream
        .ReadAsync(&buffer, ukuran as u32, InputStreamOptions::None)
        .ok()?
        .get()
        .ok()?;
    let b64 = CryptographicBuffer::EncodeToBase64String(&terisi).ok()?;
    Some(format!("data:{tipe};base64,{}", b64.to_string_lossy()))
}

#[cfg(windows)]
fn baca_media(cover_kunci_punya: Option<String>) -> Option<MediaInfo> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus;
    let sesi = sesi_media()?;
    let props = sesi.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let info = sesi.GetPlaybackInfo().ok()?;
    let main = info.PlaybackStatus().ok()?
        == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let kontrol = info.Controls().ok();
    let (mut posisi, mut durasi) = (0.0, 0.0);
    if let Ok(timeline) = sesi.GetTimelineProperties() {
        let mulai = timeline.StartTime().map(|t| t.Duration).unwrap_or(0);
        let akhir = timeline.EndTime().map(|t| t.Duration).unwrap_or(0);
        let mut pos = timeline.Position().map(|t| t.Duration).unwrap_or(0);
        // Posisi SMTC bisa basi; majukan sesuai waktu sejak update terakhir.
        if main {
            if let Ok(terakhir) = timeline.LastUpdatedTime() {
                let sekarang = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() / 100)
                    .unwrap_or(0) as i64
                    + 116_444_736_000_000_000;
                pos += (sekarang - terakhir.UniversalTime).max(0);
            }
        }
        posisi = ((pos - mulai).max(0) as f64) / 10_000_000.0;
        durasi = ((akhir - mulai).max(0) as f64) / 10_000_000.0;
        if durasi > 0.0 {
            posisi = posisi.min(durasi);
        }
    }
    let judul = props.Title().map(|v| v.to_string_lossy()).unwrap_or_default();
    let artis = props.Artist().map(|v| v.to_string_lossy()).unwrap_or_default();
    let album = props
        .AlbumTitle()
        .map(|v| v.to_string_lossy())
        .unwrap_or_default();
    let cover_kunci = format!("{judul}|{artis}|{album}");
    // Data URL cover bisa ratusan KB; kirim hanya kalau lagu berganti,
    // jangan tiap poll 1 detik (bikin IPC + GC webview berat).
    let cover = if cover_kunci_punya.as_deref() == Some(cover_kunci.as_str()) {
        None
    } else {
        baca_cover(&props)
    };
    Some(MediaInfo {
        judul,
        artis,
        album,
        cover,
        cover_kunci,
        durasi,
        posisi,
        main,
        bisa_toggle: kontrol
            .as_ref()
            .and_then(|k| k.IsPlayPauseToggleEnabled().ok())
            .unwrap_or(false),
        bisa_next: kontrol
            .as_ref()
            .and_then(|k| k.IsNextEnabled().ok())
            .unwrap_or(false),
        bisa_prev: kontrol
            .as_ref()
            .and_then(|k| k.IsPreviousEnabled().ok())
            .unwrap_or(false),
        bisa_seek: kontrol
            .as_ref()
            .and_then(|k| k.IsPlaybackPositionEnabled().ok())
            .unwrap_or(false),
    })
}

#[cfg(not(windows))]
fn baca_media(cover_kunci_punya: Option<String>) -> Option<MediaInfo> {
    None
}

#[tauri::command]
async fn media_now(cover_kunci: Option<String>) -> Option<MediaInfo> {
    tauri::async_runtime::spawn_blocking(move || baca_media(cover_kunci))
        .await
        .ok()
        .flatten()
}

#[cfg(windows)]
fn kontrol_media(aksi: &str) -> bool {
    let Some(sesi) = sesi_media() else { return false };
    let hasil = match aksi {
        "toggle" => sesi.TryTogglePlayPauseAsync().and_then(|op| op.get()),
        "next" => sesi.TrySkipNextAsync().and_then(|op| op.get()),
        "prev" => sesi.TrySkipPreviousAsync().and_then(|op| op.get()),
        _ => return false,
    };
    hasil.unwrap_or(false)
}

#[cfg(not(windows))]
fn kontrol_media(_aksi: &str) -> bool {
    false
}

#[tauri::command]
async fn media_control(aksi: String) -> bool {
    tauri::async_runtime::spawn_blocking(move || kontrol_media(&aksi))
        .await
        .unwrap_or(false)
}

#[cfg(windows)]
fn seek_media(detik: f64) -> bool {
    let Some(sesi) = sesi_media() else { return false };
    // Posisi SMTC dihitung dari StartTime timeline, satuan 100ns.
    let mulai = sesi
        .GetTimelineProperties()
        .ok()
        .and_then(|t| t.StartTime().ok())
        .map(|t| t.Duration)
        .unwrap_or(0);
    // windows crate 0.58: argumennya i64 ticks 100ns, bukan TimeSpan.
    let target: i64 = mulai + (detik * 10_000_000.0) as i64;
    sesi.TryChangePlaybackPositionAsync(target)
        .and_then(|op| op.get())
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn seek_media(_detik: f64) -> bool {
    false
}

#[tauri::command]
async fn media_seek(detik: f64) -> bool {
    tauri::async_runtime::spawn_blocking(move || seek_media(detik))
        .await
        .unwrap_or(false)
}

#[derive(serde::Serialize)]
struct Baterai {
    persen: u8,
    cas: bool,
}

#[cfg(windows)]
fn baca_baterai() -> Option<Baterai> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status).ok()? };
    // 255 = tidak diketahui (PC tanpa baterai), 128 = tidak ada baterai.
    if status.BatteryLifePercent > 100 || status.BatteryFlag == 128 {
        return None;
    }
    Some(Baterai {
        persen: status.BatteryLifePercent,
        cas: status.ACLineStatus == 1,
    })
}

#[cfg(not(windows))]
fn baca_baterai() -> Option<Baterai> {
    None
}

#[tauri::command]
fn baterai() -> Option<Baterai> {
    baca_baterai()
}

#[tauri::command]
fn buka_file(jalur: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer")
            .arg(&jalur)
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    {
        let _ = jalur;
    }
    Ok(())
}

// Autostart lewat registry HKCU Run, pakai reg.exe bawaan Windows
// supaya tidak perlu plugin/dependency tambahan.
#[cfg(windows)]
fn reg(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("reg")
        .args(args)
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

#[tauri::command]
fn autostart_status() -> bool {
    #[cfg(windows)]
    {
        reg(&["query", RUN_KEY, "/v", "ArusinIsland"])
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[tauri::command]
fn autostart_atur(aktif: bool) -> bool {
    #[cfg(windows)]
    {
        if aktif {
            let exe = std::env::current_exe()
                .map(|p| format!("\"{}\"", p.display()))
                .unwrap_or_default();
            reg(&[
                "add", RUN_KEY, "/v", "ArusinIsland", "/t", "REG_SZ", "/d", &exe, "/f",
            ])
        } else {
            reg(&["delete", RUN_KEY, "/v", "ArusinIsland", "/f"])
        }
    }
    #[cfg(not(windows))]
    {
        let _ = aktif;
        false
    }
}


#[tauri::command]
fn daftar_monitor(window: Window) -> Vec<String> {
    window
        .available_monitors()
        .map(|daftar| {
            daftar
                .iter()
                .map(|m| {
                    format!(
                        "{} {}x{}",
                        m.name().cloned().unwrap_or_else(|| "Monitor".into()),
                        m.size().width,
                        m.size().height
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

#[derive(serde::Serialize)]
struct Privasi {
    kamera: bool,
    mikrofon: bool,
}

// Privacy dots: aplikasi yang sedang memakai kamera/mikrofon tercatat di
// CapabilityAccessManager dengan LastUsedTimeStop = 0.
#[cfg(windows)]
fn perangkat_aktif(perangkat: &str) -> bool {
    use std::os::windows::process::CommandExt;
    let kunci = format!(
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\{perangkat}"
    );
    let Ok(keluaran) = std::process::Command::new("reg")
        .args(["query", &kunci, "/s"])
        .creation_flags(0x0800_0000)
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

#[cfg(windows)]
fn baca_privasi() -> Privasi {
    Privasi {
        kamera: perangkat_aktif("webcam"),
        mikrofon: perangkat_aktif("microphone"),
    }
}

#[tauri::command]
async fn privasi() -> Privasi {
    // reg.exe dua proses; jalan di blocking thread, jangan blokir UI.
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(baca_privasi)
            .await
            .unwrap_or(Privasi { kamera: false, mikrofon: false })
    }
    #[cfg(not(windows))]
    {
        Privasi { kamera: false, mikrofon: false }
    }
}

#[derive(serde::Serialize)]
struct Volume {
    persen: u8,
    bisu: bool,
}

// HUD volume lewat Core Audio endpoint bawaan Windows.
#[cfg(windows)]
fn baca_volume() -> Option<Volume> {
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
        Some(Volume {
            persen: (level * 100.0).round().clamp(0.0, 100.0) as u8,
            bisu,
        })
    }
}

#[cfg(not(windows))]
fn baca_volume() -> Option<Volume> {
    None
}

#[tauri::command]
async fn volume() -> Option<Volume> {
    tauri::async_runtime::spawn_blocking(baca_volume).await.ok().flatten()
}


#[tauri::command]
fn tampil(window: Window) -> Result<(), String> {
    window.show().map_err(|e| e.to_string())
}

// Sadar fullscreen: jendela foreground menutupi seluruh layar utama
// (selain desktop) = aplikasi fullscreen, notch sembunyi dulu.
#[cfg(windows)]
fn layar_penuh_impl() -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetSystemMetrics, GetWindowRect, SM_CXSCREEN,
        SM_CYSCREEN,
    };
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return false;
        }
        let mut kelas = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut kelas);
        let nama = String::from_utf16_lossy(&kelas[..n.max(0) as usize]);
        if nama == "Progman" || nama == "WorkerW" || nama == "Shell_TrayWnd" {
            return false;
        }
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return false;
        }
        rect.left <= 0
            && rect.top <= 0
            && rect.right >= GetSystemMetrics(SM_CXSCREEN)
            && rect.bottom >= GetSystemMetrics(SM_CYSCREEN)
    }
}

#[tauri::command]
fn layar_penuh() -> bool {
    #[cfg(windows)]
    {
        layar_penuh_impl()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

// ---- Server lokal kecil (std saja, tanpa crate): transfer file HP dan
// MCP bridge. Hanya jalan kalau toggle-nya dinyalakan user. ----
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static TRANSFER_NYALA: AtomicBool = AtomicBool::new(false);
static TRANSFER_JALAN: AtomicBool = AtomicBool::new(false);
static MCP_NYALA: AtomicBool = AtomicBool::new(false);
static MCP_JALAN: AtomicBool = AtomicBool::new(false);
static MCP_STATUS: Mutex<String> = Mutex::new(String::new());
const PORT_TRANSFER: u16 = 47821;
const PORT_MCP: u16 = 47822;
const MAKS_TRANSFER: u64 = 200 * 1024 * 1024;

fn ip_lokal() -> String {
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
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(200)),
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

// Baca header HTTP, kembalikan (baris pertama, header mentah, sisa body).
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
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(120)));
    let Some((baris, kepala, sisa)) = baca_kepala(&mut stream) else { return };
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
    // Kepala part multipart: cari filename, lalu isi file sesudahnya.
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
    let nama = if nama.trim().is_empty() { "file".to_string() } else { nama };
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
    // Stream isi file, berhenti di delimiter penutup multipart.
    let penutup = format!("\r\n--{boundary}").into_bytes();
    let mut sisa_buf = buf[awal_isi..].to_vec();
    let mut tertulis: u64 = 0;
    loop {
        if let Some(pos) = sisa_buf.windows(penutup.len()).position(|w| w == penutup.as_slice()) {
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
        "<!doctype html><meta name=viewport content='width=device-width,initial-scale=1'><body style='font-family:system-ui;background:#111;color:#eee;text-align:center;padding:40px 20px'><h2>Berhasil terkirim</h2><p>{} ({} KB) masuk Downloads/ArusinIsland</p><a href=/ style='color:#2dd4bf'>kirim lagi</a>",
        nama,
        tertulis / 1024
    );
    balas(&mut stream, "200 OK", "text/html; charset=utf-8", pesan.as_bytes());
}

#[tauri::command]
fn transfer_atur(aktif: bool) -> Option<String> {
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

fn tangani_mcp(mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(10)));
    let Some((baris, kepala, mut sisa)) = baca_kepala(&mut stream) else { return };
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
                r#"{{"jsonrpc":"2.0","id":1,"result":{{"content":[{{"type":"text","text":{}}}]}}}}"#,
                serde_json::to_string(&status).unwrap_or_else(|_| "\"{}\"".into())
            )
        } else {
            r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2024-11-05","serverInfo":{"name":"arusin-island","version":"0.1.0"},"capabilities":{"tools":{}}}}"#.to_string()
        };
        balas(&mut stream, "200 OK", "application/json", jawaban.as_bytes());
        return;
    }
    let info = format!(
        "{{\"nama\":\"arusin-island\",\"status\":\"http://{}:{}/status\"}}",
        ip_lokal(),
        PORT_MCP
    );
    balas(&mut stream, "200 OK", "application/json", info.as_bytes());
}

#[tauri::command]
fn mcp_atur(aktif: bool) -> Option<String> {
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

#[tauri::command]
fn mcp_status_atur(status: String) {
    if let Ok(mut s) = MCP_STATUS.lock() {
        *s = status;
    }
}

fn tampil_sembunyi(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
        } else {
            let _ = window.show();
            let _ = window.set_focus();
        }
    }
}

// Flag WebView2 hemat RAM. UI cuma panel 380x230, tidak butuh proses GPU,
// ekstensi, sync, atau cache disk besar. Wajib sinkron dengan
// additionalBrowserArgs di tauri.conf.json (itu yang benar-benar dipakai
// Tauri/wry; env di bawah cadangan karena WebView2 bisa mengabaikan env
// kalau aplikasi mengirim argumennya sendiri). Daftar --disable-features
// menyertakan default wry (msWebOOUI,msPdfOOUI,msSmartScreenProtection)
// supaya tidak hidup lagi. Batas bawah tetap puluhan MB: ini Chromium,
// bukan native seperti luna-land.
const FLAG_WEBVIEW_HEMAT: &str = "--disable-gpu --disable-extensions \
    --disable-background-networking --disable-component-update \
    --disable-default-apps --disable-sync --disable-domain-reliability \
    --disable-client-side-phishing-detection --safebrowsing-disable-auto-update \
    --disable-breakpad --disable-gpu-shader-disk-cache --no-first-run --no-pings \
    --enable-low-end-device-mode --renderer-process-limit=1 \
    --disk-cache-size=1048576 --media-cache-size=1048576 \
    --js-flags=--max-old-space-size=64 \
    --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate,MediaRouter,OptimizationHints,AutofillServerCommunication,BackForwardCache,CalculateNativeWinOcclusion";

pub fn run() {
    // Set sebelum Tauri/WebView2 jalan, gabung dengan isi env yang sudah ada.
    #[cfg(windows)]
    {
        let lama = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
        if !lama.contains("--disable-gpu") {
            let gabung = if lama.trim().is_empty() {
                FLAG_WEBVIEW_HEMAT.to_string()
            } else {
                format!("{lama} {FLAG_WEBVIEW_HEMAT}")
            };
            std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", gabung);
        }
    }
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![atur_ukuran, sembunyi, tampil, layar_penuh, transfer_atur, mcp_atur, mcp_status_atur, media_now, media_control, media_seek, baterai, buka_file, autostart_status, autostart_atur, daftar_monitor, privasi, volume])
        .setup(|app| {
            // Posisikan pill di tengah atas monitor utama.
            if let Some(window) = app.get_webview_window("main") {
                if let Ok(Some(monitor)) = window.primary_monitor() {
                    let skala = monitor.scale_factor();
                    let lebar_layar = monitor.size().width as f64 / skala;
                    let x_layar = monitor.position().x as f64 / skala;
                    let _ = window.set_position(LogicalPosition::new(
                        x_layar + (lebar_layar - 200.0) / 2.0,
                        0.0,
                    ));
                }
            }

            let tampil = MenuItem::with_id(app, "tampil", "Tampil / Sembunyi", true, None::<&str>)?;
            let minimal = MenuItem::with_id(app, "minimal", "Mode Minimal", true, None::<&str>)?;
            let mascot = MenuItem::with_id(app, "mascot", "Mode Mascot", true, None::<&str>)?;
            let setting = MenuItem::with_id(app, "setting", "Setting", true, None::<&str>)?;
            let keluar = MenuItem::with_id(app, "keluar", "Keluar", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&tampil, &minimal, &mascot, &setting, &keluar])?;
            TrayIconBuilder::with_id("arusin-island")
                .icon(app.default_window_icon().cloned().unwrap_or_else(|| tauri::image::Image::new_owned(vec![0, 0, 0, 0], 1, 1)))
                .tooltip("Arusin Island")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "tampil" => tampil_sembunyi(app),
                    "minimal" => { let _ = app.emit("tray-mode", "minimal"); }
                    "mascot" => { let _ = app.emit("tray-mode", "mascot"); }
                    "setting" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                        let _ = app.emit("tray-setting", ());
                    }
                    "keluar" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        tampil_sembunyi(tray.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("gagal menjalankan Arusin Island");
}
