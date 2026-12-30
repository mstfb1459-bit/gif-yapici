//! Karelerden GIF: ortak renk paleti, titremeyen noktalama, yalnız değişen yerlerin yazılması.
use crate::{
    kaynak::{Girdi, Kasa},
    yazi::{self, Yazi},
};
use corseus_ortak::{depo::Pay, image::RgbImage};
use gif::{DisposalMethod, Encoder, Frame, Repeat};
use rayon::prelude::*;
use std::{borrow::Cow, collections::HashMap, sync::mpsc::sync_channel};

#[derive(Clone, PartialEq)]
pub struct Plan {
    pub bas: f64,
    pub son: f64,
    pub hiz: f64,
    pub fps: f64,
    pub kirp: [f32; 4],
    pub cik: [u32; 2],
    pub gidis_donus: bool,
    pub yazilar: Vec<Yazi>,
    /// 0 küçük dosya, 1 dengeli, 2 yüksek
    pub kalite: u8,
    /// Bayt; 0 sınırsız.
    pub sinir: u64,
}
impl Plan {
    /// Düz oynatmadaki kare sayısı.
    pub fn kare(&self) -> usize {
        ((self.son - self.bas) / self.adim()).round().max(1.0) as usize
    }
    /// Filmde kareler arası süre.
    pub fn adim(&self) -> f64 {
        self.hiz / self.fps
    }
    pub fn toplam(&self) -> usize {
        let n = self.kare();
        if self.gidis_donus && n > 2 { n * 2 - 2 } else { n }
    }
    pub fn sure(&self) -> f64 {
        self.toplam() as f64 / self.fps
    }
    /// `i`. karenin ekranda kalma süresi (saniyenin yüzde biri).
    fn bekleme(&self, i: usize) -> u16 {
        let z = |i: usize| (i as f64 * 100.0 / self.fps).round() as u64;
        (z(i + 1) - z(i)).max(2) as u16
    }
}

