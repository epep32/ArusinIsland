use serde::{Deserialize, Serialize};
use std::path::Path;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_UPDATE_REPO: &str = "epep32/ArusinIsland";
pub const BUILD_NATIVE: &str = env!("ARUSIN_BUILD");

#[derive(Clone, Debug, Serialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub asset_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size: u64,
    pub notes: String,
    pub repo: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

pub fn parse_semver(tag: &str) -> Option<(u64, u64, u64)> {
    let trimmed = tag.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

pub fn is_trusted_github_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("").to_ascii_lowercase();
    host == "github.com"
        || host == "api.github.com"
        || host.ends_with(".githubusercontent.com")
}

pub fn sanitize_repo(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('/');
    let mut parts = trimmed.split('/');
    if let (Some(owner), Some(name), None) = (parts.next(), parts.next(), parts.next()) {
        let valid = |s: &str| {
            !s.is_empty()
                && s.len() <= 100
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        };
        if valid(owner) && valid(name) {
            return format!("{owner}/{name}");
        }
    }
    DEFAULT_UPDATE_REPO.to_string()
}


pub fn parse_tag_from_redirect_location(location: &str) -> Option<String> {
    let marker = "/releases/tag/";
    let idx = location.find(marker)?;
    let tail = &location[idx + marker.len()..];
    let tag = tail.split(['?', '#', '/']).next()?.trim();
    let cleaned = tag.trim_start_matches(['v', 'V']);
    parse_semver(cleaned).map(|_| cleaned.to_string())
}

pub fn native_build_of_tag(tag: &str) -> Option<u32> {
    // Tag rilis native Arusin Island: native-v0.1.0-<build>.
    let rest = tag.trim().strip_prefix("native-v")?;
    let (_, build) = rest.rsplit_once('-')?;
    build.parse().ok()
}

pub fn current_native_build() -> u32 {
    BUILD_NATIVE.parse().unwrap_or(0)
}

pub fn check_latest_release(repo_raw: &str) -> Result<UpdateCheckResult, String> {
    let repo = sanitize_repo(repo_raw);
    // Rilis native adalah prerelease, jadi /releases/latest tidak
    // menemukannya; ambil daftar rilis dan pilih build native
    // tertinggi, lalu bandingkan dengan build yang sedang jalan.
    let url = format!("https://api.github.com/repos/{repo}/releases?per_page=30");
    let body = https_get_bytes(&url, 8_000, None)?;
    let releases: Vec<GhRelease> =
        serde_json::from_slice(&body).map_err(|e| format!("Invalid GitHub response: {e}"))?;
    let (build, release) = releases
        .iter()
        .filter_map(|r| native_build_of_tag(&r.tag_name).map(|b| (b, r)))
        .max_by_key(|(b, _)| *b)
        .ok_or_else(|| "Belum ada rilis native Arusin Island.".to_string())?;
    let preferred_asset = release
        .assets
        .iter()
        .find(|a| a.name == "Arusin-Island-Native.exe")
        .or_else(|| release.assets.iter().find(|a| a.name.to_ascii_lowercase().ends_with(".exe")));
    Ok(UpdateCheckResult {
        current_version: format!("{APP_VERSION} build {}", current_native_build()),
        latest_version: format!("{APP_VERSION} build {build}"),
        update_available: build > current_native_build(),
        release_url: release.html_url.clone(),
        asset_url: preferred_asset.map(|a| a.browser_download_url.clone()),
        asset_name: preferred_asset.map(|a| a.name.clone()),
        asset_size: preferred_asset.map(|a| a.size).unwrap_or(0),
        notes: String::new(),
        repo: repo.clone(),
    })
}

#[allow(dead_code)]
pub fn fetch_open_meteo(lat: f64, lon: f64) -> Result<(f64, f64), String> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,precipitation"
    );
    let bytes = https_get_bytes(&url, 8_000, None)?;
    let val: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let cur = val.get("current").ok_or("Missing weather payload")?;
    let temp = cur
        .get("temperature_2m")
        .and_then(|v| v.as_f64())
        .ok_or("Missing temperature")?;
    let precip = cur
        .get("precipitation")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    Ok((temp, precip))
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct LyricCandidate {
    pub source: String,
    pub track_name: String,
    pub artist_name: String,
    pub album_name: String,
    pub duration: f64,
    pub lrc: String,
    pub score: f64,
}

pub fn clean_track_query(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    for suffix in [" - Topic", " - VEVO", " VEVO", " Official", " Music"] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            if !stripped.trim().is_empty() {
                s = stripped.trim().to_string();
            }
        }
    }
    // Strip YouTube pipe/slash metadata tails ("Artist - Title | Official Lyric Video")
    for sep in [" | ", " // ", " ｜ "] {
        if let Some((head, tail)) = s.split_once(sep) {
            let tl = tail.to_ascii_lowercase();
            if !head.trim().is_empty()
                && (tl.contains("official")
                    || tl.contains("video")
                    || tl.contains("lyric")
                    || tl.contains("lirik")
                    || tl.contains("audio")
                    || tl.contains("mv")
                    || tl.contains("sub")
                    || tl.contains("terjemahan")
                    || tl.contains("live")
                    || tl.contains("hd")
                    || tl.contains("4k")
                    || tl.contains("color coded"))
            {
                s = head.trim().to_string();
            }
        }
    }

    // Remove noise bracketed segments without stopping early on legitimate brackets like "(feat. X)"
    const NOISE_KEYWORDS: &[&str] = &[
        "official",
        "video",
        "lyric",
        "lirik",
        "audio",
        "mv",
        "m/v",
        "hd",
        "4k",
        "remaster",
        "visualizer",
        "color coded",
        "sub indo",
        "indo sub",
        "terjemahan",
        "with lyrics",
        "full version",
        "music video",
        "feat.",
        "feat ",
        "ft.",
        "ft ",
        "prod.",
    ];
    for (open, close) in [('(', ')'), ('[', ']'), ('【', '】')] {
        let mut cursor = 0usize;
        while cursor < s.len() {
            let Some(rel_a) = s[cursor..].find(open) else {
                break;
            };
            let a = cursor + rel_a;
            let after_open = a + open.len_utf8();
            let Some(rel_b) = s[after_open..].find(close) else {
                break;
            };
            let b = after_open + rel_b;
            let inner = s[after_open..b].to_ascii_lowercase();
            if NOISE_KEYWORDS.iter().any(|kw| inner.contains(kw)) {
                s.replace_range(a..b + close.len_utf8(), " ");
                cursor = a;
            } else {
                cursor = b + close.len_utf8();
            }
        }
    }

    // Strip unbracketed " feat. X" / " ft. X" tail
    let lower = s.to_ascii_lowercase();
    for marker in [" feat. ", " ft. ", " feat ", " ft "] {
        if let Some(pos) = lower.find(marker) {
            if pos >= 2 {
                s.truncate(pos);
                break;
            }
        }
    }

    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn norm_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                cur.push(lc);
            }
        } else if !cur.is_empty() {
            if cur.len() >= 2 || !cur.is_ascii() {
                out.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
        }
    }
    if !cur.is_empty() && (cur.len() >= 2 || !cur.is_ascii()) {
        out.push(cur);
    }
    out
}

fn token_overlap_ratio(needle: &str, haystack: &str) -> f64 {
    let a = norm_tokens(needle);
    let b = norm_tokens(haystack);
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let hits = a.iter().filter(|tok| b.contains(tok)).count();
    hits as f64 / a.len() as f64
}

fn variant_penalty(query_full: &str, cand_full: &str) -> f64 {
    const VARIANTS: &[&str] = &[
        "sped up",
        "speed up",
        "slowed",
        "reverb",
        "nightcore",
        "remix",
        "karaoke",
        "instrumental",
        "acoustic",
        "live",
        "cover",
        "8d",
        "pitched",
    ];
    let q = query_full.to_ascii_lowercase();
    let c = cand_full.to_ascii_lowercase();
    let mut pen = 0.0;
    for v in VARIANTS {
        let q_has = q.contains(v);
        let c_has = c.contains(v);
        if c_has && !q_has {
            pen += 18.0;
        } else if q_has && !c_has {
            pen += 8.0;
        }
    }
    pen
}

fn lyric_max_raw_timestamp(lrc: &str) -> Option<f64> {
    let mut max_ts: Option<f64> = None;
    for raw_line in lrc.lines() {
        let mut s = raw_line.trim();
        while let Some(rest) = s.strip_prefix('[') {
            let Some(end) = rest.find(']') else { break };
            let tag = &rest[..end];
            if let Some((m, sec)) = tag.split_once(':') {
                if let (Ok(mm), Ok(ss)) = (m.trim().parse::<f64>(), sec.trim().parse::<f64>()) {
                    let t = mm * 60.0 + ss;
                    if t.is_finite() && t >= 0.0 {
                        max_ts = Some(max_ts.map_or(t, |cur| cur.max(t)));
                    }
                }
            }
            s = rest[end + 1..].trim_start();
        }
    }
    max_ts
}

