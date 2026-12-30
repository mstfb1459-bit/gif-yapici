//! Ekran kaydı: yer seçilir, 3'ten geriye sayılır, "Bitir"e kadar kaydedilir.
use crate::{kaynak::Kasa, yazi};
use corseus_ortak::{cam::*, depo::Pay, dil::iki, film::boyla, win};
use std::{
    ptr::null_mut,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        mpsc::{sync_channel, TrySendError},
        Arc,
    },
    time::{Duration, Instant},
};
use tiny_skia::Pixmap;
use windows_sys::Win32::{Graphics::Gdi::*, UI::Input::KeyboardAndMouse::*, UI::WindowsAndMessaging::*};

pub const EN_UZUN: f64 = 60.0;
const FPS: f64 = 20.0;
const EN_COK_BAYT: usize = 400 << 20;
/// Bundan geniş kayıt GIF için gereksiz büyük olur, alırken küçültülür.
const EN_GENIS: u32 = 1440;

const SARI: u32 = 0xFFD23F;
const KOYU: u32 = 0x1D1430;
const KIRMIZI: u32 = 0xFF4D5E;

pub struct Ayar {
    pub fare: bool,
    pub son_yer: Option<Alan>,
    /// Kayıt sürerken gizlenecek ana pencere.
    pub pencere: isize,
}
pub enum Sonuc {
    Vazgecti,
    Tamam(Kasa, Alan),
    Olmadi,
}

pub fn calis(a: Ayar, pay: &Pay) -> Sonuc {
    let s = yurut(&a, pay);
    win::one_getir(a.pencere);
    s
}
fn yurut(a: &Ayar, pay: &Pay) -> Sonuc {
    let Some(yer) = sec(a, pay) else { return Sonuc::Vazgecti };
    if !say(yer, pay) {
        return Sonuc::Vazgecti;
    }
    kaydet(a, yer, pay).map_or(Sonuc::Olmadi, |k| Sonuc::Tamam(k, yer))
}

fn olcek(yer: Alan) -> f32 {
    let e = ekran((yer[0] + yer[2]) / 2, (yer[1] + yer[3]) / 2);
    ((e[3] - e[1]) as f32 / 900.0).clamp(1.0, 2.5)
}
fn rgba(c: u32, a: u8) -> tiny_skia::Paint<'static> {
    tiny_skia::Paint { shader: tiny_skia::Shader::SolidColor(tiny_skia::Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, a)), anti_alias: true, ..Default::default() }
}
fn hap(pm: &mut Pixmap, k: [f32; 4], r: f32, c: u32, a: u8) {
    let mut b = tiny_skia::PathBuilder::new();
    let (x0, y0, x1, y1) = (k[0], k[1], k[2], k[3]);
    let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
    let q = r * 0.4477;
    b.move_to(x0 + r, y0);
    b.line_to(x1 - r, y0);
    b.cubic_to(x1 - q, y0, x1, y0 + q, x1, y0 + r);
    b.line_to(x1, y1 - r);
    b.cubic_to(x1, y1 - q, x1 - q, y1, x1 - r, y1);
    b.line_to(x0 + r, y1);
    b.cubic_to(x0 + q, y1, x0, y1 - q, x0, y1 - r);
    b.line_to(x0, y0 + r);
    b.cubic_to(x0, y0 + q, x0 + q, y0, x0 + r, y0);
    b.close();
    if let Some(p) = b.finish() {
        pm.fill_path(&p, &rgba(c, a), tiny_skia::FillRule::Winding, Default::default(), None);
    }
}
/// Koyu zeminli yazı etiketi.
fn etiket(metin: &str, o: f32, renk: u32) -> Option<Pixmap> {
    let px = 15.0 * o;
    let en = yazi::eni(metin, px) + 30.0 * o;
    let boy = 34.0 * o;
    let mut pm = Pixmap::new(en.ceil() as u32, boy.ceil() as u32)?;
    hap(&mut pm, [0.0, 0.0, en, boy], 9.0 * o, KOYU, 240);
    yazi::satir(&mut pm, [0.0, 0.0, en, boy], metin, px, renk);
    Some(pm)
}

