//! Önizleme kareleri: tek bir arka iş hem oynayan kareleri hem şeritteki küçük resimleri hazırlar.
use crate::kaynak::{Girdi, Kaynak};
use corseus_ortak::{egui::Context, film::Kunye, image::RgbImage};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc, Condvar, Mutex, OnceLock,
    },
};

/// Önizleme karelerine ayrılan bellek.
const YER: usize = 96 << 20;
const KUCUK_BOY: u32 = 56;

/// Ekranın o an istediği kareler. Kare numarası `zaman / adim`.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Istek {
    pub adim: f64,
    pub bas: i64,
    pub son: i64,
    pub simdi: i64,
    /// Kullanıcı o kareyi bekliyor: her şeyden önce gelir.
    pub acil: bool,
    /// Küçük resimlerin arası `2^duzey * 0.05` saniye.
    pub duzey: i32,
    pub k_bas: i64,
    pub k_son: i64,
}
pub fn duzey_adim(d: i32) -> f64 {
    0.05 * 2f64.powi(d)
}
type Resim = Option<Arc<RgbImage>>;
#[derive(Default)]
struct Hal {
    istek: Mutex<Istek>,
    uyan: Condvar,
    dur: AtomicBool,
    kunye: OnceLock<Option<Kunye>>,
    kare: Mutex<(f64, BTreeMap<i64, Resim>)>,
    kucuk: Mutex<BTreeMap<(i32, i64), Resim>>,
}
pub struct Onizle(Arc<Hal>);
impl Drop for Onizle {
    fn drop(&mut self) {
        self.0.dur.store(true, Relaxed);
        drop(self.0.istek.lock());
        self.0.uyan.notify_all();
    }
}
impl Onizle {
    pub fn yeni(g: Girdi, ctx: &Context) -> Self {
        let h = Arc::new(Hal::default());
        let (a, c) = (h.clone(), ctx.clone());
        std::thread::spawn(move || {
            let k = g.ac();
            let _ = a.kunye.set(k.as_ref().map(|k| k.kunye()));
            c.request_repaint();
            if let Some(k) = k {
                calis(&a, k, &c);
            }
        });
        Self(h)
    }
    /// Dıştaki `None`: daha açılmadı. İçteki: açılamadı.
    pub fn kunye(&self) -> Option<Option<Kunye>> {
        self.0.kunye.get().copied()
    }
    pub fn iste(&self, i: Istek) {
        let mut e = self.0.istek.lock().unwrap();
        if *e != i {
            *e = i;
            self.0.uyan.notify_one();
        }
    }
    /// `Some(None)`: filmin orası boş.
    pub fn kare(&self, adim: f64, no: i64) -> Option<Resim> {
        let k = self.0.kare.lock().unwrap();
        if k.0 == adim { k.1.get(&no).cloned() } else { None }
    }
    /// Hazır olan en yakın önceki kare.
    pub fn yakin(&self, adim: f64, no: i64) -> Option<(i64, Arc<RgbImage>)> {
        let k = self.0.kare.lock().unwrap();
        if k.0 != adim {
            return None;
        }
        k.1.range(..=no).rev().find_map(|(n, r)| Some((*n, r.clone()?)))
    }
    pub fn kucuk(&self, duzey: i32, no: i64) -> Resim {
        self.0.kucuk.lock().unwrap().get(&(duzey, no)).cloned().flatten()
    }
}
fn sigdir(k: &Kunye, uzun: f64) -> [u32; 2] {
    let o = (uzun / k.en.max(k.boy) as f64).min(1.0);
    [k.en, k.boy].map(|x| ((x as f64 * o).round() as u32).max(2))
}
enum Gorev {
    Kare(i64),
    Kucuk(i32, i64),
}
fn calis(h: &Hal, mut k: Kaynak, ctx: &Context) {
    let b = k.kunye();
    const TAM: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
    let k_boy = {
        let o = (KUCUK_BOY as f64 / b.boy as f64).min(1.0);
        [((b.en as f64 * o) as u32).max(2), ((b.boy as f64 * o) as u32).max(2)]
    };
    loop {
        let (g, i) = {
            let mut i = h.istek.lock().unwrap();
            loop {
                if h.dur.load(Relaxed) {
                    return;
                }
                if i.adim > 0.0 {
                    if let Some(g) = gorev(h, &i) {
                        break (g, i.clone());
                    }
                }
                i = h.uyan.wait(i).unwrap();
            }
        };
        match g {
            Gorev::Kucuk(d, no) => {
                let r = k.kare_en_cok(no as f64 * duzey_adim(d), 40).then(|| k.resim(TAM, k_boy)).flatten();
                let mut l = h.kucuk.lock().unwrap();
                if l.len() > 600 {
                    l.retain(|x, _| x.0 == i.duzey && (i.k_bas - 60..i.k_son + 60).contains(&x.1));
                }
                l.insert((d, no), r.map(Arc::new));
                drop(l);
                ctx.request_repaint();
            }
            Gorev::Kare(no) => {
                // Uzun parçada kareler küçülür, bellek aynı kalır.
                let n = (i.son - i.bas + 1).max(1) as f64;
                let oran = b.en.min(b.boy) as f64 / b.en.max(b.boy) as f64;
                let uzun = (YER as f64 / (3.0 * n * oran)).sqrt();
                let uzun = [480.0, 400.0, 320.0, 240.0].into_iter().find(|x| *x <= uzun).unwrap_or(200.0);
                let r = k.kare(no as f64 * i.adim).then(|| k.resim(TAM, sigdir(&b, uzun))).flatten().map(Arc::new);
                let mut l = h.kare.lock().unwrap();
                if l.0 != i.adim {
                    *l = (i.adim, BTreeMap::new());
                }
                l.1.insert(no, r);
                let mut yer: usize = l.1.values().flatten().map(|r| r.len()).sum();
                while yer > YER {
                    // Seçimin en uzağındaki kare gider.
                    let uzak = |x: i64| (i.bas - x).max(x - i.son);
                    let (Some(a), Some(z)) = (l.1.keys().next().copied(), l.1.keys().next_back().copied()) else { break };
                    let at = if uzak(a) > uzak(z) { a } else { z };
                    if uzak(at) <= 0 {
                        break;
                    }
                    yer -= l.1.remove(&at).flatten().map_or(0, |r| r.len());
                }
                drop(l);
                if (no - i.simdi).abs() <= 1 || no % 8 == 0 || no == i.son {
                    ctx.request_repaint();
                }
            }
        }
    }
}
fn gorev(h: &Hal, i: &Istek) -> Option<Gorev> {
    let k = h.kare.lock().unwrap();
    let bos = BTreeMap::new();
    let l = if k.0 == i.adim { &k.1 } else { &bos };
    if (i.acil || l.is_empty()) && !l.contains_key(&i.simdi) {
        return Some(Gorev::Kare(i.simdi));
    }
    {
        let k = h.kucuk.lock().unwrap();
        if let Some(n) = (i.k_bas..=i.k_son).find(|n| !k.contains_key(&(i.duzey, *n))) {
            return Some(Gorev::Kucuk(i.duzey, n));
        }
    }
    let eksik = |a: i64, b: i64| (a..=b).find(|n| !l.contains_key(n));
    eksik(i.simdi.clamp(i.bas, i.son), i.son).or_else(|| eksik(i.bas, i.son)).map(Gorev::Kare)
}