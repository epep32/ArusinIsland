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
        .invoke_handler(tauri::generate_handler![atur_ukuran, mulai_drag, sembunyi])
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
