#![allow(dead_code)]
use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::updater::DEFAULT_UPDATE_REPO;
use crate::win_system::LocalTime;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TodoItem {
    #[serde(alias = "Title", default)]
    pub title: String,
    #[serde(alias = "Done", default)]
    pub done: bool,
    #[serde(alias = "Daily", default)]
    pub daily: bool,
    #[serde(alias = "Day", default)]
    pub day: Option<String>,
    #[serde(alias = "Time", default)]
    pub time: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    #[serde(alias = "Language")]
    pub language: String,
    #[serde(alias = "NotchMode")]
    pub notch_mode: bool,
    #[serde(default)]
    pub notch_ui_v2: bool,
    #[serde(alias = "FullscreenAutoHide")]
    pub fullscreen_auto_hide: bool,
    #[serde(alias = "Silent")]
    pub silent: bool,
    #[serde(alias = "AutoBreak")]
    pub auto_break: bool,
    #[serde(alias = "AutoLyrics")]
    pub auto_lyrics: bool,
    #[serde(alias = "AutoPeek")]
    pub auto_peek: bool,
    #[serde(alias = "AutoStart")]
    pub auto_start: bool,
    #[serde(alias = "HudOsd")]
    pub hud_osd: bool,
    #[serde(alias = "ShowSysPill")]
    pub show_sys_pill: bool,
    #[serde(alias = "Onboarded")]
    pub onboarded: bool,
    #[serde(alias = "FocusMinutes")]
    pub focus_minutes: i32,
    #[serde(alias = "WaterMinutes")]
    pub water_minutes: i32,
    #[serde(alias = "EyeMinutes")]
    pub eye_minutes: i32,
    #[serde(alias = "WaterDate")]
    pub water_date: String,
    #[serde(alias = "WaterGlasses")]
    pub water_glasses: i32,
    #[serde(alias = "City")]
    pub city: String,
    #[serde(alias = "PrayerAlert")]
    pub prayer_alert: bool,
    #[serde(alias = "UpdateRepo")]
    pub update_repo: String,
    #[serde(alias = "DismissedUpdateVersion", default)]
    pub dismissed_update_version: String,
    #[serde(alias = "SavedPairingKey", default)]
    pub saved_pairing_key: String,
    #[serde(alias = "SavedDirectSsid", default)]
    pub saved_direct_ssid: String,
    #[serde(alias = "SavedDirectPass", default)]
    pub saved_direct_pass: String,
    #[serde(alias = "MonitorMode", default = "default_monitor_mode")]
    pub monitor_mode: String,
    #[serde(alias = "ShowClockIdle", default = "default_true")]
    pub show_clock_idle: bool,
    #[serde(alias = "ClockShowDate", default)]
    pub clock_show_date: bool,
    #[serde(alias = "ShowDownloadsPill", default = "default_true")]
    pub show_downloads_pill: bool,
    #[serde(alias = "LyricsTranslate", default)]
    pub lyrics_translate: bool,
    #[serde(alias = "LyricGlobalOffset", default)]
    pub lyric_global_offset: f64,
    #[serde(alias = "SnoozedUpdateUntil", default)]
    pub snoozed_update_until: u64,
    #[serde(alias = "Todos")]
    pub todos: Vec<TodoItem>,
    /// Path aplikasi pinned di panel (maks 4 slot, kosong = belum diisi).
    #[serde(default)]
    pub pinned_apps: Vec<String>,
}

fn default_monitor_mode() -> String {
    "primary".into()
}

fn default_true() -> bool {
    true
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            language: "id".into(),
            notch_mode: true,
            notch_ui_v2: true,
            fullscreen_auto_hide: true,
            silent: false,
            auto_break: true,
            auto_lyrics: true,
            auto_peek: false,
            auto_start: true,
            hud_osd: true,
            show_sys_pill: false,
            onboarded: false,
            focus_minutes: 25,
            water_minutes: 0,
            eye_minutes: 0,
            water_date: String::new(),
            water_glasses: 0,
            city: "jakarta".into(),
            prayer_alert: false,
            update_repo: DEFAULT_UPDATE_REPO.into(),
            dismissed_update_version: String::new(),
            saved_pairing_key: String::new(),
            saved_direct_ssid: String::new(),
            saved_direct_pass: String::new(),
            monitor_mode: default_monitor_mode(),
            show_clock_idle: true,
            clock_show_date: true,
            show_downloads_pill: true,
            lyrics_translate: false,
            lyric_global_offset: 0.0,
            snoozed_update_until: 0,
            todos: Vec::new(),
            pinned_apps: Vec::new(),
        }
    }
}

