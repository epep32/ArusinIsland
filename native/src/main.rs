// Arusin Island Native — Rust + Win32 murni, tanpa Tauri/WebView.
// Notch hitam nempel tengah atas layar, digambar pakai GDI.
// Terinspirasi konsep luna-land dan tampilan Nusa Notch,
// kode ditulis sendiri dari nol.
#![windows_subsystem = "windows"]

mod data;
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

const LEBAR_PANEL: i32 = 380;
const TINGGI_PANEL: i32 = 230;
const TINGGI_NOTCH: i32 = 38;
const NAMA_TAB: [&str; 9] = [
    "musik", "lirik", "fokus", "minum", "todo", "shelf", "catatan", "notif", "setting",
];

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}
const HITAM: COLORREF = COLORREF(0x000a0a0a);
const PUTIH: COLORREF = COLORREF(0x00f5f5f5);
const ABU: COLORREF = COLORREF(0x009a9a9a);
const ABU_GELAP: COLORREF = COLORREF(0x003a3a3a);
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
}

fn lebar_notch_target(app: &App) -> i32 {
    let m = app.media.lock().map(|m| m.clone()).unwrap_or_default();
    let teks = teks_notch(app, &m);
    let kanan = if app.data.settings.tampil_baterai && app.baterai.is_some() {
        76
    } else {
        16
    };
    // 34 = ruang eq/titik kiri sampai awal teks.
    let lebar = 34 + lebar_teks(&teks, 15, true) + kanan;
    let layar = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let maks = ((layar as f32 / app.skala.max(0.5)) as i32 - 40).clamp(320, 640);
    lebar.clamp(210, maks)
}

fn teks_notch(app: &App, m: &Media) -> String {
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
    jam_sekarang().0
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
        format!("{:02}.{:02}", t.wHour, t.wMinute),
        format!("{hari}, {} {bulan}", t.wDay),
        format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay),
    )
}

fn ukuran_logis(app: &App) -> (i32, i32) {
    let t = app.anim.clamp(0.0, 1.0);
    // smootherstep: mulai dan berhenti sama-sama halus, buka maupun tutup.
    let e = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let w = app.lebar_notch_anim + (LEBAR_PANEL as f32 - app.lebar_notch_anim) * e;
    let h = TINGGI_NOTCH as f32 + (TINGGI_PANEL as f32 - TINGGI_NOTCH as f32) * e;
    (w.round() as i32, h.round() as i32)
}

fn ukuran_sekarang(app: &App) -> (i32, i32) {
    let (w, h) = ukuran_logis(app);
    (
        (w as f32 * app.skala).round() as i32,
        (h as f32 * app.skala).round() as i32,
    )
}

