// Arusin Island Native — Rust + Win32 murni, tanpa Tauri/WebView.
// Notch hitam nempel tengah atas layar, digambar pakai GDI.
// Terinspirasi konsep luna-land dan tampilan Nusa Notch,
// kode ditulis sendiri dari nol.
#![windows_subsystem = "windows"]

mod data;
mod fitur;
mod font_poppins;
mod media;

use data::{Data, Lirik};
use media::Media;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;
const WM_MOUSELEAVE: u32 = 0x02A3;
const TIMER_TICK: usize = 1;
const TIMER_LAMBAT: usize = 2;
/// Build native ini; pengingat update membandingkan dengan rilis.
const BUILD_NATIVE: u32 = 16;

const LEBAR_PANEL: i32 = 412;
const TINGGI_NOTCH: i32 = 34;

// Tinggi panel per tab kayak luna-land: musik pendek lebar,
// lirik/setting lebih tinggi, sisanya sedang.
fn tinggi_panel(app: &App) -> i32 {
    match app.tab {
        0 => if app.pin { 212 } else { 188 },
        1 => 272,
        _ => 240,
    }
}
// Mengecil Otomatis luna: pill jadi tipis (klik 2x / jendela penuh).
fn tinggi_notch(app: &App) -> i32 {
    if app.tipis || app.tipis_otomatis { 20 } else { TINGGI_NOTCH }
}
const LEBAR_SETTING: i32 = 900;
const TINGGI_SETTING: i32 = 640;
const NAMA_TAB: [&str; 9] = [
    "musik", "lirik", "fokus", "minum", "todo", "shelf", "catatan", "notif", "setting",
];

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}
// Palet sama dengan versi WebView: hitam pekat, kartu #1c1c1e,
// kartu terang #2c2c2e, teks abu bertingkat. COLORREF itu BGR.
const HITAM: COLORREF = COLORREF(0x00060606); // #060606 hitam murni luna
const PUTIH: COLORREF = COLORREF(0x00f7f5f5); // #f5f5f7
const ABU: COLORREF = COLORREF(0x00a6a1a1); // #a1a1a6
const ABU_TAB: COLORREF = COLORREF(0x00938e8e); // #8e8e93
const ABU_REDUP: COLORREF = COLORREF(0x00736e6e); // #6e6e73
const ABU_GELAP: COLORREF = COLORREF(0x00262626); // #262626
const KARTU: COLORREF = COLORREF(0x00171717); // #171717
const COVER_BG: COLORREF = COLORREF(0x001e1e1e); // #1e1e1e
const TEAL: COLORREF = COLORREF(0x00b5c435); // #35c4b5 dibalik BGR
const MERAH: COLORREF = COLORREF(0x004545e0);

#[derive(Clone, Copy, PartialEq)]
enum Aksi {
    Tab(usize),
    ToggleMusik,
    Next,
    Prev,
    Seek,
    PomoToggle,
    PomoReset,
    MinumTambah,
    MinumReset,
    TodoToggle(usize),
    TodoHapus(usize),
    Setting(usize),
    Kecilkan,
    Sembunyi,
    NotifBersihkan,
    ShelfBuka(usize),
    BukaUpdate,
    // Jendela setting terpisah gaya luna-land.
    SetKat(usize),
    SetFlush(bool),
    SetBahasa(bool),
    SetPomo(u32),
    BukaIsland,
}

struct App {
    hwnd: HWND,
    terbuka: bool,
    pin: bool,
    anim: f32, // 0 notch, 1 panel
    tab: usize,
    di_dalam: bool,
    keluar_sejak: Option<Instant>,
    lebar_notch_anim: f32,
    lebar_notch_target_terakhir: f32,
    timer_ms: u32,
    terakhir_tick: Instant,
    ukuran_terpasang: (i32, i32),
    skala: f32,
    hover_tab: Option<usize>,
    set_kat: usize,
    tanda_terakhir: String,
    media: Arc<Mutex<Media>>,
    lirik: Arc<Mutex<Lirik>>,
    data: Data,
    pomo_sisa: u64, // detik
    pomo_jalan: bool,
    pomo_terakhir: Instant,
    baterai: Option<(u8, bool)>,
    baterai_diingatkan: bool,
    notif: Vec<String>,
    input: String,
    hits: Vec<(RECT, Aksi)>,
    tersembunyi: bool,
    fullscreen_sembunyi: bool,
    tick: u64,
    autostart: bool,
    status_fitur: fitur::StatusBersama,
    terjemah_cache: std::collections::HashMap<String, String>,
    terjemah_pending: String,
    terjemah_hasil: Arc<Mutex<Option<(String, String)>>>,
    update_slot: Arc<Mutex<Option<u32>>>,
    update_build: Option<u32>,
    transfer_alamat: Option<String>,
    mcp_alamat: Option<String>,
    monitor_rect: RECT,
    setting_hwnd: HWND,
    setting_hits: Vec<(RECT, Aksi)>,
    tipis: bool,
    tipis_otomatis: bool,
    unduhan_aktif: bool,
}

// Lebar segmen pill kecil, dipakai bareng buat target lebar dan
// gambar biar isinya selalu di tengah kayak versi WebView/luna:
// [mascot/titik/eq] [lirik/jam] [hud] [sisa fokus] [privasi] [baterai]
struct Segmen {
    kiri: i32,
    teks: i32,
    hud: i32,
    pomo: i32,
    privasi: i32,
    baterai: i32,
    unduhan: i32,
}

fn hud_teks(app: &App) -> Option<String> {
    if !app.data.settings.hud_volume {
        return None;
    }
    let s = app.status_fitur.lock().ok()?;
    match &s.hud {
        Some((teks, sampai)) if *sampai > Instant::now() => Some(teks.clone()),
        _ => None,
    }
}

fn privasi_aktif(app: &App) -> (bool, bool) {
    if !app.data.settings.tampil_privasi {
        return (false, false);
    }
    app.status_fitur
        .lock()
        .map(|s| (s.kamera, s.mikrofon))
        .unwrap_or((false, false))
}

fn segmen_notch(app: &App, m: &Media) -> Segmen {
    // Logo Arusin selalu di kiri pill kayak luna (logo + jam +
    // baterai), mascot/eq menyusul kalau aktif.
    let kiri = 24
        + if app.data.settings.mascot {
            10 + 19 + if m.ada && m.main { 31 } else { 0 }
        } else if m.ada && m.main {
            10 + 21
        } else {
            0
        };
    let (kamera, mikrofon) = privasi_aktif(app);
    Segmen {
        kiri,
        teks: lebar_teks(&teks_notch(app, m), 15, true),
        hud: hud_teks(app).map(|t| lebar_teks(&t, 12, true)).unwrap_or(0),
        pomo: if app.pomo_jalan {
            lebar_teks(&format!("{:02}:{:02}", app.pomo_sisa / 60, app.pomo_sisa % 60), 13, true)
        } else {
            0
        },
        privasi: (kamera as i32 + mikrofon as i32) * 11 - if kamera && mikrofon { 4 } else { 0 },
        unduhan: if app.data.settings.pantau_unduhan && app.unduhan_aktif {
            lebar_teks("unduhan", 11, true)
        } else {
            0
        },
        baterai: if app.data.settings.tampil_baterai {
            match app.baterai {
                Some((persen, _)) => 20 + 4 + lebar_teks(&format!("{persen}%"), 11, true),
                None => 0,
            }
        } else {
            0
        },
    }
}

fn lebar_notch_target(app: &App) -> i32 {
    let m = app.media.lock().map(|m| m.clone()).unwrap_or_default();
    let seg = segmen_notch(app, &m);
    let mut lebar = 28 + seg.kiri + 10 + seg.teks;
    for tambahan in [seg.hud, seg.pomo, seg.privasi, seg.unduhan, seg.baterai] {
        if tambahan > 0 {
            lebar += 10 + tambahan;
        }
    }
    let layar = app.monitor_rect.right - app.monitor_rect.left;
    let layar = if layar > 0 {
        layar
    } else {
        unsafe { GetSystemMetrics(SM_CXSCREEN) }
    };
    let maks = ((layar as f32 / app.skala.max(0.5)) as i32 - 40).clamp(320, 640);
    lebar.clamp(136, maks)
}

fn teks_notch(app: &App, m: &Media) -> String {
    if app.tipis || app.tipis_otomatis {
        return jam_sekarang().0;
    }
    if m.ada && !m.judul.is_empty() {
        if app.data.settings.lirik_notch {
            if let Ok(l) = app.lirik.lock() {
                if let Some(i) = l.aktif(m.posisi_sekarang()) {
                    return l.baris[i].1.clone();
                }
            }
        }
        return m.judul.clone();
    }
    let (jam, tanggal, _) = jam_sekarang();
    if app.data.settings.tanggal_idle {
        format!("{jam} · {tanggal}")
    } else {
        jam
    }
}

fn jam_sekarang() -> (String, String, String) {
    // (jam "17.32", tanggal "Selasa, 29 Des", kunci tanggal "2026-12-29")
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe { GetLocalTime() };
    let hari = [
        "Minggu", "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu",
    ][(t.wDayOfWeek as usize) % 7];
    let bulan = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ][((t.wMonth.max(1) - 1) as usize) % 12];
    (
        format!("{:02}:{:02}", t.wHour, t.wMinute),
        format!("{hari}, {} {bulan}", t.wDay),
        format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay),
    )
}

fn ukuran_logis(app: &App) -> (i32, i32) {
    let t = app.anim.clamp(0.0, 1.0);
    // ease-out cubic: cepat di awal, meluncur berhenti kayak luna.
    let e = 1.0 - (1.0 - t).powi(3);
    let w = app.lebar_notch_anim + (LEBAR_PANEL as f32 - app.lebar_notch_anim) * e;
    let h = tinggi_notch(app) as f32 + (tinggi_panel(app) as f32 - tinggi_notch(app) as f32) * e;
    (w.round() as i32, h.round() as i32)
}

fn ukuran_sekarang(app: &App) -> (i32, i32) {
    let (w, h) = ukuran_logis(app);
    (
        (w as f32 * app.skala).round() as i32,
        (h as f32 * app.skala).round() as i32,
    )
}


// ---------- multi-monitor ----------

unsafe extern "system" fn kumpul_monitor(
    _hmon: HMONITOR,
    _hdc: HDC,
    rect_monitor: *mut RECT,
    data: LPARAM,
) -> windows::Win32::Foundation::BOOL {
    let daftar = &mut *(data.0 as *mut Vec<RECT>);
    daftar.push(*rect_monitor);
    windows::Win32::Foundation::BOOL(1)
}

fn daftar_monitor() -> Vec<RECT> {
    let mut daftar: Vec<RECT> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(kumpul_monitor),
            LPARAM(&mut daftar as *mut Vec<RECT> as isize),
        );
    }
    if daftar.is_empty() {
        let w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        daftar.push(rect(0, 0, w, h));
    }
    daftar
}

fn monitor_terpilih(app: &App) -> RECT {
    let daftar = daftar_monitor();
    daftar
        .get(app.data.settings.monitor)
        .copied()
        .unwrap_or(daftar[0])
}

