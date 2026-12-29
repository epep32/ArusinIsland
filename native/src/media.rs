// Baca media yang sedang main lewat SMTC Windows, sama seperti versi
// Tauri tapi tanpa perantara webview. Kode ditulis sendiri.
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Default)]
pub struct Media {
    pub judul: String,
    pub artis: String,
    pub album: String,
    pub posisi: f64,
    pub durasi: f64,
    pub main: bool,
    pub ada: bool,
    pub diperbarui: Option<Instant>,
    /// Cover album asli 68x68 BGRA (18 KB), dibaca sekali saat lagu ganti.
    pub cover: Option<Arc<Vec<u8>>>,
}

impl Media {
    pub fn posisi_sekarang(&self) -> f64 {
        let mut p = self.posisi;
        if self.main {
            if let Some(t) = self.diperbarui {
                p += t.elapsed().as_secs_f64();
            }
        }
        if self.durasi > 0.0 {
            p = p.min(self.durasi);
        }
        p.max(0.0)
    }
    pub fn kunci(&self) -> String {
        format!("{}|{}|{}", self.judul, self.artis, self.album)
    }
}

fn sesi() -> Option<windows::Media::Control::GlobalSystemMediaTransportControlsSession> {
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

fn baca() -> Option<Media> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus;
    let sesi = sesi()?;
    let props = sesi.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let info = sesi.GetPlaybackInfo().ok()?;
    let main = info.PlaybackStatus().ok()?
        == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let (mut posisi, mut durasi) = (0.0, 0.0);
    if let Ok(timeline) = sesi.GetTimelineProperties() {
        let mulai = timeline.StartTime().map(|t| t.Duration).unwrap_or(0);
        let akhir = timeline.EndTime().map(|t| t.Duration).unwrap_or(0);
        let mut pos = timeline.Position().map(|t| t.Duration).unwrap_or(0);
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
    Some(Media {
        judul: props.Title().map(|v| v.to_string_lossy()).unwrap_or_default(),
        artis: props.Artist().map(|v| v.to_string_lossy()).unwrap_or_default(),
        album: props
            .AlbumTitle()
            .map(|v| v.to_string_lossy())
            .unwrap_or_default(),
        posisi,
        durasi,
        main,
        ada: true,
        diperbarui: Some(Instant::now()),
        cover: None,
    })
}


/// Cover album asli dari thumbnail SMTC, didecode WIC bawaan Windows
/// jadi 68x68 BGRA. Tanpa crate gambar, RAM kecil.
fn baca_cover() -> Option<Arc<Vec<u8>>> {
    use windows::Storage::Streams::{Buffer, InputStreamOptions};
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory,
        WICBitmapInterpolationModeFant, WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    let sesi = sesi()?;
    let props = sesi.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?;
    let ukuran = stream.Size().ok()?;
    if ukuran == 0 || ukuran > 600_000 {
        return None;
    }
    let buffer = Buffer::Create(ukuran as u32).ok()?;
    let terisi = stream
        .ReadAsync(&buffer, ukuran as u32, InputStreamOptions::None)
        .ok()?
        .get()
        .ok()?;
    let panjang = terisi.Length().ok()? as usize;
    if panjang == 0 {
        return None;
    }
    // Salin byte dari buffer WinRT lewat IBufferByteAccess.
    let byte_akses: windows::Win32::System::WinRT::IBufferByteAccess =
        windows::core::Interface::cast(&terisi).ok()?;
    let bytes = unsafe {
        let ptr = byte_akses.Buffer().ok()?;
        std::slice::from_raw_parts(ptr, panjang).to_vec()
    };
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_ALL).ok()?;
        let wic_stream = factory.CreateStream().ok()?;
        wic_stream.InitializeFromMemory(&bytes).ok()?;
        let decoder = factory
            .CreateDecoderFromStream(
                &wic_stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&frame, 68, 68, WICBitmapInterpolationModeFant)
            .ok()?;
        let converter = factory.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppBGRA,
                windows::Win32::Graphics::Imaging::WICBitmapDitherTypeNone,
                None,
                0.0,
                windows::Win32::Graphics::Imaging::WICBitmapPaletteTypeCustom,
            )
            .ok()?;
        let mut piksel = vec![0u8; 68 * 68 * 4];
        converter.CopyPixels(std::ptr::null(), 68 * 4, &mut piksel).ok()?;
        Some(Arc::new(piksel))
    }
}

/// Thread poll media 1 detik. `on_ganti_lagu` dipanggil saat kunci lagu berubah.
pub fn mulai_poll(
    media: Arc<Mutex<Media>>,
    mut on_ganti_lagu: impl FnMut(&Media) + Send + 'static,
) {
    std::thread::spawn(move || {
        let mut kunci_terakhir = String::new();
        loop {
            match baca() {
                Some(mut m) => {
                    let kunci = m.kunci();
                    let ganti = kunci != kunci_terakhir && !m.judul.is_empty();
                    if ganti {
                        kunci_terakhir = kunci;
                        on_ganti_lagu(&m);
                    }
                    if let Ok(mut slot) = media.lock() {
                        if !ganti {
                            m.cover = slot.cover.clone();
                        }
                        *slot = m;
                    }
                    if ganti {
                        // Cover dibaca sesudah slot terisi, biar poll
                        // berikutnya tidak menimpa dengan None.
                        let cover = baca_cover();
                        if let Ok(mut slot) = media.lock() {
                            if slot.kunci() == kunci_terakhir {
                                slot.cover = cover;
                            }
                        }
                    }
                }
                None => {
                    if let Ok(mut slot) = media.lock() {
                        slot.ada = false;
                        slot.main = false;
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(1000));
        }
    });
}

pub fn kontrol(aksi: &'static str) {
    std::thread::spawn(move || {
        let Some(sesi) = sesi() else { return };
        let _ = match aksi {
            "toggle" => sesi.TryTogglePlayPauseAsync().and_then(|op| op.get()),
            "next" => sesi.TrySkipNextAsync().and_then(|op| op.get()),
            "prev" => sesi.TrySkipPreviousAsync().and_then(|op| op.get()),
            _ => return,
        };
    });
}

pub fn seek(detik: f64) {
    std::thread::spawn(move || {
        let Some(sesi) = sesi() else { return };
        let mulai = sesi
            .GetTimelineProperties()
            .ok()
            .and_then(|t| t.StartTime().ok())
            .map(|t| t.Duration)
            .unwrap_or(0);
        // windows crate 0.58: argumennya i64 ticks 100ns.
        let target: i64 = mulai + (detik * 10_000_000.0) as i64;
        let _ = sesi
            .TryChangePlaybackPositionAsync(target)
            .and_then(|op| op.get());
    });
}

pub fn baterai() -> Option<(u8, bool)> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status).ok()? };
    if status.BatteryLifePercent > 100 || status.BatteryFlag == 128 {
        return None;
    }
    Some((status.BatteryLifePercent, status.ACLineStatus == 1))
}
