//! GIF'in çıkacağı yer: bir film ya da ekran kaydı.
use corseus_ortak::{
    film::{boyla, KareOkur, Kunye},
    image::RgbImage,
};
use std::{path::PathBuf, sync::Arc};

/// Kareleri bellekte sıkıştırılmış tutar: her kare öncekinden farkıyla saklanır.
pub struct Kasa {
    pub cik: [u32; 2],
    l: Vec<(f64, bool, Vec<u8>)>,
    son: Vec<u8>,
    bayt: usize,
    pub sure: f64,
}
const ANAHTAR: usize = 12;
impl Kasa {
    pub fn yeni(cik: [u32; 2]) -> Self {
        Self { cik, l: vec![], son: vec![], bayt: 0, sure: 0.0 }
    }
    pub fn ekle(&mut self, t: f64, r: &[u8]) {
        let anahtar = self.l.len() % ANAHTAR == 0;
        let v = if anahtar {
            zstd::bulk::compress(r, 1)
        } else {
            let f: Vec<u8> = r.iter().zip(&self.son).map(|(a, b)| a ^ b).collect();
            zstd::bulk::compress(&f, 1)
        }
        .unwrap_or_default();
        self.bayt += v.len();
        self.l.push((t, anahtar, v));
        self.son.clear();
        self.son.extend_from_slice(r);
        self.sure = self.sure.max(t);
    }
    pub fn adet(&self) -> usize {
        self.l.len()
    }
    pub fn bayt(&self) -> usize {
        self.bayt
    }
    /// Kayıt bitti: yazarken kullanılan yer geri verilir.
    pub fn kapat(&mut self, sure: f64) {
        self.sure = sure;
        self.son = vec![];
    }
    pub fn okur(&self) -> KasaOkur<&Kasa> {
        KasaOkur { k: self, no: usize::MAX, v: vec![] }
    }
}
pub struct KasaOkur<K> {
    k: K,
    no: usize,
    v: Vec<u8>,
}
impl<K: std::ops::Deref<Target = Kasa>> KasaOkur<K> {
    fn git(&mut self, i: usize) -> Option<()> {
        if i == self.no {
            return Some(());
        }
        let k = i / ANAHTAR * ANAHTAR;
        let bas = if self.no < i && self.no >= k { self.no + 1 } else { k };
        for j in bas..=i {
            let n = (self.k.cik[0] * self.k.cik[1] * 3) as usize;
            let (_, a, v) = self.k.l.get(j)?;
            let v = zstd::bulk::decompress(v, n).ok()?;
            if *a {
                self.v = v;
            } else {
                self.v.iter_mut().zip(v).for_each(|(a, b)| *a ^= b);
            }
        }
        self.no = i;
        Some(())
    }
    pub fn al(&mut self, i: usize) -> Option<RgbImage> {
        self.git(i)?;
        RgbImage::from_raw(self.k.cik[0], self.k.cik[1], self.v.clone())
    }
}

#[derive(Clone)]
pub enum Girdi {
    Film(PathBuf),
    Kayit(Arc<Kasa>),
}
impl Girdi {
    pub fn ac(&self) -> Option<Kaynak> {
        Some(match self {
            Girdi::Film(y) => Kaynak::Film(Box::new(KareOkur::ac(y)?)),
            Girdi::Kayit(k) => Kaynak::Kayit(KasaOkur { k: k.clone(), no: usize::MAX, v: vec![] }),
        })
    }
}
pub enum Kaynak {
    Film(Box<KareOkur>),
    Kayit(KasaOkur<Arc<Kasa>>),
}
impl Kaynak {
    pub fn kunye(&self) -> Kunye {
        match self {
            Kaynak::Film(f) => f.bilgi,
            Kaynak::Kayit(o) => Kunye { sure: o.k.sure, en: o.k.cik[0], boy: o.k.cik[1], fps: 20.0, ses: false },
        }
    }
    pub fn kare(&mut self, t: f64) -> bool {
        self.kare_en_cok(t, usize::MAX)
    }
    pub fn kare_en_cok(&mut self, t: f64, n: usize) -> bool {
        match self {
            Kaynak::Film(f) => f.kare_en_cok(t, n),
            Kaynak::Kayit(o) => {
                let i = o.k.l.partition_point(|x| x.0 <= t + 0.002).saturating_sub(1);
                o.git(i).is_some()
            }
        }
    }
    pub fn zaman(&self) -> f64 {
        match self {
            Kaynak::Film(f) => f.zaman(),
            Kaynak::Kayit(o) => o.k.l.get(o.no).map_or(-1.0, |x| x.0),
        }
    }
    pub fn resim(&mut self, k: [f32; 4], cik: [u32; 2]) -> Option<RgbImage> {
        match self {
            Kaynak::Film(f) => f.resim(k, cik),
            Kaynak::Kayit(o) => {
                let [w, h] = o.k.cik;
                let (a, b) = (w as f64, h as f64);
                boyla(&o.v, w, h, [k[0] as f64 * a, k[1] as f64 * b, (k[2] - k[0]) as f64 * a, (k[3] - k[1]) as f64 * b], cik)
            }
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn kasa() {
        let r = |i: usize| (0..40 * 30 * 3).map(|x| (x * 7 + i * (x % 50)) as u8).collect::<Vec<u8>>();
        let mut k = Kasa::yeni([40, 30]);
        (0..40).for_each(|i| k.ekle(i as f64 * 0.1, &r(i)));
        let mut o = k.okur();
        for i in [0, 5, 39, 11, 12, 13, 38, 2] {
            assert_eq!(o.al(i).unwrap().into_raw(), r(i), "{i}");
        }
    }
}