pub struct Kodla {
    e: Option<Encoder<Vec<u8>>>,
    en: usize,
    boy: usize,
    tolerans: u8,
    renk: usize,
    nokta: f32,
    /// Ekranda duran renklerin kaynağı.
    duran: Vec<u8>,
    ilk: bool,
    parti: Vec<(RgbImage, u16)>,
    bekleyen: Option<Frame<'static>>,
}
impl Kodla {
    pub fn yeni(cik: [u32; 2], kalite: u8) -> Self {
        let (tolerans, renk, nokta) = [(10, 128, 0.35), (5, 255, 0.45), (2, 255, 0.55)][kalite.min(2) as usize];
        let (en, boy) = (cik[0] as usize, cik[1] as usize);
        Self { e: None, en, boy, tolerans, renk, nokta, duran: vec![0; en * boy * 3], ilk: true, parti: vec![], bekleyen: None }
    }
    pub fn ekle(&mut self, r: RgbImage, bekleme: u16) -> Result<(), String> {
        let yer = self.en * self.boy * 3;
        // Sahne değişince palet de değişir; uzun sahneler belleğe sığacak parçalara bölünür.
        let bol = self.parti.last().is_some_and(|(s, _)| (self.parti.len() + 1) * yer > 64 << 20 || fark(s, &r) > 26.0);
        if bol {
            self.bosalt()?;
        }
        self.parti.push((r, bekleme));
        Ok(())
    }
    fn bosalt(&mut self) -> Result<(), String> {
        if self.parti.is_empty() {
            return Ok(());
        }
        let parti = std::mem::take(&mut self.parti);
        let pal = Palet::kur(&parti, self.renk);
        let mut tablo: Vec<u8> = pal.renk.iter().flatten().copied().collect();
        tablo.resize(768, 0);
        let ortak = self.e.is_none();
        if ortak {
            let mut e = Encoder::new(vec![], self.en as u16, self.boy as u16, &tablo).map_err(|e| e.to_string())?;
            e.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
            self.e = Some(e);
        }
        let (en, nokta) = (self.en, self.nokta);
        let no: Vec<Vec<u8>> = parti.par_iter().map(|(r, _)| pal.cevir(r, en, nokta)).collect();
        let mut l: Vec<Frame<'static>> = self.bekleyen.take().into_iter().collect();
        for ((r, bekleme), mut no) in parti.iter().zip(no) {
            let (mut x0, mut x1, mut y0, mut y1) = (en, 0, self.boy, 0);
            if self.ilk {
                self.duran.copy_from_slice(r);
                (x0, x1, y0, y1) = (0, en - 1, 0, self.boy - 1);
                self.ilk = false;
            } else {
                let t = self.tolerans;
                for y in 0..self.boy {
                    let a = y * en;
                    let (yeni, eski, no) = (&r.as_raw()[a * 3..][..en * 3], &mut self.duran[a * 3..][..en * 3], &mut no[a..][..en]);
                    if yeni == eski {
                        no.fill(255);
                        continue;
                    }
                    for (x, ((n, e), c)) in yeni.chunks_exact(3).zip(eski.chunks_exact_mut(3)).zip(no).enumerate() {
                        if n[0].abs_diff(e[0]).max(n[1].abs_diff(e[1])).max(n[2].abs_diff(e[2])) > t {
                            e.copy_from_slice(n);
                            (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y);
                        } else {
                            *c = 255;
                        }
                    }
                }
            }
            if x0 > x1 {
                // Hiçbir şey değişmedi: önceki kare biraz daha dursun.
                if let Some(o) = l.last_mut() {
                    o.delay = o.delay.saturating_add(*bekleme);
                }
                continue;
            }
            let (g, y) = (x1 - x0 + 1, y1 - y0 + 1);
            let b: Vec<u8> = if g == en { no[y0 * en..(y1 + 1) * en].to_vec() } else { (y0..=y1).flat_map(|j| no[j * en + x0..][..g].iter().copied()).collect() };
            l.push(Frame {
                delay: *bekleme,
                dispose: DisposalMethod::Keep,
                transparent: Some(255),
                left: x0 as u16,
                top: y0 as u16,
                width: g as u16,
                height: y as u16,
                palette: (!ortak).then(|| tablo.clone()),
                buffer: Cow::Owned(b),
                ..Default::default()
            });
        }
        self.bekleyen = l.pop();
        self.yolla(l)
    }
    fn yolla(&mut self, mut l: Vec<Frame<'static>>) -> Result<(), String> {
        l.par_iter_mut().for_each(|f| f.make_lzw_pre_encoded());
        let e = self.e.as_mut().ok_or("bos")?;
        l.iter().try_for_each(|f| e.write_lzw_pre_encoded_frame(f)).map_err(|e| e.to_string())
    }
    pub fn boyut(&self) -> usize {
        self.e.as_ref().map_or(0, |e| e.get_ref().len())
    }
    pub fn bitir(mut self) -> Result<Vec<u8>, String> {
        self.bosalt()?;
        let s = self.bekleyen.take().into_iter().collect();
        self.yolla(s)?;
        self.e.take().ok_or("bos")?.into_inner().map_err(|e| e.to_string())
    }
}
/// İki karenin ortalama renk farkı.
fn fark(a: &RgbImage, b: &RgbImage) -> f32 {
    let (mut t, mut n) = (0u64, 0u64);
    for (x, y) in a.iter().zip(b.iter()).step_by(37) {
        t += x.abs_diff(*y) as u64;
        n += 1;
    }
    t as f32 / n.max(1) as f32
}

