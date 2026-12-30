//! Filmden kare: Windows'un kendi çözücüleriyle istenen anın resmini verir.
//! Her okuyucu tek iş parçacığında kalır.
use fast_image_resize::{images::Image, images::ImageRef, FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use image::{imageops, RgbImage};
use std::{path::Path, ptr::null_mut};
use windows::{
    core::{Result, GUID, HSTRING},
    Win32::{Media::MediaFoundation::*, System::Com::*},
};

pub const UZANTILAR: &[&str] = &["mp4", "mov", "mkv", "avi", "wmv", "webm", "m4v", "mpg", "mpeg", "ts", "m2ts", "3gp", "flv"];
pub const SUZGEC: &str = "*.mp4;*.mov;*.mkv;*.avi;*.wmv;*.webm;*.m4v;*.mpg;*.mpeg;*.ts;*.m2ts;*.3gp;*.flv";

const SES: u32 = 0xFFFF_FFFD;
const GORUNTU: u32 = 0xFFFF_FFFC;
const DOSYA: u32 = 0xFFFF_FFFF;
const YON: GUID = GUID::from_u128(0xc380465d_2271_428c_9b83_ecea3b4a85c1);

#[derive(Clone, Copy, Debug, Default)]
pub struct Kunye {
    pub sure: f64,
    /// Ekranda göründüğü boy (dönük çekim ve piksel oranı hesaba katılmış).
    pub en: u32,
    pub boy: u32,
    pub fps: f64,
    pub ses: bool,
}

/// Bu iş parçacığını film okumaya hazırlar.
pub fn hazirla() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = MFStartup(MF_VERSION, MFSTARTUP_LITE);
    }
}

/// Resmin bir parçasını istenen boya getirir. `alan`: x, y, en, boy (piksel).
pub fn boyla(v: &[u8], en: u32, boy: u32, alan: [f64; 4], cik: [u32; 2]) -> Option<RgbImage> {
    if alan == [0.0, 0.0, en as f64, boy as f64] && cik == [en, boy] {
        return RgbImage::from_raw(en, boy, v.to_vec());
    }
    let k = ImageRef::new(en, boy, v, PixelType::U8x3).ok()?;
    let mut h = Image::new(cik[0].max(1), cik[1].max(1), PixelType::U8x3);
    let s = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::CatmullRom)).crop(alan[0], alan[1], alan[2], alan[3]);
    Resizer::new().resize(&k, &mut h, &s).ok()?;
    RgbImage::from_raw(cik[0].max(1), cik[1].max(1), h.into_vec())
}