fn norm_lyric_key(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// True when two synced LRC files represent essentially the same timing version
/// (e.g. near-identical LRCLIB reposts shifted by 0.02s - 0.5s).
fn lyrics_timing_match(a: &str, b: &str) -> bool {
    let pa = crate::state::parse_lrc(a);
    let pb = crate::state::parse_lrc(b);
    let mut map_b: std::collections::HashMap<String, Vec<f64>> = std::collections::HashMap::new();
    for line in &pb {
        let k = norm_lyric_key(&line.text);
        if k.len() >= 6 {
            map_b.entry(k).or_default().push(line.seconds);
        }
    }
    let mut matched = 0usize;
    let mut checked = 0usize;
    for line in &pa {
        let k = norm_lyric_key(&line.text);
        if k.len() < 6 {
            continue;
        }
        if let Some(times) = map_b.get(&k) {
            checked += 1;
            if times.iter().any(|t| (t - line.seconds).abs() <= 2.0) {
                matched += 1;
            }
        }
    }
    matched >= 3 && matched * 2 >= checked
}

fn apply_cross_source_consensus_and_dedup(candidates: &mut Vec<LyricCandidate>) -> Vec<LyricCandidate> {
    // Only reward agreement BETWEEN independent sources (e.g. LRCLIB vs NetEase)
    // so multiple duplicate uploads of a bad MV-shifted lyric on one site cannot outvote studio sync.
    let n = candidates.len();
    let mut has_cross_match = vec![false; n];
    for i in 0..n {
        for j in (i + 1)..n {
            if candidates[i].source != candidates[j].source
                && lyrics_timing_match(&candidates[i].lrc, &candidates[j].lrc)
            {
                has_cross_match[i] = true;
                has_cross_match[j] = true;
            }
        }
    }
    for (i, c) in candidates.iter_mut().enumerate() {
        if has_cross_match[i] {
            c.score -= 6.0;
        }
    }
    candidates.sort_by(|a, b| a.score.total_cmp(&b.score));

    let mut deduped: Vec<LyricCandidate> = Vec::new();
    for cand in candidates.drain(..) {
        let dup = deduped
            .iter()
            .any(|existing| existing.lrc.trim() == cand.lrc.trim() || lyrics_timing_match(&existing.lrc, &cand.lrc));
        if !dup {
            deduped.push(cand);
            if deduped.len() >= 5 {
                break;
            }
        }
    }
    deduped
}

fn score_lrclib_candidate(
    raw_query_full: &str,
    want_title: &str,
    want_artist: &str,
    want_album: &str,
    duration_sec: f64,
    item_track: &str,
    item_artist: &str,
    item_album: &str,
    item_dur: f64,
    lrc: &str,
    idx: usize,
) -> Option<f64> {
    let parsed_lines = crate::state::parse_lrc(lrc);
    if parsed_lines.len() < 3 {
        return None;
    }
    let has_dur = (15.0..=1800.0).contains(&duration_sec);
    // Fits() guard from Lyricod-App: reject recordings whose lyrics run past the actual playing song,
    // and penalize truncated/snippet LRC uploads that end way too early.
    let mut partial_pen = 0.0;
    if has_dur {
        if let Some(last_line) = parsed_lines.iter().rev().find(|l| !l.text.trim().is_empty()) {
            if last_line.seconds > duration_sec + 6.0 {
                return None;
            }
            if duration_sec >= 60.0 && last_line.seconds < duration_sec * 0.35 {
                partial_pen = 15.0;
            }
        }
        // Catch MV-shifted uploads whose trailing timestamp (even blank end marker) exceeds studio length.
        if let Some(max_raw_ts) = lyric_max_raw_timestamp(lrc) {
            if max_raw_ts > duration_sec + 0.5 && max_raw_ts <= duration_sec + 6.5 {
                partial_pen += 6.0;
            }
        }
    }
    let dur_diff = if has_dur && item_dur >= 15.0 {
        (item_dur - duration_sec).abs()
    } else {
        8.0
    };
    // Reject wildly mismatched durations (> 25s) when we actually know track duration
    if has_dur && item_dur >= 15.0 && dur_diff > 25.0 {
        return None;
    }

    let title_sim = token_overlap_ratio(want_title, item_track)
        .max(token_overlap_ratio(item_track, want_title));
    let artist_sim = if want_artist.is_empty() {
        0.5
    } else {
        token_overlap_ratio(want_artist, item_artist)
            .max(token_overlap_ratio(item_artist, want_artist))
    };

    // Must match at least some part of title unless exact pair matched both
    if title_sim < 0.25 && artist_sim < 0.5 {
        return None;
    }

    let cand_full = format!("{item_track} {item_artist} {item_album}");
    let var_pen = variant_penalty(raw_query_full, &cand_full);

    // Lower score is better
    let mut score = dur_diff * 1.5 + var_pen + partial_pen + (idx as f64) * 0.2;
    score += (1.0 - title_sim) * 14.0;
    if !want_artist.is_empty() {
        score += (1.0 - artist_sim) * 9.0;
    }
    if !want_album.trim().is_empty() && !item_album.trim().is_empty() {
        let alb_sim = token_overlap_ratio(want_album, item_album)
            .max(token_overlap_ratio(item_album, want_album));
        if alb_sim >= 0.7 {
            score -= 3.5;
        }
    }
    if has_dur && item_dur >= 15.0 && dur_diff <= 2.5 {
        score -= 4.0;
    }
    Some(score)
}


fn fmt_lrc_ts(ms: f64) -> String {
    let total = (ms / 1000.0).max(0.0);
    let m = (total / 60.0).floor() as u64;
    let sec = total - (m as f64) * 60.0;
    format!("{m:02}:{sec:06.3}")
}

/// Lastwave (clashgram.org) JSON -> enhanced LRC dengan tag <mm:ss.mmm>
/// per kata, biar parser + sorotan karaoke yang sudah ada langsung jalan.
/// Hanya diterima kalau syncType "word" dan mayoritas baris punya words[].
fn lastwave_json_to_enhanced_lrc(val: &serde_json::Value) -> Option<String> {
    if val.get("syncType").and_then(|v| v.as_str()) != Some("word") {
        return None;
    }
    let lines = val.get("lines")?.as_array()?;
    let mut out = String::new();
    let mut word_lines = 0usize;
    let mut total_lines = 0usize;
    for line in lines {
        let start = line.get("start").and_then(|v| v.as_f64())?;
        let text = line.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
        if text.is_empty() {
            continue;
        }
        total_lines += 1;
        let words = line.get("words").and_then(|v| v.as_array());
        match words {
            Some(words) if words.len() >= 2 => {
                word_lines += 1;
                out.push_str(&format!("[{}]", fmt_lrc_ts(start)));
                for w in words {
                    let ws = w.get("start").and_then(|v| v.as_f64()).unwrap_or(start);
                    let wt = w.get("text").and_then(|v| v.as_str()).unwrap_or("");
                    let wt = wt.replace(['<', '>', '\n', '\r'], " ");
                    if wt.trim().is_empty() {
                        continue;
                    }
                    out.push_str(&format!("<{}>{}", fmt_lrc_ts(ws), wt));
                }
                out.push('\n');
            }
            _ => {
                out.push_str(&format!("[{}]{}\n", fmt_lrc_ts(start), text.replace(['<', '>'], " ")));
            }
        }
    }
    if total_lines < 3 || word_lines * 2 < total_lines {
        return None;
    }
    Some(out)
}

/// Penyedia utama online word-by-word: Lastwave Lyrics (clashgram.org),
/// gratis tanpa API key, katalog sendiri, kredit di source + README.
/// User-Agent aplikasi sudah mengidentifikasi Arusin Island.
fn fetch_lastwave_candidate(
    raw_query_full: &str,
    track: &str,
    artist: &str,
    album: &str,
    duration_sec: f64,
) -> Option<LyricCandidate> {
    use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
    if track.is_empty() || artist.is_empty() {
        return None;
    }
    let mut url = format!(
        "https://clashgram.org/v1/lyrics?title={}&artist={}",
        utf8_percent_encode(track, NON_ALPHANUMERIC),
        utf8_percent_encode(artist, NON_ALPHANUMERIC)
    );
    if !album.trim().is_empty() {
        url.push_str(&format!("&album={}", utf8_percent_encode(album.trim(), NON_ALPHANUMERIC)));
    }
    if (15.0..=1800.0).contains(&duration_sec) {
        url.push_str(&format!("&duration={:.1}", duration_sec));
    }
    let bytes = https_get_bytes(&url, 6_000, None).ok()?;
    let val = serde_json::from_slice::<serde_json::Value>(&bytes).ok()?;
    let lrc = lastwave_json_to_enhanced_lrc(&val)?;
    let item_track = val.get("title").and_then(|v| v.as_str()).unwrap_or(track).to_string();
    let item_artist = val.get("artist").and_then(|v| v.as_str()).unwrap_or(artist).to_string();
    let item_album = val.get("album").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let item_dur = val.get("durationMs").and_then(|v| v.as_f64()).map(|ms| ms / 1000.0).unwrap_or(duration_sec);
    // Skor dasar sama seperti kandidat lain (judul/artis/durasi), lalu
    // bonus besar word-by-word supaya menang dari lirik per baris.
    let score = score_lrclib_candidate(
        raw_query_full, track, artist, album, duration_sec,
        &item_track, &item_artist, &item_album, item_dur, &lrc, 0,
    )? - 50.0;
    Some(LyricCandidate {
        source: "Lastwave (clashgram.org)".into(),
        track_name: item_track,
        artist_name: item_artist,
        album_name: item_album,
        duration: item_dur,
        lrc,
        score,
    })
}

/// NetEase YRC word-by-word: "[startMs,durMs](wordStartMs,wordDurMs,0)kata..."
/// -> enhanced LRC. Baris JSON kredit {"t":...} dibuang.
fn yrc_to_enhanced_lrc(yrc: &str) -> Option<String> {
    let mut out = String::new();
    let mut word_lines = 0usize;
    for raw in yrc.lines() {
        let raw = raw.trim();
        if !raw.starts_with('[') {
            continue;
        }
        let Some(close) = raw.find(']') else { continue };
        let head = &raw[1..close];
        let Some((start_s, _dur_s)) = head.split_once(',') else { continue };
        let Ok(start_ms) = start_s.trim().parse::<f64>() else { continue };
        let rest = &raw[close + 1..];
        let mut line = format!("[{}]", fmt_lrc_ts(start_ms));
        let mut words = 0usize;
        let mut tail = rest;
        while let Some(open) = tail.find('(') {
            let Some(close_p) = tail[open..].find(')') else { break };
            let inner = &tail[open + 1..open + close_p];
            let mut parts = inner.split(',');
            let (Some(ws), Some(_wd)) = (parts.next(), parts.next()) else { break };
            let Ok(ws_ms) = ws.trim().parse::<f64>() else { break };
            let after = &tail[open + close_p + 1..];
            let next = after.find('(').unwrap_or(after.len());
            let text = after[..next].replace(['<', '>', '\n', '\r'], " ");
            if !text.trim().is_empty() {
                line.push_str(&format!("<{}>{}", fmt_lrc_ts(ws_ms), text));
                words += 1;
            }
            tail = &after[next..];
            if tail.is_empty() {
                break;
            }
        }
        if words >= 2 {
            word_lines += 1;
            out.push_str(&line);
            out.push('\n');
        }
    }
    if word_lines < 3 {
        return None;
    }
    Some(out)
}

fn candidate_has_word_timing(c: &LyricCandidate) -> bool {
    crate::state::parse_lyrics(&c.lrc).iter().any(|l| l.words.len() >= 2)
}

fn fetch_lrclib_exact_candidate(
    raw_query_full: &str,
    track: &str,
    artist: &str,
    album: &str,
    duration_sec: f64,
) -> Option<LyricCandidate> {
    use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
    if track.is_empty() || artist.is_empty() {
        return None;
    }
    let t_enc = utf8_percent_encode(track, NON_ALPHANUMERIC);
    let a_enc = utf8_percent_encode(artist, NON_ALPHANUMERIC);
    let mut url = format!("https://lrclib.net/api/get?track_name={t_enc}&artist_name={a_enc}");
    if !album.trim().is_empty() {
        let al_enc = utf8_percent_encode(album.trim(), NON_ALPHANUMERIC);
        url.push_str(&format!("&album_name={al_enc}"));
    }
    if (15.0..=1800.0).contains(&duration_sec) {
        url.push_str(&format!("&duration={}", duration_sec.round() as u64));
    }
    let bytes = https_get_bytes(&url, 6_000, None).ok()?;
    let val = serde_json::from_slice::<serde_json::Value>(&bytes).ok()?;
    let synced = val.get("syncedLyrics")?.as_str()?;
    if synced.trim().is_empty() {
        return None;
    }
    let item_track = val.get("trackName").and_then(|v| v.as_str()).unwrap_or(track).to_string();
    let item_artist = val.get("artistName").and_then(|v| v.as_str()).unwrap_or(artist).to_string();
    let item_album = val.get("albumName").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let item_dur = val.get("duration").and_then(|v| v.as_f64()).unwrap_or(duration_sec);
    let score = score_lrclib_candidate(
        raw_query_full,
        track,
        artist,
        album,
        duration_sec,
        &item_track,
        &item_artist,
        &item_album,
        item_dur,
        synced,
        0,
    )? - 3.0;
    Some(LyricCandidate {
        source: "LRCLIB".into(),
        track_name: item_track,
        artist_name: item_artist,
        album_name: item_album,
        duration: item_dur,
        lrc: synced.to_string(),
        score,
    })
}

fn fetch_netease_candidates(
    raw_query_full: &str,
    want_title: &str,
    want_artist: &str,
    want_album: &str,
    duration_sec: f64,
) -> Vec<LyricCandidate> {
    use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
    let q = if want_artist.is_empty() {
        want_title.to_string()
    } else {
        format!("{want_title} {want_artist}")
    };
    let q_enc = utf8_percent_encode(&q, NON_ALPHANUMERIC);
    let search_url = format!("https://music.163.com/api/cloudsearch/pc?s={q_enc}&type=1&limit=8");
    let Ok(bytes) = https_request_bytes(
        "POST",
        &search_url,
        "Referer: https://music.163.com/\r\nCookie: os=pc\r\n",
        5_000,
        None,
    ) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return Vec::new();
    };
    let Some(songs) = val
        .get("result")
        .and_then(|r| r.get("songs"))
        .and_then(|s| s.as_array())
    else {
        return Vec::new();
    };

    let mut ranked_ids: Vec<(f64, i64, String, String, String, f64)> = Vec::new();
    for (idx, song) in songs.iter().take(8).enumerate() {
        let Some(id) = song.get("id").and_then(|v| v.as_i64()) else {
            continue;
        };
        let s_name = song.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let s_artist = song
            .get("ar")
            .and_then(|a| a.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.get("name").and_then(|n| n.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let s_album = song
            .get("al")
            .and_then(|a| a.get("name"))
            .and_then(|n| n.as_str())
            .unwrap_or("")
            .to_string();
        let s_dur = song.get("dt").and_then(|v| v.as_f64()).unwrap_or(0.0) / 1000.0;
        let has_dur = (15.0..=1800.0).contains(&duration_sec);
        if has_dur && s_dur >= 15.0 && (s_dur - duration_sec).abs() > 25.0 {
            continue;
        }
        let t_sim = token_overlap_ratio(want_title, &s_name).max(token_overlap_ratio(&s_name, want_title));
        let a_sim = if want_artist.is_empty() {
            0.5
        } else {
            token_overlap_ratio(want_artist, &s_artist).max(token_overlap_ratio(&s_artist, want_artist))
        };
        if t_sim < 0.25 && a_sim < 0.5 {
            continue;
        }
        let dur_diff = if has_dur && s_dur >= 15.0 { (s_dur - duration_sec).abs() } else { 8.0 };
        let pre_score = dur_diff * 1.5
            + variant_penalty(raw_query_full, &format!("{s_name} {s_artist} {s_album}"))
            + (1.0 - t_sim) * 14.0
            + (1.0 - a_sim) * 9.0
            + (idx as f64) * 0.2;
        ranked_ids.push((pre_score, id, s_name, s_artist, s_album, s_dur));
    }
    ranked_ids.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut out = Vec::new();
    for (idx, (_, id, s_name, s_artist, s_album, s_dur)) in ranked_ids.into_iter().take(2).enumerate() {
        let lyr_url = format!("https://interface3.music.163.com/api/song/lyric/v1?id={id}&lv=1&tv=1&yv=1&rv=1");
        let Ok(lbytes) = https_request_bytes(
            "GET",
            &lyr_url,
            "Referer: https://music.163.com/\r\nCookie: os=pc\r\n",
            5_000,
            None,
        ) else {
            continue;
        };
        let Ok(lval) = serde_json::from_slice::<serde_json::Value>(&lbytes) else {
            continue;
        };
        let plain_lrc = lval
            .get("lrc")
            .and_then(|l| l.get("lyric"))
            .and_then(|s| s.as_str());
        // YRC word-by-word menang dari LRC per baris dalam respons yang sama.
        let yrc_lrc = lval
            .get("yrc")
            .and_then(|l| l.get("lyric"))
            .and_then(|s| s.as_str())
            .and_then(yrc_to_enhanced_lrc);
        let (lrc_owned, is_word) = match (yrc_lrc, plain_lrc) {
            (Some(y), _) => (y, true),
            (None, Some(l)) => (l.to_string(), false),
            (None, None) => continue,
        };
        if let Some(score) = score_lrclib_candidate(
            raw_query_full,
            want_title,
            want_artist,
            want_album,
            duration_sec,
            &s_name,
            &s_artist,
            &s_album,
            s_dur,
            &lrc_owned,
            idx,
        ) {
            out.push(LyricCandidate {
                source: if is_word { "NetEase YRC".into() } else { "NetEase".into() },
                track_name: s_name,
                artist_name: s_artist,
                album_name: s_album,
                duration: s_dur,
                lrc: lrc_owned,
                // Bonus word-by-word, tapi di bawah Lastwave (-50).
                score: if is_word { score - 20.0 } else { score + 0.5 },
            });
        }
    }
    out
}


/// Lirik lokal word-by-word dari web tool: file .ttml/.lrc di folder
/// lirik Arusin dicari duluan sebelum online, nama file mengandung
/// judul lagu (dan artis kalau ada). Folder:
/// Documents\ArusinIsland\Lyrics, Music\ArusinIsland\Lyrics,
/// Downloads\ArusinIsland.
fn find_local_lyric_candidates(title: &str, artist: &str) -> Vec<LyricCandidate> {
    fn norm(s: &str) -> String {
        s.to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
    let want_title = norm(title);
    let want_artist = norm(artist);
    if want_title.is_empty() {
        return Vec::new();
    }
    let Some(profile) = std::env::var_os("USERPROFILE") else {
        return Vec::new();
    };
    let profile = std::path::PathBuf::from(profile);
    let dirs = [
        profile.join("Documents").join("ArusinIsland").join("Lyrics"),
        profile.join("Music").join("ArusinIsland").join("Lyrics"),
        profile.join("Downloads").join("ArusinIsland"),
    ];
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            if ext != "ttml" && ext != "lrc" {
                continue;
            }
            let stem = norm(path.file_stem().and_then(|s| s.to_str()).unwrap_or(""));
            if !stem.contains(&want_title) {
                continue;
            }
            if !want_artist.is_empty() && !stem.contains(&want_artist) && !stem.contains(&want_title) {
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(&path) else { continue };
            if crate::state::parse_lyrics(&raw).is_empty() {
                continue;
            }
            out.push(LyricCandidate {
                source: if ext == "ttml" { "TTML lokal".into() } else { "LRC lokal".into() },
                track_name: title.into(),
                artist_name: artist.into(),
                album_name: String::new(),
                duration: 0.0,
                lrc: raw,
                score: 1000.0,
            });
        }
    }
    out
}

pub fn fetch_auto_lyrics_candidates(
    title: &str,
    artist: &str,
    album: &str,
    duration_sec: f64,
) -> Vec<LyricCandidate> {
    use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
    let raw_title = title.trim();
    let raw_artist = artist.trim();
    let clean_title = clean_track_query(title);
    let clean_artist = clean_track_query(artist);
    let clean_album = album.trim();
    if clean_title.is_empty() && raw_title.is_empty() {
        return Vec::new();
    }
    let raw_full = format!("{title} {artist} {album}");
    let mut candidates: Vec<LyricCandidate> = Vec::new();
    // File TTML/LRC lokal (word-by-word dari web tool) menang duluan.
    candidates.extend(find_local_lyric_candidates(&clean_title, &clean_artist));
    if candidates.iter().any(|c| c.source == "TTML lokal") {
        return candidates;
    }

    // Parse "Artist - Title" common in YouTube/browser SMTC titles
    let (eff_title, eff_artist) = if let Some((lhs, rhs)) = clean_title.split_once(" - ") {
        let lhs = lhs.trim();
        let rhs = rhs.trim();
        if clean_artist.is_empty()
            || clean_artist.to_ascii_lowercase().contains("youtube")
            || clean_artist.to_ascii_lowercase().contains("vevo")
            || lhs.eq_ignore_ascii_case(&clean_artist)
        {
            (rhs.to_string(), lhs.to_string())
        } else {
            (clean_title.clone(), clean_artist.clone())
        }
    } else {
        (clean_title.clone(), clean_artist.clone())
    };

    // 0. Penyedia online word-by-word dulu (Lastwave/clashgram.org).
    // Kalau tidak ketemu / bukan word, lanjut fallback biasa di bawah,
    // jadi lirik tidak kosong hanya karena wbw tidak ada.
    if let Some(c) = fetch_lastwave_candidate(&raw_full, &eff_title, &eff_artist, clean_album, duration_sec) {
        candidates.push(c);
    } else if (eff_title != raw_title || eff_artist != raw_artist)
        && !raw_title.is_empty() && !raw_artist.is_empty()
    {
        if let Some(c) = fetch_lastwave_candidate(&raw_full, raw_title, raw_artist, clean_album, duration_sec) {
            candidates.push(c);
        }
    }

    // 1. Try LRCLIB exact lookup with RAW Spotify/player title + album_name + duration FIRST
    if !raw_artist.is_empty() && !raw_title.is_empty() {
        if let Some(c) = fetch_lrclib_exact_candidate(&raw_full, raw_title, raw_artist, clean_album, duration_sec) {
            candidates.push(c);
        }
    }
    // 2. Also try cleaned title + album_name + duration if different
    if !eff_artist.is_empty() && (eff_title != raw_title || eff_artist != raw_artist) {
        if let Some(c) = fetch_lrclib_exact_candidate(&raw_full, &eff_title, &eff_artist, clean_album, duration_sec) {
            candidates.push(c);
        }
    }
    // 3. Fallback without album_name if album tag was non-standard (e.g. YouTube/Single suffix)
    if candidates.is_empty() && !clean_album.is_empty() && !eff_artist.is_empty() {
        if let Some(c) = fetch_lrclib_exact_candidate(&raw_full, &eff_title, &eff_artist, "", duration_sec) {
            candidates.push(c);
        }
    }
    if candidates.is_empty() {
        if let Some((lhs, rhs)) = clean_title.split_once(" - ") {
            let lhs = lhs.trim();
            let rhs = rhs.trim();
            if let Some(c) = fetch_lrclib_exact_candidate(&raw_full, rhs, lhs, clean_album, duration_sec) {
                candidates.push(c);
            } else if let Some(c) = fetch_lrclib_exact_candidate(&raw_full, lhs, rhs, clean_album, duration_sec) {
                candidates.push(c);
            }
        }
    }

    // 4. Always pull LRCLIB search candidates so user can switch versions (Album vs Single vs MV)
    let query = if eff_artist.is_empty()
        || eff_title.to_ascii_lowercase().contains(&eff_artist.to_ascii_lowercase())
    {
        eff_title.clone()
    } else {
        format!("{eff_title} {eff_artist}")
    };
    let q_enc = utf8_percent_encode(&query, NON_ALPHANUMERIC);
    let url = format!("https://lrclib.net/api/search?q={q_enc}");
    if let Ok(bytes) = https_get_bytes(&url, 6_000, None) {
        if let Ok(arr) = serde_json::from_slice::<serde_json::Value>(&bytes) {
            if let Some(list) = arr.as_array() {
                for (idx, item) in list.iter().take(20).enumerate() {
                    let Some(synced) = item.get("syncedLyrics").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    if synced.trim().is_empty() {
                        continue;
                    }
                    let item_track = item.get("trackName").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let item_artist = item.get("artistName").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let item_album = item.get("albumName").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let item_dur = item.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    if let Some(score) = score_lrclib_candidate(
                        &raw_full,
                        &eff_title,
                        &eff_artist,
                        clean_album,
                        duration_sec,
                        &item_track,
                        &item_artist,
                        &item_album,
                        item_dur,
                        synced,
                        idx,
                    ) {
                        candidates.push(LyricCandidate {
                            source: "LRCLIB".into(),
                            track_name: item_track,
                            artist_name: item_artist,
                            album_name: item_album,
                            duration: item_dur,
                            lrc: synced.to_string(),
                            score,
                        });
                    }
                }
            }
        }
    }

    // 5. Group LRCLIB by distinct timing cluster (not exact string match, so 0.02s-0.5s reposts
    // do not fool diversity checks), then cross-check NetEase whenever diversity is low, score is
    // weak, best LRCLIB file runs past track duration, or the track contains non-ASCII text.
    candidates.sort_by(|a, b| a.score.total_cmp(&b.score));
    let mut timing_clusters: Vec<String> = Vec::new();
    for c in &candidates {
        if !timing_clusters.iter().any(|s| s == c.lrc.trim() || lyrics_timing_match(s, &c.lrc)) {
            timing_clusters.push(c.lrc.clone());
        }
    }
    let best_over_dur = (15.0..=1800.0).contains(&duration_sec)
        && candidates.first().is_some_and(|c| {
            lyric_max_raw_timestamp(&c.lrc).is_some_and(|t| t > duration_sec + 0.5)
        });
    let has_word = candidates.iter().any(candidate_has_word_timing);
    let need_netease = !has_word
        || timing_clusters.len() < 3
        || best_over_dur
        || candidates.first().is_some_and(|c| c.score > 2.0)
        || !raw_full.is_ascii();
    if need_netease {
        let ne = fetch_netease_candidates(&raw_full, &eff_title, &eff_artist, clean_album, duration_sec);
        candidates.extend(ne);
    }

    apply_cross_source_consensus_and_dedup(&mut candidates)
}

#[allow(dead_code)]
pub fn fetch_auto_lyrics(title: &str, artist: &str, duration_sec: f64) -> Option<String> {
    fetch_auto_lyrics_candidates(title, artist, "", duration_sec)
        .into_iter()
        .next()
        .map(|c| c.lrc)
}

fn is_skippable_lyric_line(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() {
        return true;
    }
    !t.chars().any(|c| c.is_alphanumeric())
}

fn stable_hash_hex(input: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    input.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn translate_chunk_google(text: &str, target_lang: &str) -> Option<(String, String)> {
    use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
    let tl = if target_lang.eq_ignore_ascii_case("en") { "en" } else { "id" };
    let q_enc = utf8_percent_encode(text, NON_ALPHANUMERIC);
    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={tl}&dt=t&q={q_enc}"
    );
    let bytes = https_get_bytes(&url, 8_000, None).ok()?;
    let val: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let arr = val.as_array()?;
    let segs = arr.first()?.as_array()?;
    let mut translated = String::new();
    for seg in segs {
        if let Some(part) = seg.as_array().and_then(|s| s.first()).and_then(|v| v.as_str()) {
            translated.push_str(part);
        }
    }
    let detected = arr
        .get(2)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    Some((translated, detected))
}

/// Translate lyric lines 1:1 into `target_lang` ("id" or "en") with bounded local disk caching.
/// Returns a `Vec<String>` matching `lines.len()`; empty strings mean no translation needed or skipped.
pub fn translate_lrc_lines(
    lines: &[String],
    target_lang: &str,
    cache_dir: Option<&Path>,
    cache_key: &str,
) -> Vec<String> {
    if lines.is_empty() {
        return Vec::new();
    }
    let tl = if target_lang.eq_ignore_ascii_case("en") { "en" } else { "id" };
    let cache_file = cache_dir.map(|d| {
        let tr_dir = d.join("lyrics-tr-cache");
        let fname = format!("{}_{}.json", stable_hash_hex(cache_key), tl);
        (tr_dir.clone(), tr_dir.join(fname))
    });

    if let Some((_, ref fp)) = cache_file {
        if let Ok(raw) = std::fs::read_to_string(fp) {
            if let Ok(cached) = serde_json::from_str::<Vec<String>>(&raw) {
                if cached.len() == lines.len() {
                    return cached;
                }
            }
        }
    }

    // Collect unique non-skippable lines to minimize requests
    let mut unique_lines: Vec<String> = Vec::new();
    let mut idx_map: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for line in lines {
        let trimmed = line.trim();
        if is_skippable_lyric_line(trimmed) {
            continue;
        }
        if !idx_map.contains_key(trimmed) {
            idx_map.insert(trimmed.to_string(), unique_lines.len());
            unique_lines.push(trimmed.to_string());
        }
    }
    if unique_lines.is_empty() {
        return vec![String::new(); lines.len()];
    }

    let mut translated_unique = vec![String::new(); unique_lines.len()];
    let mut same_lang_votes = 0usize;
    let mut total_chunks = 0usize;

    let mut chunk_start = 0usize;
    while chunk_start < unique_lines.len() {
        let mut chunk_end = chunk_start;
        let mut chunk_len = 0usize;
        while chunk_end < unique_lines.len() {
            let add_len = unique_lines[chunk_end].len() + 1;
            if chunk_end > chunk_start && chunk_len + add_len > 1200 {
                break;
            }
            chunk_len += add_len;
            chunk_end += 1;
            if chunk_end - chunk_start >= 25 {
                break;
            }
        }
        let joined = unique_lines[chunk_start..chunk_end].join("\n");
        if let Some((tr_text, detected)) = translate_chunk_google(&joined, tl) {
            total_chunks += 1;
            if detected == tl || (tl == "id" && (detected == "id" || detected == "ms")) {
                same_lang_votes += 1;
            }
            let parts: Vec<&str> = tr_text.split('\n').collect();
            if parts.len() == (chunk_end - chunk_start) {
                for (offset, part) in parts.into_iter().enumerate() {
                    let orig = unique_lines[chunk_start + offset].trim();
                    let cand = part.trim();
                    if !cand.is_empty() && !cand.eq_ignore_ascii_case(orig) {
                        translated_unique[chunk_start + offset] = cand.to_string();
                    }
                }
            }
        }
        chunk_start = chunk_end;
    }

    // If the entire song is already in the target language, return empty translations cleanly
    let result: Vec<String> = if total_chunks > 0 && same_lang_votes == total_chunks {
        vec![String::new(); lines.len()]
    } else {
        lines
            .iter()
            .map(|l| {
                let t = l.trim();
                idx_map
                    .get(t)
                    .and_then(|&ui| translated_unique.get(ui))
                    .cloned()
                    .unwrap_or_default()
            })
            .collect()
    };

    if total_chunks > 0 {
        if let Some((ref tr_dir, ref fp)) = cache_file {
            if std::fs::create_dir_all(tr_dir).is_ok() {
                if let Ok(json_bytes) = serde_json::to_vec(&result) {
                    let _ = std::fs::write(fp, json_bytes);
                }
                // Keep cache bounded to 100 files
                if let Ok(rd) = std::fs::read_dir(tr_dir) {
                    let mut files: Vec<(std::path::PathBuf, std::time::SystemTime)> = rd
                        .flatten()
                        .filter_map(|e| {
                            let m = e.metadata().ok()?;
                            if m.is_file() {
                                Some((e.path(), m.modified().unwrap_or(std::time::UNIX_EPOCH)))
                            } else {
                                None
                            }
                        })
                        .collect();
                    if files.len() > 100 {
                        files.sort_by_key(|(_, ts)| *ts);
                        let excess = files.len() - 100;
                        for (old_p, _) in files.into_iter().take(excess) {
                            let _ = std::fs::remove_file(old_p);
                        }
                    }
                }
            }
        }
    }

    result
}

pub fn cleanup_old_binary() {
    if let Ok(exe) = std::env::current_exe() {
        let old = exe.with_extension("exe.old");
        if old.exists() {
            let _ = std::fs::remove_file(old);
        }
    }
}

pub fn download_and_install_update<F: Fn(u8)>(
    asset_url: &str,
    asset_name: &str,
    data_dir: &Path,
    on_progress: F,
) -> Result<String, String> {
    if !is_trusted_github_url(asset_url) {
        return Err("Untrusted update host. Only GitHub Releases HTTPS URLs are allowed.".into());
    }
    let updates_dir = data_dir.join("updates");
    std::fs::create_dir_all(&updates_dir).map_err(|e| e.to_string())?;

    let safe_name: String = asset_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect();
    let target_file = updates_dir.join(if safe_name.is_empty() {
        "Arusin-Island-update.exe".to_string()
    } else {
        safe_name.clone()
    });

    let bytes = https_get_bytes(asset_url, 120_000, Some(&on_progress))?;
    if bytes.len() < 64 * 1024 || &bytes[..2] != b"MZ" {
        return Err("Downloaded file is not a valid Windows executable.".into());
    }
    std::fs::write(&target_file, &bytes).map_err(|e| format!("Failed saving update: {e}"))?;

    let is_installer = safe_name.to_ascii_lowercase().contains("setup");
    if is_installer {
        std::process::Command::new(&target_file)
            .spawn()
            .map_err(|e| format!("Failed launching installer: {e}"))?;
        return Ok("Installer launched".into());
    }

    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    let backup = current.with_extension("exe.old");
    let _ = std::fs::remove_file(&backup);
    std::fs::rename(&current, &backup).map_err(|e| format!("Cannot stage current binary: {e}"))?;

    if let Err(err) = std::fs::copy(&target_file, &current) {
        let _ = std::fs::rename(&backup, &current);
        return Err(format!("Cannot install new binary: {err}"));
    }
    let _ = std::fs::remove_file(&target_file);

    std::process::Command::new(&current)
        .arg("--relaunch")
        .spawn()
        .map_err(|e| format!("Failed restarting Arusin Island: {e}"))?;
    Ok("Updated and relaunching".into())
}

#[cfg(windows)]
fn https_get_bytes(
    url: &str,
    timeout_ms: u32,
    on_progress: Option<&dyn Fn(u8)>,
) -> Result<Vec<u8>, String> {
    https_request_bytes("GET", url, "", timeout_ms, on_progress)
}

#[cfg(windows)]
fn https_request_bytes(
    method: &str,
    url: &str,
    extra_headers: &str,
    timeout_ms: u32,
    on_progress: Option<&dyn Fn(u8)>,
) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_CONTENT_LENGTH,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
        WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
        WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    };

    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "Only HTTPS URLs are permitted".to_string())?;
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().unwrap_or(443)),
        None => (host_port, 443u16),
    };

    let ua: Vec<u16> = format!("Arusin-Island/{APP_VERSION}\0")
        .encode_utf16()
        .collect();
    let host_w: Vec<u16> = host.encode_utf16().chain([0]).collect();
    let path_w: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let verb_w: Vec<u16> = method.encode_utf16().chain([0]).collect();
    let headers_w: Vec<u16> = format!("Accept: application/vnd.github+json, */*\r\n{extra_headers}\0")
        .encode_utf16()
        .collect();

    unsafe {
        let session = WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHTTP initialization failed".into());
        }
        let _ = WinHttpSetTimeouts(
            session,
            timeout_ms as i32,
            timeout_ms as i32,
            timeout_ms as i32,
            timeout_ms as i32,
        );

        let connect = WinHttpConnect(session, host_w.as_ptr(), port, 0);
        if connect.is_null() {
            WinHttpCloseHandle(session);
            return Err(format!("Cannot connect to {host}"));
        }

        let request = WinHttpOpenRequest(
            connect,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            return Err("Failed creating HTTPS request".into());
        }

        let sent = WinHttpSendRequest(
            request,
            headers_w.as_ptr(),
            (headers_w.len() - 1) as u32,
            std::ptr::null_mut(),
            0,
            0,
            0,
        );
        if sent == 0 || WinHttpReceiveResponse(request, std::ptr::null_mut()) == 0 {
            WinHttpCloseHandle(request);
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            return Err("Network request failed or timed out".into());
        }

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut status_code as *mut _ as *mut _,
            &mut status_len,
            std::ptr::null_mut(),
        );
        if !(200..300).contains(&status_code) {
            WinHttpCloseHandle(request);
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            return Err(if status_code == 404 {
                "No published GitHub Release found yet".into()
            } else {
                format!("HTTP {status_code}")
            });
        }

        let mut content_len: u32 = 0;
        let mut cl_size = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut content_len as *mut _ as *mut _,
            &mut cl_size,
            std::ptr::null_mut(),
        );

        let mut out = Vec::with_capacity((content_len as usize).min(32 * 1024 * 1024));
        const MAX_DOWNLOAD: usize = 64 * 1024 * 1024;
        let mut read_failed = false;
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(request, &mut avail) == 0 {
                read_failed = true;
                break;
            }
            if avail == 0 {
                break;
            }
            if out.len().saturating_add(avail as usize) > MAX_DOWNLOAD {
                WinHttpCloseHandle(request);
                WinHttpCloseHandle(connect);
                WinHttpCloseHandle(session);
                return Err("Download exceeds 64 MB limit".into());
            }
            let chunk_size = (avail as usize).min(65536);
            let old_len = out.len();
            out.resize(old_len + chunk_size, 0);
            let mut read: u32 = 0;
            if WinHttpReadData(
                request,
                out[old_len..].as_mut_ptr() as *mut _,
                chunk_size as u32,
                &mut read,
            ) == 0
            {
                out.truncate(old_len);
                read_failed = true;
                break;
            }
            out.truncate(old_len + read as usize);
            if read == 0 {
                break;
            }
            if let Some(cb) = on_progress {
                if content_len > 0 {
                    let pct = ((out.len() as u64 * 100) / (content_len as u64)).min(100) as u8;
                    cb(pct);
                }
            }
        }

        WinHttpCloseHandle(request);
        WinHttpCloseHandle(connect);
        WinHttpCloseHandle(session);
        if read_failed {
            return Err("Network stream interrupted before completion".into());
        }
        if !method.eq_ignore_ascii_case("HEAD")
            && content_len > 0
            && (out.len() as u64) < (content_len as u64)
        {
            return Err(format!(
                "Incomplete download ({} / {} bytes)",
                out.len(),
                content_len
            ));
        }
        Ok(out)
    }
}