/// Ekranda bir yer çizdirir. Düz tıklama bütün ekranı seçer.
fn sec(a: &Ayar, pay: &Pay) -> Option<Alan> {
    let hepsi = butun_ekranlar();
    let (ox, oy) = (hepsi[0], hepsi[1]);
    let mut c = Cam::yeni(hepsi, Tavir::Odakli, Imlec::Arti)?;
    let tam = [0, 0, c.en, c.boy];
    const LOS: [u8; 4] = [22, 10, 14, 130];
    let (fx, fy) = fare();
    let e = ekran(fx, fy);
    let o = olcek(e);
    let son = a.son_yer.filter(|s| kesisim(*s, hepsi) == *s && s[2] - s[0] >= 32 && s[3] - s[1] >= 32);
    let ciz = |c: &mut Cam, kir: Alan, s: Option<Alan>, ipucu: bool| {
        c.doldur(kir, LOS);
        if let Some(s) = s {
            c.doldur(sisir(s, 2), [0x3F, 0xD2, 0xFF, 255]);
            // Tamamen saydam yer tıklamayı arkaya geçirir, o yüzden 1.
            c.doldur(s, [0, 0, 0, 1]);
            if let Some(p) = etiket(&format!("{} × {}", s[2] - s[0], s[3] - s[1]), o, SARI) {
                let y = if s[3] + 8 + p.height() as i32 > c.boy { s[3] - p.height() as i32 - 8 } else { s[3] + 8 };
                c.bas(s[0], y, p.width(), p.data());
            }
        }
        if ipucu {
            let m = [Some(iki("Kaydedilecek yeri fareyle çiz", "Draw the area to record")), Some(iki("Tek tık: bütün ekran", "Click: whole screen")), son.map(|_| iki("Enter: son seçtiğin yer", "Enter: last area")), Some(iki("Esc: vazgeç", "Esc: cancel"))];
            let mut y = (e[1] - oy) + (40.0 * o) as i32;
            for (i, m) in m.into_iter().flatten().enumerate() {
                if let Some(p) = etiket(m, if i == 0 { o * 1.35 } else { o }, if i == 0 { SARI } else { 0xFFFFFF }) {
                    c.bas((e[0] + e[2]) / 2 - ox - p.width() as i32 / 2, y, p.width(), p.data());
                    y += p.height() as i32 + (8.0 * o) as i32;
                }
            }
        }
        c.goster(Some(kir));
    };
    ciz(&mut c, tam, None, true);
    c.one();
    win::gizle(a.pencere);
    let (mut bas, mut eski): (Option<(i32, i32)>, Option<Alan>) = (None, None);
    let pay_ver = |s: Alan| [s[0] - 4, s[1] - 60, s[2] + 160, s[3] + (60.0 * o) as i32 + 10];
    loop {
        if pay.durdu() {
            return None;
        }
        // Birikmiş fare hareketlerinden yalnız sonuncusu çizilir.
        let mut yeni = None;
        for k in olaylar(100) {
            match k.mesaj {
                WM_KEYDOWN if k.tus == VK_ESCAPE as usize => return None,
                WM_KEYDOWN if k.tus == VK_RETURN as usize && son.is_some() => return son,
                WM_RBUTTONDOWN => return None,
                WM_LBUTTONDOWN => {
                    bas = Some((k.x, k.y));
                    c.fareyi_tut(true);
                }
                WM_MOUSEMOVE => {
                    if let Some(b) = bas {
                        yeni = Some([b.0.min(k.x), b.1.min(k.y), b.0.max(k.x), b.1.max(k.y)]);
                    }
                }
                WM_LBUTTONUP => {
                    let Some(b) = bas.take() else { continue };
                    c.fareyi_tut(false);
                    let s = [b.0.min(k.x), b.1.min(k.y), b.0.max(k.x), b.1.max(k.y)];
                    let s = kesisim(s, tam);
                    let (en, boy) = (s[2] - s[0], s[3] - s[1]);
                    if en < 6 && boy < 6 {
                        return Some(ekran(k.x + ox, k.y + oy));
                    }
                    if en >= 32 && boy >= 32 {
                        return Some([s[0] + ox, s[1] + oy, s[2] + ox, s[3] + oy]);
                    }
                    // Çok küçük: baştan çizsin.
                    ciz(&mut c, tam, None, true);
                    (yeni, eski) = (None, None);
                }
                _ => {}
            }
        }
        if let Some(s) = yeni.map(|s| kesisim(s, tam)).filter(|s| s[2] - s[0] > 5 || s[3] - s[1] > 5) {
            let kir = eski.map_or(tam, |e| birlesik(pay_ver(e), pay_ver(s)));
            ciz(&mut c, kir, Some(s), false);
            eski = Some(s);
        }
    }
}