struct Duzen {
    adim: usize,
    satir: usize,
    x: usize,
    y: usize,
    en: usize,
    boy: usize,
    don: u32,
    ters: bool,
    hd: bool,
    par: f64,
}
pub struct KareOkur {
    r: IMFSourceReader,
    rgb: bool,
    d: Duzen,
    pub bilgi: Kunye,
    simdi: Option<(f64, IMFMediaBuffer)>,
    sonra: Option<(f64, IMFMediaBuffer)>,
    bitti: bool,
    ara: Vec<u8>,
}
impl KareOkur {
    pub fn ac(yol: &Path) -> Option<Self> {
        hazirla();
        [false, true].into_iter().find_map(|rgb| {
            let mut o = Self::dene(yol, rgb).ok()?;
            // Açılıp da tek kare vermeyen dosya açılmamış sayılır.
            (o.kare(0.0) && o.resim([0.0, 0.0, 1.0, 1.0], [8, 8]).is_some()).then_some(o)
        })
    }
    fn dene(yol: &Path, rgb: bool) -> Result<Self> {
        unsafe {
            let mut a = None;
            MFCreateAttributes(&mut a, 1)?;
            let a = a.unwrap();
            if rgb {
                a.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
            }
            let r = MFCreateSourceReaderFromURL(&HSTRING::from(yol), &a)?;
            r.SetStreamSelection(0xFFFF_FFFE, false)?;
            r.SetStreamSelection(GORUNTU, true)?;
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            t.SetGUID(&MF_MT_SUBTYPE, if rgb { &MFVideoFormat_RGB32 } else { &MFVideoFormat_NV12 })?;
            r.SetCurrentMediaType(GORUNTU, None, &t)?;
            let d = duzen(&r, rgb)?;
            let sure = r.GetPresentationAttribute(DOSYA, &MF_PD_DURATION).ok().and_then(|v| u64::try_from(&v).ok()).map_or(0.0, |v| v as f64 / 1e7);
            let f = r.GetCurrentMediaType(GORUNTU)?.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(30 << 32 | 1);
            let fps = ((f >> 32) as f64 / (f as u32).max(1) as f64).clamp(1.0, 240.0);
            let en = (d.en as f64 * d.par).round().max(1.0) as u32;
            let (en, boy) = if d.don % 2 == 1 { (d.boy as u32, en) } else { (en, d.boy as u32) };
            let ses = r.GetNativeMediaType(SES, 0).is_ok();
            Ok(Self { r, rgb, d, bilgi: Kunye { sure, en, boy, fps, ses }, simdi: None, sonra: None, bitti: false, ara: vec![] })
        }
    }
    fn git(&mut self, t: f64) {
        (self.simdi, self.sonra, self.bitti) = (None, None, false);
        let _ = unsafe { self.r.SetCurrentPosition(&GUID::zeroed(), &((t.max(0.0) * 1e7) as i64).into()) };
    }
    fn oku(&mut self) -> Option<(f64, IMFMediaBuffer)> {
        loop {
            let (mut bayrak, mut t, mut s) = (0u32, 0i64, None);
            unsafe { self.r.ReadSample(GORUNTU, 0, None, Some(&mut bayrak), Some(&mut t), Some(&mut s)).ok()? };
            if bayrak & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                self.d = duzen(&self.r, self.rgb).ok()?;
            }
            if let Some(s) = s {
                return Some((t as f64 / 1e7, unsafe { s.ConvertToContiguousBuffer().ok()? }));
            }
            if bayrak & (MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0) as u32 != 0 {
                return None;
            }
        }
    }
    /// `t` anında ekranda duran kareye gelir.
    pub fn kare(&mut self, t: f64) -> bool {
        self.kare_en_cok(t, usize::MAX)
    }
    /// Aynısı, ama en çok `n` kare çözer: küçük resimlerde yakın kare yeter.
    pub fn kare_en_cok(&mut self, t: f64, n: usize) -> bool {
        let atla = match &self.simdi {
            None => t > 0.5 || self.bitti,
            Some(s) => t < s.0 - 0.001 && s.0 > 0.0 || t > s.0 + 2.0 && !self.bitti,
        };
        if atla {
            self.git(t);
        }
        self.ilerle(t, n);
        if self.simdi.is_none() && t > 0.0 {
            // Filmin sonu künyede yazandan önce geldiyse son kare kullanılır.
            self.git(t - 1.5);
            self.ilerle(t, n);
        }
        self.simdi.is_some()
    }
    fn ilerle(&mut self, t: f64, n: usize) {
        for _ in 0..n {
            if self.sonra.is_none() && !self.bitti {
                self.sonra = self.oku();
                self.bitti = self.sonra.is_none();
            }
            match &self.sonra {
                Some(s) if s.0 <= t + 0.002 || self.simdi.is_none() => self.simdi = self.sonra.take(),
                _ => break,
            }
        }
    }
    /// Eldeki karenin zamanı.
    pub fn zaman(&self) -> f64 {
        self.simdi.as_ref().map_or(-1.0, |s| s.0)
    }
    /// Eldeki kareden `kirp` (0..1, sol üst sağ alt) parçasını istenen boyda verir.
    pub fn resim(&mut self, kirp: [f32; 4], cik: [u32; 2]) -> Option<RgbImage> {
        let b = &self.simdi.as_ref()?.1;
        let k = kirp.map(|x| x.clamp(0.0, 1.0) as f64);
        let k = match self.d.don {
            1 => [k[1], 1.0 - k[2], k[3], 1.0 - k[0]],
            2 => [1.0 - k[2], 1.0 - k[3], 1.0 - k[0], 1.0 - k[1]],
            3 => [1.0 - k[3], k[0], 1.0 - k[1], k[2]],
            _ => k,
        };
        let mut ara = std::mem::take(&mut self.ara);
        let oldu = unsafe {
            let (mut p, mut n) = (null_mut(), 0);
            b.Lock(&mut p, None, Some(&mut n)).ok()?;
            let c = !p.is_null() && rgb_yap(&self.d, self.rgb, std::slice::from_raw_parts(p, n as usize), &mut ara);
            let _ = b.Unlock();
            c
        };
        let (en, boy) = (self.d.en as f64, self.d.boy as f64);
        let s = if self.d.don % 2 == 1 { [cik[1], cik[0]] } else { cik };
        let r = if oldu { boyla(&ara, self.d.en as u32, self.d.boy as u32, [k[0] * en, k[1] * boy, (k[2] - k[0]) * en, (k[3] - k[1]) * boy], s) } else { None };
        self.ara = ara;
        let r = r?;
        Some(match self.d.don {
            1 => imageops::rotate90(&r),
            2 => imageops::rotate180(&r),
            3 => imageops::rotate270(&r),
            _ => r,
        })
    }
}

