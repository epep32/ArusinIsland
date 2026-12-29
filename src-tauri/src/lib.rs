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
// Di-cache per lagu supaya poll tiap detik tidak membaca stream berulang.
#[cfg(windows)]
fn baca_cover(
    props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
    kunci: &str,
) -> Option<String> {
    use std::sync::Mutex;
    use windows::Security::Cryptography::CryptographicBuffer;
    use windows::Storage::Streams::{Buffer, InputStreamOptions};
    static CACHE: Mutex<Option<(String, Option<String>)>> = Mutex::new(None);
    if let Ok(cache) = CACHE.lock() {
        if let Some((k, v)) = &*cache {
            if k == kunci {
                return v.clone();
            }
        }
    }
    let hasil = (|| {
        let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?;
        let ukuran = stream.Size().ok()?;
        if ukuran == 0 || ukuran > 3_000_000 {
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
    })();
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some((kunci.to_string(), hasil.clone()));
    }
    hasil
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
        baca_cover(&props, &cover_kunci)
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

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![atur_ukuran, sembunyi, media_now, media_control, media_seek, baterai, buka_file, autostart_status, autostart_atur, daftar_monitor, privasi, volume])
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