/// Kaydedilecek yerin çevresindeki çerçeve; tıklamalar altından geçer.
fn cerceve(yer: Alan, renk: [u8; 4]) -> Option<Cam> {
    let d = sisir(yer, 3);
    let mut c = Cam::yeni(d, Tavir::Gecirgen, Imlec::Ok)?;
    let tam = [0, 0, c.en, c.boy];
    c.doldur(tam, renk);
    c.doldur(sisir(tam, -3), [0; 4]);
    gizle(&mut c);
    c.goster(None);
    Some(c)
}
/// Kendi pencerelerimiz kayda girmez. Tanıtım resmi çekerken `GIF_DENEME` ile kapatılır.
fn gizle(c: &mut Cam) {
    c.kayitta_gizle(std::env::var_os("GIF_DENEME").is_none());
}
fn say(yer: Alan, pay: &Pay) -> bool {
    let _c = cerceve(yer, [0x3F, 0xD2, 0xFF, 255]);
    let o = olcek(yer);
    let b = (110.0 * o) as i32;
    let (mx, my) = ((yer[0] + yer[2]) / 2, (yer[1] + yer[3]) / 2);
    let Some(mut c) = Cam::yeni([mx - b / 2, my - b / 2, mx - b / 2 + b, my - b / 2 + b], Tavir::Tiklanir, Imlec::Ok) else { return true };
    for n in (1..=3).rev() {
        let Some(mut pm) = Pixmap::new(b as u32, b as u32) else { return true };
        let bf = b as f32;
        hap(&mut pm, [0.0, 0.0, bf, bf], bf, KOYU, 235);
        yazi::satir(&mut pm, [0.0, 0.0, bf, bf], &n.to_string(), 62.0 * o, SARI);
        c.dilim().fill(0);
        c.bas(0, 0, b as u32, pm.data());
        c.goster(None);
        let z = Instant::now();
        while z.elapsed() < Duration::from_millis(800) {
            for k in olaylar(40) {
                // Sayaca tıklamak vazgeçirir.
                if k.mesaj == WM_LBUTTONDOWN || k.mesaj == WM_RBUTTONDOWN {
                    return false;
                }
            }
            if pay.durdu() {
                return false;
            }
        }
    }
    true
}