#[cfg(windows)]
fn https_probe_redirect_location(url: &str, timeout_ms: u32) -> Result<String, String> {
    use windows_sys::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_DISABLE_REDIRECTS, WINHTTP_FLAG_SECURE,
        WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_QUERY_LOCATION, WinHttpCloseHandle, WinHttpConnect,
        WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
    };

    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "Only HTTPS URLs are permitted".to_string())?;
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().unwrap_or(443)),
        None => (host_port, 443u16),
    };

    let ua: Vec<u16> = format!("Arusin-Island/{APP_VERSION}\0").encode_utf16().collect();
    let host_w: Vec<u16> = host.encode_utf16().chain([0]).collect();
    let path_w: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let verb_w: Vec<u16> = "HEAD\0".encode_utf16().collect();

    unsafe {
        let session = WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHTTP init failed".into());
        }
        let _ = WinHttpSetTimeouts(
            session,
            timeout_ms as i32,
            timeout_ms as i32,
            timeout_ms as i32,
            timeout_ms as i32,
        );
        let connect = WinHttpConnect(session, host_w.as_ptr(), port, 0);
        if connect.is_null() {
            WinHttpCloseHandle(session);
            return Err(format!("Cannot connect to {host}"));
        }
        let request = WinHttpOpenRequest(
            connect,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            return Err("Failed creating HEAD request".into());
        }
        let disable_flag = WINHTTP_DISABLE_REDIRECTS;
        let _ = WinHttpSetOption(
            request,
            WINHTTP_OPTION_DISABLE_FEATURE,
            &disable_flag as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let ok = WinHttpSendRequest(request, std::ptr::null(), 0, std::ptr::null_mut(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(request, std::ptr::null_mut()) != 0;
        let mut loc = Err("No redirect location".to_string());
        if ok {
            let mut buf = vec![0u16; 512];
            let mut byte_len = (buf.len() * 2) as u32;
            if WinHttpQueryHeaders(
                request,
                WINHTTP_QUERY_LOCATION,
                std::ptr::null(),
                buf.as_mut_ptr() as *mut _,
                &mut byte_len,
                std::ptr::null_mut(),
            ) != 0
            {
                let chars = (byte_len as usize / 2).min(buf.len());
                let s = String::from_utf16_lossy(&buf[..chars])
                    .trim_end_matches('\0')
                    .to_string();
                if !s.is_empty() {
                    loc = Ok(s);
                }
            }
        }
        WinHttpCloseHandle(request);
        WinHttpCloseHandle(connect);
        WinHttpCloseHandle(session);
        loc
    }
}

pub fn is_trusted_model_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("").to_ascii_lowercase();
    host == "github.com"
        || host.ends_with(".githubusercontent.com")
        || host == "huggingface.co"
        || host.ends_with(".huggingface.co")
        || host.ends_with(".hf.co")
}

