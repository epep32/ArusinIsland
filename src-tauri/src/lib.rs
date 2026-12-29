use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    LogicalPosition, LogicalSize, Manager, Window,
};

// Ubah ukuran jendela sambil menjaga titik tengah-atas tetap di tempat,
// jadi pill mengembang ke bawah seperti Dynamic Island, bukan geser miring.
#[tauri::command]
fn atur_ukuran(window: Window, lebar: f64, tinggi: f64) -> Result<(), String> {
    let skala = window.scale_factor().map_err(|e| e.to_string())?;
    let pos = window.outer_position().map_err(|e| e.to_string())?;
    let lama = window.outer_size().map_err(|e| e.to_string())?;
    let tengah_x = pos.x as f64 / skala + lama.width as f64 / skala / 2.0;
    window
        .set_size(LogicalSize::new(lebar, tinggi))
        .map_err(|e| e.to_string())?;
    window
        .set_position(LogicalPosition::new(
            tengah_x - lebar / 2.0,
            pos.y as f64 / skala,
        ))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn mulai_drag(window: Window) -> Result<(), String> {
    window.start_dragging().map_err(|e| e.to_string())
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
        .join()
        .ok()?;
    manager.GetCurrentSession().ok()
}

#[cfg(windows)]
fn baca_media() -> Option<MediaInfo> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus;
    let sesi = sesi_media()?;
    let props = sesi.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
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
    Some(MediaInfo {
        judul: props.Title().map(|v| v.to_string_lossy()).unwrap_or_default(),
        artis: props.Artist().map(|v| v.to_string_lossy()).unwrap_or_default(),
        album: props
            .AlbumTitle()
            .map(|v| v.to_string_lossy())
            .unwrap_or_default(),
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
    })
}

#[cfg(not(windows))]
fn baca_media() -> Option<MediaInfo> {
    None
}

#[tauri::command]
async fn media_now() -> Option<MediaInfo> {
    tauri::async_runtime::spawn_blocking(baca_media)
        .await
        .ok()
        .flatten()
}

#[cfg(windows)]
fn kontrol_media(aksi: &str) -> bool {
    let Some(sesi) = sesi_media() else { return false };
    let hasil = match aksi {
        "toggle" => sesi.TryTogglePlayPauseAsync().and_then(|op| op.join()),
        "next" => sesi.TrySkipNextAsync().and_then(|op| op.join()),
        "prev" => sesi.TrySkipPreviousAsync().and_then(|op| op.join()),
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
        .invoke_handler(tauri::generate_handler![atur_ukuran, mulai_drag, sembunyi, media_now, media_control])
        .setup(|app| {
            // Posisikan pill di tengah atas monitor utama.
            if let Some(window) = app.get_webview_window("main") {
                if let Ok(Some(monitor)) = window.primary_monitor() {
                    let skala = monitor.scale_factor();
                    let lebar_layar = monitor.size().width as f64 / skala;
                    let x_layar = monitor.position().x as f64 / skala;
                    let _ = window.set_position(LogicalPosition::new(
                        x_layar + (lebar_layar - 190.0) / 2.0,
                        10.0,
                    ));
                }
            }

            let tampil = MenuItem::with_id(app, "tampil", "Tampil / Sembunyi", true, None::<&str>)?;
            let keluar = MenuItem::with_id(app, "keluar", "Keluar", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&tampil, &keluar])?;
            TrayIconBuilder::with_id("arusin-island")
                .icon(app.default_window_icon().cloned().expect("ikon bawaan"))
                .tooltip("Arusin Island")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "tampil" => tampil_sembunyi(app),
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