/// Ekranın bir parçasını kendi belleğimize alır.
struct Tarayici {
    ekran: HDC,
    dc: HDC,
    bmp: HBITMAP,
    eski: HGDIOBJ,
    bit: *mut u8,
    yer: Alan,
}
impl Tarayici {
    fn yeni(yer: Alan) -> Option<Self> {
        unsafe {
            let ekran = GetDC(null_mut());
            let dc = CreateCompatibleDC(ekran);
            let mut b: BITMAPINFO = std::mem::zeroed();
            b.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: yer[2] - yer[0], biHeight: yer[1] - yer[3], biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let mut bit = null_mut();
            let bmp = CreateDIBSection(dc, &b, DIB_RGB_COLORS, &mut bit, null_mut(), 0);
            if bmp.is_null() {
                DeleteDC(dc);
                ReleaseDC(null_mut(), ekran);
                return None;
            }
            let eski = SelectObject(dc, bmp);
            Some(Self { ekran, dc, bmp, eski, bit: bit.cast(), yer })
        }
    }
    fn al(&mut self, fare: bool) -> Option<Vec<u8>> {
        unsafe {
            let (en, boy) = (self.yer[2] - self.yer[0], self.yer[3] - self.yer[1]);
            if BitBlt(self.dc, 0, 0, en, boy, self.ekran, self.yer[0], self.yer[1], SRCCOPY) == 0 {
                return None;
            }
            if fare {
                self.imlec();
            }
            GdiFlush();
            let n = (en * boy) as usize;
            let mut v = vec![0u8; n * 3];
            for (a, b) in v.chunks_exact_mut(3).zip(std::slice::from_raw_parts(self.bit, n * 4).chunks_exact(4)) {
                (a[0], a[1], a[2]) = (b[2], b[1], b[0]);
            }
            Some(v)
        }
    }
    unsafe fn imlec(&self) {
        let mut i: CURSORINFO = std::mem::zeroed();
        i.cbSize = size_of::<CURSORINFO>() as u32;
        if GetCursorInfo(&mut i) == 0 || i.flags & CURSOR_SHOWING == 0 {
            return;
        }
        let mut b: ICONINFO = std::mem::zeroed();
        if GetIconInfo(i.hCursor, &mut b) != 0 {
            DrawIconEx(self.dc, i.ptScreenPos.x - self.yer[0] - b.xHotspot as i32, i.ptScreenPos.y - self.yer[1] - b.yHotspot as i32, i.hCursor, 0, 0, 0, null_mut(), DI_NORMAL);
            DeleteObject(b.hbmMask);
            if !b.hbmColor.is_null() {
                DeleteObject(b.hbmColor);
            }
        }
    }
}
impl Drop for Tarayici {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.eski);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
            ReleaseDC(null_mut(), self.ekran);
        }
    }
}

fn kaydet(a: &Ayar, yer: Alan, pay: &Pay) -> Option<Kasa> {
    let (en, boy) = ((yer[2] - yer[0]) as u32, (yer[3] - yer[1]) as u32);
    let cik = if en.max(boy) > EN_GENIS {
        let o = EN_GENIS as f64 / en.max(boy) as f64;
        [(en as f64 * o).round() as u32, (boy as f64 * o).round() as u32]
    } else {
        [en, boy]
    };
    let dur = Arc::new(AtomicBool::new(false));
    let doldu = Arc::new(AtomicU32::new(0));
    // Alan ile sıkıştıran ayrı: ağır bir kare ekranı alma hızını düşürmez.
    let (ver, al) = sync_channel::<(f64, Vec<u8>)>(4);
    let (d1, d2, fare) = (dur.clone(), dur.clone(), a.fare);
    let alan = std::thread::spawn(move || {
        let Some(mut t) = Tarayici::yeni(yer) else { return 0.0 };
        let z = Instant::now();
        let mut i = 0u32;
        loop {
            let simdi = z.elapsed().as_secs_f64();
            if d1.load(Relaxed) || simdi >= EN_UZUN {
                d1.store(true, Relaxed);
                return simdi.min(EN_UZUN);
            }
            if let Some(v) = t.al(fare) {
                if let Err(TrySendError::Disconnected(_)) = ver.try_send((simdi, v)) {
                    return simdi;
                }
            }
            i = (i + 1).max((simdi * FPS) as u32);
            let hedef = Duration::from_secs_f64(i as f64 / FPS);
            std::thread::sleep(hedef.saturating_sub(z.elapsed()));
        }
    });
    let dl = doldu.clone();
    let sikistir = std::thread::spawn(move || {
        let mut k = Kasa::yeni(cik);
        let mut son: Vec<u8> = vec![];
        for (t, v) in al {
            if v == son {
                continue;
            }
            if cik == [en, boy] {
                k.ekle(t, &v);
            } else if let Some(r) = boyla(&v, en, boy, [0.0, 0.0, en as f64, boy as f64], cik) {
                k.ekle(t, &r);
            }
            son = v;
            dl.store((k.bayt() * 100 / EN_COK_BAYT) as u32, Relaxed);
            if k.bayt() > EN_COK_BAYT {
                d2.store(true, Relaxed);
            }
        }
        k
    });
    dugme(yer, &dur, pay);
    dur.store(true, Relaxed);
    let sure = alan.join().ok()?;
    let mut k = sikistir.join().ok()?;
    k.kapat(sure);
    (k.adet() > 0 && sure > 0.05).then_some(k)
}