/// Gözün duyarlığına göre kırmızı, yeşil, mavi ağırlığı.
const AGIR: [f32; 3] = [1.3, 1.8, 1.1];
struct Palet {
    renk: Vec<[u8; 3]>,
    /// Renkler palete aynen sığdıysa yaklaştırma yapılmaz.
    tam: Option<HashMap<[u8; 3], u8>>,
    tablo: Vec<u8>,
    aralik: f32,
}
impl Palet {
    fn kur(l: &[(RgbImage, u16)], n: usize) -> Self {
        if let Some(t) = az_renk(l, n) {
            let mut renk = vec![[0; 3]; t.len()];
            t.iter().for_each(|(c, i)| renk[*i as usize] = *c);
            return Self { renk, tam: Some(t), tablo: vec![], aralik: 0.0 };
        }
        let toplam: usize = l.iter().map(|r| r.0.len() / 3).sum();
        let atla = (toplam / 3_000_000).max(1);
        let kova = l
            .par_iter()
            .map(|(r, _)| {
                let mut k = vec![[0u32; 4]; 32768];
                for c in r.chunks_exact(3).step_by(atla) {
                    let k = &mut k[(c[0] as usize >> 3) << 10 | (c[1] as usize >> 3) << 5 | c[2] as usize >> 3];
                    for (k, v) in k.iter_mut().zip([1, c[0] as u32, c[1] as u32, c[2] as u32]) {
                        *k += v;
                    }
                }
                k
            })
            .reduce(|| vec![[0; 4]; 32768], |mut a, b| {
                a.iter_mut().zip(b).for_each(|(a, b)| (0..4).for_each(|i| a[i] += b[i]));
                a
            });
        // Az görülen renkler de paletten pay alsın diye ağırlık yumuşatılır.
        let mut v: Vec<(f32, [f32; 3])> = kova.iter().filter(|k| k[0] > 0).map(|k| ((k[0] as f32).powf(0.7), std::array::from_fn(|i| k[i + 1] as f32 / k[0] as f32 * AGIR[i]))).collect();
        let mut orta = bol(&mut v, n);
        for _ in 0..4 {
            let t = v
                .par_chunks(1024)
                .map(|p| {
                    let mut t = vec![[0f32; 4]; orta.len()];
                    for (w, c) in p {
                        let t = &mut t[yakin(&orta, *c)];
                        t[0] += w;
                        (0..3).for_each(|i| t[i + 1] += c[i] * w);
                    }
                    t
                })
                .reduce(|| vec![[0.0; 4]; orta.len()], |mut a, b| {
                    a.iter_mut().zip(b).for_each(|(a, b)| (0..4).for_each(|i| a[i] += b[i]));
                    a
                });
            orta.iter_mut().zip(t).filter(|(_, t)| t[0] > 0.0).for_each(|(o, t)| *o = std::array::from_fn(|i| t[i + 1] / t[0]));
        }
        let mut ara: Vec<f32> = orta.iter().enumerate().map(|(i, a)| orta.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, b)| uzak(a, b)).fold(f32::MAX, f32::min).sqrt()).collect();
        ara.sort_by(f32::total_cmp);
        let aralik = (ara[ara.len() / 2] / 1.45).clamp(1.0, 28.0);
        let tablo = (0..1usize << 18).into_par_iter().map(|i| yakin(&orta, [(i >> 12) as f32, (i >> 6 & 63) as f32, (i & 63) as f32].map(|x| x * 4.0 + 2.0).iter().zip(AGIR).map(|(a, b)| a * b).collect::<Vec<_>>().try_into().unwrap()) as u8).collect();
        Self { renk: orta.iter().map(|o| std::array::from_fn(|i| (o[i] / AGIR[i]).round().clamp(0.0, 255.0) as u8)).collect(), tam: None, tablo, aralik }
    }
    fn cevir(&self, r: &RgbImage, en: usize, nokta: f32) -> Vec<u8> {
        if let Some(t) = &self.tam {
            let mut son = ([0; 3], t.get(&[0; 3]).copied().unwrap_or(0));
            return r
                .chunks_exact(3)
                .map(|c| {
                    let c = [c[0], c[1], c[2]];
                    if c != son.0 {
                        son = (c, t.get(&c).copied().unwrap_or(0));
                    }
                    son.1
                })
                .collect();
        }
        // 8x8 sıralı desen: kareden kareye aynı kaldığı için titremez ve iyi sıkışır.
        let g = self.aralik * nokta * 2.0;
        let desen: [[i32; 8]; 8] = std::array::from_fn(|y| std::array::from_fn(|x| ((sira(x, y) as f32 + 0.5) / 64.0 * g - g * 0.5).round() as i32));
        let mut c = Vec::with_capacity(r.len() / 3);
        for (y, s) in r.chunks_exact(en * 3).enumerate() {
            let d = &desen[y & 7];
            c.extend(s.chunks_exact(3).enumerate().map(|(x, p)| {
                let d = d[x & 7];
                let q = |v: u8| ((v as i32 + d).clamp(0, 255) >> 2) as usize;
                self.tablo[q(p[0]) << 12 | q(p[1]) << 6 | q(p[2])]
            }));
        }
        c
    }
}
fn sira(x: usize, y: usize) -> usize {
    (0..3).fold(0, |a, i| {
        let (x, y) = (x >> i & 1, y >> i & 1);
        a | ((x ^ y) << 1 | y) << (4 - 2 * i)
    })
}
fn uzak(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}
fn yakin(l: &[[f32; 3]], c: [f32; 3]) -> usize {
    let mut en = (f32::MAX, 0);
    for (i, o) in l.iter().enumerate() {
        let u = uzak(o, &c);
        if u < en.0 {
            en = (u, i);
        }
    }
    en.1
}
fn az_renk(l: &[(RgbImage, u16)], n: usize) -> Option<HashMap<[u8; 3], u8>> {
    let mut t = HashMap::new();
    let mut son = None;
    for c in l.iter().flat_map(|r| r.0.chunks_exact(3)) {
        let c = [c[0], c[1], c[2]];
        if son == Some(c) {
            continue;
        }
        son = Some(c);
        let y = t.len();
        t.entry(c).or_insert(y as u8);
        if t.len() > n {
            return None;
        }
    }
    Some(t)
}
/// En dağınık kutuyu ortasından bölerek `n` başlangıç rengi bulur.
fn bol(v: &mut [(f32, [f32; 3])], n: usize) -> Vec<[f32; 3]> {
    struct Kutu {
        a: usize,
        b: usize,
        puan: f32,
        eksen: usize,
        orta: [f32; 3],
    }
    let olc = |v: &[(f32, [f32; 3])], a: usize, b: usize| {
        let w: f32 = v[a..b].iter().map(|x| x.0).sum();
        let orta: [f32; 3] = std::array::from_fn(|i| v[a..b].iter().map(|x| x.0 * x.1[i]).sum::<f32>() / w);
        let s: [f32; 3] = std::array::from_fn(|i| v[a..b].iter().map(|x| x.0 * (x.1[i] - orta[i]).powi(2)).sum());
        let eksen = (0..3).max_by(|a, b| s[*a].total_cmp(&s[*b])).unwrap();
        Kutu { a, b, puan: if b - a > 1 { s[eksen] } else { 0.0 }, eksen, orta }
    };
    let mut l = vec![olc(v, 0, v.len())];
    while l.len() < n {
        let Some((i, k)) = l.iter().enumerate().max_by(|a, b| a.1.puan.total_cmp(&b.1.puan)).filter(|k| k.1.puan > 0.0) else { break };
        let (a, b, e, o) = (k.a, k.b, k.eksen, k.orta[k.eksen]);
        let mut m = a;
        for j in a..b {
            if v[j].1[e] < o {
                v.swap(m, j);
                m += 1;
            }
        }
        if m == a || m == b {
            l[i].puan = 0.0;
            continue;
        }
        l[i] = olc(v, a, m);
        l.push(olc(v, m, b));
    }
    l.iter().map(|k| k.orta).collect()
}