fn pasang_posisi(app: &mut App, paksa: bool) {
    let (w, h) = ukuran_sekarang(app);
    if !paksa && app.ukuran_terpasang == (w, h) {
        return;
    }
    app.ukuran_terpasang = (w, h);
    app.monitor_rect = monitor_terpilih(app);
    let x = app.monitor_rect.left + (app.monitor_rect.right - app.monitor_rect.left - w) / 2;
    // Dynamic Pill melayang 10px; Flush Notch nempel rata tepi atas.
    let y = app.monitor_rect.top
        + if app.data.settings.flush_notch { 0 } else { (10.0 * app.skala).round() as i32 };
    unsafe {
        let _ = SetWindowPos(
            app.hwnd,
            HWND_TOPMOST,
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        // Sudut membulat semua sisi kayak luna-land: pill kecil
        // radius penuh, panel radius besar 26.
        let r_logis = if app.anim < 0.55 { h as f32 / app.skala / 2.0 } else { 28.0 };
        let r = (r_logis * app.skala).round() as i32;
        if app.data.settings.flush_notch {
            // Sudut atas siku, bawah membulat: gabung rect atas + roundrect.
            let atas = CreateRectRgn(0, 0, w + 1, r + 1);
            let bulat = CreateRoundRectRgn(0, 0, w + 1, h + 1, r * 2, r * 2);
            CombineRgn(atas, atas, bulat, RGN_OR);
            let _ = DeleteObject(bulat);
            SetWindowRgn(app.hwnd, atas, true);
        } else {
            let bulat = CreateRoundRectRgn(0, 0, w + 1, h + 1, r * 2, r * 2);
            SetWindowRgn(app.hwnd, bulat, true);
        }
    }
}

fn gambar_ulang(app: &App) {
    unsafe {
        let _ = InvalidateRect(app.hwnd, None, false);
    }
}

// ---------- helper GDI ----------

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn isi_rect(hdc: HDC, r: RECT, warna: COLORREF) {
    unsafe {
        let brush = CreateSolidBrush(warna);
        FillRect(hdc, &r, brush);
        let _ = DeleteObject(brush);
    }
}

fn kotak_bulat(hdc: HDC, r: RECT, radius: i32, isi: Option<COLORREF>, garis: Option<COLORREF>) {
    unsafe {
        let brush = match isi {
            Some(c) => CreateSolidBrush(c),
            None => HBRUSH(GetStockObject(NULL_BRUSH).0),
        };
        let pen = match garis {
            Some(c) => CreatePen(PS_SOLID, 1, c),
            None => HPEN(GetStockObject(NULL_PEN).0),
        };
        let brush_lama = SelectObject(hdc, brush);
        let pen_lama = SelectObject(hdc, pen);
        let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
        SelectObject(hdc, brush_lama);
        SelectObject(hdc, pen_lama);
        if isi.is_some() {
            let _ = DeleteObject(brush);
        }
        if garis.is_some() {
            let _ = DeleteObject(pen);
        }
    }
}

fn garis(hdc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, warna: COLORREF, tebal: i32) {
    unsafe {
        let pen = CreatePen(PS_SOLID, tebal, warna);
        let lama = SelectObject(hdc, pen);
        let _ = MoveToEx(hdc, x1, y1, None);
        let _ = LineTo(hdc, x2, y2);
        SelectObject(hdc, lama);
        let _ = DeleteObject(pen);
    }
}

fn lingkaran(hdc: HDC, cx: i32, cy: i32, r: i32, isi: Option<COLORREF>, garis_w: Option<COLORREF>, tebal: i32) {
    unsafe {
        let brush = match isi {
            Some(c) => CreateSolidBrush(c),
            None => HBRUSH(GetStockObject(NULL_BRUSH).0),
        };
        let pen = match garis_w {
            Some(c) => CreatePen(PS_SOLID, tebal, c),
            None => HPEN(GetStockObject(NULL_PEN).0),
        };
        let brush_lama = SelectObject(hdc, brush);
        let pen_lama = SelectObject(hdc, pen);
        let _ = Ellipse(hdc, cx - r, cy - r, cx + r, cy + r);
        SelectObject(hdc, brush_lama);
        SelectObject(hdc, pen_lama);
        if isi.is_some() {
            let _ = DeleteObject(brush);
        }
        if garis_w.is_some() {
            let _ = DeleteObject(pen);
        }
    }
}

// ---------- tipografi ----------
// Font utama Poppins (Regular/Medium/SemiBold) dibundel di exe,
// lisensi OFL 1.1 (native/fonts/OFL.txt), dimuat dari memori.
// Kalau gagal dimuat, fallback berurutan: Segoe UI Variable
// Text/Display, Segoe UI, lalu Inter kalau terpasang di PC user.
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
    let mut acc: u32 = 0;
    let mut bits = 0;
    for c in s.bytes() {
        if c == b'=' {
            break;
        }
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

fn muat_poppins() -> bool {
    use std::sync::OnceLock;
    static HASIL: OnceLock<bool> = OnceLock::new();
    *HASIL.get_or_init(|| unsafe {
        let mut ok = true;
        for b64 in [font_poppins::REGULAR, font_poppins::MEDIUM, font_poppins::SEMIBOLD] {
            // Buffer font harus tetap hidup selama aplikasi jalan,
            // jadi sengaja di-leak (total sekitar 459 KB).
            let data: &'static [u8] = Box::leak(decode_base64(b64).into_boxed_slice());
            let mut jumlah: u32 = 0;
            let handle = AddFontMemResourceEx(
                data.as_ptr() as *const core::ffi::c_void,
                data.len() as u32,
                None,
                &mut jumlah,
            );
            if handle.is_invalid() || jumlah == 0 {
                ok = false;
            }
        }
        ok
    })
}

unsafe extern "system" fn enum_font_cb(
    _logfont: *const LOGFONTW,
    _textmetric: *const TEXTMETRICW,
    _tipe: u32,
    lparam: LPARAM,
) -> i32 {
    *(lparam.0 as *mut bool) = true;
    0 // berhenti, satu saja cukup
}

fn font_terpasang(nama: &str) -> bool {
    unsafe {
        let hdc = GetDC(None);
        if hdc.is_invalid() {
            return false;
        }
        let mut lf = LOGFONTW::default();
        lf.lfCharSet = FONT_CHARSET(1); // DEFAULT_CHARSET
        for (i, u) in nama.encode_utf16().take(31).enumerate() {
            lf.lfFaceName[i] = u;
        }
        let mut ketemu = false;
        EnumFontFamiliesExW(
            hdc,
            &lf,
            Some(enum_font_cb),
            LPARAM(&mut ketemu as *mut bool as isize),
            0,
        );
        ReleaseDC(None, hdc);
        ketemu
    }
}

// Keluarga + bobot GDI buat bobot logis 400/500/600.
fn keluarga_font(bobot: i32, display: bool) -> (String, i32) {
    if muat_poppins() {
        // Tiap bobot Poppins keluarga sendiri di name table-nya,
        // jadi pakai nama persis biar tidak faux-bold.
        return match bobot {
            500 => ("Poppins Medium".to_string(), 400),
            600.. => ("Poppins SemiBold".to_string(), 400),
            _ => ("Poppins".to_string(), 400),
        };
    }
    let kandidat: &[&str] = if display {
        &["Segoe UI Variable Display", "Segoe UI Variable Text", "Segoe UI", "Inter"]
    } else {
        &["Segoe UI Variable Text", "Segoe UI Variable Display", "Segoe UI", "Inter"]
    };
    for nama in kandidat {
        if font_terpasang(nama) {
            return (nama.to_string(), bobot);
        }
    }
    ("Segoe UI".to_string(), bobot)
}

fn font_bobot(ukuran: i32, bobot: i32) -> HFONT {
    // Cache per (ukuran, bobot): bikin font tiap teks tiap frame itu
    // yang bikin animasi berat. Font cache hidup selama aplikasi jalan.
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static CACHE: RefCell<HashMap<(i32, i32), isize>> = RefCell::new(HashMap::new());
    }
    CACHE.with(|c| {
        if let Some(v) = c.borrow().get(&(ukuran, bobot)) {
            return HFONT(*v as *mut core::ffi::c_void);
        }
        let (keluarga, bobot_gdi) = keluarga_font(bobot, ukuran >= 17);
        let nama = wide(&keluarga);
        let f = unsafe {
            CreateFontW(
                -ukuran,
                0,
                0,
                0,
                bobot_gdi,
                0,
                0,
                0,
                1, // DEFAULT_CHARSET
                4, // OUT_TT_PRECIS
                0, // CLIP_DEFAULT_PRECIS
                5, // CLEARTYPE_QUALITY
                0, // DEFAULT_PITCH | FF_DONTCARE
                PCWSTR(nama.as_ptr()),
            )
        };
        c.borrow_mut().insert((ukuran, bobot), f.0 as isize);
        f
    })
}

fn lebar_teks(s: &str, ukuran: i32, tebal: bool) -> i32 {
    lebar_bobot(s, ukuran, if tebal { 600 } else { 400 })
}

fn lebar_bobot(s: &str, ukuran: i32, bobot: i32) -> i32 {
    unsafe {
        let hdc = GetDC(None);
        if hdc.is_invalid() {
            return s.chars().count() as i32 * ukuran / 2;
        }
        let lama = SelectObject(hdc, font_bobot(ukuran, bobot));
        let w = wide(s);
        let mut sz = SIZE::default();
        let ok = GetTextExtentPoint32W(hdc, &w, &mut sz).as_bool();
        SelectObject(hdc, lama);
        ReleaseDC(None, hdc);
        if ok {
            sz.cx
        } else {
            s.chars().count() as i32 * ukuran / 2
        }
    }
}

fn teks(hdc: HDC, s: &str, r: RECT, ukuran: i32, tebal: bool, warna: COLORREF, format: DRAW_TEXT_FORMAT) {
    teks_bobot(hdc, s, r, ukuran, if tebal { 600 } else { 400 }, warna, format)
}

fn teks_bobot(hdc: HDC, s: &str, mut r: RECT, ukuran: i32, bobot: i32, warna: COLORREF, format: DRAW_TEXT_FORMAT) {
    unsafe {
        let f = font_bobot(ukuran, bobot);
        let lama = SelectObject(hdc, f);
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, warna);
        let mut w = wide(s);
        // DT_NOPREFIX: '&' di teks ("charger & baterai") bukan
        // mnemonic, tanpa ini tampil jadi underscore.
        DrawTextW(hdc, &mut w, &mut r, format | DT_NOPREFIX);
        SelectObject(hdc, lama);
        // font dari cache, jangan dihapus
    }
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

fn potong(s: &str, maks: usize) -> String {
    if s.chars().count() <= maks {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(maks.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn fmt_waktu(detik: f64) -> String {
    let d = detik.max(0.0) as u64;
    format!("{}:{:02}", d / 60, d % 60)
}

// ---------- ikon tab digambar sendiri ----------
// 0 musik, 1 lirik, 2 fokus, 3 minum, 4 todo, 5 shelf,
// 6 catatan, 7 notif, 8 setting, 9 prev, 10 play, 11 pause,
// 12 next, 13 sembunyi, 14 kecilkan.
// Ikon dirender per piksel pakai signed-distance di resolusi
// fisik DPI sebenarnya (supersample 8x8), ditempel 1:1 tanpa
// downscale HALFTONE. Garis GDI 2px lama kelihatan burik di
// ukuran kecil; jalur ini sama dengan logo pill yang tajam.
thread_local! {
    // Skala gambar efektif (DPI x animasi) buat render ikon.
    static SKALA_GAMBAR: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((1.0, 1.0)) };
    // (jenis, lebar fisik, tinggi fisik, warna, latar, bitmap)
    static CACHE_IKON: std::cell::RefCell<Vec<(usize, i32, i32, COLORREF, COLORREF, HBITMAP)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn sd_seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (pax, pay) = (px - ax, py - ay);
    let (bax, bay) = (bx - ax, by - ay);
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay)).clamp(0.0, 1.0);
    let (dx, dy) = (pax - bax * h, pay - bay * h);
    (dx * dx + dy * dy).sqrt()
}

fn sd_lingkaran(px: f32, py: f32, cx: f32, cy: f32, r: f32) -> f32 {
    ((px - cx) * (px - cx) + (py - cy) * (py - cy)).sqrt() - r
}

// Segitiga isi: jarak bertanda (negatif di dalam).
fn sd_segitiga(px: f32, py: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    fn silang(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
        ax * by - ay * bx
    }
    let d = sd_seg(px, py, a.0, a.1, b.0, b.1)
        .min(sd_seg(px, py, b.0, b.1, c.0, c.1))
        .min(sd_seg(px, py, c.0, c.1, a.0, a.1));
    let s1 = silang(b.0 - a.0, b.1 - a.1, px - a.0, py - a.1);
    let s2 = silang(c.0 - b.0, c.1 - b.1, px - b.0, py - b.1);
    let s3 = silang(a.0 - c.0, a.1 - c.1, px - c.0, py - c.1);
    if (s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0) {
        -d
    } else {
        d
    }
}

// Jarak bertanda ikon di kotak desain 20x20 (x,y di -10..10).
// Negatif = kena tinta. Garis tebal 2,2px (setengah 1,1).
fn jarak_ikon(jenis: usize, x: f32, y: f32) -> f32 {
    let g = 1.1f32; // setengah tebal garis
    match jenis {
        0 => {
            // nada: dua tangkai + balok miring + kepala elips isi
            let kepala = |cx: f32, cy: f32| {
                let (dx, dy) = ((x - cx) / 3.4, (y - cy) / 2.5);
                ((dx * dx + dy * dy).sqrt() - 1.0) * 2.5
            };
            (sd_seg(x, y, 5.0, -8.0, 5.0, 4.5)
                .min(sd_seg(x, y, -4.0, -6.0, -4.0, 5.5))
                .min(sd_seg(x, y, -4.0, -6.0, 5.0, -8.0))
                - g)
                .min(kepala(-6.2, 6.0))
                .min(kepala(2.8, 5.0))
        }
        1 => {
            // garis teks lirik
            let mut d = f32::MAX;
            for (i, kanan) in [7.0f32, 2.0, 7.0, 0.0].iter().enumerate() {
                d = d.min(sd_seg(x, y, -7.0, -6.0 + i as f32 * 4.0, *kanan, -6.0 + i as f32 * 4.0));
            }
            d - g
        }
        2 => {
            // target fokus: dua cincin + titik tengah isi
            (sd_lingkaran(x, y, 0.0, 0.0, 8.0).abs() - g)
                .min(sd_lingkaran(x, y, 0.0, 0.0, 4.2).abs() - g)
                .min(sd_lingkaran(x, y, 0.0, 0.0, 1.7))
        }
        3 => {
            // gelas minum: badan trapesium + garis air
            sd_seg(x, y, -6.5, -8.0, 6.5, -8.0)
                .min(sd_seg(x, y, -6.5, -8.0, -4.5, 8.0))
                .min(sd_seg(x, y, 6.5, -8.0, 4.5, 8.0))
                .min(sd_seg(x, y, -4.5, 8.0, 4.5, 8.0))
                .min(sd_seg(x, y, -5.6, -1.0, 5.6, -1.0))
                - g
        }
        4 => {
            // kotak centang
            (sd_kotak_bulat(x, y, 0.0, 0.0, 7.5, 7.5, 2.5).abs() - g)
                .min(sd_seg(x, y, -4.0, 0.5, -1.2, 3.8) - g)
                .min(sd_seg(x, y, -1.2, 3.8, 4.8, -3.8) - g)
        }
        5 => {
            // folder shelf
            sd_seg(x, y, -8.5, 6.5, -8.5, -5.5)
                .min(sd_seg(x, y, -8.5, -5.5, -2.5, -5.5))
                .min(sd_seg(x, y, -2.5, -5.5, -0.5, -2.5))
                .min(sd_seg(x, y, -0.5, -2.5, 8.5, -2.5))
                .min(sd_seg(x, y, 8.5, -2.5, 8.5, 6.5))
                .min(sd_seg(x, y, 8.5, 6.5, -8.5, 6.5))
                - g
        }
        6 => {
            // dokumen catatan
            let mut d = sd_kotak_bulat(x, y, 0.0, 0.0, 6.5, 8.5, 2.0).abs() - g;
            for (i, kanan) in [3.5f32, 3.5, 1.0].iter().enumerate() {
                d = d.min(sd_seg(x, y, -3.5, -3.5 + i as f32 * 3.5, *kanan, -3.5 + i as f32 * 3.5) - g);
            }
            d
        }
        7 => {
            // lonceng: kubah setengah lingkaran + sisi + alas + bandul
            let kubah = if y <= -1.0 {
                sd_lingkaran(x, y, 0.0, -1.0, 6.0).abs() - g
            } else {
                f32::MAX
            };
            kubah
                .min(sd_seg(x, y, -6.0, -1.0, -7.0, 5.5) - g)
                .min(sd_seg(x, y, 6.0, -1.0, 7.0, 5.5) - g)
                .min(sd_seg(x, y, -7.5, 5.5, 7.5, 5.5) - g)
                .min(sd_lingkaran(x, y, 0.0, 8.6, 1.6))
        }
        8 => {
            // slider setting: garis + knob cincin tebal
            let mut d = f32::MAX;
            for (i, pos) in [-3.5f32, 3.5, -1.0].iter().enumerate() {
                let yy = -6.0 + i as f32 * 6.0;
                d = d.min(sd_seg(x, y, -8.0, yy, 8.0, yy) - g);
                d = d.min(sd_lingkaran(x, y, *pos, yy, 2.9).abs() - 1.2);
            }
            d
        }
        9 => {
            // prev: dua segitiga isi kayak luna
            sd_segitiga(x, y, (-1.0, -7.0), (-1.0, 7.0), (-9.0, 0.0))
                .min(sd_segitiga(x, y, (9.0, -7.0), (9.0, 7.0), (1.0, 0.0)))
        }
        10 => sd_segitiga(x, y, (-5.5, -8.0), (-5.5, 8.0), (8.5, 0.0)),
        11 => {
            // pause: dua palang isi membulat
            sd_kotak_bulat(x, y, -4.0, 0.0, 2.0, 8.0, 1.2)
                .min(sd_kotak_bulat(x, y, 4.0, 0.0, 2.0, 8.0, 1.2))
        }
        12 => {
            // next: dua segitiga isi kayak luna
            sd_segitiga(x, y, (-9.0, -7.0), (-9.0, 7.0), (-1.0, 0.0))
                .min(sd_segitiga(x, y, (1.0, -7.0), (1.0, 7.0), (9.0, 0.0)))
        }
        13 => sd_seg(x, y, -7.0, 0.0, 7.0, 0.0) - 1.2,
        _ => {
            // kecilkan: chevron atas
            sd_seg(x, y, -7.0, 3.5, 0.0, -3.5)
                .min(sd_seg(x, y, 0.0, -3.5, 7.0, 3.5))
                - 1.2
        }
    }
}

fn bitmap_ikon(hdc: HDC, jenis: usize, ukuran: i32, warna: COLORREF, latar: COLORREF) -> HBITMAP {
    let (sx, sy) = SKALA_GAMBAR.with(|s| s.get());
    let pw = ((ukuran as f32 * sx.max(0.5)).round() as i32).max(1);
    let ph = ((ukuran as f32 * sy.max(0.5)).round() as i32).max(1);
    CACHE_IKON.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((_, _, _, _, _, bmp)) = cache
            .iter()
            .find(|(j, w, h, wr, l, _)| *j == jenis && *w == pw && *h == ph && *wr == warna && *l == latar)
        {
            return *bmp;
        }
        // Animasi mengubah skala terus; cache jangan tumbuh tanpa batas.
        if cache.len() > 256 {
            unsafe {
                for (_, _, _, _, _, bmp) in cache.drain(..) {
                    let _ = DeleteObject(bmp);
                }
            }
        }
        let bmp = unsafe {
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = pw;
            info.bmiHeader.biHeight = -ph; // top-down
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB.0;
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(hdc, &info, DIB_RGB_COLORS, &mut bits, None, 0)
                .unwrap_or_default();
            if !bits.is_null() {
                let piksel = std::slice::from_raw_parts_mut(bits as *mut u8, (pw * ph * 4) as usize);
                let pisah = |c: COLORREF| {
                    (
                        (c.0 & 0xff) as u32,
                        ((c.0 >> 8) & 0xff) as u32,
                        ((c.0 >> 16) & 0xff) as u32,
                    )
                };
                let (fr, fg, fb) = pisah(warna);
                let (br, bg, bb) = pisah(latar);
                let ss = 8i32;
                for j in 0..ph {
                    for i in 0..pw {
                        let mut a = 0u32;
                        for dj in 0..ss {
                            for di in 0..ss {
                                // titik sampel ke kotak desain -10..10
                                let x = ((i * ss + di) as f32 / (pw * ss) as f32 - 0.5) * 20.0;
                                let y = ((j * ss + dj) as f32 / (ph * ss) as f32 - 0.5) * 20.0;
                                if jarak_ikon(jenis, x, y) <= 0.0 {
                                    a += 1;
                                }
                            }
                        }
                        let total = (ss * ss) as u32;
                        let idx = ((j * pw + i) * 4) as usize;
                        piksel[idx] = ((fb * a + bb * (total - a)) / total) as u8;
                        piksel[idx + 1] = ((fg * a + bg * (total - a)) / total) as u8;
                        piksel[idx + 2] = ((fr * a + br * (total - a)) / total) as u8;
                        piksel[idx + 3] = 255;
                    }
                }
            }
            bmp
        };
        cache.push((jenis, pw, ph, warna, latar, bmp));
        bmp
    })
}

