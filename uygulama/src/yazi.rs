//! Resmin üstündeki yazılar: önizlemede de GIF'te de aynı çizim kullanılır.
use ab_glyph::{Font, FontVec, OutlineCurve};
use corseus_ortak::image::RgbImage;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};
use tiny_skia::{Color, FillRule, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform};

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Yazi {
    pub metin: String,
    /// Yazının ortası, resmin eni ve boyuna oranla.
    pub x: f32,
    pub y: f32,
    /// Harf boyu, resmin kısa kenarına oranla.
    pub boy: f32,
    pub renk: u32,
    pub yuz: u8,
    /// Kenar çizgisi yerine arkasında kutu.
    pub kutulu: bool,
}
impl Default for Yazi {
    fn default() -> Self {
        Self { metin: String::new(), x: 0.5, y: 0.86, boy: 0.13, renk: 0xFFFFFF, yuz: 0, kutulu: false }
    }
}

const YUZLER: [&[&str]; 4] = [&["seguibl.ttf", "ariblk.ttf", "segoeuib.ttf"], &["impact.ttf", "arialbd.ttf"], &["comicbd.ttf", "comic.ttf"], &["segoeuib.ttf", "arialbd.ttf"]];
const YEDEK: [&[&str]; 2] = [&["segoeuib.ttf", "arialbd.ttf"], &["seguiemj.ttf", "seguisym.ttf"]];

fn ac(l: &[&str]) -> Option<FontVec> {
    let k = std::path::PathBuf::from(std::env::var_os("SystemRoot")?).join("Fonts");
    l.iter().find_map(|y| FontVec::try_from_vec(std::fs::read(k.join(y)).ok()?).ok())
}
fn font(n: usize) -> Option<Arc<FontVec>> {
    static F: [OnceLock<Option<Arc<FontVec>>>; 6] = [const { OnceLock::new() }; 6];
    F[n].get_or_init(|| ac(if n < 4 { YUZLER[n] } else { YEDEK[n - 4] }).map(Arc::new)).clone()
}