/// Bütün işi yapar. Boyut sınırı aşılırsa resmi küçültüp yeniden dener.
pub fn uret(g: &Girdi, plan: &Plan, pay: &Pay) -> Result<(Vec<u8>, [u32; 2]), String> {
    let mut p = plan.clone();
    for tur in 0..6 {
        let c = bir_kez(g, &p, pay, tur)?;
        let n = c.len() as u64;
        if p.sinir == 0 || n <= p.sinir || p.cik[0] <= 80 {
            return Ok((c, p.cik));
        }
        let o = ((p.sinir as f64 / n as f64).sqrt() * 0.96).clamp(0.25, 0.95);
        p.cik = p.cik.map(|x| ((x as f64 * o).round() as u32).max(32));
    }
    bir_kez(g, &p, pay, 6).map(|c| (c, p.cik))
}
fn bir_kez(g: &Girdi, p: &Plan, pay: &Pay, tur: u32) -> Result<Vec<u8>, String> {
    let ust = yazi::ciz(&p.yazilar, p.cik);
    let (n, toplam) = (p.kare(), p.toplam());
    let (yolla, al) = sync_channel::<(RgbImage, u16)>(6);
    std::thread::scope(|s| {
        let oku = s.spawn(move || -> Result<(), String> {
            let mut k = g.ac().ok_or("ac")?;
            let mut geri = (toplam > n).then(|| Kasa::yeni(p.cik));
            let mut son: Option<(f64, RgbImage)> = None;
            for i in 0..n {
                let t = p.bas + i as f64 * p.adim();
                if !k.kare(t) {
                    break;
                }
                let z = k.zaman();
                if son.as_ref().is_none_or(|s| s.0 != z) {
                    let mut r = k.resim(p.kirp, p.cik).ok_or("kare")?;
                    if let Some(u) = &ust {
                        yazi::bas(&mut r, u);
                    }
                    son = Some((z, r));
                }
                let r = &son.as_ref().unwrap().1;
                if let Some(g) = &mut geri {
                    g.ekle(i as f64, r);
                }
                if yolla.send((r.clone(), p.bekleme(i))).is_err() {
                    return Ok(());
                }
            }
            if let Some(k) = geri {
                let mut o = k.okur();
                for (j, i) in (1..k.adet().saturating_sub(1)).rev().enumerate() {
                    if yolla.send((o.al(i).ok_or("kasa")?, p.bekleme(n + j))).is_err() {
                        return Ok(());
                    }
                }
            }
            Ok(())
        });
        pay.toplam(toplam as u64);
        let mut e = Kodla::yeni(p.cik, p.kalite);
        let mut i = 0;
        let mut asti = false;
        for (r, b) in al {
            if pay.durdu() {
                return Err("durdu".into());
            }
            e.ekle(r, b)?;
            i += 1;
            pay.yapilan.store(i as u64, std::sync::atomic::Ordering::Relaxed);
            // Sınırı çok aşacağı şimdiden belli olan denemeyi sonuna kadar götürme.
            if p.sinir > 0 && tur < 5 && e.boyut() as u64 > p.sinir * 3 {
                asti = true;
                break;
            }
        }
        if asti {
            let o = toplam as f64 / i as f64;
            return Ok(vec![0; (e.boyut() as f64 * o) as usize]);
        }
        oku.join().map_err(|_| "okur")??;
        e.bitir()
    })
}