/// Kayıt sürerken görünen "Bitir" düğmesi. Basılınca ya da süre dolunca döner.
fn dugme(yer: Alan, dur: &AtomicBool, pay: &Pay) {
    const F9: i32 = 9;
    let _c = cerceve(yer, [0x5E, 0x4D, 0xFF, 255]);
    let tus = unsafe { RegisterHotKey(null_mut(), F9, MOD_NOREPEAT, VK_F9 as u32) != 0 };
    let o = olcek(yer);
    let metin = if tus { iki("Bitir (F9)", "Finish (F9)") } else { iki("Bitir", "Finish") };
    let px = 15.0 * o;
    let (sol, sag) = (92.0 * o, yazi::eni(metin, px) + 34.0 * o);
    let (en, boy) = (sol + sag + 5.0 * o, 42.0 * o);
    let (w, h) = (en.ceil() as i32, boy.ceil() as i32);
    let e = ekran((yer[0] + yer[2]) / 2, (yer[1] + yer[3]) / 2);
    let x = ((yer[0] + yer[2]) / 2 - w / 2).clamp(e[0] + 4, (e[2] - w - 4).max(e[0] + 4));
    // Önce altına, sonra üstüne; ikisi de yoksa içine (kayıtta görünmez).
    let y = if yer[3] + 10 + h <= e[3] {
        yer[3] + 10
    } else if yer[1] - 10 - h >= e[1] {
        yer[1] - 10 - h
    } else {
        yer[3] - h - 14
    };
    let z = Instant::now();
    if let Some(mut c) = Cam::yeni([x, y, x + w, y + h], Tavir::Tiklanir, Imlec::El) {
        gizle(&mut c);
        let mut son = u64::MAX;
        'dis: while !dur.load(Relaxed) && !pay.durdu() {
            let ms = z.elapsed().as_millis() as u64;
            if ms / 500 != son {
                son = ms / 500;
                if let Some(mut pm) = Pixmap::new(w as u32, h as u32) {
                    hap(&mut pm, [0.0, 0.0, en, boy], boy, KOYU, 245);
                    if son % 2 == 0 {
                        let r = 6.0 * o;
                        let (mx, my) = (20.0 * o, boy / 2.0);
                        hap(&mut pm, [mx - r, my - r, mx + r, my + r], r, KIRMIZI, 255);
                    }
                    yazi::satir(&mut pm, [30.0 * o, 0.0, sol - 4.0 * o, boy], &format!("{:02}:{:02}", ms / 60000, ms / 1000 % 60), px, 0xFFFFFF);
                    hap(&mut pm, [sol, 5.0 * o, en - 5.0 * o, boy - 5.0 * o], boy, SARI, 255);
                    yazi::satir(&mut pm, [sol, 0.0, en - 5.0 * o, boy], metin, px, KOYU);
                    c.dilim().fill(0);
                    c.bas(0, 0, w as u32, pm.data());
                    c.goster(None);
                }
            }
            for k in olaylar(50) {
                if k.mesaj == WM_HOTKEY || k.mesaj == WM_LBUTTONDOWN {
                    break 'dis;
                }
            }
        }
    }
    if tus {
        unsafe { UnregisterHotKey(null_mut(), F9) };
    }
}