// Ikon ukuran logis `ukuran` (kotak desain 20) di tengah cx,cy.
fn ikon_ukuran(hdc: HDC, jenis: usize, cx: i32, cy: i32, ukuran: i32, warna: COLORREF, latar: COLORREF) {
    let (sx, sy) = SKALA_GAMBAR.with(|s| s.get());
    let pw = ((ukuran as f32 * sx.max(0.5)).round() as i32).max(1);
    let ph = ((ukuran as f32 * sy.max(0.5)).round() as i32).max(1);
    let bmp = bitmap_ikon(hdc, jenis, ukuran, warna, latar);
    unsafe {
        let mem = CreateCompatibleDC(hdc);
        let lama = SelectObject(mem, bmp);
        SetStretchBltMode(hdc, COLORONCOLOR);
        let _ = StretchBlt(
            hdc,
            cx - ukuran / 2,
            cy - ukuran / 2,
            ukuran,
            ukuran,
            mem,
            0,
            0,
            pw,
            ph,
            SRCCOPY,
        );
        SelectObject(mem, lama);
        let _ = DeleteDC(mem);
    }
}

fn ikon(hdc: HDC, tab: usize, cx: i32, cy: i32, warna: COLORREF) {
    ikon_ukuran(hdc, tab, cx, cy, 20, warna, HITAM);
}


// Logo Arusin Island (AIS), satu keluarga Arusin, disederhanakan
// biar tajam di ukuran kecil: kotak membulat gelap #161a1e,
// kapsul pill outline teal #35c4b5 tebal, satu gelombang arus
// putih tebal di tengah. Tiga bentuk saja, tanpa panel/titik/
// detail kecil yang hilang di 16px. Geometri sama dengan
// scripts/make_icon.py dan native/build.rs (ikon exe).
// Render per piksel SDF di resolusi fisik, lihat bitmap_logo.
thread_local! {
    // (lebar fisik, tinggi fisik, latar, pill, bitmap)
    static CACHE_LOGO: std::cell::RefCell<Vec<(i32, i32, COLORREF, bool, HBITMAP)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn sd_kotak_bulat(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - r);
    let qy = (py - cy).abs() - (hy - r);
    let (ax, ay) = (qx.max(0.0), qy.max(0.0));
    (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - r
}

// Warna logo di titik logis. Pill: tanpa kotak gelap (nyatu sama
// latar pill, bikin burik), kapsul teal + gelombang putih tebal
// 3px biar kontras dan kebaca di ukuran kecil kayak luna.
// Kotak: logo persegi buat sidebar setting.
fn warna_logo(x: f32, y: f32, w: f32, h: f32, pill: bool) -> Option<(u8, u8, u8)> {
    if pill {
        let mut warna = None;
        if sd_kotak_bulat(x, y, w / 2.0, h / 2.0, w / 2.0 - 1.5, h / 2.0 - 1.5, h / 2.0 - 1.5).abs() <= 1.5 {
            warna = Some((53, 196, 181));
        }
        let (x0, x1) = (w * 0.25, w * 0.75);
        if (x0..=x1).contains(&x) {
            let fx = (x - x0) / (x1 - x0);
            let gy = h / 2.0 + 2.0 * (fx * std::f32::consts::TAU).sin();
            let slope = 2.0 * std::f32::consts::TAU / (x1 - x0)
                * (fx * std::f32::consts::TAU).cos();
            if (y - gy).abs() / (1.0 + slope * slope).sqrt() <= 1.5 {
                warna = Some((245, 245, 247));
            }
        }
        return warna;
    }
    let (nx, ny) = (x / w, y / h);
    let mut warna = None;
    if sd_kotak_bulat(nx, ny, 0.5, 0.5, 0.5, 0.5, 0.24) <= 0.0 {
        warna = Some((22, 26, 30));
    }
    if sd_kotak_bulat(nx, ny, 0.5, 0.5, 0.37, 0.20, 0.20).abs() <= 0.045 {
        warna = Some((53, 196, 181));
    }
    if (0.29..=0.71).contains(&nx) {
        let fx = (nx - 0.29) / 0.42;
        let gy = 0.50 + 0.07 * (fx * std::f32::consts::TAU).sin();
        let slope = 0.07 * std::f32::consts::TAU / 0.42
            * (fx * std::f32::consts::TAU).cos();
        if (ny - gy).abs() / (1.0 + slope * slope).sqrt() <= 0.05 {
            warna = Some((245, 245, 247));
        }
    }
    warna
}

// Render logo per piksel di resolusi fisik DPI sebenarnya,
// supersample 8x8, tanpa downscale HALFTONE yang bikin blur.
// Hasil di-cache per ukuran fisik + latar.
fn bitmap_logo(hdc: HDC, w_logis: i32, h_logis: i32, skala: f32, latar: COLORREF, pill: bool) -> HBITMAP {
    let skala = skala.max(0.5);
    let pw = ((w_logis as f32 * skala).round() as i32).max(1);
    let ph = ((h_logis as f32 * skala).round() as i32).max(1);
    CACHE_LOGO.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((_, _, _, _, bmp)) = cache
            .iter()
            .find(|(cw, ch, l, pl, _)| *cw == pw && *ch == ph && *l == latar && *pl == pill)
        {
            return *bmp;
        }
        let bmp = unsafe {
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = pw;
            info.bmiHeader.biHeight = -ph; // top-down
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB.0;
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(hdc, &info, DIB_RGB_COLORS, &mut bits, None, 0)
                .unwrap_or_default();
            if !bits.is_null() {
                let piksel = std::slice::from_raw_parts_mut(
                    bits as *mut u8,
                    (pw * ph * 4) as usize,
                );
                let (br, bg, bb) = (
                    (latar.0 & 0xff) as u32,
                    ((latar.0 >> 8) & 0xff) as u32,
                    ((latar.0 >> 16) & 0xff) as u32,
                );
                let ss = 8i32;
                for j in 0..ph {
                    for i in 0..pw {
                        let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
                        for dj in 0..ss {
                            for di in 0..ss {
                                // titik sampel dalam koordinat logis
                                let x = (i * ss + di) as f32 / (ss as f32 * skala);
                                let y = (j * ss + dj) as f32 / (ss as f32 * skala);
                                if let Some((pr, pg, pb)) =
                                    warna_logo(x, y, w_logis as f32, h_logis as f32, pill)
                                {
                                    r += pr as u32;
                                    g += pg as u32;
                                    b += pb as u32;
                                    a += 1;
                                }
                            }
                        }
                        let total = (ss * ss) as u32;
                        let idx = ((j * pw + i) * 4) as usize;
                        piksel[idx] = ((b + bb * (total - a)) / total) as u8;
                        piksel[idx + 1] = ((g + bg * (total - a)) / total) as u8;
                        piksel[idx + 2] = ((r + br * (total - a)) / total) as u8;
                        piksel[idx + 3] = 255;
                    }
                }
            }
            bmp
        };
        cache.push((pw, ph, latar, pill, bmp));
        bmp
    })
}

fn tempel_logo(hdc: HDC, bmp: HBITMAP, x: i32, y: i32, w_logis: i32, h_logis: i32, skala: f32) {
    unsafe {
        let pw = ((w_logis as f32 * skala.max(0.5)).round() as i32).max(1);
        let ph = ((h_logis as f32 * skala.max(0.5)).round() as i32).max(1);
        let mem = CreateCompatibleDC(hdc);
        let lama = SelectObject(mem, bmp);
        // Sumber sudah persis ukuran fisik tujuan, jadi pemetaan
        // 1:1; COLORONCOLOR biar tidak di-blur HALFTONE.
        SetStretchBltMode(hdc, COLORONCOLOR);
        let _ = StretchBlt(hdc, x, y, w_logis, h_logis, mem, 0, 0, pw, ph, SRCCOPY);
        SelectObject(mem, lama);
        let _ = DeleteDC(mem);
    }
}

fn gambar_logo(hdc: HDC, x: i32, y: i32, ukuran: i32, latar: COLORREF, skala: f32) {
    let bmp = bitmap_logo(hdc, ukuran, ukuran, skala, latar, false);
    tempel_logo(hdc, bmp, x, y, ukuran, ukuran, skala);
}

// Logo di pill (dian): 24x18, lebih besar dari sebelumnya 20x20
// kotak gelap, bentuknya kapsul + gelombang doang kayak luna.
fn gambar_logo_pill(hdc: HDC, x: i32, cy: i32, skala: f32) {
    let bmp = bitmap_logo(hdc, 24, 18, skala, HITAM, true);
    tempel_logo(hdc, bmp, x, cy - 9, 24, 18, skala);
}

// Warna piksel logo ternormalisasi buat ikon tray/jendela
// ber-alpha, geometri sama dengan warna_logo kotak.
fn piksel_logo(x: f32, y: f32) -> Option<(u8, u8, u8)> {
    fn sd_kotak(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
        let qx = (px - cx).abs() - (hx - r);
        let qy = (py - cy).abs() - (hy - r);
        let (ax, ay) = (qx.max(0.0), qy.max(0.0));
        (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - r
    }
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
        let slope = 0.07 * std::f32::consts::TAU / 0.42
            * (fx * std::f32::consts::TAU).cos();
        if (y - gy).abs() / (1.0 + slope * slope).sqrt() <= 0.042 {
            warna = Some((245, 245, 247));
        }
    }
    warna
}

// Ikon tray/jendela dari logo yang sama, supersample 4x dengan
// alpha beneran biar sudut membulatnya bersih di latar apa pun.
fn ikon_logo(ukuran: i32) -> HICON {
    unsafe {
        let hdc = GetDC(None);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = ukuran;
        info.bmiHeader.biHeight = -ukuran; // top-down
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB.0;
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let warna_bmp = CreateDIBSection(hdc, &info, DIB_RGB_COLORS, &mut bits, None, 0)
            .unwrap_or_default();
        if !bits.is_null() {
            let piksel = std::slice::from_raw_parts_mut(
                bits as *mut u8,
                (ukuran * ukuran * 4) as usize,
            );
            let ss = 4;
            for j in 0..ukuran {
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
                    let idx = ((j * ukuran + i) * 4) as usize;
                    if a > 0 {
                        piksel[idx] = (b / a) as u8;
                        piksel[idx + 1] = (g / a) as u8;
                        piksel[idx + 2] = (r / a) as u8;
                        piksel[idx + 3] = (a * 255 / (ss * ss) as u32) as u8;
                    }
                }
            }
        }
        let mask = CreateBitmap(ukuran, ukuran, 1, 1, None);
        let info_ikon = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: warna_bmp,
        };
        let ikon = CreateIconIndirect(&info_ikon).unwrap_or_default();
        let _ = DeleteObject(warna_bmp);
        let _ = DeleteObject(mask);
        ReleaseDC(None, hdc);
        ikon
    }
}

fn gambar_baterai(hdc: HDC, x: i32, cy: i32, persen: u8, cas: bool) {
    // Ring seperti indikator HP user: lingkaran terisi persen,
    // petir di tengah kalau lagi dicas.
    let r = 10;
    lingkaran(hdc, x, cy, r, None, Some(ABU_GELAP), 2);
    let warna = if persen <= 20 && !cas { MERAH } else { TEAL };
    unsafe {
        let pen = CreatePen(PS_SOLID, 2, warna);
        let lama = SelectObject(hdc, pen);
        let brush_lama = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        // Arc dari atas searah jarum jam sesuai persen.
        let sudut = (persen as f64 / 100.0) * std::f64::consts::TAU;
        let x2 = x + (r as f64 * sudut.sin()) as i32;
        let y2 = cy - (r as f64 * sudut.cos()) as i32;
        if persen >= 100 {
            let _ = Ellipse(hdc, x - r, cy - r, x + r, cy + r);
        } else if persen > 0 {
            let _ = Arc(hdc, x - r, cy - r, x + r, cy + r, x, cy - r, x2, y2);
        }
        SelectObject(hdc, lama);
        SelectObject(hdc, brush_lama);
        let _ = DeleteObject(pen);
    }
    if cas {
        // petir kecil gambar sendiri
        garis(hdc, x + 1, cy - 5, x - 2, cy + 1, PUTIH, 2);
        garis(hdc, x - 2, cy + 1, x + 1, cy + 1, PUTIH, 2);
        garis(hdc, x + 1, cy + 1, x - 1, cy + 5, PUTIH, 2);
    }
    teks(
        hdc,
        &format!("{persen}%"),
        rect(x + 14, cy - 8, 34, 16),
        11,
        true,
        ABU,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER,
    );
}