fn pasang_posisi(app: &mut App, paksa: bool) {
    let (w, h) = ukuran_sekarang(app);
    if !paksa && app.ukuran_terpasang == (w, h) {
        return;
    }
    app.ukuran_terpasang = (w, h);
    let layar = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let x = (layar - w) / 2;
    unsafe {
        let _ = SetWindowPos(
            app.hwnd,
            HWND_TOPMOST,
            x,
            0,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        // Sudut atas siku, bawah membulat: gabung rect atas + round rect.
        let r = ((if app.anim > 0.5 { 18 } else { 16 }) as f32 * app.skala).round() as i32;
        let bulat = CreateRoundRectRgn(0, 0, w + 1, h + 1, r * 2, r * 2);
        let atas = CreateRectRgn(0, 0, w, r);
        let gabung = CreateRectRgn(0, 0, 0, 0);
        CombineRgn(gabung, bulat, atas, RGN_OR);
        SetWindowRgn(app.hwnd, gabung, true);
        let _ = DeleteObject(bulat);
        let _ = DeleteObject(atas);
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
        let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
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

fn font(ukuran: i32, tebal: bool) -> HFONT {
    // Cache per (ukuran, tebal): bikin font tiap teks tiap frame itu
    // yang bikin animasi berat. Font cache hidup selama aplikasi jalan.
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static CACHE: RefCell<HashMap<(i32, bool), isize>> = RefCell::new(HashMap::new());
    }
    CACHE.with(|c| {
        if let Some(v) = c.borrow().get(&(ukuran, tebal)) {
            return HFONT(*v as *mut core::ffi::c_void);
        }
        let nama = wide("Segoe UI");
        let f = unsafe {
            CreateFontW(
                -ukuran,
                0,
                0,
                0,
                if tebal { 600 } else { 400 },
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
        c.borrow_mut().insert((ukuran, tebal), f.0 as isize);
        f
    })
}

fn lebar_teks(s: &str, ukuran: i32, tebal: bool) -> i32 {
    unsafe {
        let hdc = GetDC(None);
        if hdc.is_invalid() {
            return s.chars().count() as i32 * ukuran / 2;
        }
        let lama = SelectObject(hdc, font(ukuran, tebal));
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

fn teks(hdc: HDC, s: &str, mut r: RECT, ukuran: i32, tebal: bool, warna: COLORREF, format: DRAW_TEXT_FORMAT) {
    unsafe {
        let f = font(ukuran, tebal);
        let lama = SelectObject(hdc, f);
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, warna);
        let mut w = wide(s);
        DrawTextW(hdc, &mut w, &mut r, format);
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
// 0 musik, 1 lirik, 2 fokus, 3 minum, 4 todo, 5 shelf, 6 catatan, 7 notif, 8 setting
fn ikon(hdc: HDC, tab: usize, cx: i32, cy: i32, warna: COLORREF) {
    match tab {
        0 => {
            // nada musik
            garis(hdc, cx + 4, cy - 7, cx + 4, cy + 5, warna, 2);
            garis(hdc, cx + 4, cy - 7, cx - 3, cy - 5, warna, 2);
            garis(hdc, cx - 3, cy - 5, cx - 3, cy + 6, warna, 2);
            lingkaran(hdc, cx - 5, cy + 6, 3, Some(warna), None, 1);
            lingkaran(hdc, cx + 2, cy + 5, 3, Some(warna), None, 1);
        }
        1 => {
            // garis teks lirik
            for (i, lebar) in [14, 10, 14, 8].iter().enumerate() {
                let y = cy - 6 + i as i32 * 4;
                garis(hdc, cx - 7, y, cx - 7 + lebar, y, warna, 2);
            }
        }
        2 => {
            // target fokus
            lingkaran(hdc, cx, cy, 8, None, Some(warna), 2);
            lingkaran(hdc, cx, cy, 4, None, Some(warna), 2);
            lingkaran(hdc, cx, cy, 1, Some(warna), None, 1);
        }
        3 => {
            // gelas minum
            garis(hdc, cx - 6, cy - 8, cx - 4, cy + 8, warna, 2);
            garis(hdc, cx + 6, cy - 8, cx + 4, cy + 8, warna, 2);
            garis(hdc, cx - 4, cy + 8, cx + 4, cy + 8, warna, 2);
            garis(hdc, cx - 5, cy - 2, cx + 5, cy - 2, warna, 2);
        }
        4 => {
            // kotak centang
            kotak_bulat(hdc, rect(cx - 7, cy - 7, 14, 14), 4, None, Some(warna));
            garis(hdc, cx - 4, cy, cx - 1, cy + 4, warna, 2);
            garis(hdc, cx - 1, cy + 4, cx + 5, cy - 4, warna, 2);
        }
        5 => {
            // folder shelf
            garis(hdc, cx - 8, cy + 6, cx - 8, cy - 5, warna, 2);
            garis(hdc, cx - 8, cy - 5, cx - 2, cy - 5, warna, 2);
            garis(hdc, cx - 2, cy - 5, cx, cy - 2, warna, 2);
            garis(hdc, cx, cy - 2, cx + 8, cy - 2, warna, 2);
            garis(hdc, cx + 8, cy - 2, cx + 8, cy + 6, warna, 2);
            garis(hdc, cx + 8, cy + 6, cx - 8, cy + 6, warna, 2);
        }
        6 => {
            // dokumen catatan
            kotak_bulat(hdc, rect(cx - 6, cy - 8, 12, 16), 3, None, Some(warna));
            garis(hdc, cx - 3, cy - 3, cx + 3, cy - 3, warna, 2);
            garis(hdc, cx - 3, cy + 1, cx + 3, cy + 1, warna, 2);
            garis(hdc, cx - 3, cy + 5, cx + 1, cy + 5, warna, 2);
        }
        7 => {
            // lonceng notif
            garis(hdc, cx - 6, cy + 5, cx + 6, cy + 5, warna, 2);
            garis(hdc, cx - 6, cy + 5, cx - 4, cy - 4, warna, 2);
            garis(hdc, cx + 6, cy + 5, cx + 4, cy - 4, warna, 2);
            garis(hdc, cx - 4, cy - 4, cx + 4, cy - 4, warna, 2);
            lingkaran(hdc, cx, cy + 8, 2, Some(warna), None, 1);
        }
        _ => {
            // slider setting
            for (i, pos) in [-3, 4, -1].iter().enumerate() {
                let y = cy - 6 + i as i32 * 6;
                garis(hdc, cx - 8, y, cx + 8, y, warna, 2);
                lingkaran(hdc, cx + pos, y, 3, Some(HITAM), Some(warna), 2);
            }
        }
    }
}

fn gambar_baterai(hdc: HDC, x: i32, cy: i32, persen: u8, cas: bool) {
    // Ring seperti indikator HP user: lingkaran terisi persen,
    // petir di tengah kalau lagi dicas.
    let r = 9;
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
        rect(x + 12, cy - 8, 32, 16),
        12,
        false,
        ABU,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER,
    );
}

fn tombol(hdc: HDC, r: RECT, label: &str, utama: bool) {
    if utama {
        kotak_bulat(hdc, r, 14, Some(PUTIH), None);
        teks(hdc, label, r, 13, true, HITAM, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    } else {
        kotak_bulat(hdc, r, 14, None, Some(ABU_GELAP));
        teks(hdc, label, r, 13, false, PUTIH, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    }
}

// ---------- gambar utama ----------

fn gambar(app: &mut App, hdc: HDC, w: i32, h: i32) {
    app.hits.clear();
    isi_rect(hdc, rect(0, 0, w, h), HITAM);
    if app.anim < 0.55 {
        gambar_notch(app, hdc, w, h);
    } else {
        gambar_panel(app, hdc);
    }
}

fn gambar_notch(app: &mut App, hdc: HDC, w: i32, h: i32) {
    let m = app.media.lock().map(|m| m.clone()).unwrap_or_default();
    let cy = h / 2;
    // eq bars / titik teal kiri
    if m.ada && m.main {
        for i in 0..3 {
            let fase = ((app.tick / 3 + i as u64 * 2) % 5) as i32;
            let tinggi = 4 + fase * 2;
            isi_rect(hdc, rect(14 + i * 5, cy - tinggi / 2, 3, tinggi), TEAL);
        }
    } else {
        lingkaran(hdc, 18, cy, 4, Some(TEAL), None, 1);
    }
    let teks_notch = teks_notch(app, &m);
    let kanan = if app.data.settings.tampil_baterai && app.baterai.is_some() {
        76
    } else {
        16
    };
    teks(
        hdc,
        &teks_notch,
        rect(34, 0, w - 34 - kanan, h),
        15,
        true,
        PUTIH,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
    );
    if app.data.settings.tampil_baterai {
        if let Some((persen, cas)) = app.baterai {
            gambar_baterai(hdc, w - 58, cy, persen, cas);
        }
    }
}

fn gambar_panel(app: &mut App, hdc: HDC) {
    let (jam, tanggal, _) = jam_sekarang();
    // header: jam + tanggal kiri
    teks(hdc, &jam, rect(14, 6, 76, 20), 16, true, PUTIH, DT_LEFT | DT_SINGLELINE);
    teks(hdc, &tanggal, rect(14, 26, 86, 14), 11, false, ABU, DT_LEFT | DT_SINGLELINE);
    // tab ikon tengah (ikon saja sesuai permintaan, label kecil di bawahnya)
    let mulai_x = 94;
    for tab in 0..9 {
        let r = rect(mulai_x + tab as i32 * 25, 6, 24, 26);
        if tab == app.tab {
            kotak_bulat(hdc, r, 8, Some(rgb(42, 42, 42)), None);
        }
        ikon(hdc, tab, r.left + 12, r.top + 13, if tab == app.tab { PUTIH } else { ABU });
        app.hits.push((r, Aksi::Tab(tab)));
    }
    // label fitur: yang lagi di-hover, kalau tidak ada ya tab aktif.
    // biar jelas lagi di fitur apa tanpa nama permanen di semua ikon.
    let label_tab = app.hover_tab.unwrap_or(app.tab);
    let cx_label = mulai_x + label_tab as i32 * 25 + 12;
    teks(
        hdc,
        NAMA_TAB[label_tab],
        rect(cx_label - 30, 33, 60, 14),
        11,
        true,
        if app.hover_tab.is_some() && app.hover_tab != Some(app.tab) { ABU } else { TEAL },
        DT_CENTER | DT_SINGLELINE,
    );
    // baterai kanan atas, tidak lagi ketimpa ikon tab
    if app.data.settings.tampil_baterai {
        if let Some((persen, cas)) = app.baterai {
            gambar_baterai(hdc, LEBAR_PANEL - 48, 18, persen, cas);
        }
    }
    let r_kecil = rect(LEBAR_PANEL - 24, 32, 18, 14);
    garis(hdc, r_kecil.left + 3, 39, r_kecil.left + 15, 39, ABU, 2);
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
        _ => tab_setting(app, hdc),
    }
}

fn media_klon(app: &App) -> Media {
    app.media.lock().map(|m| m.clone()).unwrap_or_default()
}

fn tab_musik(app: &mut App, hdc: HDC) {
    let m = media_klon(app);
    // cover placeholder kotak netral + ikon nada
    kotak_bulat(hdc, rect(16, 52, 44, 44), 8, Some(rgb(32, 32, 32)), None);
    ikon(hdc, 0, 38, 74, TEAL);
    if m.ada && !m.judul.is_empty() {
        teks(hdc, &m.judul, rect(70, 50, 294, 22), 17, true, PUTIH, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
        teks(hdc, &m.artis, rect(70, 74, 294, 18), 14, false, ABU, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
    } else {
        teks(hdc, "tidak ada lagu", rect(70, 58, 294, 20), 15, true, PUTIH, DT_LEFT | DT_SINGLELINE);
        teks(hdc, "putar lagu di aplikasi musik apa pun", rect(70, 80, 294, 16), 12, false, ABU, DT_LEFT | DT_SINGLELINE);
    }
    // lirik aktif + berikutnya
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
    if !aktif.is_empty() {
        teks(hdc, &aktif, rect(16, 104, 348, 24), 17, true, PUTIH, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
        teks(hdc, &berikut, rect(16, 130, 348, 18), 13, false, ABU, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
    // progres
    let bar = rect(16, 152, 348, 5);
    kotak_bulat(hdc, bar, 3, Some(ABU_GELAP), None);
    if m.durasi > 0.0 {
        let lebar = ((posisi / m.durasi) * 348.0) as i32;
        kotak_bulat(hdc, rect(16, 152, lebar.max(5), 5), 3, Some(TEAL), None);
    }
    app.hits.push((rect(16, 146, 348, 16), Aksi::Seek));
    teks(hdc, &fmt_waktu(posisi), rect(16, 160, 60, 14), 11, false, ABU, DT_LEFT | DT_SINGLELINE);
    teks(hdc, &fmt_waktu(m.durasi), rect(304, 160, 60, 14), 11, false, ABU, DT_RIGHT | DT_SINGLELINE);
    // kontrol
    let cy = 196;
    for (i, aksi) in [Aksi::Prev, Aksi::ToggleMusik, Aksi::Next].iter().enumerate() {
        let cx = 150 + i as i32 * 40;
        let utama = i == 1;
        lingkaran(hdc, cx, cy, if utama { 17 } else { 14 }, if utama { Some(PUTIH) } else { None }, if utama { None } else { Some(ABU_GELAP) }, 1);
        let warna = if utama { HITAM } else { PUTIH };
        match i {
            0 => {
                garis(hdc, cx - 4, cy - 6, cx - 4, cy + 6, warna, 2);
                garis(hdc, cx + 6, cy - 6, cx - 2, cy, warna, 2);
                garis(hdc, cx - 2, cy, cx + 6, cy + 6, warna, 2);
            }
            1 => {
                if m.main {
                    garis(hdc, cx - 4, cy - 6, cx - 4, cy + 6, warna, 3);
                    garis(hdc, cx + 4, cy - 6, cx + 4, cy + 6, warna, 3);
                } else {
                    garis(hdc, cx - 4, cy - 7, cx - 4, cy + 7, warna, 2);
                    garis(hdc, cx - 4, cy - 7, cx + 7, cy, warna, 2);
                    garis(hdc, cx + 7, cy, cx - 4, cy + 7, warna, 2);
                }
            }
            _ => {
                garis(hdc, cx + 4, cy - 6, cx + 4, cy + 6, warna, 2);
                garis(hdc, cx - 6, cy - 6, cx + 2, cy, warna, 2);
                garis(hdc, cx + 2, cy, cx - 6, cy + 6, warna, 2);
            }
        }
        let label = match i {
            0 => "sebelum",
            1 => if m.main { "jeda" } else { "putar" },
            _ => "berikut",
        };
        teks(hdc, label, rect(cx - 30, cy + 18, 60, 13), 10, false, ABU, DT_CENTER | DT_SINGLELINE);
        app.hits.push((rect(cx - 18, cy - 18, 36, 36), *aksi));
    }
}

fn tab_lirik(app: &mut App, hdc: HDC) {
    let m = media_klon(app);
    let posisi = m.posisi_sekarang();
    let baris = app.lirik.lock().map(|l| l.baris.clone()).unwrap_or_default();
    if baris.is_empty() {
        teks(hdc, "lirik belum ketemu", rect(16, 90, 348, 20), 15, true, PUTIH, DT_CENTER | DT_SINGLELINE);
        teks(hdc, "lirik sinkron diambil dari lrclib", rect(16, 114, 348, 16), 12, false, ABU, DT_CENTER | DT_SINGLELINE);
        return;
    }
    let aktif = baris.iter().rposition(|(t, _)| *t <= posisi).unwrap_or(0);
    let mulai = aktif.saturating_sub(2);
    for (n, i) in (mulai..baris.len().min(mulai + 6)).enumerate() {
        let y = 52 + n as i32 * 29;
        let (ukuran, tebal, warna) = if i == aktif {
            (19, true, PUTIH)
        } else {
            (14, false, ABU)
        };
        teks(hdc, &baris[i].1, rect(16, y, 348, 26), ukuran, tebal, warna, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    }
}

fn tab_fokus(app: &mut App, hdc: HDC) {
    let total = (app.data.settings.pomo_menit as u64) * 60;
    let sisa = app.pomo_sisa;
    let cx = 110;
    let cy = 132;
    let r = 52;
    lingkaran(hdc, cx, cy, r, None, Some(ABU_GELAP), 5);
    unsafe {
        let pen = CreatePen(PS_SOLID, 5, MERAH);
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
        rect(cx - 50, cy - 16, 100, 32),
        28,
        true,
        PUTIH,
        DT_CENTER | DT_SINGLELINE | DT_VCENTER,
    );
    teks(hdc, "fokus", rect(200, 76, 160, 20), 16, true, PUTIH, DT_LEFT | DT_SINGLELINE);
    teks(
        hdc,
        &format!("sesi {} menit", app.data.settings.pomo_menit),
        rect(200, 100, 160, 16),
        12,
        false,
        ABU,
        DT_LEFT | DT_SINGLELINE,
    );
    let r1 = rect(200, 128, 110, 34);
    tombol(hdc, r1, if app.pomo_jalan { "jeda" } else { "mulai" }, true);
    app.hits.push((r1, Aksi::PomoToggle));
    let r2 = rect(200, 170, 110, 30);
    tombol(hdc, r2, "ulang", false);
    app.hits.push((r2, Aksi::PomoReset));
}

fn tab_minum(app: &mut App, hdc: HDC) {
    let target = app.data.settings.target_minum.max(1);
    teks(hdc, &format!("{} ml", app.data.minum_ml), rect(16, 60, 220, 36), 30, true, PUTIH, DT_LEFT | DT_SINGLELINE);
    teks(hdc, &format!("dari target {target} ml hari ini"), rect(16, 100, 300, 16), 12, false, ABU, DT_LEFT | DT_SINGLELINE);
    kotak_bulat(hdc, rect(16, 126, 348, 8), 4, Some(ABU_GELAP), None);
    let lebar = ((app.data.minum_ml as f32 / target as f32).min(1.0) * 348.0) as i32;
    if lebar > 0 {
        kotak_bulat(hdc, rect(16, 126, lebar.max(8), 8), 4, Some(TEAL), None);
    }
    let r1 = rect(16, 152, 130, 36);
    tombol(hdc, r1, "+ 250 ml", true);
    app.hits.push((r1, Aksi::MinumTambah));
    let r2 = rect(158, 152, 110, 36);
    tombol(hdc, r2, "ulang", false);
    app.hits.push((r2, Aksi::MinumReset));
}

fn tab_todo(app: &mut App, hdc: HDC) {
    if app.data.todos.is_empty() {
        teks(hdc, "belum ada todo", rect(16, 70, 348, 18), 14, false, ABU, DT_LEFT | DT_SINGLELINE);
    }
    for (i, (teks_todo, selesai)) in app.data.todos.iter().take(5).enumerate() {
        let y = 52 + i as i32 * 28;
        kotak_bulat(hdc, rect(16, y + 2, 16, 16), 4, None, Some(if *selesai { TEAL } else { ABU }));
        if *selesai {
            garis(hdc, 19, y + 10, 23, y + 14, TEAL, 2);
            garis(hdc, 23, y + 14, 29, y + 5, TEAL, 2);
        }
        teks(
            hdc,
            &potong(teks_todo, 40),
            rect(42, y, 290, 20),
            15,
            false,
            if *selesai { ABU } else { PUTIH },
            DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
        teks(hdc, "×", rect(338, y, 24, 20), 16, false, ABU, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
        app.hits.push((rect(12, y, 320, 24), Aksi::TodoToggle(i)));
        app.hits.push((rect(334, y, 32, 24), Aksi::TodoHapus(i)));
    }
    kotak_bulat(hdc, rect(16, 196, 348, 26), 8, Some(rgb(28, 28, 28)), None);
    let tampil = if app.input.is_empty() {
        "ketik todo lalu enter".to_string()
    } else {
        format!("{}▏", app.input)
    };
    teks(
        hdc,
        &potong(&tampil, 48),
        rect(24, 196, 332, 26),
        14,
        false,
        if app.input.is_empty() { ABU } else { PUTIH },
        DT_LEFT | DT_SINGLELINE | DT_VCENTER,
    );
}

fn berkas_shelf() -> Vec<std::path::PathBuf> {
    let unduhan = std::env::var("USERPROFILE")
        .map(|p| std::path::PathBuf::from(p).join("Downloads").join("ArusinIsland"))
        .unwrap_or_default();
    let mut hasil: Vec<_> = std::fs::read_dir(&unduhan)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect())
        .unwrap_or_default();
    hasil.sort();
    hasil.truncate(6);
    hasil
}

fn tab_shelf(app: &mut App, hdc: HDC) {
    let berkas = berkas_shelf();
    if berkas.is_empty() {
        teks(hdc, "shelf kosong", rect(16, 70, 348, 18), 14, true, PUTIH, DT_LEFT | DT_SINGLELINE);
        teks(hdc, "file di Downloads/ArusinIsland tampil di sini", rect(16, 94, 348, 16), 12, false, ABU, DT_LEFT | DT_SINGLELINE);
        teks(hdc, "transfer hp belum masuk versi native", rect(16, 114, 348, 16), 12, false, ABU, DT_LEFT | DT_SINGLELINE);
        return;
    }
    for (i, jalur) in berkas.iter().enumerate() {
        let y = 52 + i as i32 * 28;
        ikon(hdc, 6, 26, y + 12, TEAL);
        let nama = jalur.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        teks(hdc, &potong(&nama, 42), rect(44, y, 320, 24), 15, false, PUTIH, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        app.hits.push((rect(12, y, 356, 26), Aksi::ShelfBuka(i)));
    }
}

fn tab_catatan(app: &mut App, hdc: HDC) {
    kotak_bulat(hdc, rect(16, 50, 348, 140), 10, Some(rgb(24, 24, 24)), None);
    let isi = if app.data.catatan.is_empty() {
        "ketik catatan cepat di sini".to_string()
    } else {
        format!("{}▏", app.data.catatan)
    };
    teks(
        hdc,
        &isi,
        rect(26, 58, 328, 124),
        15,
        false,
        if app.data.catatan.is_empty() { ABU } else { PUTIH },
        DT_LEFT | DT_WORDBREAK,
    );
    teks(hdc, "tersimpan otomatis di perangkat ini", rect(16, 198, 348, 14), 11, false, ABU, DT_LEFT | DT_SINGLELINE);
}

fn tab_notif(app: &mut App, hdc: HDC) {
    if app.notif.is_empty() {
        teks(hdc, "tidak ada notifikasi", rect(16, 80, 348, 18), 14, false, ABU, DT_CENTER | DT_SINGLELINE);
        return;
    }
    for (i, n) in app.notif.iter().rev().take(5).enumerate() {
        let y = 54 + i as i32 * 28;
        lingkaran(hdc, 24, y + 10, 4, Some(TEAL), None, 1);
        teks(hdc, &potong(n, 44), rect(38, y, 326, 20), 14, false, PUTIH, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    }
    let r = rect(16, 192, 130, 30);
    tombol(hdc, r, "bersihkan", false);
    app.hits.push((r, Aksi::NotifBersihkan));
}

fn tab_setting(app: &mut App, hdc: HDC) {
    let s = &app.data.settings;
    let baris: Vec<(String, bool)> = vec![
        ("hover membuka panel".into(), s.hover_buka),
        ("lirik di notch".into(), s.lirik_notch),
        ("tampil baterai".into(), s.tampil_baterai),
        ("sembunyi saat fullscreen".into(), s.sembunyi_fullscreen),
        ("jalan saat windows mulai".into(), app.autostart),
        (format!("durasi fokus: {} menit", s.pomo_menit), false),
        (format!("target minum: {} ml", s.target_minum), false),
    ];
    for (i, (label, aktif)) in baris.iter().enumerate() {
        let y = 50 + i as i32 * 25;
        teks(hdc, label, rect(16, y, 258, 20), 14, false, PUTIH, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
        teks(
            hdc,
            if i < 5 { if *aktif { "nyala" } else { "mati" } } else { "ubah" },
            rect(276, y, 42, 20),
            11,
            false,
            if *aktif { TEAL } else { ABU },
            DT_RIGHT | DT_SINGLELINE | DT_VCENTER,
        );
        if i < 5 {
            // toggle pill
            let r = rect(322, y + 1, 40, 20);
            kotak_bulat(hdc, r, 10, Some(if *aktif { TEAL } else { ABU_GELAP }), None);
            lingkaran(hdc, if *aktif { 352 } else { 332 }, y + 11, 7, Some(PUTIH), None, 1);
        } else {
            teks(hdc, "›", rect(330, y, 32, 20), 18, false, ABU, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
        }
        app.hits.push((rect(12, y - 2, 356, 24), Aksi::Setting(i)));
    }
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
    app.notif.push(teks.to_string());
    if app.notif.len() > 20 {
        app.notif.remove(0);
    }
}

fn tangani_klik(app: &mut App, x: i32, y: i32) {
    if app.anim < 0.55 {
        buka(app, true);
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
        Aksi::Tab(t) => app.tab = t,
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
        Aksi::Setting(i) => {
            let s = &mut app.data.settings;
            match i {
                0 => s.hover_buka = !s.hover_buka,
                1 => s.lirik_notch = !s.lirik_notch,
                2 => s.tampil_baterai = !s.tampil_baterai,
                3 => s.sembunyi_fullscreen = !s.sembunyi_fullscreen,
                4 => {
                    app.autostart = !app.autostart;
                    data::autostart_atur(app.autostart);
                }
                5 => {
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
                _ => {
                    s.target_minum = match s.target_minum {
                        1500 => 2000,
                        2000 => 2500,
                        2500 => 3000,
                        _ => 1500,
                    };
                }
            }
            simpan(app);
        }
        Aksi::Kecilkan => tutup(app),
        Aksi::Sembunyi => sembunyi_tampil(app),
        Aksi::NotifBersihkan => app.notif.clear(),
        Aksi::ShelfBuka(i) => {
            if let Some(jalur) = berkas_shelf().get(i) {
                let _ = std::process::Command::new("explorer").arg(jalur).spawn();
            }
        }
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

fn layar_penuh() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() {
            return false;
        }
        let lebar = GetSystemMetrics(SM_CXSCREEN);
        let tinggi = GetSystemMetrics(SM_CYSCREEN);
        r.left <= 0 && r.top <= 0 && r.right >= lebar && r.bottom >= tinggi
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
    // 340ms penuh, di 16ms per frame jadi sekitar 21 frame mulus.
    let target = if app.terbuka { 1.0 } else { 0.0 };
    let mut bergerak = false;
    if (app.anim - target).abs() > 0.001 {
        let langkah = dt / 0.34;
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
                buka(app, false);
                app.tab = 2;
            } else {
                app.pomo_sisa -= detik;
            }
        }
    }
    atur_timer(app);
}

fn tick_lambat(app: &mut App) {
    app.baterai = media::baterai();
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
    // sadar fullscreen
    if app.data.settings.sembunyi_fullscreen && !app.tersembunyi {
        let penuh = layar_penuh();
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

// ---------- tray ----------

fn tray_tambah(hwnd: HWND) {
    unsafe {
        let ikon = LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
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
        let keluar = wide("Keluar");
        let _ = AppendMenuW(menu, MF_STRING, 1, PCWSTR(tampil.as_ptr()));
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
            2 => {
                tray_hapus(app.hwnd);
                PostQuitMessage(0);
            }
            _ => {}
        }
    }
}

// ---------- window proc ----------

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
            if (app.skala - 1.0).abs() > 0.01 {
                SetGraphicsMode(mem, GM_ADVANCED);
                let xf = XFORM {
                    eM11: app.skala,
                    eM12: 0.0,
                    eM21: 0.0,
                    eM22: app.skala,
                    eDx: 0.0,
                    eDy: 0.0,
                };
                let _ = SetWorldTransform(mem, &xf);
            }
            gambar(app, mem, w, h);
            let _ = StretchBlt(hdc, 0, 0, fw, fh, mem, 0, 0, w, h, SRCCOPY);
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
            let mx = ((lparam.0 & 0xffff) as i16 as f32 / app.skala) as i32;
            let my = (((lparam.0 >> 16) & 0xffff) as i16 as f32 / app.skala) as i32;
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
        WM_LBUTTONDOWN => {
            let x = ((lparam.0 & 0xffff) as i16 as f32 / app.skala) as i32;
            let y = (((lparam.0 >> 16) & 0xffff) as i16 as f32 / app.skala) as i32;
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
    });

    unsafe {
        // Tanpa ini Windows men-stretch bitmap notch di scaling
        // 125%/150% dan font-nya blur.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let kelas = wide("ArusinIslandNative");
        let judul = wide("Arusin Island");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: windows::Win32::Foundation::HINSTANCE(instance.0),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(kelas.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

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