/// Eldeki önizleme karelerinden yaklaşık boyut: birkaç kısa parça gerçekten kodlanır.
pub fn tahmin(parcalar: &[Vec<RgbImage>], p: &Plan) -> Option<u64> {
    let (mut tam, mut fark, mut nt, mut nf) = (0f64, 0f64, 0.0, 0.0);
    let mut alan = 0.0;
    for l in parcalar.iter().filter(|l| !l.is_empty()) {
        let cik = [l[0].width(), l[0].height()];
        alan = (cik[0] * cik[1]) as f64;
        let boy = |l: &[RgbImage]| {
            let mut e = Kodla::yeni(cik, p.kalite);
            l.iter().try_for_each(|r| e.ekle(r.clone(), 5)).ok()?;
            e.bitir().ok().map(|b| (b.len() - 800) as f64)
        };
        let ilk = boy(&l[..1])?;
        tam += ilk;
        nt += 1.0;
        if l.len() > 1 {
            // İlk farklar küçük çıkar (kayıp birikip sonra yazılır), ikinci yarı ölçülür.
            let y = l.len() / 2;
            fark += boy(l)? - if y > 1 { boy(&l[..y])? } else { ilk };
            nf += (l.len() - y.max(1)) as f64;
        }
    }
    if nt == 0.0 {
        return None;
    }
    let f = if nf > 0.0 { fark / nf } else { 0.0 };
    let olcek = ((p.cik[0] * p.cik[1]) as f64 / alan).powf(0.92);
    // Uzun kayıtta fark kareleri örnektekinden büyük çıkar: ölçülen pay 1,2.
    let f = f * 1.2;
    Some((800.0 + (tam / nt + f.max(0.0) * (p.toplam() - 1) as f64) * olcek) as u64)
}