fn tombol(hdc: HDC, r: RECT, label: &str, utama: bool) {
    let radius = (r.bottom - r.top) / 2;
    if utama {
        kotak_bulat(hdc, r, radius, Some(PUTIH), None);
        teks(hdc, label, r, 13, true, HITAM, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    } else {
        kotak_bulat(hdc, r, radius, Some(ABU_GELAP), None);
        teks(hdc, label, r, 13, true, PUTIH, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    }
}

// Kotak garis putus-putus buat area shelf.
fn kotak_putus(hdc: HDC, r: RECT, radius: i32, warna: COLORREF) {
    unsafe {
        let brush = HBRUSH(GetStockObject(NULL_BRUSH).0);
        let pen = CreatePen(PS_DASH, 1, warna);
        let brush_lama = SelectObject(hdc, brush);
        let pen_lama = SelectObject(hdc, pen);
        let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
        SelectObject(hdc, brush_lama);
        SelectObject(hdc, pen_lama);
        let _ = DeleteObject(pen);
    }
}

// ---------- gambar utama ----------

fn gambar(app: &mut App, hdc: HDC, w: i32, h: i32) {
    app.hits.clear();
    isi_rect(hdc, rect(0, 0, w, h), HITAM);
    // garis tepi tipis biar panel kebaca di atas latar gelap
    let radius_tepi = if app.anim < 0.55 { h / 2 } else { 28 };
    if app.data.settings.flush_notch {
        // Tepi atas rata: garis samping + bawah saja.
        garis(hdc, 0, 0, 0, h - radius_tepi, rgb(31, 31, 34), 1);
        garis(hdc, w - 1, 0, w - 1, h - radius_tepi, rgb(31, 31, 34), 1);
        garis(hdc, radius_tepi, h - 1, w - radius_tepi, h - 1, rgb(31, 31, 34), 1);
    } else {
        kotak_bulat(hdc, rect(0, 0, w - 1, h - 1), radius_tepi, None, Some(rgb(31, 31, 34)));
    }
    if app.anim < 0.55 {
        gambar_notch(app, hdc, w, h);
    } else {
        gambar_panel(app, hdc);
    }
}

fn gambar_notch(app: &mut App, hdc: HDC, w: i32, h: i32) {
    // Pill luna: logo nempel kiri, teks di tengah, baterai/ekstra
    // nempel kanan, tengahnya kosong. Bukan semua ngumpul di tengah.
    let m = app.media.lock().map(|m| m.clone()).unwrap_or_default();
    let cy = h / 2;
    let seg = segmen_notch(app, &m);
    // lebar blok kanan
    let mut kanan = 0;
    for tambahan in [seg.hud, seg.pomo, seg.privasi, seg.unduhan, seg.baterai] {
        if tambahan > 0 {
            kanan += tambahan + 10;
        }
    }
    if kanan > 0 { kanan -= 10; }
    let kiri_w = seg.kiri;
    // logo + mascot/eq di kiri
    let mut x = 14;
    gambar_logo_pill(hdc, x, cy, app.skala);
    x += 24;
    if app.data.settings.mascot {
        x += 10;
        let kedip = app.tick % 84 >= 80;
        let lonjak = if m.ada && m.main && (app.tick / 4) % 2 == 0 { -2 } else { 0 };
        let tinggi = if kedip { 2 } else { 11 };
        kotak_bulat(hdc, rect(x, cy + lonjak - tinggi / 2, 7, tinggi), 3, Some(PUTIH), None);
        kotak_bulat(hdc, rect(x + 12, cy + lonjak - tinggi / 2, 7, tinggi), 3, Some(PUTIH), None);
        x += 19;
        if m.ada && m.main {
            x += 10;
            for i in 0..4 {
                let fase = ((app.tick / 3 + i as u64 * 2) % 5) as i32;
                let tinggi = 4 + fase * 3;
                kotak_bulat(hdc, rect(x + i * 6, cy + 7 - tinggi, 3, tinggi), 2, Some(TEAL), None);
            }
        }
    } else if m.ada && m.main {
        x += 10;
        for i in 0..4 {
            let fase = ((app.tick / 3 + i as u64 * 2) % 5) as i32;
            let tinggi = 4 + fase * 3;
            kotak_bulat(hdc, rect(x + i * 6, cy + 7 - tinggi, 3, tinggi), 2, Some(TEAL), None);
        }
    }
    // teks: idle jam nempel kanan (luna: logo kiri, jam kanan);
    // ada lagu/lirik: teks mulai sesudah eq, rata kiri.
    let teks_str = teks_notch(app, &m);
    let area_kiri = 14 + kiri_w + 10;
    let area_kanan = w - 14 - if kanan > 0 { kanan + 10 } else { 0 };
    let teks_w = seg.teks.min((area_kanan - area_kiri).max(30));
    let teks_x = if m.ada && !m.judul.is_empty() {
        area_kiri
    } else {
        (area_kanan - teks_w).max(area_kiri)
    };
    teks(
        hdc,
        &teks_str,
        rect(teks_x, 0, teks_w, h),
        14,
        true,
        PUTIH,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
    );
    // blok kanan nempel tepi kanan
    let mut rx = w - 14 - kanan;
    if seg.hud > 0 {
        if let Some(hud) = hud_teks(app) {
            teks(hdc, &hud, rect(rx, 0, seg.hud, h), 12, true, TEAL, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
            rx += seg.hud + 10;
        }
    }
    if seg.pomo > 0 {
        teks(hdc, &format!("{:02}:{:02}", app.pomo_sisa / 60, app.pomo_sisa % 60), rect(rx, 0, seg.pomo, h), 13, true, TEAL, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
        rx += seg.pomo + 10;
    }
    if seg.privasi > 0 {
        let (kamera, mikrofon) = privasi_aktif(app);
        if kamera { lingkaran(hdc, rx + 4, cy, 4, Some(rgb(48, 209, 88)), None, 1); rx += 11; }
        if mikrofon { lingkaran(hdc, rx + 4, cy, 4, Some(rgb(255, 159, 10)), None, 1); rx += 11; }
        rx += 6;
    }
    if seg.unduhan > 0 {
        teks(hdc, "unduhan", rect(rx, 0, seg.unduhan, h), 11, true, TEAL, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
        rx += seg.unduhan + 10;
    }
    if seg.baterai > 0 {
        if let Some((persen, cas)) = app.baterai {
            gambar_baterai(hdc, rx + 12, cy, persen, cas);
        }
    }
}

fn gambar_panel(app: &mut App, hdc: HDC) {
    // Layout luna-land dari video user: baris ikon kecil di atas
    // tengah, tanpa wadah pill, tanpa header jam besar. Jam kecil
    // di kiri, baterai + tombol kecil di kanan, konten di bawah.
    // Luna tidak ada jam/tanggal di kiri atas panel, ikon saja.
    // baris ikon tab kecil tengah: 9 ikon 28px, aktif putih + titik
    let ikon_w = 28;
    let total_w = 9 * ikon_w;
    let tampil_tab = app.pin || app.tab != 0;
    let mulai_x = (LEBAR_PANEL - total_w) / 2;
    for tab in if tampil_tab { 0..9 } else { 0..0 } {
        let r = rect(mulai_x + tab as i32 * ikon_w, 6, ikon_w, 26);
        let warna = if tab == app.tab {
            PUTIH
        } else if app.hover_tab == Some(tab) {
            PUTIH
        } else {
            ABU_REDUP
        };
        ikon_ukuran(hdc, tab, r.left + ikon_w / 2, 17, 17, warna, HITAM);
        app.hits.push((r, Aksi::Tab(tab)));
    }
    if app.data.settings.tampil_baterai {
        if let Some((persen, cas)) = app.baterai {
            gambar_baterai(hdc, LEBAR_PANEL - 96, 18, persen, cas);
        }
    }
    // tombol kecil kanan atas: sembunyi + kecilkan, polos tanpa lingkaran
    let r_sembunyi = rect(LEBAR_PANEL - 48, 8, 20, 20);
    app.hits.push((r_sembunyi, Aksi::Sembunyi));
    let r_kecil = rect(LEBAR_PANEL - 26, 8, 20, 20);
    app.hits.push((r_kecil, Aksi::Kecilkan));

    match app.tab {
        0 => tab_musik(app, hdc),
        1 => tab_lirik(app, hdc),
        2 => tab_fokus(app, hdc),
        3 => tab_minum(app, hdc),
        4 => tab_todo(app, hdc),
        5 => tab_shelf(app, hdc),
        6 => tab_catatan(app, hdc),
        7 => tab_notif(app, hdc),
        _ => tab_musik(app, hdc),
    }

    // tooltip nama tab yang di-hover
    if let Some(tab) = app.hover_tab {
        if tab != app.tab {
            let label = NAMA_TAB[tab];
            let lw = lebar_teks(label, 11, true) + 16;
            let cx = mulai_x + tab as i32 * ikon_w + ikon_w / 2;
            let r = rect(cx - lw / 2, 36, lw, 18);
            kotak_bulat(hdc, r, 9, Some(ABU_GELAP), None);
            teks(hdc, label, r, 11, true, PUTIH, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
        }
    }
}

fn media_klon(app: &App) -> Media {
    app.media.lock().map(|m| m.clone()).unwrap_or_default()
}


// Gambar cover 68x68 BGRA ke kotak 46x46 sudut membulat.
fn gambar_cover(hdc: HDC, piksel: &[u8], x: i32, y: i32) {
    if piksel.len() < 68 * 68 * 4 {
        return;
    }
    unsafe {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 68,
                biHeight: -68, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: 0, // BI_RGB
                ..Default::default()
            },
            ..Default::default()
        };
        let region = CreateRoundRectRgn(x, y, x + 46, y + 46, 24, 24);
        SelectClipRgn(hdc, region);
        SetStretchBltMode(hdc, HALFTONE);
        let _ = StretchDIBits(
            hdc,
            x,
            y,
            46,
            46,
            0,
            0,
            68,
            68,
            Some(piksel.as_ptr() as *const core::ffi::c_void),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        SelectClipRgn(hdc, None);
        let _ = DeleteObject(region);
    }
}

fn tab_musik(app: &mut App, hdc: HDC) {
    // Luna-land: judul tengah kecil, artis abu di bawahnya, lirik
    // aktif tebal rata kiri, terjemahan/baris berikut abu kecil,
    // progres tipis, kontrol polos di tengah bawah.
    let m = media_klon(app);
    let dy = if app.pin { 0 } else { -24 };
    if !m.ada || m.judul.is_empty() {
        // Kosong persis luna: kotak cover kiri, judul di kanannya,
        // ajakan redup rata kiri di bawahnya. Tanpa ikon tengah.
        kotak_bulat(hdc, rect(20, 44 + dy, 46, 46), 12, Some(COVER_BG), None);
        ikon_ukuran(hdc, 0, 43, 67 + dy, 22, ABU, COVER_BG);
        teks(hdc, t(app, "Tidak Ada Lagu", "No Song Playing"), rect(78, 48 + dy, 330, 22), 16, true, PUTIH, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
        teks_bobot(hdc, "Spotify · YouTube · Browser", rect(78, 70 + dy, 330, 18), 12, 500, ABU, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
        teks_bobot(hdc, t(app, "Putar lagu untuk lirik live", "Play a song for live lyrics"), rect(20, 108 + dy, 372, 18), 13, 500, ABU_REDUP, DT_LEFT | DT_SINGLELINE);
        kotak_bulat(hdc, rect(58, 142 + dy, 296, 3), 2, Some(ABU_GELAP), None);
        teks_bobot(hdc, "0:00", rect(20, 136 + dy, 34, 14), 11, 500, ABU_REDUP, DT_LEFT | DT_SINGLELINE);
        teks_bobot(hdc, "0:00", rect(358, 136 + dy, 34, 14), 11, 500, ABU_REDUP, DT_RIGHT | DT_SINGLELINE);
        for (i, jenis) in [9usize, 10, 12].iter().enumerate() {
            ikon_ukuran(hdc, *jenis, 166 + i as i32 * 40, 176 + dy, 20, PUTIH, HITAM);
        }
        return;
    }
    match &m.cover {
        Some(piksel) => gambar_cover(hdc, piksel, 20, 44 + dy),
        None => {
            kotak_bulat(hdc, rect(20, 44 + dy, 46, 46), 12, Some(COVER_BG), None);
            ikon_ukuran(hdc, 0, 43, 67 + dy, 22, ABU, COVER_BG);
        }
    }
    teks(hdc, &m.judul, rect(78, 48 + dy, 300, 22), 16, true, PUTIH, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    teks_bobot(hdc, &m.artis, rect(78, 70 + dy, 300, 18), 12, 500, ABU, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    // eq kecil kanan atas area musik
    if m.main {
        for i in 0..4 {
            let fase = ((app.tick / 3 + i as u64 * 2) % 5) as i32;
            let tinggi = 4 + fase * 2;
            kotak_bulat(hdc, rect(370 + i * 6, 68 + dy - tinggi, 3, tinggi), 1, Some(TEAL), None);
        }
    }

    let posisi = m.posisi_sekarang();
    let (aktif, berikut) = if let Ok(l) = app.lirik.lock() {
        match l.aktif(posisi) {
            Some(i) => (
                l.baris[i].1.clone(),
                l.baris.get(i + 1).map(|b| b.1.clone()).unwrap_or_default(),
            ),
            None => (String::new(), String::new()),
        }
    } else {
        (String::new(), String::new())
    };
    if aktif.is_empty() {
        teks(hdc, "lirik belum ketemu", rect(20, 92 + dy, 372, 18), 12, false, ABU_REDUP, DT_LEFT | DT_SINGLELINE);
    } else {
        teks(hdc, &aktif, rect(20, 96 + dy, 372, 26), 20, true, PUTIH, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        let bawah = if app.data.settings.terjemah_lirik {
            app.terjemah_cache.get(&aktif).cloned().unwrap_or_else(|| berikut.clone())
        } else {
            berikut.clone()
        };
        teks_bobot(hdc, &bawah, rect(20, 122 + dy, 372, 16), 12, 500, ABU, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
    }

    // progres tipis 3px + waktu kecil
    kotak_bulat(hdc, rect(20, 142 + dy, 372, 3), 2, Some(ABU_GELAP), None);
    if m.durasi > 0.0 {
        let lebar = ((posisi / m.durasi).clamp(0.0, 1.0) * 372.0) as i32;
        if lebar > 0 {
            kotak_bulat(hdc, rect(20, 142 + dy, lebar.max(3), 3), 2, Some(PUTIH), None);
        }
    }
    app.hits.push((rect(16, 134 + dy, 380, 14), Aksi::Seek));
    teks_bobot(hdc, &fmt_waktu(posisi), rect(20, 147 + dy, 50, 14), 11, 500, ABU_REDUP, DT_LEFT | DT_SINGLELINE);
    teks_bobot(hdc, &fmt_waktu(m.durasi), rect(342, 147 + dy, 50, 14), 11, 500, ABU_REDUP, DT_RIGHT | DT_SINGLELINE);

    // kontrol polos tengah: prev / pause-play / next, tanpa lingkaran
    let cy = 176 + dy;
    for (i, aksi) in [Aksi::Prev, Aksi::ToggleMusik, Aksi::Next].iter().enumerate() {
        let cx = 166 + i as i32 * 40;
        let jenis = match i {
            0 => 9,
            1 => {
                if m.main {
                    11
                } else {
                    10
                }
            }
            _ => 12,
        };
        ikon_ukuran(hdc, jenis, cx, cy, 20, PUTIH, HITAM);
        app.hits.push((rect(cx - 18, cy - 16, 36, 32), *aksi));
    }
}

fn tab_lirik(app: &mut App, hdc: HDC) {
    // Luna-land: lirik tengah, aktif tebal putih besar, sekitarnya
    // abu lebih kecil, tanpa kartu.
    let m = media_klon(app);
    let posisi = m.posisi_sekarang();
    let baris = app.lirik.lock().map(|l| l.baris.clone()).unwrap_or_default();
    if baris.is_empty() {
        teks(hdc, "lirik belum ada, puter lagu dulu", rect(20, 130, 372, 18), 13, false, ABU_REDUP, DT_CENTER | DT_SINGLELINE);
        return;
    }
    teks(hdc, &jam_sekarang().0, rect(20, 42, 60, 18), 13, true, PUTIH, DT_LEFT | DT_SINGLELINE);
    teks_bobot(hdc, &m.judul, rect(70, 40, 300, 18), 13, 500, ABU, DT_CENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    let aktif = baris.iter().rposition(|(t, _)| *t <= posisi).unwrap_or(0);
    let mulai = aktif.saturating_sub(3);
    for (n, i) in (mulai..baris.len().min(mulai + 7)).enumerate() {
        let y = 64 + n as i32 * 28;
        if i == aktif {
            teks(hdc, &baris[i].1, rect(24, y, 364, 26), 19, true, PUTIH, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        } else {
            teks(hdc, &baris[i].1, rect(24, y, 364, 26), 13, false, ABU, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        }
    }
}

fn tab_fokus(app: &mut App, hdc: HDC) {
    // Ring 82 di tengah kayak WebView, tombol pill di bawahnya.
    let total = (app.data.settings.pomo_menit as u64) * 60;
    let sisa = app.pomo_sisa;
    let cx = LEBAR_PANEL / 2;
    let cy = 116;
    let r = 41;
    lingkaran(hdc, cx, cy, r, None, Some(ABU_GELAP), 7);
    unsafe {
        let pen = CreatePen(PS_SOLID, 7, MERAH);
        let lama = SelectObject(hdc, pen);
        let brush_lama = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        let frac = if total > 0 {
            1.0 - (sisa as f64 / total as f64)
        } else {
            0.0
        };
        let sudut = frac * std::f64::consts::TAU;
        let x2 = cx + (r as f64 * sudut.sin()) as i32;
        let y2 = cy - (r as f64 * sudut.cos()) as i32;
        if frac >= 0.999 {
            let _ = Ellipse(hdc, cx - r, cy - r, cx + r, cy + r);
        } else if frac > 0.0 {
            let _ = Arc(hdc, cx - r, cy - r, cx + r, cy + r, cx, cy - r, x2, y2);
        }
        SelectObject(hdc, lama);
        SelectObject(hdc, brush_lama);
        let _ = DeleteObject(pen);
    }
    teks(
        hdc,
        &format!("{:02}:{:02}", sisa / 60, sisa % 60),
        rect(cx - 50, cy - 14, 100, 28),
        21,
        true,
        PUTIH,
        DT_CENTER | DT_SINGLELINE | DT_VCENTER,
    );
    teks(
        hdc,
        &format!("fokus {} menit", app.data.settings.pomo_menit),
        rect(120, 164, 200, 15),
        11,
        false,
        ABU_TAB,
        DT_CENTER | DT_SINGLELINE,
    );
    let r1 = rect(cx - 76, 186, 72, 30);
    tombol(hdc, r1, if app.pomo_jalan { "jeda" } else { "mulai" }, true);
    app.hits.push((r1, Aksi::PomoToggle));
    let r2 = rect(cx + 4, 186, 72, 30);
    tombol(hdc, r2, "reset", false);
    app.hits.push((r2, Aksi::PomoReset));
}

fn tab_minum(app: &mut App, hdc: HDC) {
    let target = app.data.settings.target_minum.max(1);
    teks(hdc, "minum hari ini", rect(120, 74, 200, 15), 12, false, ABU_TAB, DT_CENTER | DT_SINGLELINE);
    teks(hdc, &format!("{} ml", app.data.minum_ml), rect(120, 90, 200, 32), 24, true, PUTIH, DT_CENTER | DT_SINGLELINE);
    kotak_bulat(hdc, rect(90, 128, 260, 8), 4, Some(ABU_GELAP), None);
    let lebar = ((app.data.minum_ml as f32 / target as f32).min(1.0) * 260.0) as i32;
    if lebar > 0 {
        kotak_bulat(hdc, rect(90, 128, lebar.max(8), 8), 4, Some(TEAL), None);
    }
    teks(
        hdc,
        &format!("target {target} ml"),
        rect(120, 142, 200, 15),
        12,
        false,
        ABU_TAB,
        DT_CENTER | DT_SINGLELINE,
    );
    let r1 = rect(120, 172, 84, 32);
    tombol(hdc, r1, "+250 ml", true);
    app.hits.push((r1, Aksi::MinumTambah));
    let r2 = rect(212, 172, 80, 32);
    tombol(hdc, r2, "reset", false);
    app.hits.push((r2, Aksi::MinumReset));
}

fn tab_todo(app: &mut App, hdc: HDC) {
    // Form pill di atas, daftar kartu di bawah, kayak WebView.
    kotak_bulat(hdc, rect(20, 72, 332, 30), 15, Some(KARTU), None);
    let tampil = if app.input.is_empty() {
        "tambah tugas, enter...".to_string()
    } else {
        format!("{}▏", app.input)
    };
    teks(
        hdc,
        &potong(&tampil, 44),
        rect(32, 72, 312, 30),
        13,
        false,
        if app.input.is_empty() { ABU_REDUP } else { PUTIH },
        DT_LEFT | DT_SINGLELINE | DT_VCENTER,
    );
    lingkaran(hdc, 370, 87, 15, Some(PUTIH), None, 1);
    garis(hdc, 364, 87, 376, 87, HITAM, 2);
    garis(hdc, 370, 81, 370, 93, HITAM, 2);
    if app.data.todos.is_empty() {
        teks(hdc, "belum ada tugas", rect(20, 140, 372, 18), 13, false, ABU_REDUP, DT_CENTER | DT_SINGLELINE);
    }
    for (i, (teks_todo, selesai)) in app.data.todos.iter().take(4).enumerate() {
        let y = 108 + i as i32 * 28;
        kotak_bulat(hdc, rect(20, y, 372, 24), 10, Some(KARTU), None);
        kotak_bulat(hdc, rect(30, y + 4, 16, 16), 4, None, Some(if *selesai { TEAL } else { ABU_TAB }));
        if *selesai {
            garis(hdc, 33, y + 12, 37, y + 16, TEAL, 2);
            garis(hdc, 37, y + 16, 43, y + 7, TEAL, 2);
        }
        teks(
            hdc,
            &potong(teks_todo, 40),
            rect(56, y, 302, 24),
            13,
            false,
            if *selesai { ABU_REDUP } else { PUTIH },
            DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
        teks(hdc, "×", rect(356, y, 24, 24), 15, false, ABU_REDUP, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
        app.hits.push((rect(20, y, 338, 24), Aksi::TodoToggle(i)));
        app.hits.push((rect(352, y, 40, 24), Aksi::TodoHapus(i)));
    }
}

fn berkas_shelf() -> Vec<std::path::PathBuf> {
    let unduhan = std::env::var("USERPROFILE")
        .map(|p| std::path::PathBuf::from(p).join("Downloads").join("ArusinIsland"))
        .unwrap_or_default();
    let mut hasil: Vec<_> = std::fs::read_dir(&unduhan)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect())
        .unwrap_or_default();
    hasil.sort();
    hasil.truncate(4);
    hasil
}

fn tab_shelf(app: &mut App, hdc: HDC) {
    // Luna-land Files: label Files/Notes tengah, pill Connect putih kanan.
    teks(hdc, "Files", rect(166, 42, 40, 16), 12, true, PUTIH, DT_CENTER | DT_SINGLELINE);
    teks(hdc, "Notes", rect(208, 42, 40, 16), 12, false, ABU_REDUP, DT_CENTER | DT_SINGLELINE);
    let r_connect = rect(320, 40, 72, 22);
    tombol(hdc, r_connect, if app.data.settings.transfer_hp { "putus" } else { "connect" }, true);
    app.hits.push((r_connect, Aksi::Setting(11)));
    kotak_putus(hdc, rect(20, 84, 372, 40), 12, ABU_GELAP);
    let info_shelf = if app.data.settings.transfer_hp {
        match &app.transfer_alamat {
            Some(alamat) => format!("buka {alamat} di hp buat kirim file"),
            None => "transfer hp gagal jalan, port dipakai aplikasi lain".to_string(),
        }
    } else {
        "file di Downloads/ArusinIsland tampil di sini".to_string()
    };
    teks(hdc, &info_shelf, rect(20, 84, 372, 40), 12, false, ABU_TAB, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    let berkas = berkas_shelf();
    if berkas.is_empty() {
        teks(hdc, "shelf kosong", rect(20, 140, 372, 18), 13, false, ABU_REDUP, DT_CENTER | DT_SINGLELINE);
        if !app.data.settings.transfer_hp {
            teks(hdc, "nyalakan transfer hp di setting > shelf", rect(20, 162, 372, 15), 11, false, ABU_REDUP, DT_CENTER | DT_SINGLELINE);
        }
        return;
    }
    for (i, jalur) in berkas.iter().enumerate() {
        let y = 132 + i as i32 * 28;
        kotak_bulat(hdc, rect(20, y, 372, 24), 10, Some(KARTU), None);
        ikon(hdc, 6, 36, y + 12, TEAL);
        let nama = jalur.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        teks(hdc, &potong(&nama, 42), rect(54, y, 328, 24), 13, true, PUTIH, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        app.hits.push((rect(20, y, 372, 24), Aksi::ShelfBuka(i)));
    }
}

fn tab_catatan(app: &mut App, hdc: HDC) {
    teks(hdc, "catatan cepat", rect(20, 72, 200, 15), 12, false, ABU_TAB, DT_LEFT | DT_SINGLELINE);
    kotak_bulat(hdc, rect(20, 90, 372, 116), 14, Some(KARTU), None);
    let isi = if app.data.catatan.is_empty() {
        "tulis di sini, kesimpan sendiri...".to_string()
    } else {
        format!("{}▏", app.data.catatan)
    };
    teks(
        hdc,
        &isi,
        rect(36, 100, 340, 98),
        14,
        false,
        if app.data.catatan.is_empty() { ABU_REDUP } else { PUTIH },
        DT_LEFT | DT_WORDBREAK,
    );
    teks(hdc, "tersimpan otomatis di perangkat ini", rect(20, 214, 372, 14), 11, false, ABU_REDUP, DT_LEFT | DT_SINGLELINE);
}

fn tab_notif(app: &mut App, hdc: HDC) {
    let mut y_mulai = 72;
    if let Some(build) = app.update_build {
        if build > BUILD_NATIVE {
            let r = rect(20, 72, 372, 30);
            kotak_bulat(hdc, r, 12, Some(KARTU), Some(ABU_GELAP));
            teks(
                hdc,
                &format!("update native build {build} tersedia"),
                rect(32, 72, 300, 30),
                13,
                true,
                PUTIH,
                DT_LEFT | DT_SINGLELINE | DT_VCENTER,
            );
            teks(hdc, "unduh", rect(350, 72, 54, 30), 12, true, TEAL, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
            app.hits.push((r, Aksi::BukaUpdate));
            y_mulai = 108;
        }
    }
    teks(hdc, "Notifications", rect(20, 42, 160, 16), 12, true, PUTIH, DT_LEFT | DT_SINGLELINE);
    if app.notif.is_empty() && y_mulai == 72 {
        ikon_ukuran(hdc, 7, LEBAR_PANEL / 2, 116, 30, ABU_REDUP, HITAM);
        teks(hdc, "All caught up", rect(20, 134, 372, 18), 13, true, PUTIH, DT_CENTER | DT_SINGLELINE);
        teks(hdc, "notif fokus, minum, dan update muncul di sini", rect(20, 154, 372, 14), 10, false, ABU_REDUP, DT_CENTER | DT_SINGLELINE);
        return;
    }
    for (i, n) in app.notif.iter().rev().take(4).enumerate() {
        let y = y_mulai + i as i32 * 32;
        kotak_bulat(hdc, rect(20, y, 372, 26), 12, Some(KARTU), None);
        lingkaran(hdc, 36, y + 13, 4, Some(TEAL), None, 1);
        teks(hdc, &potong(n, 44), rect(50, y, 332, 26), 13, false, PUTIH, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    }
    let r = rect(156, 210, 100, 26);
    tombol(hdc, r, "bersihkan", false);
    app.hits.push((r, Aksi::NotifBersihkan));
}

// ---------- logika ----------

fn buka(app: &mut App, pin: bool) {
    app.terbuka = true;
    if pin {
        app.pin = true;
    }
    app.terakhir_tick = Instant::now();
    atur_timer(app);
    gambar_ulang(app);
}

fn tutup(app: &mut App) {
    app.terbuka = false;
    app.pin = false;
    app.hover_tab = None;
    app.terakhir_tick = Instant::now();
    atur_timer(app);
    gambar_ulang(app);
}

fn simpan(app: &App) {
    data::simpan(&app.data);
}

fn tambah_notif(app: &mut App, teks: &str) {
    if !app.data.settings.notifikasi_island {
        return;
    }
    app.notif.push(teks.to_string());
    if app.notif.len() > 20 {
        app.notif.remove(0);
    }
}

fn tangani_klik(app: &mut App, x: i32, y: i32) {
    if !app.terbuka {
        buka(app, true);
        return;
    }
    // Klik ikon tab langsung diproses walau animasi buka belum
    // selesai, biar klik pertama (mis. setting) tidak hilang.
    if y >= 0 && y < 36 {
        let mulai_x = (LEBAR_PANEL - 9 * 28) / 2;
        if x >= mulai_x && x < mulai_x + 9 * 28 {
            let tab = ((x - mulai_x) / 28) as usize;
            if tab == 8 {
                tutup(app);
                buka_setting(app);
            } else {
                app.tab = tab;
                app.anim = 1.0;
                pasang_posisi(app, true);
            }
            gambar_ulang(app);
            return;
        }
    }
    if app.anim < 0.55 {
        app.anim = 1.0;
        pasang_posisi(app, true);
        gambar_ulang(app);
        return;
    }
    // hit terakhir menang (digambar paling akhir)
    let aksi = app
        .hits
        .iter()
        .rev()
        .find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
        .map(|(r, a)| (*r, *a));
    let Some((r, aksi)) = aksi else { return };
    match aksi {
        Aksi::Tab(8) => {
            tutup(app);
            buka_setting(app);
        }
        Aksi::Tab(t) => { app.tab = t; pasang_posisi(app, true); }
        Aksi::ToggleMusik => media::kontrol("toggle"),
        Aksi::Next => media::kontrol("next"),
        Aksi::Prev => media::kontrol("prev"),
        Aksi::Seek => {
            let m = media_klon(app);
            if m.durasi > 0.0 {
                let rasio = (x - r.left) as f64 / (r.right - r.left) as f64;
                media::seek(rasio.clamp(0.0, 1.0) * m.durasi);
            }
        }
        Aksi::PomoToggle => {
            if app.pomo_sisa == 0 {
                app.pomo_sisa = app.data.settings.pomo_menit as u64 * 60;
            }
            app.pomo_jalan = !app.pomo_jalan;
            app.pomo_terakhir = Instant::now();
        }
        Aksi::PomoReset => {
            app.pomo_jalan = false;
            app.pomo_sisa = app.data.settings.pomo_menit as u64 * 60;
        }
        Aksi::MinumTambah => {
            app.data.minum_ml += 250;
            if app.data.minum_ml >= app.data.settings.target_minum {
                tambah_notif(app, "target minum hari ini tercapai");
            }
            simpan(app);
        }
        Aksi::MinumReset => {
            app.data.minum_ml = 0;
            simpan(app);
        }
        Aksi::TodoToggle(i) => {
            if let Some(t) = app.data.todos.get_mut(i) {
                t.1 = !t.1;
            }
            simpan(app);
        }
        Aksi::TodoHapus(i) => {
            if i < app.data.todos.len() {
                app.data.todos.remove(i);
            }
            simpan(app);
        }
        Aksi::Setting(i) => ubah_setting(app, i),
        Aksi::BukaUpdate => {
            let _ = std::process::Command::new("explorer")
                .arg("https://github.com/epep32/ArusinIsland/releases")
                .spawn();
        }
        Aksi::Kecilkan => tutup(app),
        Aksi::Sembunyi => sembunyi_tampil(app),
        Aksi::NotifBersihkan => app.notif.clear(),
        Aksi::ShelfBuka(i) => {
            if let Some(jalur) = berkas_shelf().get(i) {
                let _ = std::process::Command::new("explorer").arg(jalur).spawn();
            }
        }
        _ => {}
    }
    gambar_ulang(app);
}

fn sembunyi_tampil(app: &mut App) {
    app.tersembunyi = !app.tersembunyi;
    unsafe {
        let _ = ShowWindow(app.hwnd, if app.tersembunyi { SW_HIDE } else { SW_SHOWNA });
    }
    if !app.tersembunyi {
        pasang_posisi(app, true);
    }
}

fn layar_penuh(app: &App) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() || fg == app.hwnd {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() {
            return false;
        }
        let m = app.monitor_rect;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

fn sedang_animasi(app: &App) -> bool {
    let target = if app.terbuka { 1.0 } else { 0.0 };
    (app.anim - target).abs() > 0.001
        || (app.lebar_notch_anim - app.lebar_notch_target_terakhir).abs() > 0.5
}

// Timer cepat 16ms hanya saat animasi; idle melambat biar hemat.
fn atur_timer(app: &mut App) {
    let m = media_klon(app);
    let mau = if sedang_animasi(app) {
        16
    } else if !app.terbuka && m.ada && m.main {
        200 // eq bars + cek ganti lirik notch
    } else if app.terbuka && ((app.tab <= 1 && m.ada && m.main) || app.pomo_jalan) {
        250 // progres lagu / lirik panel / pomodoro
    } else {
        500
    };
    if mau != app.timer_ms {
        app.timer_ms = mau;
        unsafe {
            SetTimer(app.hwnd, TIMER_TICK, mau, None);
        }
    }
}

// Sidik isi layar: repaint idle hanya kalau yang tampil benar-benar berubah.
fn tanda_layar(app: &App) -> String {
    let m = media_klon(app);
    let (jam, _, _) = jam_sekarang();
    let lirik_aktif = app
        .lirik
        .lock()
        .ok()
        .and_then(|l| l.aktif(m.posisi_sekarang()).map(|i| l.baris[i].1.clone()))
        .unwrap_or_default();
    format!(
        "{}|{}|{}|{}|{}|{:?}|{}|{}|{}|{}|{}|{}",
        app.terbuka,
        app.tab,
        jam,
        m.judul,
        m.main,
        app.baterai,
        lirik_aktif,
        m.posisi_sekarang() as i64,
        app.pomo_sisa,
        app.pomo_jalan,
        app.data.minum_ml,
        app.notif.len()
    ) + &format!("|{}|{}|{}", app.data.settings.flush_notch, app.tipis || app.tipis_otomatis, app.unduhan_aktif) + &format!(
        "|{:?}|{:?}|{}|{:?}",
        hud_teks(app),
        privasi_aktif(app),
        app.terjemah_cache.len(),
        app.update_build
    )
}

fn tick(app: &mut App) {
    app.tick += 1;
    let sekarang = Instant::now();
    let dt = sekarang
        .duration_since(app.terakhir_tick)
        .as_secs_f32()
        .clamp(0.001, 0.05);
    app.terakhir_tick = sekarang;

    // animasi buka/tutup berbasis waktu nyata, bukan langkah per tick:
    // 320ms penuh, di 16ms per frame jadi sekitar 24 frame mulus.
    let target = if app.terbuka { 1.0 } else { 0.0 };
    let mut bergerak = false;
    if (app.anim - target).abs() > 0.001 {
        let langkah = dt / 0.32;
        app.anim = if app.anim < target {
            (app.anim + langkah).min(target)
        } else {
            (app.anim - langkah).max(target)
        };
        bergerak = true;
    }
    // lebar notch meluncur ke lebar lirik baru, tidak lompat.
    let lebar_target = lebar_notch_target(app) as f32;
    app.lebar_notch_target_terakhir = lebar_target;
    if (app.lebar_notch_anim - lebar_target).abs() > 0.5 {
        let faktor = (dt * 14.0).min(1.0);
        app.lebar_notch_anim += (lebar_target - app.lebar_notch_anim) * faktor;
        if (app.lebar_notch_anim - lebar_target).abs() <= 0.5 {
            app.lebar_notch_anim = lebar_target;
        }
        bergerak = true;
    }
    if bergerak {
        pasang_posisi(app, false);
        gambar_ulang(app);
        app.tanda_terakhir = tanda_layar(app);
    } else {
        // idle: repaint hanya kalau isi berubah (lirik ganti, progres
        // jalan, jam ganti menit, eq bars bergerak).
        let mut tanda = tanda_layar(app);
        if !app.terbuka {
            let m = media_klon(app);
            if m.ada && m.main {
                tanda.push_str(&format!("|eq{}", app.tick % 5));
            }
        }
        if tanda != app.tanda_terakhir {
            app.tanda_terakhir = tanda;
            pasang_posisi(app, false);
            gambar_ulang(app);
        }
    }
    // hover keluar -> tutup setelah 600ms, kecuali di-pin klik
    if app.terbuka && !app.pin && !app.di_dalam {
        match app.keluar_sejak {
            None => app.keluar_sejak = Some(sekarang),
            Some(t) if t.elapsed() >= Duration::from_millis(600) => {
                app.keluar_sejak = None;
                tutup(app);
            }
            _ => {}
        }
    } else {
        app.keluar_sejak = None;
    }
    // pomodoro
    if app.pomo_jalan {
        let lewat = app.pomo_terakhir.elapsed();
        if lewat >= Duration::from_secs(1) {
            let detik = lewat.as_secs();
            app.pomo_terakhir += Duration::from_secs(detik);
            if detik >= app.pomo_sisa {
                app.pomo_sisa = 0;
                app.pomo_jalan = false;
                tambah_notif(app, "sesi fokus selesai, istirahat dulu");
                if app.data.settings.notifikasi_island {
                    buka(app, false);
                    app.tab = 2;
                }
            } else {
                app.pomo_sisa -= detik;
            }
        }
    }
    // hasil terjemahan dari thread
    if let Ok(mut slot) = app.terjemah_hasil.lock() {
        if let Some((asli, hasil)) = slot.take() {
            if app.terjemah_cache.len() > 200 {
                app.terjemah_cache.clear();
            }
            app.terjemah_cache.insert(asli, hasil);
            gambar_ulang(app);
        }
    }
    // minta terjemahan baris aktif kalau toggle nyala
    if app.data.settings.terjemah_lirik && app.terbuka && app.tab == 0 {
        let m = media_klon(app);
        let aktif = app
            .lirik
            .lock()
            .ok()
            .and_then(|l| l.aktif(m.posisi_sekarang()).map(|i| l.baris[i].1.clone()));
        if let Some(baris) = aktif {
            if !app.terjemah_cache.contains_key(&baris) && app.terjemah_pending != baris {
                app.terjemah_pending = baris.clone();
                let slot = app.terjemah_hasil.clone();
                std::thread::spawn(move || {
                    let hasil = data::terjemah(&baris);
                    if let Ok(mut s) = slot.lock() {
                        *s = Some((baris, hasil));
                    }
                });
            }
        }
    }
    atur_timer(app);
}

fn tick_lambat(app: &mut App) {
    app.baterai = media::baterai();
    let update_slot = app.update_slot.clone();
    if let Ok(slot) = update_slot.lock() {
        if let Some(build) = *slot {
            if app.update_build != Some(build) {
                app.update_build = Some(build);
                if build > BUILD_NATIVE && app.data.settings.cek_update {
                    tambah_notif(app, &format!("update native build {build} sudah rilis"));
                }
                gambar_ulang(app);
            }
        }
    }
    if app.data.settings.mcp_bridge {
        let m = media_klon(app);
        let status = format!(
            "{{\"musik\":{{\"judul\":{},\"artis\":{},\"main\":{}}},\"pomodoro\":{{\"sisa_detik\":{},\"jalan\":{}}},\"todo_belum\":{},\"minum_ml\":{}}}",
            fitur::json_teks(&m.judul),
            fitur::json_teks(&m.artis),
            m.main,
            app.pomo_sisa,
            app.pomo_jalan,
            app.data.todos.iter().filter(|t| !t.1).count(),
            app.data.minum_ml
        );
        fitur::mcp_status_atur(status);
    }
    if let Some((persen, cas)) = app.baterai {
        if persen <= 20 && !cas && !app.baterai_diingatkan {
            app.baterai_diingatkan = true;
            tambah_notif(app, &format!("baterai tinggal {persen}%, colok cas"));
        }
        if cas || persen > 30 {
            app.baterai_diingatkan = false;
        }
    }
    // reset minum harian
    let (_, _, kunci_tanggal) = jam_sekarang();
    if app.data.minum_tanggal != kunci_tanggal {
        app.data.minum_tanggal = kunci_tanggal;
        app.data.minum_ml = 0;
        simpan(app);
    }
    // Pantau Unduhan di Pill: file .crdownload/.part di Downloads.
    let unduhan_baru = if app.data.settings.pantau_unduhan {
        std::env::var("USERPROFILE")
            .map(|p| std::path::PathBuf::from(p).join("Downloads"))
            .ok()
            .and_then(|d| std::fs::read_dir(d).ok())
            .map(|rd| {
                rd.flatten().any(|e| {
                    let nama = e.file_name().to_string_lossy().to_lowercase();
                    nama.ends_with(".crdownload")
                        || nama.ends_with(".part")
                        || nama.ends_with(".download")
                })
            })
            .unwrap_or(false)
    } else {
        false
    };
    if unduhan_baru != app.unduhan_aktif {
        app.unduhan_aktif = unduhan_baru;
        pasang_posisi(app, true);
        gambar_ulang(app);
    }
    // Mengecil Otomatis: jendela penuh -> pill tipis, bukan sembunyi.
    if app.data.settings.mengecil_otomatis && !app.tersembunyi {
        let penuh = layar_penuh(app);
        if penuh != app.tipis_otomatis {
            app.tipis_otomatis = penuh;
            if penuh && app.fullscreen_sembunyi {
                app.fullscreen_sembunyi = false;
                unsafe {
                    let _ = ShowWindow(app.hwnd, SW_SHOWNA);
                }
            }
            pasang_posisi(app, true);
            gambar_ulang(app);
        }
    } else if app.tipis_otomatis {
        app.tipis_otomatis = false;
        pasang_posisi(app, true);
        gambar_ulang(app);
    }
    // sadar fullscreen
    if app.data.settings.sembunyi_fullscreen
        && !app.data.settings.mengecil_otomatis
        && !app.tersembunyi
    {
        let penuh = layar_penuh(app);
        if penuh && !app.fullscreen_sembunyi {
            app.fullscreen_sembunyi = true;
            unsafe {
                let _ = ShowWindow(app.hwnd, SW_HIDE);
            }
        } else if !penuh && app.fullscreen_sembunyi {
            app.fullscreen_sembunyi = false;
            unsafe {
                let _ = ShowWindow(app.hwnd, SW_SHOWNA);
            }
            pasang_posisi(app, true);
        }
    }
}

fn ubah_setting(app: &mut App, i: usize) {
            use std::sync::atomic::Ordering;
            match i {
                0 => app.data.settings.hover_buka = !app.data.settings.hover_buka,
                1 => app.data.settings.lirik_notch = !app.data.settings.lirik_notch,
                2 => app.data.settings.tampil_baterai = !app.data.settings.tampil_baterai,
                3 => {
                    app.data.settings.sembunyi_fullscreen =
                        !app.data.settings.sembunyi_fullscreen
                }
                4 => {
                    app.autostart = !app.autostart;
                    data::autostart_atur(app.autostart);
                }
                5 => {
                    let s = &mut app.data.settings;
                    s.pomo_menit = match s.pomo_menit {
                        15 => 25,
                        25 => 45,
                        45 => 60,
                        _ => 15,
                    };
                    if !app.pomo_jalan {
                        app.pomo_sisa = s.pomo_menit as u64 * 60;
                    }
                }
                6 => {
                    let s = &mut app.data.settings;
                    s.target_minum = match s.target_minum {
                        1500 => 2000,
                        2000 => 2500,
                        2500 => 3000,
                        _ => 1500,
                    };
                }
                7 => app.data.settings.terjemah_lirik = !app.data.settings.terjemah_lirik,
                8 => {
                    app.data.settings.tampil_privasi = !app.data.settings.tampil_privasi;
                    fitur::PRIVASI_NYALA
                        .store(app.data.settings.tampil_privasi, Ordering::SeqCst);
                }
                9 => {
                    app.data.settings.hud_volume = !app.data.settings.hud_volume;
                    fitur::HUD_NYALA.store(app.data.settings.hud_volume, Ordering::SeqCst);
                }
                10 => app.data.settings.cek_update = !app.data.settings.cek_update,
                11 => {
                    app.data.settings.transfer_hp = !app.data.settings.transfer_hp;
                    app.transfer_alamat =
                        fitur::transfer_atur(app.data.settings.transfer_hp);
                }
                12 => {
                    app.data.settings.mcp_bridge = !app.data.settings.mcp_bridge;
                    app.mcp_alamat = fitur::mcp_atur(app.data.settings.mcp_bridge);
                }
                13 => app.data.settings.mascot = !app.data.settings.mascot,
                15 => {
                    app.data.settings.flush_notch = !app.data.settings.flush_notch;
                    pasang_posisi(app, true);
                }
                16 => app.data.settings.tanggal_idle = !app.data.settings.tanggal_idle,
                17 => app.data.settings.pantau_unduhan = !app.data.settings.pantau_unduhan,
                18 => {
                    app.data.settings.mengecil_otomatis =
                        !app.data.settings.mengecil_otomatis;
                    if !app.data.settings.mengecil_otomatis {
                        app.tipis = false;
                        app.tipis_otomatis = false;
                    }
                    pasang_posisi(app, true);
                }
                19 => {
                    app.data.settings.notifikasi_island =
                        !app.data.settings.notifikasi_island
                }
                _ => {
                    let jumlah = daftar_monitor().len().max(1);
                    app.data.settings.monitor = (app.data.settings.monitor + 1) % jumlah;
                    pasang_posisi(app, true);
                }
            }
            simpan(app);
}

// ---------- jendela setting terpisah gaya luna-land ----------
// Sidebar + kartu toggle terang bahasa Indonesia, digambar GDI
// sendiri. Kategori: Dynamic Island / Transfer HP / AI Agent /
// Pembaruan / Panduan, pilihan Dynamic Pill vs Flush Notch,
// ID/EN, tombol Buka Island.

fn t<'a>(app: &App, id: &'a str, en: &'a str) -> &'a str {
    if app.data.settings.bahasa_en { en } else { id }
}

const SET_BG: COLORREF = COLORREF(0x00ecf1f2); // #f2f1ec krem luna, BGR
const SET_SIDEBAR: COLORREF = COLORREF(0x00e4eaec); // #eceae4
const SET_CARD: COLORREF = COLORREF(0x00ffffff);
const SET_INK: COLORREF = COLORREF(0x00141414);
const SET_MUTED: COLORREF = COLORREF(0x006e6e6e);
const SET_LINE: COLORREF = COLORREF(0x00d8dfE1);
const SET_OFF: COLORREF = COLORREF(0x00bec6c8);
const SET_TEAL: COLORREF = COLORREF(0x006e760f); // #0f766e teal gelap Arusin, BGR

fn saklar_setting(hdc: HDC, x: i32, y: i32, aktif: bool) {
    kotak_bulat(
        hdc,
        rect(x, y, 38, 22),
        11,
        Some(if aktif { SET_TEAL } else { SET_OFF }),
        None,
    );
    lingkaran(hdc, if aktif { x + 27 } else { x + 11 }, y + 11, 8, Some(SET_CARD), None, 1);
}

fn baris_toggle(
    app: &mut App,
    hdc: HDC,
    x: i32,
    y: i32,
    w: i32,
    judul: &str,
    desc: &str,
    aktif: bool,
    indeks: usize,
) {
    teks(hdc, judul, rect(x, y + 1, w - 60, 17), 14, true, SET_INK, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
    teks_bobot(hdc, desc, rect(x, y + 18, w - 60, 15), 12, 500, SET_MUTED, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
    saklar_setting(hdc, x + w - 38, y + 7, aktif);
    garis(hdc, x, y + 35, x + w, y + 35, SET_LINE, 1);
    app.setting_hits.push((rect(x, y, w, 36), Aksi::Setting(indeks)));
}

fn gambar_setting(app: &mut App, hdc: HDC) {
    app.setting_hits.clear();
    isi_rect(hdc, rect(0, 0, LEBAR_SETTING, TINGGI_SETTING), SET_BG);
    isi_rect(hdc, rect(0, 0, 210, TINGGI_SETTING), SET_SIDEBAR);
    // logo + nama di sidebar
    gambar_logo(hdc, 22, 24, 30, SET_SIDEBAR, app.skala);
    teks(hdc, "Arusin Island", rect(62, 24, 140, 20), 16, true, SET_INK, DT_LEFT | DT_SINGLELINE);
    teks(hdc, &format!("v0.1.0 · native {}", BUILD_NATIVE), rect(62, 44, 140, 15), 11, false, SET_MUTED, DT_LEFT | DT_SINGLELINE);

    let kategori = [
        t(app, "Dynamic Island", "Dynamic Island"),
        t(app, "Transfer HP", "Phone Transfer"),
        t(app, "AI Agent", "AI Agent"),
        t(app, "Pembaruan", "Updates"),
        t(app, "Panduan", "Guide"),
    ];
    let ikon_kat = [0usize, 5, 2, 7, 6];
    for (i, nama) in kategori.iter().enumerate() {
        let y = 84 + i as i32 * 44;
        if i == app.set_kat {
            kotak_bulat(hdc, rect(14, y, 182, 36), 10, Some(SET_CARD), None);
        }
        ikon_ukuran(hdc, ikon_kat[i], 36, y + 18, 20, if i == app.set_kat { SET_INK } else { SET_MUTED }, SET_SIDEBAR);
        teks(
            hdc,
            nama,
            rect(54, y, 140, 36),
            13,
            i == app.set_kat,
            if i == app.set_kat { SET_INK } else { SET_MUTED },
            DT_LEFT | DT_SINGLELINE | DT_VCENTER,
        );
        app.setting_hits.push((rect(14, y, 182, 36), Aksi::SetKat(i)));
    }
    // ID / EN + Buka Island di bawah sidebar
    kotak_bulat(hdc, rect(14, 536, 182, 34), 10, Some(rgb(226, 224, 216)), None);
    let en = app.data.settings.bahasa_en;
    if !en {
        kotak_bulat(hdc, rect(18, 540, 86, 26), 8, Some(SET_CARD), None);
    } else {
        kotak_bulat(hdc, rect(106, 540, 86, 26), 8, Some(SET_CARD), None);
    }
    teks(hdc, "ID", rect(18, 540, 86, 26), 12, true, SET_INK, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    teks(hdc, "EN", rect(106, 540, 86, 26), 12, true, SET_INK, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    app.setting_hits.push((rect(18, 540, 86, 26), Aksi::SetBahasa(false)));
    app.setting_hits.push((rect(106, 540, 86, 26), Aksi::SetBahasa(true)));
    let r_buka = rect(14, 582, 182, 40);
    kotak_bulat(hdc, r_buka, 12, Some(SET_TEAL), None);
    teks(hdc, t(app, "Buka Island", "Open Island"), r_buka, 13, true, SET_CARD, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    app.setting_hits.push((r_buka, Aksi::BukaIsland));

    let x = 238;
    let w = LEBAR_SETTING - x - 28;
    let s = app.data.settings.clone();
    match app.set_kat {
        0 => {
            teks(hdc, "Dynamic Island", rect(x, 22, w, 30), 24, true, SET_INK, DT_LEFT | DT_SINGLELINE);
            // Dua kartu pilihan bentuk, kayak luna-land.
            for (i, flush) in [false, true].iter().enumerate() {
                let cx = x + i as i32 * 320;
                let dipilih = s.flush_notch == *flush;
                kotak_bulat(
                    hdc,
                    rect(cx, 60, 304, 104),
                    14,
                    Some(SET_CARD),
                    Some(if dipilih { SET_INK } else { SET_LINE }),
                );
                kotak_bulat(hdc, rect(cx + 12, 72, 280, 44), 8, Some(rgb(238, 237, 231)), None);
                if *flush {
                    kotak_bulat(hdc, rect(cx + 112, 72, 80, 20), 8, Some(SET_INK), None);
                    isi_rect(hdc, rect(cx + 112, 72, 80, 8), SET_INK);
                } else {
                    kotak_bulat(hdc, rect(cx + 107, 86, 90, 18), 9, Some(SET_INK), None);
                }
                lingkaran(hdc, cx + 172, if *flush { 82 } else { 95 }, 3, Some(TEAL), None, 1);
                teks(
                    hdc,
                    if *flush { "Flush Notch" } else { "Dynamic Pill" },
                    rect(cx + 14, 123, 220, 18),
                    14,
                    true,
                    SET_INK,
                    DT_LEFT | DT_SINGLELINE,
                );
                teks(
                    hdc,
                    if *flush {
                        t(app, "Menempel rata di tepi atas", "Flush against the top edge")
                    } else {
                        t(app, "Kapsul melayang di tengah", "Floating capsule in the center")
                    },
                    rect(cx + 14, 142, 240, 15),
                    12,
                    false,
                    SET_MUTED,
                    DT_LEFT | DT_SINGLELINE,
                );
                if dipilih {
                    lingkaran(hdc, cx + 278, 140, 10, Some(SET_TEAL), None, 1);
                    garis(hdc, cx + 273, 140, cx + 277, 144, SET_CARD, 2);
                    garis(hdc, cx + 277, 144, cx + 284, 135, SET_CARD, 2);
                }
                app.setting_hits.push((rect(cx, 60, 304, 104), Aksi::SetFlush(*flush)));
            }
            // Kartu daftar toggle.
            kotak_bulat(hdc, rect(x, 176, w, 332), 14, Some(SET_CARD), None);
            let baris: [(usize, &str, &str, bool); 9] = [
                (9, t(app, "HUD Island", "Island HUD"), t(app, "Suara, charger & baterai tanpa popup Windows", "Volume, charger & battery without Windows popups"), s.hud_volume),
                (1, t(app, "Lirik Sinkron", "Synced Lyrics"), t(app, "Lirik berjalan mengikuti lagu di pill & panel", "Lyrics follow the song in the pill & panel"), s.lirik_notch),
                (7, t(app, "Terjemahan Lirik Asing", "Foreign Lyric Translation"), t(app, "Tampilkan terjemahan halus di bawah lirik asing (ber-cache lokal)", "Show a soft translation under foreign lyrics (local cache)"), s.terjemah_lirik),
                (16, t(app, "Tanggal di Jam Idle", "Date on Idle Clock"), t(app, "Tampilkan hari dan tanggal singkat di samping jam saat idle", "Show the day and short date next to the idle clock"), s.tanggal_idle),
                (17, t(app, "Pantau Unduhan di Pill", "Watch Downloads in Pill"), t(app, "Tandai unduhan browser yang sedang aktif berjalan", "Mark browser downloads that are actively running"), s.pantau_unduhan),
                (18, t(app, "Mengecil Otomatis", "Auto Shrink"), t(app, "Jadi tipis saat jendela penuh (atau klik 2x Island)", "Go slim when a window is full (or double-click Island)"), s.mengecil_otomatis),
                (3, t(app, "Sembunyi saat Fullscreen", "Hide on Fullscreen"), t(app, "Otomatis hilang saat game atau video layar penuh", "Auto-hide during fullscreen games or video"), s.sembunyi_fullscreen),
                (19, t(app, "Notifikasi Island", "Island Notifications"), t(app, "Banner singkat untuk fokus, minum, baterai, dan update", "Short banners for focus, water, battery, and updates"), s.notifikasi_island),
                (4, t(app, "Jalankan saat Windows Nyala", "Run at Windows Startup"), t(app, "Aktif otomatis di latar belakang saat Windows nyala", "Start automatically in the background with Windows"), app.autostart),
            ];
            for (n, (indeks, judul, desc, aktif)) in baris.iter().enumerate() {
                baris_toggle(app, hdc, x + 16, 180 + n as i32 * 36, w - 32, judul, desc, *aktif, *indeks);
            }
            // Layar tampilan + durasi fokus.
            kotak_bulat(hdc, rect(x, 520, w, 96), 14, Some(SET_CARD), None);
            teks(hdc, t(app, "Layar Tampilan", "Display"), rect(x + 16, 530, 260, 16), 14, true, SET_INK, DT_LEFT | DT_SINGLELINE);
            teks(hdc, t(app, "Posisi multi-monitor · klik buat ganti", "Multi-monitor position · click to switch"), rect(x + 16, 547, 320, 13), 12, false, SET_MUTED, DT_LEFT | DT_SINGLELINE);
            let label_monitor = if s.monitor == 0 {
                t(app, "Utama", "Main").to_string()
            } else {
                format!("Monitor {}", s.monitor + 1)
            };
            let r_mon = rect(x + w - 128, 528, 112, 30);
            kotak_bulat(hdc, r_mon, 9, Some(SET_CARD), Some(SET_LINE));
            teks(hdc, &label_monitor, r_mon, 12, true, SET_INK, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
            app.setting_hits.push((r_mon, Aksi::Setting(14)));
            garis(hdc, x + 16, 566, x + w - 16, 566, SET_LINE, 1);
            teks(hdc, t(app, "Durasi Fokus", "Focus Duration"), rect(x + 16, 574, 220, 16), 14, true, SET_INK, DT_LEFT | DT_SINGLELINE);
            teks(hdc, t(app, "Timer Pomodoro di Dynamic Island", "Pomodoro timer in the Dynamic Island"), rect(x + 16, 591, 280, 13), 12, false, SET_MUTED, DT_LEFT | DT_SINGLELINE);
            kotak_bulat(hdc, rect(x + w - 216, 572, 200, 32), 10, Some(rgb(226, 224, 216)), None);
            for (i, menit) in [15u32, 25, 45, 50].iter().enumerate() {
                let r = rect(x + w - 212 + i as i32 * 49, 576, 46, 24);
                if s.pomo_menit == *menit {
                    kotak_bulat(hdc, r, 8, Some(SET_CARD), None);
                }
                teks(hdc, &format!("{menit}m"), r, 12, s.pomo_menit == *menit, SET_INK, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
                app.setting_hits.push((r, Aksi::SetPomo(*menit)));
            }
        }
        1 => {
            teks(hdc, t(app, "Transfer HP", "Phone Transfer"), rect(x, 22, w, 30), 24, true, SET_INK, DT_LEFT | DT_SINGLELINE);
            kotak_bulat(hdc, rect(x, 64, w, 150), 14, Some(SET_CARD), None);
            baris_toggle(app, hdc, x + 16, 72, w - 32, t(app, "Terima File dari HP (Wi-Fi)", "Receive Files from Phone (Wi-Fi)"), t(app, "Server lokal kecil, cuma jalan saat toggle ini nyala", "Small local server, only runs while this is on"), s.transfer_hp, 11);
            let info = if s.transfer_hp {
                match &app.transfer_alamat {
                    Some(a) => format!("{} {a}", t(app, "Buka di HP:", "Open on phone:")),
                    None => t(app, "Gagal jalan, port dipakai aplikasi lain", "Failed to start, port is in use").to_string(),
                }
            } else {
                t(app, "File masuk ke Downloads/ArusinIsland, maks 200 MB", "Files land in Downloads/ArusinIsland, max 200 MB").to_string()
            };
            teks(hdc, &info, rect(x + 16, 122, w - 32, 16), 12, false, SET_MUTED, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
            let r = rect(x + 16, 152, 140, 36);
            kotak_bulat(hdc, r, 12, Some(SET_TEAL), None);
            teks(hdc, if s.transfer_hp { t(app, "Putus", "Disconnect") } else { "Connect" }, r, 13, true, SET_CARD, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
            app.setting_hits.push((r, Aksi::Setting(11)));
            teks(hdc, t(app, "Tab Files di Island menampilkan file yang sudah masuk, klik buat membuka.", "The Files tab in Island lists received files, click to open."), rect(x, 234, w, 36), 12, false, SET_MUTED, DT_LEFT | DT_WORDBREAK);
        }
        2 => {
            teks(hdc, "AI Agent", rect(x, 22, w, 30), 24, true, SET_INK, DT_LEFT | DT_SINGLELINE);
            kotak_bulat(hdc, rect(x, 64, w, 150), 14, Some(SET_CARD), None);
            baris_toggle(app, hdc, x + 16, 72, w - 32, t(app, "MCP Bridge (Lokal)", "MCP Bridge (Local)"), t(app, "Status musik, fokus, todo & minum buat agen AI di PC ini", "Music, focus, todo & water status for AI agents on this PC"), s.mcp_bridge, 12);
            baris_toggle(app, hdc, x + 16, 108, w - 32, t(app, "Privacy Dots", "Privacy Dots"), t(app, "Titik hijau/oranye saat kamera atau mikrofon dipakai", "Green/orange dot while camera or microphone is in use"), s.tampil_privasi, 8);
            baris_toggle(app, hdc, x + 16, 144, w - 32, t(app, "Mode Mascot", "Mascot Mode"), t(app, "Mata berkedip di pill, lonjak saat lagu main", "Blinking eyes in the pill, bouncing while music plays"), s.mascot, 13);
            let info = match &app.mcp_alamat {
                Some(a) => format!("MCP: {a}"),
                None => t(app, "Server MCP cuma jalan saat toggle nyala, biar RAM tetap kecil.", "The MCP server only runs while on, keeping RAM small.").to_string(),
            };
            teks(hdc, &info, rect(x, 234, w, 18), 12, false, SET_MUTED, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
        }
        3 => {
            teks(hdc, t(app, "Pembaruan", "Updates"), rect(x, 22, w, 30), 24, true, SET_INK, DT_LEFT | DT_SINGLELINE);
            kotak_bulat(hdc, rect(x, 64, w, 110), 14, Some(SET_CARD), None);
            baris_toggle(app, hdc, x + 16, 72, w - 32, t(app, "Cek Update Otomatis", "Check for Updates"), t(app, "Periksa rilis native terbaru tiap 6 jam", "Check the latest native release every 6 hours"), s.cek_update, 10);
            teks(hdc, &format!("Arusin Island Native v0.1.0 · build {BUILD_NATIVE}"), rect(x + 16, 122, w - 32, 16), 12, false, SET_MUTED, DT_LEFT | DT_SINGLELINE);
            let status = match app.update_build {
                Some(b) if b > BUILD_NATIVE => format!("{} {b}", t(app, "Update tersedia: build", "Update available: build")),
                _ => t(app, "Sudah versi terbaru yang diketahui", "Already on the latest known version").to_string(),
            };
            teks(hdc, &status, rect(x + 16, 142, w - 32, 16), 12, true, SET_INK, DT_LEFT | DT_SINGLELINE);
            let r = rect(x, 194, 170, 38);
            kotak_bulat(hdc, r, 12, Some(SET_TEAL), None);
            teks(hdc, t(app, "Buka Rilis", "Open Releases"), r, 13, true, SET_CARD, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
            app.setting_hits.push((r, Aksi::BukaUpdate));
        }
        _ => {
            teks(hdc, t(app, "Panduan", "Guide"), rect(x, 22, w, 30), 24, true, SET_INK, DT_LEFT | DT_SINGLELINE);
            let langkah = [
                t(app, "Arahkan kursor ke pill di tengah atas buat membuka panel.", "Hover the pill at the top center to open the panel."),
                t(app, "Klik pill buat mengunci panel, klik ikon buat ganti tab.", "Click the pill to pin the panel, click icons to switch tabs."),
                t(app, "Klik 2x Island buat jadi tipis kalau Mengecil Otomatis nyala.", "Double-click Island to go slim when Auto Shrink is on."),
                t(app, "Klik kanan ikon tray buat tampil/sembunyi, setting, keluar.", "Right-click the tray icon to show/hide, settings, quit."),
            ];
            for (i, teks_langkah) in langkah.iter().enumerate() {
                lingkaran(hdc, x + 12, 82 + i as i32 * 34, 11, Some(SET_INK), None, 1);
                teks(hdc, &format!("{}", i + 1), rect(x + 1, 82 + i as i32 * 34 - 8, 22, 16), 11, true, SET_CARD, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
                teks(hdc, teks_langkah, rect(x + 34, 82 + i as i32 * 34 - 9, w - 34, 18), 13, false, SET_INK, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
            }
            kotak_bulat(hdc, rect(x, 232, w, 150), 14, Some(SET_CARD), None);
            baris_toggle(app, hdc, x + 16, 240, w - 32, t(app, "Hover Buat Buka", "Hover to Open"), t(app, "Panel membuka saat kursor menyentuh pill", "Panel opens when the cursor touches the pill"), s.hover_buka, 0);
            baris_toggle(app, hdc, x + 16, 276, w - 32, t(app, "Tampilkan Baterai", "Show Battery"), t(app, "Ring persen baterai, petir saat dicas", "Battery percent ring, bolt while charging"), s.tampil_baterai, 2);
            teks(hdc, t(app, "Target Minum Harian", "Daily Water Target"), rect(x + 16, 322, 300, 16), 14, true, SET_INK, DT_LEFT | DT_SINGLELINE);
            teks(hdc, &format!("{} ml · {}", s.target_minum, t(app, "klik buat ganti", "click to change")), rect(x + 16, 340, 300, 14), 12, false, SET_MUTED, DT_LEFT | DT_SINGLELINE);
            let r = rect(x + w - 128, 320, 112, 32);
            kotak_bulat(hdc, r, 10, Some(SET_CARD), Some(SET_LINE));
            teks(hdc, &format!("{} ml", s.target_minum), r, 12, true, SET_INK, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
            app.setting_hits.push((r, Aksi::Setting(6)));
        }
    }
}

fn gambar_ulang_setting(app: &App) {
    if !app.setting_hwnd.is_invalid() {
        unsafe {
            let _ = InvalidateRect(app.setting_hwnd, None, false);
        }
    }
}

fn buka_setting(app: &mut App) {
    unsafe {
        if app.setting_hwnd.is_invalid() {
            let instance = GetModuleHandleW(None).unwrap_or_default();
            let kelas = wide("ArusinIslandSetting");
            let judul = wide("Arusin Island — Setting");
            let m = monitor_terpilih(app);
            let w = (LEBAR_SETTING as f32 * app.skala).round() as i32;
            let h = (TINGGI_SETTING as f32 * app.skala).round() as i32 + 32;
            let x = m.left + (m.right - m.left - w) / 2;
            let y = m.top + (m.bottom - m.top - h) / 2;
            if let Ok(hwnd) = CreateWindowExW(
                WS_EX_APPWINDOW,
                PCWSTR(kelas.as_ptr()),
                PCWSTR(judul.as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                x,
                y,
                w,
                h,
                None,
                None,
                windows::Win32::Foundation::HINSTANCE(instance.0),
                Some(app as *mut App as *const core::ffi::c_void),
            ) {
                app.setting_hwnd = hwnd;
            }
        }
        if !app.setting_hwnd.is_invalid() {
            let _ = ShowWindow(app.setting_hwnd, SW_SHOW);
            let _ = SetForegroundWindow(app.setting_hwnd);
            gambar_ulang_setting(app);
        }
    }
}

fn tangani_klik_setting(app: &mut App, x: i32, y: i32) {
    let aksi = app
        .setting_hits
        .iter()
        .rev()
        .find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
        .map(|(_, a)| *a);
    let Some(aksi) = aksi else { return };
    match aksi {
        Aksi::SetKat(k) => app.set_kat = k,
        Aksi::SetFlush(flush) => {
            app.data.settings.flush_notch = flush;
            simpan(app);
            pasang_posisi(app, true);
            gambar_ulang(app);
        }
        Aksi::SetBahasa(en) => {
            app.data.settings.bahasa_en = en;
            simpan(app);
        }
        Aksi::SetPomo(menit) => {
            app.data.settings.pomo_menit = menit;
            if !app.pomo_jalan {
                app.pomo_sisa = menit as u64 * 60;
            }
            simpan(app);
        }
        Aksi::BukaIsland => {
            if app.tersembunyi {
                sembunyi_tampil(app);
            }
            buka(app, true);
            unsafe {
                let _ = ShowWindow(app.setting_hwnd, SW_HIDE);
            }
        }
        Aksi::Setting(i) => ubah_setting(app, i),
        Aksi::BukaUpdate => {
            let _ = std::process::Command::new("explorer")
                .arg("https://github.com/epep32/ArusinIsland/releases")
                .spawn();
        }
        _ => {}
    }
    gambar_ulang_setting(app);
    gambar_ulang(app);
}

// ---------- tray ----------

fn tray_tambah(hwnd: HWND) {
    unsafe {
        let ikon = ikon_logo(32);
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: ikon,
            ..Default::default()
        };
        let tip = wide("Arusin Island Native");
        nid.szTip[..tip.len().min(127)].copy_from_slice(&tip[..tip.len().min(127)]);
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn tray_hapus(hwnd: HWND) {
    unsafe {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn menu_tray(app: &mut App) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let tampil = wide(if app.tersembunyi { "Tampil" } else { "Sembunyi" });
        let setting = wide("Setting");
        let keluar = wide("Keluar");
        let _ = AppendMenuW(menu, MF_STRING, 1, PCWSTR(tampil.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, 3, PCWSTR(setting.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, 2, PCWSTR(keluar.as_ptr()));
        let mut pos = POINT::default();
        let _ = GetCursorPos(&mut pos);
        let _ = SetForegroundWindow(app.hwnd);
        let pilihan = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pos.x,
            pos.y,
            0,
            app.hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        match pilihan.0 {
            1 => sembunyi_tampil(app),
            3 => buka_setting(app),
            2 => {
                tray_hapus(app.hwnd);
                PostQuitMessage(0);
            }
            _ => {}
        }
    }
}

// ---------- window proc ----------


// Koordinat mouse jendela -> koordinat desain panel 380x230,
// memperhitungkan skala animasi dan DPI.
fn mouse_panel(app: &App, lparam: LPARAM) -> (i32, i32) {
    let mx = (lparam.0 & 0xffff) as i16 as f32 / app.skala;
    let my = ((lparam.0 >> 16) & 0xffff) as i16 as f32 / app.skala;
    if app.terbuka {
        let (w, h) = ukuran_logis(app);
        (
            (mx * LEBAR_PANEL as f32 / w.max(1) as f32) as i32,
            (my * tinggi_panel(app) as f32 / h.max(1) as f32) as i32,
        )
    } else {
        (mx as i32, my as i32)
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    if msg == WM_CREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return LRESULT(0);
    }
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *ptr;
    if hwnd == app.setting_hwnd && !app.setting_hwnd.is_invalid() {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut client = RECT::default();
                let _ = GetClientRect(hwnd, &mut client);
                let fw = (client.right - client.left).max(1);
                let fh = (client.bottom - client.top).max(1);
                let mem = CreateCompatibleDC(hdc);
                let bmp = CreateCompatibleBitmap(hdc, fw, fh);
                let bmp_lama = SelectObject(mem, bmp);
                let sx = fw as f32 / LEBAR_SETTING as f32;
                let sy = fh as f32 / TINGGI_SETTING as f32;
                SKALA_GAMBAR.with(|s| s.set((sx, sy)));
                SetGraphicsMode(mem, GM_ADVANCED);
                let xf = XFORM { eM11: sx, eM12: 0.0, eM21: 0.0, eM22: sy, eDx: 0.0, eDy: 0.0 };
                let _ = SetWorldTransform(mem, &xf);
                gambar_setting(app, mem);
                let _ = BitBlt(hdc, 0, 0, fw, fh, mem, 0, 0, SRCCOPY);
                SelectObject(mem, bmp_lama);
                let _ = DeleteObject(bmp);
                let _ = DeleteDC(mem);
                let _ = EndPaint(hwnd, &ps);
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_LBUTTONDOWN => {
                let mut client = RECT::default();
                let _ = GetClientRect(hwnd, &mut client);
                let fw = (client.right - client.left).max(1) as f32;
                let fh = (client.bottom - client.top).max(1) as f32;
                let mx = (lparam.0 & 0xffff) as i16 as f32 * LEBAR_SETTING as f32 / fw;
                let my = ((lparam.0 >> 16) & 0xffff) as i16 as f32 * TINGGI_SETTING as f32 / fh;
                tangani_klik_setting(app, mx as i32, my as i32);
                return LRESULT(0);
            }
            WM_CLOSE => {
                let _ = ShowWindow(hwnd, SW_HIDE);
                return LRESULT(0);
            }
            _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let (w, h) = ukuran_logis(app);
            let (fw, fh) = ukuran_sekarang(app);
            // double buffer biar tidak flicker; digambar di koordinat
            // logis tapi bitmap-nya fisik sesuai skala DPI, jadi teks
            // tetap tajam di scaling Windows 125%/150%.
            let mem = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, fw, fh);
            let bmp_lama = SelectObject(mem, bmp);
            // Panel digambar di koordinat desain 380x230 lalu
            // diskalakan ke ukuran jendela saat animasi, jadi
            // membesarnya fluid kayak transform scale WebView.
            // Notch digambar 1:1. Skala DPI tetap dikalikan.
            let (sx, sy) = if app.anim >= 0.55 {
                (
                    app.skala * w as f32 / LEBAR_PANEL as f32,
                    app.skala * h as f32 / tinggi_panel(app) as f32,
                )
            } else {
                (app.skala, app.skala)
            };
            SKALA_GAMBAR.with(|s| s.set((sx, sy)));
            if (sx - 1.0).abs() > 0.01 || (sy - 1.0).abs() > 0.01 {
                SetGraphicsMode(mem, GM_ADVANCED);
                let xf = XFORM {
                    eM11: sx,
                    eM12: 0.0,
                    eM21: 0.0,
                    eM22: sy,
                    eDx: 0.0,
                    eDy: 0.0,
                };
                let _ = SetWorldTransform(mem, &xf);
            }
            if app.anim >= 0.55 {
                gambar(app, mem, LEBAR_PANEL, tinggi_panel(app));
            } else {
                gambar(app, mem, w, h);
            }
            let _ = BitBlt(hdc, 0, 0, fw, fh, mem, 0, 0, SRCCOPY);
            SelectObject(mem, bmp_lama);
            let _ = DeleteObject(bmp);
            let _ = DeleteDC(mem);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_TIMER => {
            match wparam.0 {
                TIMER_TICK => tick(app),
                TIMER_LAMBAT => tick_lambat(app),
                _ => {}
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (mx, my) = mouse_panel(app, lparam);
            let hover = if app.anim >= 0.55 {
                app.hits
                    .iter()
                    .rev()
                    .find(|(r, a)| {
                        matches!(a, Aksi::Tab(_))
                            && mx >= r.left && mx < r.right && my >= r.top && my < r.bottom
                    })
                    .and_then(|(_, a)| match a {
                        Aksi::Tab(t) => Some(*t),
                        _ => None,
                    })
            } else {
                None
            };
            if hover != app.hover_tab {
                app.hover_tab = hover;
                gambar_ulang(app);
            }
            if !app.di_dalam {
                app.di_dalam = true;
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
                if !app.terbuka && app.data.settings.hover_buka {
                    buka(app, false);
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            app.di_dalam = false;
            if app.hover_tab.is_some() {
                app.hover_tab = None;
                gambar_ulang(app);
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xffff) as u32;
            if dpi > 0 {
                app.skala = dpi as f32 / 96.0;
                pasang_posisi(app, true);
                gambar_ulang(app);
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            if app.data.settings.mengecil_otomatis {
                app.tipis = !app.tipis;
                if app.tipis {
                    tutup(app);
                }
                pasang_posisi(app, true);
                gambar_ulang(app);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = mouse_panel(app, lparam);
            let _ = SetFocus(hwnd);
            tangani_klik(app, x, y);
            LRESULT(0)
        }
        WM_CHAR => {
            let c = char::from_u32(wparam.0 as u32).unwrap_or('\0');
            if app.terbuka {
                match app.tab {
                    4 => {
                        // todo
                        if c == '\r' {
                            let teks = app.input.trim().to_string();
                            if !teks.is_empty() {
                                app.data.todos.push((teks, false));
                                app.input.clear();
                                simpan(app);
                            }
                        } else if c == '\u{8}' {
                            app.input.pop();
                        } else if !c.is_control() && app.input.chars().count() < 80 {
                            app.input.push(c);
                        }
                        gambar_ulang(app);
                    }
                    6 => {
                        // catatan
                        if c == '\r' {
                            app.data.catatan.push('\n');
                        } else if c == '\u{8}' {
                            app.data.catatan.pop();
                        } else if !c.is_control() && app.data.catatan.chars().count() < 2000 {
                            app.data.catatan.push(c);
                        }
                        simpan(app);
                        gambar_ulang(app);
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_TRAY => {
            let kejadian = (lparam.0 & 0xffff) as u32;
            if kejadian == WM_LBUTTONUP {
                sembunyi_tampil(app);
            } else if kejadian == WM_RBUTTONUP {
                menu_tray(app);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            tray_hapus(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    let media_slot = Arc::new(Mutex::new(Media::default()));
    let lirik_slot = Arc::new(Mutex::new(Lirik::default()));

    // poll media + ambil lirik saat lagu ganti
    {
        let lirik_thread = lirik_slot.clone();
        media::mulai_poll(media_slot.clone(), move |m| {
            let (judul, artis, album, durasi, kunci) = (
                m.judul.clone(),
                m.artis.clone(),
                m.album.clone(),
                m.durasi,
                m.kunci(),
            );
            let lirik_thread = lirik_thread.clone();
            std::thread::spawn(move || {
                let baris = data::ambil_lirik(&judul, &artis, &album, durasi);
                if let Ok(mut slot) = lirik_thread.lock() {
                    *slot = Lirik { kunci, baris };
                }
            });
        });
    }

    let mut data_awal = data::muat();
    let (_, _, kunci_tanggal) = jam_sekarang();
    if data_awal.minum_tanggal != kunci_tanggal {
        data_awal.minum_tanggal = kunci_tanggal;
        data_awal.minum_ml = 0;
    }
    let pomo_awal = data_awal.settings.pomo_menit as u64 * 60;

    let mut app = Box::new(App {
        hwnd: HWND::default(),
        terbuka: false,
        pin: false,
        anim: 0.0,
        tab: 0,
        di_dalam: false,
        keluar_sejak: None,
        lebar_notch_anim: 240.0,
        lebar_notch_target_terakhir: 240.0,
        timer_ms: 500,
        terakhir_tick: Instant::now(),
        ukuran_terpasang: (0, 0),
        skala: 1.0,
        hover_tab: None,
        set_kat: 0,
        tanda_terakhir: String::new(),
        media: media_slot,
        lirik: lirik_slot,
        data: data_awal,
        pomo_sisa: pomo_awal,
        pomo_jalan: false,
        pomo_terakhir: Instant::now(),
        baterai: media::baterai(),
        baterai_diingatkan: false,
        notif: Vec::new(),
        input: String::new(),
        hits: Vec::new(),
        tersembunyi: false,
        fullscreen_sembunyi: false,
        tick: 0,
        autostart: data::autostart_aktif(),
        status_fitur: Arc::new(Mutex::new(fitur::StatusFitur::default())),
        terjemah_cache: std::collections::HashMap::new(),
        terjemah_pending: String::new(),
        terjemah_hasil: Arc::new(Mutex::new(None)),
        update_slot: Arc::new(Mutex::new(None)),
        update_build: None,
        transfer_alamat: None,
        mcp_alamat: None,
        monitor_rect: RECT::default(),
        setting_hwnd: HWND::default(),
        setting_hits: Vec::new(),
        tipis: false,
        tipis_otomatis: false,
        unduhan_aktif: false,
    });

    // Fitur tambahan: poll privasi/HUD, server kalau toggle tersimpan
    // nyala, cek update sekarang + tiap 6 jam.
    {
        use std::sync::atomic::Ordering;
        fitur::PRIVASI_NYALA.store(app.data.settings.tampil_privasi, Ordering::SeqCst);
        fitur::HUD_NYALA.store(app.data.settings.hud_volume, Ordering::SeqCst);
        fitur::mulai_poll_fitur(app.status_fitur.clone());
        if app.data.settings.transfer_hp {
            app.transfer_alamat = fitur::transfer_atur(true);
        }
        if app.data.settings.mcp_bridge {
            app.mcp_alamat = fitur::mcp_atur(true);
        }
        let slot = app.update_slot.clone();
        let cek = app.data.settings.cek_update;
        std::thread::spawn(move || loop {
            if cek {
                if let Some(build) = data::build_native_terbaru() {
                    if let Ok(mut s) = slot.lock() {
                        *s = Some(build);
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(6 * 3600));
        });
    }

    unsafe {
        // Tanpa ini Windows men-stretch bitmap notch di scaling
        // 125%/150% dan font-nya blur.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // Poppins dibundel; kalau gagal, keluarga_font fallback sendiri.
        let _ = muat_poppins();
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let kelas = wide("ArusinIslandNative");
        let judul = wide("Arusin Island");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(wnd_proc),
            hInstance: windows::Win32::Foundation::HINSTANCE(instance.0),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: ikon_logo(32),
            hIconSm: ikon_logo(16),
            lpszClassName: PCWSTR(kelas.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let kelas_setting = wide("ArusinIslandSetting");
        let wc_setting = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: windows::Win32::Foundation::HINSTANCE(instance.0),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: ikon_logo(32),
            hIconSm: ikon_logo(16),
            lpszClassName: PCWSTR(kelas_setting.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc_setting);

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(kelas.as_ptr()),
            PCWSTR(judul.as_ptr()),
            WS_POPUP,
            0,
            0,
            240,
            TINGGI_NOTCH,
            None,
            None,
            windows::Win32::Foundation::HINSTANCE(instance.0),
            Some(&mut *app as *mut App as *const core::ffi::c_void),
        )
        .expect("gagal bikin jendela notch");
        app.hwnd = hwnd;
        let dpi = GetDpiForWindow(hwnd);
        if dpi > 0 {
            app.skala = dpi as f32 / 96.0;
        }
        app.lebar_notch_anim = lebar_notch_target(&app) as f32;
        app.lebar_notch_target_terakhir = app.lebar_notch_anim;
        pasang_posisi(&mut app, true);
        let _ = ShowWindow(hwnd, SW_SHOWNA);
        tray_tambah(hwnd);
        SetTimer(hwnd, TIMER_TICK, 500, None);
        SetTimer(hwnd, TIMER_LAMBAT, 1000, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    // app tetap hidup sampai loop selesai
    drop(app);
}