struct Yerlesim {
    yol: Option<Path>,
    /// Yazının kapladığı yer (piksel).
    kutu: [f32; 4],
    boy: f32,
}
fn yerles(y: &Yazi, cik: [u32; 2]) -> Option<Yerlesim> {
    let (en, boy) = (cik[0] as f32, cik[1] as f32);
    let f: Vec<Arc<FontVec>> = [y.yuz.min(3) as usize, 4, 5].into_iter().filter_map(font).collect();
    let sec = |c: char| f.iter().find(|f| f.glyph_id(c).0 != 0).or(f.first());
    let ol = |f: &FontVec| 1.0 / f.units_per_em().unwrap_or(2048.0);
    let satir: Vec<&str> = y.metin.split('\n').collect();
    let eni = |s: &str| s.chars().filter_map(|c| sec(c).map(|f| f.h_advance_unscaled(f.glyph_id(c)) * ol(f))).sum::<f32>();
    let genis = satir.iter().map(|s| eni(s)).fold(0.0, f32::max);
    // Taşan yazı küçülür, hiçbir harf dışarıda kalmaz.
    let b = (y.boy * en.min(boy)).min(en * 0.94 / genis.max(0.01)).min(boy * 0.94 / (satir.len() as f32 * 1.15)).max(2.0);
    let (w, h) = (genis * b, satir.len() as f32 * b * 1.15);
    let x0 = (y.x * en - w * 0.5).clamp(0.0f32.min(en - w), (en - w).max(0.0));
    let y0 = (y.y * boy - h * 0.5).clamp(0.0f32.min(boy - h), (boy - h).max(0.0));
    let mut p = PathBuilder::new();
    for (i, s) in satir.iter().enumerate() {
        let mut x = x0 + (w - eni(s) * b) * 0.5;
        let taban = y0 + b * (0.92 + i as f32 * 1.15);
        for c in s.chars() {
            let Some(f) = sec(c) else { continue };
            let o = ol(f) * b;
            let g = f.glyph_id(c);
            let n = |q: ab_glyph::Point| (x + q.x * o, taban - q.y * o);
            let mut son = None;
            for e in f.outline(g).into_iter().flat_map(|d| d.curves) {
                let (bas, bit) = match &e {
                    OutlineCurve::Line(a, b) | OutlineCurve::Quad(a, _, b) | OutlineCurve::Cubic(a, _, _, b) => (*a, *b),
                };
                if son != Some(bas) {
                    if son.is_some() {
                        p.close();
                    }
                    let a = n(bas);
                    p.move_to(a.0, a.1);
                }
                let z = n(bit);
                match e {
                    OutlineCurve::Line(..) => p.line_to(z.0, z.1),
                    OutlineCurve::Quad(_, k, _) => p.quad_to(n(k).0, n(k).1, z.0, z.1),
                    OutlineCurve::Cubic(_, k, l, _) => p.cubic_to(n(k).0, n(k).1, n(l).0, n(l).1, z.0, z.1),
                }
                son = Some(bit);
            }
            if son.is_some() {
                p.close();
            }
            x += f.h_advance_unscaled(g) * o;
        }
    }
    Some(Yerlesim { yol: p.finish(), kutu: [x0, y0, x0 + w, y0 + h], boy: b })
}
/// Tutulacak kutu, resme oranla: sol, üst, sağ, alt.
pub fn kutu(y: &Yazi, cik: [u32; 2]) -> [f32; 4] {
    let Some(r) = yerles(y, cik) else { return [0.0; 4] };
    let p = r.boy * 0.15;
    let k = r.kutu;
    [(k[0] - p) / cik[0] as f32, (k[1] - p) / cik[1] as f32, (k[2] + p) / cik[0] as f32, (k[3] + p) / cik[1] as f32]
}
fn koyu(c: u32) -> bool {
    let (r, g, b) = (c >> 16 & 255, c >> 8 & 255, c & 255);
    r * 3 + g * 6 + b < 1000
}
/// Hiç yazı yoksa `None`.
pub fn ciz(l: &[Yazi], cik: [u32; 2]) -> Option<Pixmap> {
    let l: Vec<&Yazi> = l.iter().filter(|y| !y.metin.trim().is_empty()).collect();
    if l.is_empty() {
        return None;
    }
    let mut pm = Pixmap::new(cik[0], cik[1])?;
    for y in l {
        let Some(Yerlesim { yol: Some(yol), kutu: k, boy }) = yerles(y, cik) else { continue };
        let boya = |c: u32, a: u8| Paint { shader: tiny_skia::Shader::SolidColor(Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, a)), anti_alias: true, ..Default::default() };
        let zit = if koyu(y.renk) { 0xFFFFFF } else { 0x101010 };
        let t = Transform::identity();
        if y.kutulu {
            let p = boy * 0.22;
            if let Some(r) = Rect::from_ltrb(k[0] - p, k[1] - p * 0.4, k[2] + p, k[3] + p * 0.4) {
                pm.fill_rect(r, &boya(zit, 225), t, None);
            }
        } else {
            pm.stroke_path(&yol, &boya(zit, 255), &Stroke { width: (boy * 0.17).max(1.5), line_join: LineJoin::Round, ..Default::default() }, t, None);
        }
        pm.fill_path(&yol, &boya(y.renk, 255), FillRule::Winding, t, None);
    }
    Some(pm)
}
/// Tek satırın eni (piksel).
pub fn eni(metin: &str, px: f32) -> f32 {
    let Some(f) = font(3) else { return metin.chars().count() as f32 * px * 0.6 };
    metin.chars().map(|c| f.h_advance_unscaled(f.glyph_id(c))).sum::<f32>() / f.units_per_em().unwrap_or(2048.0) * px
}
/// Kutunun ortasına düz bir satır yazar.
pub fn satir(pm: &mut Pixmap, k: [f32; 4], metin: &str, px: f32, renk: u32) {
    let (en, boy) = (k[2] - k[0], k[3] - k[1]);
    let y = Yazi { metin: metin.into(), y: 0.5, boy: px / en.min(boy), yuz: 3, ..Default::default() };
    if let Some(Yerlesim { yol: Some(yol), .. }) = yerles(&y, [en as u32, boy as u32]) {
        let p = Paint { shader: tiny_skia::Shader::SolidColor(Color::from_rgba8((renk >> 16) as u8, (renk >> 8) as u8, renk as u8, 255)), anti_alias: true, ..Default::default() };
        pm.fill_path(&yol, &p, FillRule::Winding, Transform::from_translate(k[0], k[1]), None);
    }
}
pub fn bas(r: &mut RgbImage, u: &Pixmap) {
    for (a, u) in r.chunks_exact_mut(3).zip(u.data().chunks_exact(4)) {
        if u[3] > 0 {
            let t = 255 - u[3] as u32;
            (0..3).for_each(|i| a[i] = (u[i] as u32 + (a[i] as u32 * t + 127) / 255).min(255) as u8);
        }
    }
}