#[cfg(windows)]
pub fn https_download_to_file<F: Fn(u8)>(
    url: &str,
    dest: &Path,
    timeout_ms: u32,
    on_progress: F,
) -> Result<u64, String> {
    use std::io::Write;
    use windows_sys::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_CONTENT_LENGTH,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
        WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
        WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    };

    if !is_trusted_model_url(url) {
        return Err("Untrusted download host".into());
    }
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "Only HTTPS URLs are permitted".to_string())?;
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().unwrap_or(443)),
        None => (host_port, 443u16),
    };

    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = dest.with_extension("part");
    let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;

    let ua: Vec<u16> = format!("Arusin-Island/{APP_VERSION}\0").encode_utf16().collect();
    let host_w: Vec<u16> = host.encode_utf16().chain([0]).collect();
    let path_w: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let verb_w: Vec<u16> = "GET\0".encode_utf16().collect();

    let mut written: u64 = 0;
    unsafe {
        let session = WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        );
        if session.is_null() {
            let _ = std::fs::remove_file(&tmp);
            return Err("WinHTTP initialization failed".into());
        }
        let _ = WinHttpSetTimeouts(
            session,
            timeout_ms as i32,
            timeout_ms as i32,
            timeout_ms as i32,
            timeout_ms as i32,
        );
        let connect = WinHttpConnect(session, host_w.as_ptr(), port, 0);
        if connect.is_null() {
            WinHttpCloseHandle(session);
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Cannot connect to {host}"));
        }
        let request = WinHttpOpenRequest(
            connect,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            let _ = std::fs::remove_file(&tmp);
            return Err("Failed creating download request".into());
        }
        let ok = WinHttpSendRequest(request, std::ptr::null(), 0, std::ptr::null_mut(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(request, std::ptr::null_mut()) != 0;
        if !ok {
            WinHttpCloseHandle(request);
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            let _ = std::fs::remove_file(&tmp);
            return Err("Download request failed or timed out".into());
        }
        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut status_code as *mut _ as *mut _,
            &mut status_len,
            std::ptr::null_mut(),
        );
        if !(200..300).contains(&status_code) {
            WinHttpCloseHandle(request);
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("HTTP {status_code}"));
        }

        let mut content_len: u64 = 0;
        let mut cl_buf = [0u16; 32];
        let mut cl_bytes = (cl_buf.len() * 2) as u32;
        if WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_CONTENT_LENGTH,
            std::ptr::null(),
            cl_buf.as_mut_ptr() as *mut _,
            &mut cl_bytes,
            std::ptr::null_mut(),
        ) != 0
        {
            let s = String::from_utf16_lossy(&cl_buf[..(cl_bytes as usize / 2).min(cl_buf.len())]);
            content_len = s.trim_matches('\0').trim().parse::<u64>().unwrap_or(0);
        }

        const MAX_STREAM_DOWNLOAD: u64 = 220 * 1024 * 1024;
        let mut last_pct: u8 = 255;
        let mut buf = [0u8; 32768];
        let mut stream_err = false;
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(request, &mut avail) == 0 {
                stream_err = true;
                break;
            }
            if avail == 0 {
                break;
            }
            let chunk = (avail as usize).min(buf.len());
            let mut read: u32 = 0;
            if WinHttpReadData(request, buf.as_mut_ptr() as *mut _, chunk as u32, &mut read) == 0 {
                stream_err = true;
                break;
            }
            if read == 0 {
                break;
            }
            written = written.saturating_add(read as u64);
            if written > MAX_STREAM_DOWNLOAD {
                WinHttpCloseHandle(request);
                WinHttpCloseHandle(connect);
                WinHttpCloseHandle(session);
                drop(file);
                let _ = std::fs::remove_file(&tmp);
                return Err("File exceeds 220 MB safety limit".into());
            }
            if let Err(e) = file.write_all(&buf[..read as usize]) {
                WinHttpCloseHandle(request);
                WinHttpCloseHandle(connect);
                WinHttpCloseHandle(session);
                drop(file);
                let _ = std::fs::remove_file(&tmp);
                return Err(format!("Disk write failed: {e}"));
            }
            if content_len > 0 {
                let pct = ((written.saturating_mul(100)) / content_len).min(100) as u8;
                if pct != last_pct {
                    last_pct = pct;
                    on_progress(pct);
                }
            }
        }
        WinHttpCloseHandle(request);
        WinHttpCloseHandle(connect);
        WinHttpCloseHandle(session);

        if stream_err {
            drop(file);
            let _ = std::fs::remove_file(&tmp);
            return Err("Download stream interrupted".into());
        }
        if content_len > 0 && written < content_len {
            drop(file);
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Incomplete download ({written} / {content_len} bytes)"));
        }
    }

    drop(file);
    if written < 16 * 1024 {
        let _ = std::fs::remove_file(&tmp);
        return Err("Incomplete download".into());
    }
    let _ = std::fs::remove_file(dest);
    std::fs::rename(&tmp, dest).map_err(|e| format!("Failed finalizing download: {e}"))?;
    Ok(written)
}