impl UiConfig {
    pub fn load(dir: &Path) -> Self {
        let primary = dir.join("arusin-ui.json");
        let legacy = dir.join("reyland-ui.json");
        let src = if primary.exists() { primary } else { legacy };
        let Ok(raw) = std::fs::read_to_string(&src) else {
            return Self::default();
        };
        let mut cfg: UiConfig = serde_json::from_str(&raw).unwrap_or_default();
        // Migrasi UI notch: sekali saja paksa nempel atas, setelah
        // itu pilihan pill/notch user di setting tetap dihormati.
        if !cfg.notch_ui_v2 {
            cfg.notch_mode = true;
            cfg.notch_ui_v2 = true;
            let _ = cfg.save(dir);
        }
        let prev_repo = cfg.update_repo.clone();
        cfg.normalize();
        if cfg.update_repo != prev_repo {
            let _ = cfg.save(dir);
        }
        cfg
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join("arusin-ui.next");
        let data = serde_json::to_vec_pretty(self).unwrap_or_default();
        std::fs::write(&tmp, data)?;
        std::fs::rename(tmp, dir.join("arusin-ui.json"))?;
        Ok(())
    }

    pub fn normalize(&mut self) {
        if self.language != "en" && self.language != "id" {
            self.language = "id".into();
        }
        self.focus_minutes = self.focus_minutes.clamp(1, 180);
        self.pinned_apps.truncate(4);
        self.lyric_global_offset = self.lyric_global_offset.clamp(-5.0, 5.0);
        self.water_minutes = self.water_minutes.clamp(0, 1440);
        self.eye_minutes = self.eye_minutes.clamp(0, 1440);
        if find_city(&self.city).is_none() {
            self.city = "jakarta".into();
        }
        let repo_trim = self.update_repo.trim();
        if repo_trim.is_empty() || repo_trim.eq_ignore_ascii_case("fibzzyy/luna-land") || repo_trim.eq_ignore_ascii_case("fibzzyy/arusin-dynamic-island") {
            self.update_repo = DEFAULT_UPDATE_REPO.into();
        }
        let mm = self.monitor_mode.trim().to_ascii_lowercase();
        let valid_mon = mm == "primary"
            || mm == "cursor"
            || mm.parse::<usize>().is_ok_and(|n| (1..=16).contains(&n));
        self.monitor_mode = if valid_mon { mm } else { default_monitor_mode() };
        for todo in &mut self.todos {
            if let Some(d) = &todo.day {
                if d.len() > 10 && d.is_char_boundary(10) && d.contains('T') {
                    todo.day = Some(d[..10].to_string());
                } else if d.starts_with("/Date(") {
                    todo.day = parse_ms_json_date(d);
                }
            }
        }
    }

    pub fn is_en(&self) -> bool {
        self.language == "en"
    }

    pub fn ensure_saved_pairing_key(&mut self, dir: &Path) -> String {
        if self.saved_pairing_key.trim().len() < 16 {
            self.saved_pairing_key = uuid::Uuid::new_v4().simple().to_string();
            let _ = self.save(dir);
        }
        self.saved_pairing_key.clone()
    }

    pub fn ensure_saved_direct_creds(&mut self, dir: &Path) -> (String, String) {
        let mut changed = false;
        if self.saved_direct_ssid.trim().is_empty() {
            let tag = &uuid::Uuid::new_v4().simple().to_string()[..4].to_uppercase();
            self.saved_direct_ssid = format!("DIRECT-LL-ArusinIsland-{tag}");
            changed = true;
        }
        if self.saved_direct_pass.trim().len() < 8 {
            let raw = uuid::Uuid::new_v4().simple().to_string();
            self.saved_direct_pass = format!("Arusin{}", &raw[..6]);
            changed = true;
        }
        if changed {
            let _ = self.save(dir);
        }
        (self.saved_direct_ssid.clone(), self.saved_direct_pass.clone())
    }

    pub fn reset_saved_pairing(&mut self, dir: &Path) -> String {
        self.saved_pairing_key = uuid::Uuid::new_v4().simple().to_string();
        let tag = &uuid::Uuid::new_v4().simple().to_string()[..4].to_uppercase();
        self.saved_direct_ssid = format!("DIRECT-LL-ArusinIsland-{tag}");
        let raw = uuid::Uuid::new_v4().simple().to_string();
        self.saved_direct_pass = format!("Arusin{}", &raw[..6]);
        let _ = self.save(dir);
        self.saved_pairing_key.clone()
    }
}