fn duzen(r: &IMFSourceReader, rgb: bool) -> Result<Duzen> {
    unsafe {
        let t = r.GetCurrentMediaType(GORUNTU)?;
        let b = t.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (en, satir) = ((b >> 32) as usize, b as u32 as usize);
        let (mut x, mut y, mut gen, mut boy) = (0, 0, en, satir);
        let mut a = [0u8; 16];
        if !rgb && t.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut a, None).is_ok() {
            let s = |i: usize| i16::from_le_bytes([a[i], a[i + 1]]).max(0) as usize;
            let g = |i: usize| i32::from_le_bytes([a[i], a[i + 1], a[i + 2], a[i + 3]]).max(0) as usize;
            if g(8) > 0 && s(2) + g(8) <= en && g(12) > 0 && s(6) + g(12) <= satir {
                (x, y, gen, boy) = (s(2), s(6), g(8), g(12));
            }
        }
        let don = r.GetNativeMediaType(GORUNTU, 0).and_then(|n| n.GetUINT32(&YON)).unwrap_or(0) / 90 % 4;
        let p = t.GetUINT64(&MF_MT_PIXEL_ASPECT_RATIO).unwrap_or(1 << 32 | 1);
        let par = ((p >> 32) as f64 / (p as u32).max(1) as f64).clamp(0.2, 5.0);
        let adim = t.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(0, |a| a as i32);
        let ters = rgb && adim < 0;
        let adim = if adim == 0 { en * if rgb { 4 } else { 1 } } else { adim.unsigned_abs() as usize };
        Ok(Duzen { adim, satir, x, y, en: gen, boy, don, ters, hd: boy >= 720, par })
    }
}
fn rgb_yap(d: &Duzen, rgb: bool, v: &[u8], c: &mut Vec<u8>) -> bool {
    let gerek = if rgb { d.adim * d.satir } else { d.adim * d.satir * 3 / 2 };
    if v.len() < gerek || d.en == 0 || d.boy == 0 {
        return false;
    }
    c.resize(d.en * d.boy * 3, 0);
    let (kr, kgu, kgv, kb) = if d.hd { (459, 55, 136, 541) } else { (409, 100, 208, 516) };
    for (j, s) in c.chunks_exact_mut(d.en * 3).enumerate() {
        let y = j + d.y;
        if rgb {
            let y = if d.ters { d.satir - 1 - y } else { y };
            let q = &v[y * d.adim + d.x * 4..][..d.en * 4];
            for (o, q) in s.chunks_exact_mut(3).zip(q.chunks_exact(4)) {
                (o[0], o[1], o[2]) = (q[2], q[1], q[0]);
            }
            continue;
        }
        let ys = &v[y * d.adim + d.x..][..d.en];
        let uv = &v[d.adim * d.satir + y / 2 * d.adim..];
        for (i, (o, &p)) in s.chunks_exact_mut(3).zip(ys).enumerate() {
            let q = (i + d.x) & !1;
            let p = (p as i32 - 16) * 298 + 128;
            let (u, w) = (uv[q] as i32 - 128, uv[q + 1] as i32 - 128);
            o[0] = ((p + kr * w) >> 8).clamp(0, 255) as u8;
            o[1] = ((p - kgu * u - kgv * w) >> 8).clamp(0, 255) as u8;
            o[2] = ((p + kb * u) >> 8).clamp(0, 255) as u8;
        }
    }
    true
}