#[cfg(test)]
mod test {
    use super::*;
    fn kare(i: usize, cok: bool) -> RgbImage {
        RgbImage::from_fn(120, 80, |x, y| {
            let ic = (x as i32 - 20 - i as i32 * 6).pow(2) + (y as i32 - 40).pow(2) < 200;
            corseus_ortak::image::Rgb(if ic { [240, 60, 40] } else if cok { [(x * 2) as u8, (y * 3) as u8, (x + y) as u8] } else { [20, 40, 90] })
        })
    }
    /// Yazılan GIF baştan oynatılınca her kare aslına benzer.
    #[test]
    fn gidip_geliyor() {
        for cok in [false, true] {
            let mut e = Kodla::yeni([120, 80], 2);
            for i in 0..12 {
                // 5. kare 4'ün aynısı: birleşmeli.
                e.ekle(kare(if i == 5 { 4 } else { i }, cok), 7).unwrap();
            }
            let b = e.bitir().unwrap();
            let mut o = gif::DecodeOptions::new();
            o.set_color_output(gif::ColorOutput::RGBA);
            let mut o = o.read_info(&b[..]).unwrap();
            let mut ekran = vec![0u8; 120 * 80 * 4];
            let (mut sure, mut n) = (0, 0);
            while let Some(f) = o.read_next_frame().unwrap() {
                for (j, s) in f.buffer.chunks_exact(f.width as usize * 4).enumerate() {
                    for (i, c) in s.chunks_exact(4).enumerate().filter(|c| c.1[3] > 0) {
                        ekran[((j + f.top as usize) * 120 + i + f.left as usize) * 4..][..4].copy_from_slice(c);
                    }
                }
                sure += f.delay;
                let asil = kare(if n > 4 { n + 1 } else { n }, cok);
                let hata: u32 = asil.chunks_exact(3).zip(ekran.chunks_exact(4)).map(|(a, b)| (0..3).map(|i| a[i].abs_diff(b[i]) as u32).sum::<u32>()).sum();
                let hata = hata as f32 / (120.0 * 80.0 * 3.0);
                assert!(hata < if cok { 6.0 } else { 0.01 }, "kare {n} hata {hata}");
                n += 1;
            }
            assert_eq!((n, sure), (11, 84));
            println!("cok={cok} {} bayt", b.len());
        }
    }
    #[test]
    fn bekleme() {
        let p = Plan { bas: 0.0, son: 2.0, hiz: 1.0, fps: 15.0, kirp: [0.0, 0.0, 1.0, 1.0], cik: [8, 8], gidis_donus: true, yazilar: vec![], kalite: 1, sinir: 0 };
        assert_eq!((p.kare(), p.toplam()), (30, 58));
        assert_eq!((0..15).map(|i| p.bekleme(i) as u32).sum::<u32>(), 100);
    }
    /// Gerçek film: FILM=<yol>
    #[test]
    fn film() {
        let Some(y) = std::env::var_os("FILM") else { return };
        let g = Girdi::Film(y.into());
        for (kalite, gd, sinir) in [(0, false, 0), (1, false, 0), (2, false, 0), (1, true, 0), (1, false, 1_000_000)] {
            let p = Plan { bas: 10.0, son: 13.0, hiz: 1.0, fps: 15.0, kirp: [0.0, 0.0, 1.0, 1.0], cik: [480, 270], gidis_donus: gd, yazilar: vec![], kalite, sinir };
            let z = std::time::Instant::now();
            let (b, c) = uret(&g, &p, &Pay::default()).unwrap();
            println!("kalite {kalite} gd {gd} sinir {sinir}: {} KB {c:?} {:?}", b.len() / 1024, z.elapsed());
            std::fs::write(std::env::temp_dir().join(format!("gif-sina-{kalite}-{gd}-{sinir}.gif")), b).unwrap();
        }
    }
}