fn parse_ms_json_date(raw: &str) -> Option<String> {
    let inner = raw.strip_prefix("/Date(")?.strip_suffix(")/")?;
    let ms_str = inner.split(['+', '-']).next()?;
    let ms: i64 = ms_str.parse().ok()?;
    let secs = ms.div_euclid(1000) + 7 * 3600;
    let days = secs.div_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    (y as i32, m as u32, d as u32)
}

pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = m as u64;
    let d = d as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe as i64 - 719468
}

pub fn shift_iso_date(iso: &str, delta_days: i64) -> String {
    let parts: Vec<i32> = iso.split('-').filter_map(|p| p.parse().ok()).collect();
    if parts.len() != 3 {
        return iso.to_string();
    }
    let days = days_from_civil(parts[0], parts[1] as u32, parts[2] as u32) + delta_days;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn format_display_date(iso: &str, en: bool) -> String {
    let parts: Vec<i32> = iso.split('-').filter_map(|p| p.parse().ok()).collect();
    if parts.len() != 3 {
        return iso.to_string();
    }
    let (y, m, d) = (parts[0], parts[1] as usize, parts[2]);
    let days = days_from_civil(y, m as u32, d as u32);
    let dow = ((days + 4).rem_euclid(7)) as usize;
    let days_id = ["Min", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab"];
    let days_en = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let mon_id = ["", "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"];
    let mon_en = ["", "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let day_name = if en { days_en[dow] } else { days_id[dow] };
    let mon_name = if en {
        mon_en.get(m).copied().unwrap_or("")
    } else {
        mon_id.get(m).copied().unwrap_or("")
    };
    format!("{day_name}, {d} {mon_name} {y}")
}

#[derive(Clone, Copy)]
pub struct CitySpec {
    pub key: &'static str,
    pub label: &'static str,
    pub lat: f64,
    pub lon: f64,
    pub tz_hours: f64,
}

pub const CITIES: &[CitySpec] = &[
    CitySpec { key: "jakarta", label: "Jakarta", lat: -6.18, lon: 106.83, tz_hours: 7.0 },
    CitySpec { key: "bandung", label: "Bandung", lat: -6.92, lon: 107.62, tz_hours: 7.0 },
    CitySpec { key: "yogyakarta", label: "Yogyakarta", lat: -7.80, lon: 110.37, tz_hours: 7.0 },
    CitySpec { key: "surabaya", label: "Surabaya", lat: -7.26, lon: 112.75, tz_hours: 7.0 },
    CitySpec { key: "medan", label: "Medan", lat: 3.59, lon: 98.67, tz_hours: 7.0 },
    CitySpec { key: "makassar", label: "Makassar", lat: -5.15, lon: 119.43, tz_hours: 8.0 },
    CitySpec { key: "denpasar", label: "Denpasar", lat: -8.65, lon: 115.22, tz_hours: 8.0 },
    CitySpec { key: "jayapura", label: "Jayapura", lat: -2.53, lon: 140.72, tz_hours: 9.0 },
];

pub fn find_city(key: &str) -> Option<&'static CitySpec> {
    CITIES.iter().find(|c| c.key == key)
}

pub fn next_city(current: &str) -> &'static CitySpec {
    let idx = CITIES.iter().position(|c| c.key == current).unwrap_or(0);
    &CITIES[(idx + 1) % CITIES.len()]
}

#[derive(Clone, Debug)]
pub struct PrayerSchedule {
    pub city_label: &'static str,
    pub slots: [(&'static str, i32); 6],
    pub next_index: Option<usize>,
    pub next_diff_min: i32,
}

pub fn compute_prayer_schedule(city_key: &str, utc: LocalTime, en: bool) -> PrayerSchedule {
    let city = find_city(city_key).unwrap_or(&CITIES[0]);
    let utc_total_min = (utc.hour as i32) * 60 + (utc.minute as i32);
    let city_total_min = utc_total_min + (city.tz_hours as i32) * 60;
    let day_shift = city_total_min.div_euclid(1440);
    let now_min = city_total_min.rem_euclid(1440);
    let day_of_year = ((utc.day_of_year as i32 - 1 + day_shift).rem_euclid(365)) as f64;

    let gamma = 2.0 * std::f64::consts::PI * day_of_year / 365.0;
    let decl = 0.006918 - 0.399912 * gamma.cos() + 0.070257 * gamma.sin()
        - 0.006758 * (2.0 * gamma).cos()
        + 0.000907 * (2.0 * gamma).sin()
        - 0.002697 * (3.0 * gamma).cos()
        + 0.00148 * (3.0 * gamma).sin();
    let eq = 229.18
        * (0.000075 + 0.001868 * gamma.cos() - 0.032077 * gamma.sin()
            - 0.014615 * (2.0 * gamma).cos()
            - 0.040849 * (2.0 * gamma).sin());
    let rad = std::f64::consts::PI / 180.0;
    let phi = city.lat * rad;
    let noon = 720.0 - 4.0 * city.lon - eq + 60.0 * city.tz_hours;

    let offset = |alt: f64| -> f64 {
        let cos = ((alt * rad).sin() - phi.sin() * decl.sin()) / (phi.cos() * decl.cos());
        cos.clamp(-1.0, 1.0).acos() * 4.0 / rad
    };
    let asr_alt = (1.0 / (1.0 + (phi - decl).abs().tan())).atan() / rad;

    let names = if en {
        ["Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha"]
    } else {
        ["Subuh", "Terbit", "Zuhur", "Asar", "Magrib", "Isya"]
    };
    let mins = [
        (noon - offset(-20.0)).round() as i32,
        (noon - offset(-0.833)).round() as i32,
        noon.round() as i32,
        (noon + offset(asr_alt)).round() as i32,
        (noon + offset(-0.833)).round() as i32,
        (noon + offset(-18.0)).round() as i32,
    ];
    let mut slots = [("", 0); 6];
    let mut next_index = None;
    let mut next_diff_min = 0;
    for i in 0..6 {
        let m = mins[i].rem_euclid(1440);
        slots[i] = (names[i], m);
        if next_index.is_none() && i != 1 && m >= now_min {
            next_index = Some(i);
            next_diff_min = m - now_min;
        }
    }
    PrayerSchedule {
        city_label: city.label,
        slots,
        next_index,
        next_diff_min,
    }
}

#[derive(Clone, Debug)]
pub struct LyricWord {
    pub seconds: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct LyricLine {
    pub seconds: f64,
    pub text: String,
    /// Timing per kata (TTML word-by-word / enhanced LRC), kosong
    /// kalau sumbernya cuma per baris.
    pub words: Vec<LyricWord>,
}

fn strip_enhanced_lrc_tags(raw: &str) -> String {
    if !raw.contains('<') {
        return raw.trim().to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(a) = rest.find('<') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        if let Some(b) = after.find('>') {
            let inner = after[..b].trim();
            let is_time_tag = inner.contains(':')
                && inner
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, ':' | '.' | ' '));
            if is_time_tag {
                rest = &after[b + 1..];
                continue;
            }
        }
        out.push('<');
        rest = after;
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn parse_enhanced_lrc_words(raw: &str) -> Vec<LyricWord> {
    let mut words = Vec::new();
    let mut rest = raw;
    let mut cur: Option<(f64, String)> = None;
    while let Some(a) = rest.find('<') {
        if let Some((sec, text)) = cur.take() {
            let text = text.trim().to_string();
            if !text.is_empty() {
                words.push(LyricWord { seconds: sec, end: 0.0, text });
            }
        } else if !rest[..a].trim().is_empty() {
            // Teks sebelum tag pertama tidak punya timing kata.
            return Vec::new();
        }
        let after = &rest[a + 1..];
        let Some(b) = after.find('>') else { break };
        let inner = after[..b].trim();
        let parsed = inner.split_once(':').and_then(|(m, s)| {
            Some(m.trim().parse::<f64>().ok()? * 60.0 + s.replace(':', ".").trim().parse::<f64>().ok()?)
        });
        let Some(sec) = parsed else { return Vec::new() };
        let tail = &after[b + 1..];
        let next = tail.find('<').unwrap_or(tail.len());
        cur = Some((sec, tail[..next].to_string()));
        rest = &tail[next..];
        if rest.is_empty() {
            break;
        }
    }
    if let Some((sec, text)) = cur.take() {
        let text = text.trim().to_string();
        if !text.is_empty() {
            words.push(LyricWord { seconds: sec, end: 0.0, text });
        }
    }
    if words.len() < 2 {
        return Vec::new();
    }
    for i in 0..words.len() {
        if i + 1 < words.len() {
            words[i].end = words[i + 1].seconds;
        }
    }
    words
}

pub fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut out = Vec::new();
    let mut offset_ms = 0.0f64;

    for line in raw.lines() {
        let mut rest = line.trim();
        let mut stamps = Vec::new();
        while let Some(after_open) = rest.strip_prefix('[') {
            let Some(close) = after_open.find(']') else {
                break;
            };
            let tag = after_open[..close].trim();
            if let Some(off_str) = tag
                .strip_prefix("offset:")
                .or_else(|| tag.strip_prefix("OFFSET:"))
            {
                if let Ok(ms) = off_str.trim().parse::<f64>() {
                    offset_ms = ms;
                }
            } else if let Some((min_s, sec_raw)) = tag.split_once(':') {
                let sec_norm = sec_raw.replace(':', ".");
                if let (Ok(m), Ok(s)) = (min_s.trim().parse::<f64>(), sec_norm.trim().parse::<f64>()) {
                    stamps.push(m * 60.0 + s);
                }
            }
            rest = &after_open[close + 1..];
        }
        let text = strip_enhanced_lrc_tags(rest);
        let words = parse_enhanced_lrc_words(rest);
        if !stamps.is_empty() {
            for seconds in stamps {
                out.push(LyricLine {
                    seconds,
                    text: text.clone(),
                    words: words.clone(),
                });
            }
        }
    }

    if offset_ms.abs() > 0.5 {
        let shift = offset_ms / 1000.0;
        for item in &mut out {
            item.seconds = (item.seconds - shift).max(0.0);
            for word in &mut item.words {
                word.seconds = (word.seconds - shift).max(0.0);
                if word.end > 0.0 {
                    word.end = (word.end - shift).max(0.0);
                }
            }
        }
    }

    out.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
    while out.first().is_some_and(|l| l.text.is_empty()) {
        out.remove(0);
    }
    let mut cleaned: Vec<LyricLine> = Vec::with_capacity(out.len());
    for item in out {
        if item.text.is_empty() && cleaned.last().is_some_and(|p| p.text.is_empty()) {
            continue;
        }
        cleaned.push(item);
    }
    while cleaned.last().is_some_and(|l| l.text.is_empty()) {
        cleaned.pop();
    }
    cleaned
}


/// Waktu TTML: "00:01:23.456", "01:23.456", "83.456s", "1.5m", "500ms".
fn parse_ttml_time(raw: &str) -> Option<f64> {
    let v = raw.trim();
    if let Some(ms) = v.strip_suffix("ms") {
        return ms.trim().parse::<f64>().ok().map(|n| n / 1000.0);
    }
    if let Some(sec) = v.strip_suffix('s') {
        return sec.trim().parse::<f64>().ok();
    }
    if let Some(min) = v.strip_suffix('m') {
        return min.trim().parse::<f64>().ok().map(|n| n * 60.0);
    }
    let mut total = 0.0f64;
    for part in v.split(':') {
        total = total * 60.0 + part.trim().parse::<f64>().ok()?;
    }
    Some(total)
}

fn ttml_attr(tag: &str, name: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let needle = format!("{name}={quote}");
        if let Some(start) = tag.find(&needle) {
            let rest = &tag[start + needle.len()..];
            if let Some(end) = rest.find(quote) {
                return Some(rest[..end].to_string());
            }
        }
    }
    None
}

fn decode_xml_entities(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(a) = rest.find('&') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        let Some(b) = after.find(';').filter(|b| *b <= 10) else {
            out.push('&');
            rest = after;
            continue;
        };
        let ent = &after[..b];
        let decoded = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => ent
                .strip_prefix("#x")
                .or_else(|| ent.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse::<u32>().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &after[b + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// TTML (Apple Music style): tiap <p begin="..."> satu baris lirik,
/// <span begin="..."> per kata digabung jadi teks barisnya, karena
/// tampilan island memang per baris seperti LRC.
pub fn parse_ttml(raw: &str) -> Vec<LyricLine> {
    let mut out = Vec::new();
    let mut rest = raw;
    while let Some(p_start) = rest.find("<p").filter(|i| {
        matches!(rest[*i + 2..].chars().next(), Some(c) if c.is_whitespace() || c == '>')
    }) {
        let after = &rest[p_start..];
        let Some(tag_end) = after.find('>') else { break };
        let open_tag = &after[..tag_end];
        if open_tag.ends_with('/') {
            rest = &after[tag_end + 1..];
            continue;
        }
        let inner_start = tag_end + 1;
        let Some(close) = after[inner_start..].find("</p>") else { break };
        let inner = &after[inner_start..inner_start + close];
        rest = &after[inner_start + close + 4..];

        let seconds = ttml_attr(open_tag, "begin")
            .and_then(|v| parse_ttml_time(&v))
            .or_else(|| {
                // Baris tanpa begin: pakai begin span kata pertama.
                let span = inner.find("<span")?;
                let span_tag = &inner[span..inner[span..].find('>')? + span];
                ttml_attr(span_tag, "begin").and_then(|v| parse_ttml_time(&v))
            });
        let Some(seconds) = seconds else { continue };

        // Span per kata disimpan timing-nya buat karaoke word-by-word;
        // teks baris adalah gabungan semua kata di dalam <p>.
        let mut text = String::new();
        let mut words: Vec<LyricWord> = Vec::new();
        let mut inner_rest = inner;
        let mut open_span: Option<(f64, f64)> = None;
        while let Some(a) = inner_rest.find('<') {
            let chunk = &inner_rest[..a];
            text.push_str(chunk);
            if let Some((begin, end)) = open_span {
                let word = decode_xml_entities(chunk).trim().to_string();
                if !word.is_empty() {
                    words.push(LyricWord { seconds: begin, end, text: word });
                }
            }
            let Some(b) = inner_rest[a..].find('>') else { break };
            let tag = &inner_rest[a + 1..a + b];
            if tag.starts_with("br") {
                text.push(' ');
            } else if tag.starts_with("span") && !tag.ends_with('/') {
                let begin = ttml_attr(tag, "begin").and_then(|v| parse_ttml_time(&v));
                let end = ttml_attr(tag, "end").and_then(|v| parse_ttml_time(&v)).unwrap_or(0.0);
                if let Some(begin) = begin {
                    open_span = Some((begin, end));
                }
            } else if tag.starts_with("/span") {
                open_span = None;
            }
            inner_rest = &inner_rest[a + b + 1..];
        }
        text.push_str(inner_rest);
        if words.len() < 2 {
            words.clear();
        } else {
            for i in 0..words.len() {
                if words[i].end <= words[i].seconds && i + 1 < words.len() {
                    words[i].end = words[i + 1].seconds;
                }
            }
        }
        let text = decode_xml_entities(&text)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !text.is_empty() {
            out.push(LyricLine { seconds, text, words });
        }
    }
    out.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
    out
}

/// Deteksi format otomatis: TTML kalau isinya XML TTML, selain itu LRC.
pub fn parse_lyrics(raw: &str) -> Vec<LyricLine> {
    let head = raw.trim_start_matches('\u{feff}').trim_start();
    if head.starts_with('<') && (raw.contains("<tt") || raw.contains("ttml") || raw.contains("<p ")) {
        let lines = parse_ttml(raw);
        if !lines.is_empty() {
            return lines;
        }
    }
    parse_lrc(raw)
}

pub fn parse_ics(raw: &str, tz_offset_hours: i32) -> Vec<TodoItem> {
    let mut unfolded = String::with_capacity(raw.len());
    for line in raw.replace("\r\n", "\n").replace('\r', "\n").lines() {
        if line.starts_with(' ') || line.starts_with('\t') {
            unfolded.push_str(line.trim_start());
        } else {
            if !unfolded.is_empty() {
                unfolded.push('\n');
            }
            unfolded.push_str(line);
        }
    }
    let mut items = Vec::new();
    for block in unfolded.split("BEGIN:VEVENT").skip(1) {
        let body = block.split("END:VEVENT").next().unwrap_or("");
        let mut title = String::new();
        let mut start_val = String::new();
        for line in body.lines() {
            let upper = line.to_ascii_uppercase();
            if upper.starts_with("SUMMARY") {
                if let Some((_, val)) = line.split_once(':') {
                    title = val.trim().replace("\\,", ",").replace("\\n", " ");
                }
            } else if upper.starts_with("DTSTART") {
                if let Some((_, val)) = line.split_once(':') {
                    start_val = val.trim().to_string();
                }
            }
        }
        if title.is_empty() || start_val.len() < 8 || !start_val.is_ascii() {
            continue;
        }
        let Ok(y) = start_val[0..4].parse::<i32>() else { continue };
        let Ok(m) = start_val[4..6].parse::<u32>() else { continue };
        let Ok(d) = start_val[6..8].parse::<u32>() else { continue };
        let mut days = days_from_civil(y, m, d);
        let mut time = None;
        if start_val.len() >= 15 && start_val.as_bytes()[8] == b'T' {
            if let (Ok(hh), Ok(mm)) = (start_val[9..11].parse::<i32>(), start_val[11..13].parse::<i32>()) {
                let mut total_min = hh * 60 + mm;
                if start_val.ends_with('Z') {
                    total_min += tz_offset_hours * 60;
                    days += total_min.div_euclid(1440) as i64;
                    total_min = total_min.rem_euclid(1440);
                }
                time = Some(format!("{:02}:{:02}", total_min / 60, total_min % 60));
            }
        }
        let (fy, fm, fd) = civil_from_days(days);
        items.push(TodoItem {
            title,
            done: false,
            daily: false,
            day: Some(format!("{fy:04}-{fm:02}-{fd:02}")),
            time,
        });
    }
    items
}

pub fn format_bytes(bytes: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    let mut u = 0;
    while val >= 1024.0 && u + 1 < units.len() {
        val /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{bytes} B")
    } else {
        format!("{val:.1} {}", units[u])
    }
}

pub fn now_unix_epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Only treat a `.crdownload` or `.part` file as an active browser download if it was
/// modified recently (<= 45s) OR its byte size actually grew since the previous poll.
/// This prevents old/abandoned partial files in `Downloads` from hijacking the idle clock.
pub fn is_active_download_file(
    name: &str,
    bytes: u64,
    prev_bytes: Option<u64>,
    modified_age_secs: Option<u64>,
) -> bool {
    let lower = name.to_ascii_lowercase();
    if !(lower.ends_with(".crdownload") || lower.ends_with(".part")) {
        return false;
    }
    let growing = prev_bytes.is_some_and(|prev| bytes > prev);
    if growing {
        return true;
    }
    modified_age_secs.is_some_and(|age| age <= 45)
}

pub fn format_idle_clock_label(lt: LocalTime, show_date: bool, en: bool) -> String {
    if !show_date {
        return lt.hhmm();
    }
    // 1970-01-01 was Thursday (index 4 where 0 = Sunday)
    let days = days_from_civil(lt.year, lt.month, lt.day);
    let dow = (days + 4).rem_euclid(7) as usize;
    let day_name = if en {
        ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][dow]
    } else {
        ["Min", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab"][dow]
    };
    format!("{day_name} {} · {}", lt.day, lt.hhmm())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LyricSyncPref {
    pub offset: f64,
    #[serde(default)]
    pub candidate_idx: usize,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LyricSyncStore {
    #[serde(default)]
    pub entries: std::collections::HashMap<String, LyricSyncPref>,
}

impl LyricSyncStore {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("lyric-sync.json");
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join("lyric-sync.next");
        let data = serde_json::to_vec_pretty(self).unwrap_or_default();
        std::fs::write(&tmp, data)?;
        std::fs::rename(tmp, dir.join("lyric-sync.json"))?;
        Ok(())
    }

    pub fn normalize_key(title: &str, artist: &str) -> String {
        format!(
            "{}::{}",
            title.trim().to_ascii_lowercase(),
            artist.trim().to_ascii_lowercase()
        )
    }

    pub fn get(&self, title: &str, artist: &str) -> Option<LyricSyncPref> {
        let key = Self::normalize_key(title, artist);
        self.entries.get(&key).cloned()
    }

    pub fn set(&mut self, title: &str, artist: &str, offset: f64, candidate_idx: usize) {
        let key = Self::normalize_key(title, artist);
        if offset.abs() < 0.01 && candidate_idx == 0 {
            self.entries.remove(&key);
            return;
        }
        self.entries.insert(
            key,
            LyricSyncPref {
                offset: (offset * 10.0).round() / 10.0,
                candidate_idx,
                updated_at: now_unix_epoch(),
            },
        );
        if self.entries.len() > 200 {
            let mut by_age: Vec<(String, u64)> = self
                .entries
                .iter()
                .map(|(k, v)| (k.clone(), v.updated_at))
                .collect();
            by_age.sort_by_key(|(_, ts)| *ts);
            let drop_n = self.entries.len().saturating_sub(200);
            for (k, _) in by_age.into_iter().take(drop_n) {
                self.entries.remove(&k);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_timestamps_sorted() {
        let lines = parse_lrc("[01:02.50]Second\n[00:10.00][00:20.00]<00:10.00>Repeat <00:10.50>word\n");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text, "Repeat word");
        assert!((lines[0].seconds - 10.0).abs() < 0.01);
        assert_eq!(lines[2].text, "Second");
    }

    #[test]
    fn parses_ttml_line_and_word_timing() {
        let ttml = r#"<?xml version="1.0"?><tt xmlns="http://www.w3.org/ns/ttml"><body><div>
        <p begin="00:00:12.559" end="00:00:15.000"><span begin="00:00:12.559">Jika</span> <span begin="00:00:13.000">teringat</span> &amp; dikau</p>
        <p begin="83.5s">Baris kedua</p>
        <p><span begin="01:30.25">Tanpa</span> begin baris</p>
        </div></body></tt>"#;
        let lines = parse_lyrics(ttml);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text, "Jika teringat & dikau");
        assert!((lines[0].seconds - 12.559).abs() < 0.01);
        assert!((lines[1].seconds - 83.5).abs() < 0.01);
        assert_eq!(lines[0].words.len(), 2);
        assert_eq!(lines[0].words[1].text, "teringat");
        assert!((lines[0].words[0].end - 13.0).abs() < 0.01);
        assert_eq!(lines[2].text, "Tanpa begin baris");
        assert!((lines[2].seconds - 90.25).abs() < 0.01);
    }

    #[test]
    fn parses_malformed_word_by_word_without_panic() {
        // Data wbw rusak dari penyedia/file lokal tidak boleh panic:
        // timing mundur, tag kosong, span tanpa tutup, unicode.
        let lrc = "[00:10.00]<00:10.00>halo <00:09.00>dunia <99:99.99>\u{1f600}\n[00:05.00]<00:05.00>awal <00:05.50>lagi\n[bad]<x>y\n";
        let lines = parse_lyrics(lrc);
        assert!(!lines.is_empty());
        let ttml = "<tt><body><div><p begin=\"00:00:01.000\"><span begin=\"00:00:01.000\">satu <span begin=\"00:00:02.000\">dua</p><p begin=\"x\">rusak</p><p";
        let lines = parse_lyrics(ttml);
        assert!(lines.iter().all(|l| l.seconds.is_finite()));
    }

    #[test]
    fn parses_ics_event_utc_shift() {
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:Kuliah\\, Pagi\r\nDTSTART:20261222T013000Z\r\nEND:VEVENT\r\nEND:VCALENDAR";
        let events = parse_ics(ics, 7);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].title, "Kuliah, Pagi");
        assert_eq!(events[0].day.as_deref(), Some("2026-12-22"));
        assert_eq!(events[0].time.as_deref(), Some("08:30"));
    }

    #[test]
    fn prayer_times_jakarta_reasonable() {
        let utc = LocalTime {
            year: 2026,
            month: 6,
            day: 15,
            hour: 5,
            minute: 0,
            second: 0,
            day_of_year: 166,
        };
        let sched = compute_prayer_schedule("jakarta", utc, false);
        assert_eq!(sched.city_label, "Jakarta");
        assert!((240..=305).contains(&sched.slots[0].1));
        assert!((1045..=1105).contains(&sched.slots[4].1));
    }

    #[test]
    fn issue1_ignores_stale_orphan_crdownload_and_accepts_active() {
        // Stale .crdownload from 2 hours ago (7200s) and not growing -> MUST NOT hijack clock!
        assert!(!is_active_download_file("old_installer.exe.crdownload", 4096, Some(4096), Some(7200)));
        assert!(!is_active_download_file("abandoned.zip.part", 1024, None, Some(120)));
        assert!(!is_active_download_file("finished.pdf", 9999, None, Some(1)));

        // Actively modified recently (<= 45s) or growing bytes -> active download!
        assert!(is_active_download_file("fresh.zip.crdownload", 500_000, None, Some(3)));
        assert!(is_active_download_file("growing.mp4.part", 2_000_000, Some(1_500_000), Some(60)));
    }

    #[test]
    fn idle_clock_date_formatting_id_and_en() {
        let lt = LocalTime {
            year: 2026,
            month: 12,
            day: 27,
            hour: 11,
            minute: 45,
            second: 0,
            day_of_year: 361,
        };
        assert_eq!(format_idle_clock_label(lt, false, false), "11:45");
        assert_eq!(format_idle_clock_label(lt, true, false), "Min 27 · 11:45");
        assert_eq!(format_idle_clock_label(lt, true, true), "Sun 27 · 11:45");
    }

    #[test]
    fn lyric_sync_store_persists_per_track_offset_and_candidate() {
        let dir = std::env::temp_dir().join(format!("arusin_sync_test_{}", uuid::Uuid::new_v4().simple()));
        let mut store = LyricSyncStore::default();
        store.set("Nights", "Frank Ocean", -1.4, 2);
        store.save(&dir).expect("save lyric-sync.json");

        let reloaded = LyricSyncStore::load(&dir);
        let pref = reloaded.get("nights ", " FRANK OCEAN").expect("case-insensitive lookup");
        assert!((pref.offset - (-1.4)).abs() < 0.01);
        assert_eq!(pref.candidate_idx, 2);

        // Resetting back to default cleans entry
        let mut s2 = reloaded;
        s2.set("Nights", "Frank Ocean", 0.0, 0);
        assert!(s2.get("Nights", "Frank Ocean").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