#[cfg(not(windows))]
pub fn https_download_to_file<F: Fn(u8)>(
    _url: &str,
    _dest: &Path,
    _timeout_ms: u32,
    _on_progress: F,
) -> Result<u64, String> {
    Err("WinHTTP only available on Windows".into())
}

#[cfg(not(windows))]
fn https_probe_redirect_location(_url: &str, _timeout_ms: u32) -> Result<String, String> {
    Err("WinHTTP only available on Windows".into())
}

#[cfg(not(windows))]
fn https_request_bytes(
    _method: &str,
    _url: &str,
    _extra_headers: &str,
    _timeout_ms: u32,
    _on_progress: Option<&dyn Fn(u8)>,
) -> Result<Vec<u8>, String> {
    Err("WinHTTP only available on Windows".into())
}

#[cfg(not(windows))]
fn https_get_bytes(
    _url: &str,
    _timeout_ms: u32,
    _on_progress: Option<&dyn Fn(u8)>,
) -> Result<Vec<u8>, String> {
    Err("WinHTTP only available on Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer("0.2.0", "0.2.1"));
        assert!(is_newer("0.2.0", "v0.3.0"));
        assert!(is_newer("0.2.0", "1.0.0"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.2.0", "0.1.9"));
    }

    #[test]
    fn trusted_github_hosts_validated() {
        assert!(is_trusted_github_url("https://github.com/epep32/ArusinIsland/releases/download/native-v0.1.0-18/Arusin-Island-Native.exe"));
        assert!(is_trusted_github_url("https://objects.githubusercontent.com/some/asset"));
        assert!(!is_trusted_github_url("https://example.com/api/download?type=portable"));
        assert!(!is_trusted_github_url("http://github.com/epep32/x"));
        assert!(!is_trusted_github_url("https://evil.example.com/github.com/x.exe"));
    }

    #[test]
    fn redirect_location_tag_parsing_works() {
        assert_eq!(
            parse_tag_from_redirect_location("https://github.com/epep32/ArusinIsland/releases/tag/v0.3.0"),
            Some("0.3.0".to_string())
        );
        assert_eq!(
            parse_tag_from_redirect_location("https://github.com/epep32/ArusinIsland/releases/tag/0.3.1?foo=1"),
            Some("0.3.1".to_string())
        );
        assert_eq!(parse_tag_from_redirect_location("https://github.com/epep32/ArusinIsland"), None);
    }

    #[test]
    fn clean_track_query_strips_nested_and_youtube_noise() {
        // Previously broke early on "(feat. ...)" and failed to strip "(Official Music Video)"!
        assert_eq!(
            clean_track_query("Tulus - Hati-Hati di Jalan (feat. Someone) (Official Music Video)"),
            "Tulus - Hati-Hati di Jalan"
        );
        assert_eq!(
            clean_track_query("YOASOBI - Idol | Official Lyric Video [4K]"),
            "YOASOBI - Idol"
        );
        assert_eq!(
            clean_track_query("Frank Ocean - Topic"),
            "Frank Ocean"
        );
        assert_eq!(
            clean_track_query("Nadhif Basalamah - penjaga hati [Lirik + Terjemahan]"),
            "Nadhif Basalamah - penjaga hati"
        );
    }

    #[test]
    fn lrclib_scorer_prefers_studio_duration_over_sped_up_or_mismatched() {
        let sample_lrc = "[00:10.00]Line one\n[00:20.00]Line two\n[00:30.00]Line three\n";
        let studio = score_lrclib_candidate(
            "Nights Frank Ocean Blonde",
            "Nights",
            "Frank Ocean",
            "Blonde",
            307.0,
            "Nights",
            "Frank Ocean",
            "Blonde",
            307.0,
            sample_lrc,
            0,
        )
        .expect("studio candidate valid");
        let sped_up = score_lrclib_candidate(
            "Nights Frank Ocean Blonde",
            "Nights",
            "Frank Ocean",
            "Blonde",
            307.0,
            "Nights (Sped Up)",
            "Frank Ocean",
            "TikTok",
            290.0,
            sample_lrc,
            0,
        )
        .expect("sped up candidate scored");
        let way_off = score_lrclib_candidate(
            "Nights Frank Ocean Blonde",
            "Nights",
            "Frank Ocean",
            "Blonde",
            307.0,
            "Nights",
            "Frank Ocean",
            "Short Edit",
            180.0,
            sample_lrc,
            0,
        );
        let exceeds_dur = score_lrclib_candidate(
            "Short Song Artist",
            "Short Song",
            "Artist",
            "",
            25.0,
            "Short Song",
            "Artist",
            "",
            25.0,
            "[00:10.00]A\n[00:20.00]B\n[00:45.00]Way past end\n",
            0,
        );
        assert!(studio < sped_up, "studio ({studio}) must beat sped_up ({sped_up})");
        assert!(way_off.is_none(), "candidate >25s off must be rejected");
        assert!(exceeds_dur.is_none(), "Fits() must reject lyrics past song duration");
    }

    #[test]
    fn cross_source_consensus_beats_shifted_lrclib_duplicates_and_dedups_clusters() {
        let lrc_mv_a = "\
[02:31.39] Tapi kau selalu di hatiku, wo-oh, wo-oh
[02:53.96] Bagaimana
[03:04.43] Oh-oh-oh
[03:09.50] Bagaimana kalau aku tidak baik-baik saja?
[03:53.41] ";
        let lrc_mv_b = "\
[02:31.29] Tapi kau selalu di hatiku, wo-oh, wo-oh
[02:53.86] Bagaimana
[03:04.33] Oh-oh-oh
[03:09.40] Bagaimana kalau aku tidak baik-baik saja?
[03:53.31] ";
        let lrc_studio_lrclib = "\
[02:19.41] Tapi kau selalu di hatiku, wo-wo
[02:39.66] Bagaimana?
[02:58.19] Bagaimana kalau aku tidak baik-baik saja?
[03:06.27] Terus mengingatmu, memikirkanmu, semua tentang dirimu
[03:37.96] ";
        let lrc_studio_netease = "\
[02:19.40] Tapi kau selalu di hatiku, wo-wo
[02:39.65] Bagaimana?
[02:58.18] Bagaimana kalau aku tidak baik-baik saja?
[03:06.26] Terus mengingatmu, memikirkanmu, semua tentang dirimu
[03:37.95] ";
        assert!(lyrics_timing_match(lrc_mv_a, lrc_mv_b));
        assert!(lyrics_timing_match(lrc_studio_lrclib, lrc_studio_netease));
        assert!(!lyrics_timing_match(lrc_mv_a, lrc_studio_netease));

        // Even when shifted LRCLIB gets a slightly better raw metadata score,
        // the studio pair agreed across LRCLIB + NetEase AND avoids the over-duration penalty.
        let s_mv = score_lrclib_candidate(
            "Bagaimana Kalau Aku Tidak Baik Baik Saja Judika",
            "Bagaimana Kalau Aku Tidak Baik Baik Saja",
            "Judika",
            "Bagaimana Kalau Aku Tidak Baik Baik Saja",
            231.8,
            "Bagaimana Kalau Aku Tidak Baik Baik Saja",
            "Judika",
            "Bagaimana Kalau Aku Tidak Baik Baik Saja",
            232.0,
            lrc_mv_a,
            0,
        )
        .unwrap();
        let s_studio_ne = score_lrclib_candidate(
            "Bagaimana Kalau Aku Tidak Baik Baik Saja Judika",
            "Bagaimana Kalau Aku Tidak Baik Baik Saja",
            "Judika",
            "Bagaimana Kalau Aku Tidak Baik Baik Saja",
            231.8,
            "Bagaimana Kalau Aku Tidak Baik Baik Saja",
            "Judika",
            "Bagaimana Kalau Aku Tidak Baik Baik Saja",
            231.8,
            lrc_studio_netease,
            0,
        )
        .unwrap();
        assert!(s_studio_ne < s_mv, "over-duration trailing timestamp must penalize shifted MV upload");

        let mut cands = vec![
            LyricCandidate { source: "LRCLIB".into(), track_name: "Judika".into(), artist_name: "Judika".into(), album_name: "".into(), duration: 232.0, lrc: lrc_mv_a.into(), score: s_mv },
            LyricCandidate { source: "LRCLIB".into(), track_name: "Judika".into(), artist_name: "Judika".into(), album_name: "".into(), duration: 232.0, lrc: lrc_mv_b.into(), score: s_mv + 0.1 },
            LyricCandidate { source: "LRCLIB".into(), track_name: "Judika".into(), artist_name: "Judika Entertainment".into(), album_name: "".into(), duration: 233.0, lrc: lrc_studio_lrclib.into(), score: s_mv + 3.0 },
            LyricCandidate { source: "NetEase".into(), track_name: "Judika".into(), artist_name: "Judika".into(), album_name: "".into(), duration: 231.8, lrc: lrc_studio_netease.into(), score: s_studio_ne + 0.5 },
        ];
        let ranked = apply_cross_source_consensus_and_dedup(&mut cands);
        assert_eq!(ranked.len(), 2, "near-identical MV and studio pairs must collapse into 2 distinct timing clusters");
        assert!(ranked[0].lrc.contains("02:58.1"), "studio consensus candidate must rank #1");
    }

    #[test]
    fn lastwave_word_json_becomes_enhanced_lrc_with_word_timing() {
        let val = serde_json::json!({
            "title": "Cincin", "artist": "Hindia", "syncType": "word",
            "lines": [
                {"start": 27453, "end": 29021, "text": "Kau bermasalah jiwa",
                 "words": [{"text": "Kau ", "start": 27453}, {"text": "bermasalah ", "start": 27657}, {"text": "jiwa", "start": 28432}]},
                {"start": 29021, "end": 30517, "text": "Aku pun rada gila",
                 "words": [{"text": "Aku ", "start": 29021}, {"text": "pun ", "start": 29400}, {"text": "rada ", "start": 29600}, {"text": "gila", "start": 29948}]},
                {"start": 30517, "end": 33533, "text": "Jodoh akal-akalan neraka",
                 "words": [{"text": "Jodoh ", "start": 30517}, {"text": "akal-akalan ", "start": 30950}, {"text": "neraka", "start": 32000}]}
            ]
        });
        let lrc = lastwave_json_to_enhanced_lrc(&val).expect("word json converts");
        let parsed = crate::state::parse_lyrics(&lrc);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].text, "Kau bermasalah jiwa");
        assert_eq!(parsed[0].words.len(), 3);
        assert!((parsed[0].words[1].seconds - 27.657).abs() < 0.001);
        // syncType line ditolak: bukan wbw, fallback biasa yang jalan.
        let line_only = serde_json::json!({"syncType": "line", "lines": []});
        assert!(lastwave_json_to_enhanced_lrc(&line_only).is_none());
    }

    #[test]
    fn netease_yrc_becomes_enhanced_lrc_with_word_timing() {
        let yrc = "{\"t\":0,\"c\":[{\"tx\":\"credit\"}]}\n[27453,1568](27453,204,0)Kau (27657,775,0)bermasalah (28432,589,0)jiwa\n[29021,1496](29021,378,0)Aku (29400,200,0)pun (29600,348,0)rada (29948,569,0)gila\n[30517,3016](30517,433,0)Jodoh (30950,1050,0)akal-akalan (32000,1533,0)neraka\n";
        let lrc = yrc_to_enhanced_lrc(yrc).expect("yrc converts");
        let parsed = crate::state::parse_lyrics(&lrc);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[1].words.len(), 4);
        assert!((parsed[1].words[3].seconds - 29.948).abs() < 0.001);
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires internet access to clashgram.org"]
    fn live_lastwave_word_by_word_for_indonesian_track() {
        let c = fetch_lastwave_candidate("Cincin Hindia", "Cincin", "Hindia", "", 266.0)
            .expect("Lastwave should return word lyrics for Cincin - Hindia");
        assert!(candidate_has_word_timing(&c));
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires internet access to lrclib.net"]
    fn live_lrclib_auto_lyrics_fetches_synced_lrc() {
        let cands = fetch_auto_lyrics_candidates("Nights", "Frank Ocean", "Blonde", 307.0);
        assert!(!cands.is_empty(), "LRCLIB should return synced candidates for Nights - Frank Ocean");
        let parsed = crate::state::parse_lrc(&cands[0].lrc);
        assert!(parsed.len() >= 10, "expected >= 10 synced lines, got {}", parsed.len());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires internet access to lrclib.net, NetEase, and translate.googleapis.com"]
    fn live_lyrics_multi_track_and_translation_cache() {
        // Test real YouTube-style noisy title + Indonesian/English/Mandarin tracks
        let cands_yt = fetch_auto_lyrics_candidates(
            "Nadhif Basalamah - penjaga hati (Official Music Video)",
            "Nadhif Basalamah - Topic",
            "",
            260.0,
        );
        assert!(!cands_yt.is_empty(), "should match noisy YouTube Indonesian title");

        let cands_en = fetch_auto_lyrics_candidates("Blinding Lights", "The Weeknd", "After Hours", 200.0);
        assert!(!cands_en.is_empty(), "should match Blinding Lights");

        let cands_hk = fetch_auto_lyrics_candidates(
            "Hong Kong (feat. 王菲季候風)",
            "The Weeknd",
            "Hong Kong (feat. 王菲季候風)",
            217.0,
        );
        assert!(!cands_hk.is_empty(), "should match Hong Kong with album_name + NetEase/LRCLIB");

        let sample_lines = vec![
            "Round your city, round the clock".to_string(),
            "Everybody needs you".to_string(),
            "♪".to_string(),
        ];
        let tmp = std::env::temp_dir().join(format!("arusin_tr_test_{}", uuid::Uuid::new_v4().simple()));
        let tr1 = translate_lrc_lines(&sample_lines, "id", Some(&tmp), "live_test_nights");
        assert_eq!(tr1.len(), sample_lines.len());
        assert!(!tr1[0].is_empty(), "expected Indonesian translation for line 0");
        assert!(!tr1[1].is_empty(), "expected Indonesian translation for line 1");
        assert!(tr1[2].is_empty(), "instrumental line must stay empty");

        // Second call must hit disk cache immediately
        let t0 = std::time::Instant::now();
        let tr2 = translate_lrc_lines(&sample_lines, "id", Some(&tmp), "live_test_nights");
        assert_eq!(tr1, tr2);
        assert!(t0.elapsed().as_millis() < 50, "cached translation should load instantaneously");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires internet access to GitHub Releases"]
    fn live_update_check_endpoint_works() {
        let res = check_latest_release(DEFAULT_UPDATE_REPO).expect("update check should succeed");
        assert!(parse_semver(&res.latest_version).is_some(), "latest version must be valid semver: {}", res.latest_version);
        assert!(res.release_url.starts_with("https://"), "release_url must be HTTPS");
    }
}
