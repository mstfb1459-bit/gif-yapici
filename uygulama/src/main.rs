#![windows_subsystem = "windows"]
//! GIF Yapıcı: videodan ya da ekrandan küçük, temiz GIF.

mod gifle;
mod kaynak;
mod kayit;
mod onizle;
mod pano;
mod yazi;

use corseus_ortak::{
    cam::Alan,
    depo::{self, Depo, Is},
    dil::iki,
    dosya::{self, Neyi},
    egui::{self, pos2, vec2, Align2, Color32, CursorIcon, Id, Key, Modifiers, Rect, Sense, Stroke, TextureHandle, Ui, UiBuilder, WidgetInfo, WidgetType},
    film, ikif,
    image::RgbImage,
    kabuk::{self, sayi, Bilgi, Kabuk, Uygulama},
    tema::{self, kalin, simge_yazi, yazi as harf, Tur},
    ton,
};
use gifle::Plan;
use kaynak::Girdi;
use onizle::{duzey_adim, Istek, Onizle};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf, sync::Arc, time::Instant};
use yazi::Yazi;

static BILGI: Bilgi = Bilgi {
    kimlik: "GifYapici",
    ad: ("GIF Yapıcı", "GIF Maker"),
    surum: env!("CARGO_PKG_VERSION"),
    simge: include_bytes!(concat!(env!("OUT_DIR"), "/simge64.rgba")),
    takim: [0x2A2140, 0x211934, 0x382D54, 0x463968, 0x574A7C, 0xF6F2FF, 0xB6AAD2, 0xFFD23F, 0xFFDF70, 0xFFEFB5, 0x1D1430],
    boy: [980.0, 680.0],
    en_az: [960.0, 560.0],
    tepsili: false,
    yazilar: &[],
};
const BOYLAR: [u32; 5] = [240, 320, 480, 640, 0];
const HIZLAR: [f64; 5] = [0.5, 1.0, 1.5, 2.0, 4.0];
const AKIS: [f64; 4] = [10.0, 15.0, 20.0, 25.0];
const SINIR: [u64; 6] = [0, 2, 5, 8, 10, 15];
const EN_UZUN: f64 = 60.0;
const EN_KISA: f64 = 0.2;
const RENKLER: [u32; 7] = [0xFFFFFF, 0xFFD23F, 0xFF5A5F, 0x4CD4B0, 0x5AA9FF, 0xFF8AD8, 0x111111];
const EN_COK_YAZI: usize = 4;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Secim {
    boy: usize,
    hiz: usize,
    akis: usize,
    kalite: u8,
    sinir: usize,
    git_gel: bool,
    fare: bool,
    son_yer: Option<Alan>,
    yazi: Yazi,
}
impl Default for Secim {
    fn default() -> Self {
        Self { boy: 2, hiz: 1, akis: 1, kalite: 1, sinir: 0, git_gel: false, fare: true, son_yer: None, yazi: Yazi::default() }
    }
}
/// Geri alınabilen kısım.
#[derive(Clone, PartialEq)]
struct Belge {
    bas: f64,
    son: f64,
    kirp: [f32; 4],
    yazilar: Vec<Yazi>,
}
#[derive(Clone, Copy, PartialEq)]
enum Tut {
    Bas,
    Son,
    /// Tutulan yerin seçimin başına uzaklığı.
    Orta(f64),
}
#[derive(Clone, Copy, PartialEq)]
enum Kirpma {
    Kose(usize),
    Orta,
}
struct Acik {
    ad: String,
    yol: Option<PathBuf>,
    girdi: Girdi,
    on: Onizle,
    kunye: Option<film::Kunye>,
    b: Belge,
    geri: Vec<Belge>,
    ileri: Vec<Belge>,
    son_neden: (&'static str, Instant),
    /// Şeritte görünen aralık.
    gor: [f64; 2],
    secili: Option<usize>,
    odakla: bool,
    kirpiyor: bool,
    oran: usize,
    /// GIF'in içinde geçen süre.
    faz: f64,
    oynuyor: bool,
    saat: Instant,
    /// Kenar çekilirken gösterilen film anı.
    bak: Option<f64>,
    tut: Option<Tut>,
    kirp_tut: Option<(Kirpma, [f32; 4], egui::Pos2)>,
    yazi_tut: Option<(f32, f32)>,
    doku: Option<(i64, f64, TextureHandle)>,
    kucuk: HashMap<(i32, i64), TextureHandle>,
    ust: Option<(Vec<Yazi>, [u32; 2], TextureHandle)>,
    tahmin: Option<(Plan, u64)>,
    tahminci: Option<(Plan, Is<Option<u64>>)>,
    degisen: (Option<Plan>, Instant),
    cikarildi: bool,
}
struct Biten {
    yol: PathBuf,
    bayt: u64,
    cik: [u32; 2],
    istenen: [u32; 2],
    sure: f64,
}
struct Program {
    d: Depo<Secim>,
    a: Option<Acik>,
    sec: Option<Is<Vec<PathBuf>>>,
    yer: Option<Is<Option<PathBuf>>>,
    uret: Option<(Is<Result<Biten, String>>, Instant)>,
    biten: Option<Biten>,
    kayit: Option<Is<kayit::Sonuc>>,
    /// Çevrilmemiş kaydın yerine açılmak istenen.
    sirada: Option<Sirada>,
}
enum Sirada {
    Film(PathBuf),
    Kayit,
}

fn main() {
    kabuk::calistir(&BILGI, |k| {
        let mut p = Program { d: Depo::ac(k.veri.join("secim.json")), a: None, sec: None, yer: None, uret: None, biten: None, kayit: None, sirada: None };
        if let Some(y) = std::env::args_os().skip(1).map(PathBuf::from).find(|y| y.is_file()) {
            p.film_ac(y, k);
        }
        p
    });
}

fn ad_ver(c: &egui::Response, ad: impl ToString) {
    let ad = ad.to_string();
    c.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &ad));
}
fn perde<R>(ctx: &egui::Context, id: &str, en: f32, ic: impl FnOnce(&mut Ui) -> R) -> R {
    let e = ctx.screen_rect();
    egui::Area::new(Id::new((id, "arka"))).order(egui::Order::Middle).fixed_pos(e.min).show(ctx, |ui| {
        ui.allocate_rect(e, Sense::click_and_drag());
        ui.painter().rect_filled(e, 0.0, Color32::from_black_alpha(130));
    });
    egui::Area::new(Id::new(id))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            egui::Frame::none().fill(ton::kart()).rounding(14.0).inner_margin(22.0).stroke(Stroke::new(1.0_f32, ton::kenar())).show(ui, |ui| {
                ui.set_width(en);
                ic(ui)
            })
            .inner
        })
        .inner
}
fn boyut(b: u64) -> String {
    if b >= 1 << 20 { format!("{} MB", sayi(b as f64 / 1048576.0, 1)) } else { format!("{} KB", (b / 1024).max(1)) }
}
fn saat(t: f64) -> String {
    let s = t.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}
fn sn(t: f64) -> String {
    ikif!("{} sn", "{} s", sayi(t, 1))
}
fn doku(ctx: &egui::Context, ad: &str, r: &RgbImage) -> TextureHandle {
    ctx.load_texture(ad, egui::ColorImage::from_rgb([r.width() as usize, r.height() as usize], r), egui::TextureOptions::LINEAR)
}
fn hiz_adi(h: f64) -> String {
    if h.fract() == 0.0 { format!("{h:.0}×") } else { format!("{}×", sayi(h, 1)) }
}
/// Altında seçenek listesi açılan düğme; seçilenin sırasını verir.
fn acilir(ui: &mut Ui, ad: &str, simdi: &str, l: &[String], secili: usize) -> Option<usize> {
    let g = ui.painter().layout_no_wrap(ad.into(), harf(12.0), ton::sonuk());
    let s = ui.painter().layout_no_wrap(simdi.into(), kalin(14.0), ton::yazi());
    let en = g.size().x.max(s.size().x + 18.0) + 22.0;
    let (q, r) = ui.allocate_exact_size(vec2(en, 44.0), Sense::click());
    ad_ver(&r, ad);
    let id = r.id.with("liste");
    let acik = ui.memory(|m| m.is_popup_open(id));
    let h = ui.ctx().animate_bool_with_time(r.id.with("h"), r.hovered() || acik, 0.12);
    let p = ui.painter();
    p.rect(q, 10.0, tema::ara(ton::kart(), ton::kart2(), h), Stroke::new(1.0_f32, tema::ara(ton::kenar(), ton::acik(), if acik { 1.0 } else { h * 0.4 })));
    p.galley(q.min + vec2(11.0, 5.0), g, ton::sonuk());
    let y = q.top() + 21.0;
    p.text(pos2(q.left() + 11.0 + s.size().x + 7.0, y + 10.0), Align2::LEFT_CENTER, "\u{E70D}", simge_yazi(8.5), ton::sonuk());
    p.galley(pos2(q.left() + 11.0, y), s, ton::yazi());
    let r = r.on_hover_cursor(CursorIcon::PointingHand);
    if r.clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    let mut sonuc = None;
    egui::popup::popup_above_or_below_widget(ui, id, &r, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(en.max(150.0));
        for (i, m) in l.iter().enumerate() {
            if tema::menu_satiri(ui, if i == secili { "\u{E73E}" } else { "" }, m, i == secili).clicked() {
                sonuc = Some(i);
            }
        }
    });
    sonuc
}

impl Acik {
    fn yeni(ad: String, yol: Option<PathBuf>, girdi: Girdi, ctx: &egui::Context) -> Self {
        Self {
            ad,
            yol,
            on: Onizle::yeni(girdi.clone(), ctx),
            girdi,
            kunye: None,
            b: Belge { bas: 0.0, son: 0.0, kirp: [0.0, 0.0, 1.0, 1.0], yazilar: vec![] },
            geri: vec![],
            ileri: vec![],
            son_neden: ("", Instant::now()),
            gor: [0.0, 1.0],
            secili: None,
            odakla: false,
            kirpiyor: false,
            oran: 0,
            faz: 0.0,
            oynuyor: true,
            saat: Instant::now(),
            bak: None,
            tut: None,
            kirp_tut: None,
            yazi_tut: None,
            doku: None,
            kucuk: HashMap::new(),
            ust: None,
            tahmin: None,
            tahminci: None,
            degisen: (None, Instant::now()),
            cikarildi: false,
        }
    }
    fn kaydi_var(&self) -> bool {
        matches!(self.girdi, Girdi::Kayit(_)) && !self.cikarildi
    }
    /// Değişiklikten hemen önce çağrılır; aynı iş sürerken tek adım sayılır.
    fn degis(&mut self, neden: &'static str) {
        let simdi = Instant::now();
        let ayni = !neden.is_empty() && self.son_neden.0 == neden && simdi.duration_since(self.son_neden.1).as_millis() < 900;
        self.son_neden = (neden, simdi);
        if !ayni {
            self.geri.push(self.b.clone());
            if self.geri.len() > 200 {
                self.geri.remove(0);
            }
        }
        self.ileri.clear();
    }
    fn geri_al(&mut self, ileri: bool) {
        let (a, b) = if ileri { (&mut self.ileri, &mut self.geri) } else { (&mut self.geri, &mut self.ileri) };
        if let Some(x) = a.pop() {
            b.push(std::mem::replace(&mut self.b, x));
            self.secili = self.secili.filter(|s| *s < self.b.yazilar.len());
            self.son_neden.0 = "";
            self.goster_secimi();
        }
    }
    fn sure(&self) -> f64 {
        self.kunye.map_or(1.0, |k| k.sure.max(0.05))
    }
    fn goster_secimi(&mut self) {
        let en = self.gor[1] - self.gor[0];
        if self.b.bas < self.gor[0] || self.b.son > self.gor[1] {
            let en = en.max((self.b.son - self.b.bas) * 1.3).min(self.sure());
            let bas = ((self.b.bas + self.b.son - en) / 2.0).clamp(0.0, self.sure() - en);
            self.gor = [bas, bas + en];
        }
    }
    fn plan(&self, s: &Secim) -> Plan {
        let k = self.kunye.unwrap_or_default();
        let kr = self.b.kirp;
        let (en, boy) = (k.en as f64 * (kr[2] - kr[0]) as f64, k.boy as f64 * (kr[3] - kr[1]) as f64);
        let uzun = BOYLAR[s.boy.min(4)];
        let o = if uzun == 0 { 1.0 } else { (uzun as f64 / en.max(boy)).min(1.0) };
        Plan {
            bas: self.b.bas,
            son: self.b.son,
            hiz: HIZLAR[s.hiz.min(4)],
            fps: AKIS[s.akis.min(3)],
            kirp: kr,
            cik: [en, boy].map(|x| ((x * o).round() as u32).max(16)),
            gidis_donus: s.git_gel,
            yazilar: if self.b.yazilar.iter().all(|y| y.metin.trim().is_empty()) { vec![] } else { self.b.yazilar.clone() },
            kalite: s.kalite,
            sinir: SINIR[s.sinir.min(5)] * 1_000_000,
        }
    }
    /// GIF'in `faz` anında görünen film anı.
    fn film_ani(&self, p: &Plan) -> f64 {
        let (n, t) = (p.kare(), p.toplam());
        let i = ((self.faz * p.fps) as usize).min(t - 1);
        p.bas + if i < n { i } else { 2 * n - 2 - i } as f64 * p.adim()
    }
    fn ilerle(&mut self, p: &Plan, ctx: &egui::Context) {
        let gecen = self.saat.elapsed().as_secs_f64().min(0.25);
        self.saat = Instant::now();
        if !self.oynuyor || self.bak.is_some() || self.kirpiyor {
            return;
        }
        let eski = self.faz;
        self.faz += gecen;
        if self.faz >= p.sure() {
            self.faz = 0.0;
        }
        let no = (self.film_ani(p) / p.adim()).round() as i64;
        if self.on.kare(p.adim(), no).is_none() {
            // Kare hazır değil: saat onu bekler.
            self.faz = eski;
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
            return;
        }
        let sonraki = ((self.faz * p.fps).floor() + 1.0) / p.fps - self.faz;
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(sonraki.max(0.004)));
    }
    fn dondur(&mut self, t: f64, p: &Plan) {
        self.oynuyor = false;
        self.faz = ((t - p.bas) / p.adim()).round().clamp(0.0, (p.kare() - 1) as f64) / p.fps + 0.0005;
    }
}

impl Program {
    fn film_ac(&mut self, y: PathBuf, k: &mut Kabuk) {
        if self.a.as_ref().is_some_and(|a| a.kaydi_var()) {
            self.sirada = Some(Sirada::Film(y));
            self.kayit_sor(k);
            return;
        }
        self.a = None;
        self.a = Some(Acik::yeni(dosya::ad(&y), Some(y.clone()), Girdi::Film(y), &k.ctx));
    }
    fn kayit_sor(&self, k: &mut Kabuk) {
        k.sor(1, iki("Kaydın silinsin mi?", "Discard your recording?"), iki("Son ekran kaydını daha GIF yapmadın. Devam edersen kaybolur.", "You haven't turned the last recording into a GIF yet. It will be lost."), iki("Devam et", "Continue"));
    }
    fn film_sec(&mut self, k: &Kabuk) {
        if self.sec.is_none() {
            self.sec = Some(k.sec(iki("Video seç", "Choose a video"), (iki("Videolar", "Videos"), film::SUZGEC), Neyi::Tek));
        }
    }
    fn kaydi_baslat(&mut self, k: &mut Kabuk) {
        if self.kayit.is_some() || self.uret.is_some() {
            return;
        }
        if self.a.as_ref().is_some_and(|a| a.kaydi_var()) {
            self.sirada = Some(Sirada::Kayit);
            self.kayit_sor(k);
            return;
        }
        if let Some(a) = &mut self.a {
            a.oynuyor = false;
        }
        let a = kayit::Ayar { fare: self.d.fare, son_yer: self.d.son_yer, pencere: k.sahip };
        self.kayit = Some(Is::basla(&k.ctx, move |p| kayit::calis(a, p)));
    }
    fn gif_yap(&mut self, k: &Kabuk) {
        let Some(a) = self.a.as_mut().filter(|a| a.kunye.is_some()) else { return };
        if self.yer.is_some() || self.uret.is_some() || self.biten.is_some() || self.kayit.is_some() {
            return;
        }
        a.kirpiyor = false;
        let ad = a.yol.as_ref().and_then(|y| y.file_stem()).map_or_else(|| iki("Ekran kaydı", "Screen recording").to_string(), |s| s.to_string_lossy().into_owned());
        self.yer = Some(k.kaydet_yeri(iki("GIF'i kaydet", "Save the GIF"), &ad, "GIF", "gif"));
    }
    fn uretmeye_basla(&mut self, y: PathBuf, k: &Kabuk) {
        let Some(a) = &mut self.a else { return };
        a.oynuyor = false;
        let (g, p) = (a.girdi.clone(), a.plan(&self.d));
        self.uret = Some((
            Is::basla(&k.ctx, move |pay| {
                let (v, cik) = gifle::uret(&g, &p, pay)?;
                depo::guvenli_yaz(&y, &v).map_err(|e| e.to_string())?;
                Ok(Biten { yol: y, bayt: v.len() as u64, cik, istenen: p.cik, sure: p.sure() })
            }),
            Instant::now(),
        ));
    }

    fn tuslar(&mut self, k: &mut Kabuk) {
        let c = k.ctx.clone();
        if k.soru_acik() || self.uret.is_some() || self.kayit.is_some() || c.memory(|m| m.any_popup_open()) {
            return;
        }
        let bas = |m, t| c.input_mut(|i| i.consume_key(m, t));
        if self.biten.is_some() {
            if bas(Modifiers::NONE, Key::Escape) || bas(Modifiers::NONE, Key::Enter) {
                self.biten = None;
            }
            return;
        }
        if bas(Modifiers::COMMAND, Key::O) {
            self.film_sec(k);
        }
        if bas(Modifiers::COMMAND, Key::R) {
            self.kaydi_baslat(k);
        }
        if bas(Modifiers::COMMAND, Key::S) {
            self.gif_yap(k);
        }
        let s = self.d.clone();
        let Some(a) = &mut self.a else { return };
        if bas(Modifiers::NONE, Key::Escape) {
            a.kirpiyor = false;
            a.secili = None;
        }
        if c.wants_keyboard_input() {
            return;
        }
        if bas(Modifiers::COMMAND, Key::Z) {
            a.geri_al(false);
        }
        if bas(Modifiers::COMMAND, Key::Y) {
            a.geri_al(true);
        }
        if bas(Modifiers::NONE, Key::Delete) {
            if let Some(i) = a.secili.take() {
                a.degis("");
                a.b.yazilar.remove(i);
            }
        }
        if bas(Modifiers::NONE, Key::Space) {
            a.oynuyor = !a.oynuyor;
        }
        let p = a.plan(&s);
        for (t, y) in [(Key::ArrowLeft, -1.0), (Key::ArrowRight, 1.0)] {
            if bas(Modifiers::NONE, t) {
                let f = a.film_ani(&p) + y * p.adim();
                a.dondur(f, &p);
            }
        }
    }

    fn karsila(&mut self, ui: &mut Ui, k: &mut Kabuk) {
        let r = ui.max_rect();
        let c = r.center();
        let p = ui.painter();
        // Küçük örnek: film şeridinde sarı seçim.
        let s = Rect::from_center_size(pos2(c.x, c.y - 96.0), vec2(420.0, 56.0));
        for i in 0..7 {
            let q = Rect::from_min_size(pos2(s.left() + i as f32 * 60.0, s.top()), vec2(58.0, 56.0));
            p.rect_filled(q, 5.0, ton::kart());
            let a = i as f32 * 0.55;
            p.circle_filled(pos2(q.center().x + (a - 1.6) * 9.0, q.center().y - (a.sin() * 12.0)), 7.0, if (2..5).contains(&i) { ton::acik() } else { ton::kart2() });
        }
        p.rect_stroke(Rect::from_min_size(pos2(s.left() + 118.0, s.top() - 3.0), vec2(182.0, 62.0)), 8.0, Stroke::new(4.0_f32, ton::bakir()));
        p.text(pos2(c.x, c.y - 24.0), Align2::CENTER_CENTER, iki("Videodan ya da ekrandan GIF yap", "Make a GIF from a video or your screen"), kalin(24.0), ton::yazi());
        p.text(pos2(c.x, c.y + 10.0), Align2::CENTER_CENTER, iki("Videoyu buraya bırak ya da ekranını kaydet.", "Drop a video here or record your screen."), harf(15.0), ton::sonuk());
        ui.allocate_new_ui(UiBuilder::new().max_rect(Rect::from_center_size(pos2(c.x, c.y + 62.0), vec2(376.0, 44.0))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if tema::dugme(ui, "\u{E8B2}", iki("Video aç", "Open video"), Tur::Ana, 44.0, 183.0).clicked() {
                self.film_sec(k);
            }
            if tema::dugme(ui, "\u{E7C8}", iki("Ekranı kaydet", "Record screen"), Tur::Yan, 44.0, 183.0).clicked() {
                self.kaydi_baslat(k);
            }
        });
    }

    fn ekran(&mut self, ui: &mut Ui, r: Rect) {
        let s = self.d.clone();
        let Some(a) = &mut self.a else { return };
        let Some(ky) = a.kunye else {
            ui.painter().text(r.center(), Align2::CENTER_CENTER, iki("Video açılıyor…", "Opening the video…"), harf(16.0), ton::sonuk());
            return;
        };
        let c = ui.ctx().clone();
        let p = a.plan(&s);
        a.ilerle(&p, &c);
        let t = a.bak.unwrap_or_else(|| a.film_ani(&p));
        let no = (t / p.adim()).round() as i64;
        // Bekleyen kareyi hazırlat, eldekini göster.
        if a.doku.as_ref().is_none_or(|d| d.0 != no || d.1 != p.adim()) {
            if let Some((n, r)) = a.on.yakin(p.adim(), no) {
                let g = egui::ColorImage::from_rgb([r.width() as usize, r.height() as usize], &r);
                match &mut a.doku {
                    Some(d) => {
                        d.2.set(g, egui::TextureOptions::LINEAR);
                        (d.0, d.1) = (n, p.adim());
                    }
                    None => a.doku = Some((n, p.adim(), c.load_texture("kare", g, egui::TextureOptions::LINEAR))),
                }
            }
        }
        let kr = if a.kirpiyor { [0.0, 0.0, 1.0, 1.0] } else { a.b.kirp };
        let oran = ky.en as f32 * (kr[2] - kr[0]) / (ky.boy as f32 * (kr[3] - kr[1]));
        let al = r.shrink2(vec2(16.0, 4.0));
        let boy = if al.width() / al.height() > oran { vec2(al.height() * oran, al.height()) } else { vec2(al.width(), al.width() / oran) };
        let q = Rect::from_center_size(al.center(), boy);
        let pt = ui.painter().clone();
        pt.rect_filled(q, 0.0, Color32::from_rgb(10, 7, 18));
        if let Some(d) = &a.doku {
            pt.image(d.2.id(), q, Rect::from_min_max(pos2(kr[0], kr[1]), pos2(kr[2], kr[3])), Color32::WHITE);
        }
        if a.kirpiyor {
            Self::kirp_ciz(ui, a, q, ky);
            return;
        }
        let ic = ui.interact(q, Id::new("resim"), Sense::click());
        ad_ver(&ic, iki("Önizleme", "Preview"));
        // Yazılar GIF'e basılanla aynı çizimden gelir.
        let ppp = c.pixels_per_point();
        let olcu = [(q.width() * ppp).round().max(1.0) as u32, (q.height() * ppp).round().max(1.0) as u32];
        if a.ust.as_ref().is_none_or(|u| u.0 != a.b.yazilar || u.1 != olcu) {
            let pm = yazi::ciz(&a.b.yazilar, olcu);
            let g = pm.map_or_else(|| egui::ColorImage::new([1, 1], Color32::TRANSPARENT), |pm| egui::ColorImage::from_rgba_premultiplied([olcu[0] as usize, olcu[1] as usize], pm.data()));
            a.ust = Some((a.b.yazilar.clone(), olcu, c.load_texture("ust", g, egui::TextureOptions::LINEAR)));
        }
        if let Some(u) = a.ust.as_ref().filter(|_| !a.b.yazilar.is_empty()) {
            pt.image(u.2.id(), q, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        let mut bosluga = ic.clicked();
        for i in 0..a.b.yazilar.len() {
            let k = yazi::kutu(&a.b.yazilar[i], olcu);
            let kq = Rect::from_min_max(q.min + vec2(k[0], k[1]) * q.size(), q.min + vec2(k[2], k[3]) * q.size());
            let r = ui.interact(kq, Id::new(("yazi", i)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::Move);
            ad_ver(&r, ikif!("Yazı {}", "Text {}", i + 1));
            if r.clicked() || r.drag_started() {
                a.secili = Some(i);
                bosluga = false;
            }
            if r.drag_started() {
                a.degis("");
                a.yazi_tut = r.interact_pointer_pos().map(|f| {
                    let o = kq.center();
                    (o.x - f.x, o.y - f.y)
                });
            }
            if let (true, Some(t), Some(f)) = (r.dragged(), a.yazi_tut, r.interact_pointer_pos()) {
                let mut x = (f.x + t.0 - q.left()) / q.width();
                if (x - 0.5).abs() * q.width() < 7.0 {
                    x = 0.5;
                    pt.vline(q.center().x, q.y_range(), Stroke::new(1.0_f32, ton::bakir()));
                }
                let y = &mut a.b.yazilar[i];
                y.x = x.clamp(0.0, 1.0);
                y.y = ((f.y + t.1 - q.top()) / q.height()).clamp(0.0, 1.0);
            }
            if a.secili == Some(i) || r.hovered() {
                pt.rect_stroke(kq, 5.0, Stroke::new(if a.secili == Some(i) { 2.0_f32 } else { 1.0 }, ton::bakir()));
            }
        }
        if bosluga {
            if a.secili.is_some() {
                a.secili = None;
            } else {
                a.oynuyor = !a.oynuyor;
            }
        }
        if !a.oynuyor && a.bak.is_none() {
            let o = q.center();
            if a.secili.is_none() {
                pt.circle_filled(o, 27.0, Color32::from_black_alpha(150));
                pt.text(o + vec2(2.0, 0.0), Align2::CENTER_CENTER, "\u{E768}", simge_yazi(22.0), Color32::WHITE);
            }
        }
        if a.on.kare(p.adim(), no).is_none() {
            let o = q.right_top() + vec2(-14.0, 14.0);
            pt.circle_filled(o, 5.0, ton::bakir().gamma_multiply(0.4 + 0.6 * ((c.input(|i| i.time) * 5.0).sin() as f32).abs()));
        }
    }
    fn kirp_ciz(ui: &mut Ui, a: &mut Acik, q: Rect, ky: film::Kunye) {
        let k = a.b.kirp;
        let s = Rect::from_min_max(q.min + vec2(k[0], k[1]) * q.size(), q.min + vec2(k[2], k[3]) * q.size());
        let p = ui.painter().clone();
        let kara = Color32::from_black_alpha(150);
        for d in [Rect::from_min_max(q.min, pos2(q.right(), s.top())), Rect::from_min_max(pos2(q.left(), s.bottom()), q.max), Rect::from_min_max(pos2(q.left(), s.top()), s.left_bottom()), Rect::from_min_max(s.right_top(), pos2(q.right(), s.bottom()))] {
            p.rect_filled(d, 0.0, kara);
        }
        for i in 1..3 {
            let f = i as f32 / 3.0;
            let c = Stroke::new(1.0_f32, Color32::from_white_alpha(60));
            p.vline(s.left() + s.width() * f, s.y_range(), c);
            p.hline(s.x_range(), s.top() + s.height() * f, c);
        }
        p.rect_stroke(s, 0.0, Stroke::new(2.0_f32, ton::bakir()));
        let kose = [s.left_top(), s.right_top(), s.right_bottom(), s.left_bottom()];
        for x in kose {
            p.rect_filled(Rect::from_center_size(x, vec2(12.0, 12.0)), 3.0, ton::bakir());
        }
        let r = ui.interact(q.expand(8.0), Id::new("kirp"), Sense::click_and_drag());
        ad_ver(&r, iki("Kırpma alanı", "Crop area"));
        let ne = |f: egui::Pos2| kose.iter().position(|x| x.distance(f) < 18.0).map(Kirpma::Kose).or_else(|| s.contains(f).then_some(Kirpma::Orta));
        if let Some(n) = r.hover_pos().and_then(ne) {
            ui.ctx().set_cursor_icon(match n {
                Kirpma::Orta => CursorIcon::Move,
                Kirpma::Kose(i) => if i % 2 == 0 { CursorIcon::ResizeNwSe } else { CursorIcon::ResizeNeSw },
            });
        }
        if r.drag_started() {
            let f = ui.input(|i| i.pointer.press_origin()).unwrap_or(s.min);
            a.kirp_tut = ne(f).map(|n| (n, k, f));
            if a.kirp_tut.is_some() {
                a.degis("");
            }
        }
        if !r.dragged() {
            a.kirp_tut = None;
        }
        let (Some((n, e, b)), Some(f)) = (a.kirp_tut, r.interact_pointer_pos()) else { return };
        let d = (f - b) / q.size();
        a.b.kirp = match n {
            Kirpma::Orta => {
                let (x, y) = (d.x.clamp(-e[0], 1.0 - e[2]), d.y.clamp(-e[1], 1.0 - e[3]));
                [e[0] + x, e[1] + y, e[2] + x, e[3] + y]
            }
            Kirpma::Kose(i) => {
                let (sol, ust) = (i == 0 || i == 3, i < 2);
                // Karşı köşe yerinde durur.
                let (sx, sy) = (if sol { e[2] } else { e[0] }, if ust { e[3] } else { e[1] });
                let (mut x, mut y) = (if sol { e[0] } else { e[2] } + d.x, if ust { e[1] } else { e[3] } + d.y);
                let en_az = 0.08;
                x = if sol { x.clamp(0.0, sx - en_az) } else { x.clamp(sx + en_az, 1.0) };
                y = if ust { y.clamp(0.0, sy - en_az) } else { y.clamp(sy + en_az, 1.0) };
                if let Some(o) = oran(a.oran) {
                    let o = o * ky.boy as f32 / ky.en as f32;
                    let (mut w, mut h) = ((x - sx).abs(), (y - sy).abs());
                    if w / h > o { w = h * o } else { h = w / o }
                    x = if sol { sx - w } else { sx + w };
                    y = if ust { sy - h } else { sy + h };
                }
                [x.min(sx), y.min(sy), x.max(sx), y.max(sy)]
            }
        };
    }

    fn ayar_sirasi(&mut self, ui: &mut Ui) {
        let mut s = self.d.clone();
        let Some(a) = &mut self.a else { return };
        let Some(ky) = a.kunye else { return };
        ui.spacing_mut().item_spacing.x = 8.0;
        if a.kirpiyor {
            let l = [iki("Serbest", "Free"), iki("Kare", "Square"), iki("Dikey 9:16", "Tall 9:16"), iki("Yatay 16:9", "Wide 16:9")];
            for (i, m) in l.iter().enumerate() {
                if kabuk::cip(ui, m, a.oran == i, 40.0).clicked() {
                    a.oran = i;
                    if let Some(o) = oran(i) {
                        a.degis("");
                        // Ortası aynı kalan, filme sığan en büyük alan.
                        let o = o * ky.boy as f32 / ky.en as f32;
                        let (w, h) = if o > 1.0 { (1.0, 1.0 / o) } else { (o, 1.0) };
                        let k = a.b.kirp;
                        let x = ((k[0] + k[2] - w) / 2.0).clamp(0.0, 1.0 - w);
                        let y = ((k[1] + k[3] - h) / 2.0).clamp(0.0, 1.0 - h);
                        a.b.kirp = [x, y, x + w, y + h];
                    }
                }
            }
            if tema::dugme(ui, "\u{E777}", iki("Bütün resim", "Whole picture"), Tur::Sade, 40.0, 0.0).clicked() && a.b.kirp != [0.0, 0.0, 1.0, 1.0] {
                a.degis("");
                a.b.kirp = [0.0, 0.0, 1.0, 1.0];
                a.oran = 0;
            }
            if tema::dugme(ui, "\u{E73E}", iki("Tamam", "Done"), Tur::Ana, 40.0, 110.0).clicked() {
                a.kirpiyor = false;
            }
            return;
        }
        if let Some(i) = a.secili.filter(|i| *i < a.b.yazilar.len()) {
            Self::yazi_sirasi(ui, a, i, &mut s);
            if s.yazi != self.d.yazi {
                self.d.yaz().yazi = s.yazi;
            }
            return;
        }
        let kr = a.b.kirp;
        let uzun = (ky.en as f32 * (kr[2] - kr[0])).max(ky.boy as f32 * (kr[3] - kr[1])).round() as u32;
        let ad = |i: usize| match BOYLAR[i] {
            0 => iki("Aslı gibi", "Original").to_string(),
            b => ikif!("{} piksel", "{} pixels", b),
        };
        let mut degisti = false;
        let mut sor = |ui: &mut Ui, ad: &str, simdi: &str, l: &[String], x: &mut usize| {
            if let Some(i) = acilir(ui, ad, simdi, l, *x) {
                *x = i;
                degisti = true;
            }
        };
        let simdi = if BOYLAR[s.boy.min(4)] == 0 || BOYLAR[s.boy.min(4)] >= uzun { ikif!("{} piksel", "{} pixels", uzun) } else { ad(s.boy) };
        sor(ui, iki("Boy", "Size"), &simdi, &(0..5).map(ad).collect::<Vec<_>>(), &mut s.boy);
        sor(ui, iki("Hız", "Speed"), &hiz_adi(HIZLAR[s.hiz.min(4)]), &HIZLAR.map(hiz_adi), &mut s.hiz);
        let akis = |f: f64| ikif!("{} kare", "{} fps", f as u32);
        sor(ui, iki("Akıcılık", "Smoothness"), &akis(AKIS[s.akis.min(3)]), &AKIS.map(akis), &mut s.akis);
        let kl = [iki("Küçük dosya", "Small file"), iki("Dengeli", "Balanced"), iki("En güzel", "Best looking")].map(String::from);
        let mut q = s.kalite.min(2) as usize;
        sor(ui, iki("Kalite", "Quality"), &kl[q].clone(), &kl, &mut q);
        s.kalite = q as u8;
        let sl = SINIR.map(|x| if x == 0 { iki("Sınır yok", "No limit").to_string() } else { ikif!("En çok {} MB", "Up to {} MB", x) });
        sor(ui, iki("Dosya boyutu", "File size"), &sl[s.sinir.min(5)].clone(), &sl, &mut s.sinir);
        ui.add_space(2.0);
        if tema::dugme(ui, "\u{E8AB}", iki("Git gel", "Boomerang"), if s.git_gel { Tur::Ana } else { Tur::Yan }, 44.0, 0.0).on_hover_text(iki("Sona gelince geri sarar", "Plays forward, then backward")).clicked() {
            s.git_gel = !s.git_gel;
            degisti = true;
        }
        let kirpik = a.b.kirp != [0.0, 0.0, 1.0, 1.0];
        if tema::dugme(ui, "\u{E7A8}", iki("Kırp", "Crop"), if kirpik { Tur::Ana } else { Tur::Yan }, 44.0, 0.0).clicked() {
            a.kirpiyor = true;
        }
        if tema::dugme(ui, "\u{E8D2}", iki("Yazı ekle", "Add text"), Tur::Yan, 44.0, 0.0).clicked() && a.b.yazilar.len() < EN_COK_YAZI {
            a.degis("");
            let mut y = s.yazi.clone();
            y.metin = iki("YAZIN BURAYA", "YOUR TEXT").into();
            // Üst üste binmesin: her yeni yazı boş kalan yere gelir.
            (y.x, y.y) = (0.5, [0.86, 0.14, 0.5, 0.32].into_iter().find(|y| a.b.yazilar.iter().all(|z| (z.y - y).abs() > 0.1)).unwrap_or(0.68));
            a.b.yazilar.push(y);
            a.secili = Some(a.b.yazilar.len() - 1);
            a.odakla = true;
        }
        if degisti {
            a.faz = 0.0;
            *self.d.yaz() = s;
        }
    }
    fn yazi_sirasi(ui: &mut Ui, a: &mut Acik, i: usize, s: &mut Secim) {
        let mut y = a.b.yazilar[i].clone();
        let id = Id::new("yazi metni");
        let r = tema::kutu(ui, id, &mut y.metin, iki("Yazını yaz", "Type your text"), 220.0, 80);
        if std::mem::take(&mut a.odakla) {
            r.request_focus();
            let mut d = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            d.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(y.metin.chars().count()))));
            d.store(ui.ctx(), id);
        }
        let l = [iki("Kalın", "Heavy"), iki("Afiş", "Poster"), iki("Çizgi roman", "Comic"), iki("Düz", "Plain")].map(String::from);
        if let Some(n) = acilir(ui, iki("Yazı tipi", "Font"), &l[y.yuz.min(3) as usize].clone(), &l, y.yuz as usize) {
            y.yuz = n as u8;
        }
        let mut b = (y.boy * 100.0).round() as u32;
        if tema::sayac(ui, &mut b, 5, 40, 1, iki("Yazı boyu", "Text size"), |b| b.to_string()) {
            y.boy = b as f32 / 100.0;
        }
        ui.add_space(4.0);
        for c in RENKLER {
            let (q, r) = ui.allocate_exact_size(vec2(24.0, 40.0), Sense::click());
            ad_ver(&r, ikif!("Renk {:06X}", "Colour {:06X}", c));
            let o = if y.renk == c { 11.0 } else { 9.0 };
            ui.painter().circle(q.center(), o, ton::renk(c), Stroke::new(if y.renk == c { 3.0_f32 } else { 1.0 }, if y.renk == c { ton::acik() } else { ton::kenar() }));
            if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                y.renk = c;
            }
            ui.add_space(-6.0);
        }
        ui.add_space(8.0);
        if tema::ikon_dugme(ui, "\u{E8D3}", iki("Arkasına kutu koy", "Box behind the text"), Tur::Yan, 40.0, y.kutulu).clicked() {
            y.kutulu = !y.kutulu;
        }
        if tema::ikon_dugme(ui, tema::ikon::SIL, iki("Yazıyı sil", "Delete text"), Tur::Yan, 40.0, false).clicked() {
            a.degis("");
            a.b.yazilar.remove(i);
            a.secili = None;
            return;
        }
        if tema::dugme(ui, "\u{E73E}", iki("Tamam", "Done"), Tur::Ana, 40.0, 0.0).clicked() {
            a.secili = None;
        }
        if y != a.b.yazilar[i] {
            a.degis("yazi");
            s.yazi = Yazi { metin: String::new(), ..y.clone() };
            a.b.yazilar[i] = y;
        }
    }

    fn serit(&mut self, ui: &mut Ui, r: Rect) {
        let s = self.d.clone();
        let Some(a) = &mut self.a else { return };
        let Some(ky) = a.kunye else { return };
        let c = ui.ctx().clone();
        let (sure, p) = (a.sure(), a.plan(&s));
        let uzun = sure > a.gor[1] - a.gor[0] + 0.01;
        let q = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() - if uzun { 20.0 } else { 0.0 }));
        let en = a.gor[1] - a.gor[0];
        let x = |t: f64| q.left() + ((t - a.gor[0]) / en) as f32 * q.width();
        let ic = ui.interact(q.expand2(vec2(8.0, 4.0)), Id::new("serit"), Sense::click_and_drag());
        ad_ver(&ic, iki("Film şeridi", "Film strip"));
        let (xb, xs) = (x(a.b.bas), x(a.b.son));
        let ne = |f: egui::Pos2| {
            // Kısa seçimde de iki kenar ayrı tutulabilsin.
            let pay = ((xs - xb) * 0.3).clamp(4.0, 12.0);
            if f.x > xb - 14.0 && f.x < xb + pay {
                Some(Tut::Bas)
            } else if f.x > xs - pay && f.x < xs + 14.0 {
                Some(Tut::Son)
            } else if f.x >= xb && f.x <= xs {
                Some(Tut::Orta(0.0))
            } else {
                None
            }
        };
        let an = |f: f32, g: [f64; 2]| g[0] + ((f - q.left()) / q.width()) as f64 * (g[1] - g[0]);
        if let Some(n) = ic.hover_pos().filter(|_| a.tut.is_none()).map(ne) {
            c.set_cursor_icon(match n {
                Some(Tut::Orta(_)) => CursorIcon::Grab,
                Some(_) => CursorIcon::ResizeHorizontal,
                None => CursorIcon::PointingHand,
            });
        }
        if ic.drag_started() {
            let f = ui.input(|i| i.pointer.press_origin()).unwrap_or(q.min);
            let t = an(f.x, a.gor);
            a.degis("");
            a.tut = Some(match ne(f) {
                Some(Tut::Orta(_)) => Tut::Orta(t - a.b.bas),
                Some(n) => n,
                None => {
                    // Boş yerden çekmek yeni seçim çizer.
                    let t = t.clamp(0.0, sure - EN_KISA);
                    (a.b.bas, a.b.son) = (t, t + EN_KISA);
                    Tut::Son
                }
            });
        }
        if ic.clicked() {
            if let Some(f) = ic.interact_pointer_pos() {
                let t = an(f.x, a.gor);
                if t >= a.b.bas && t <= a.b.son {
                    a.dondur(t, &p);
                } else {
                    a.degis("");
                    let u = a.b.son - a.b.bas;
                    a.b.bas = (t - u / 2.0).clamp(0.0, sure - u);
                    a.b.son = a.b.bas + u;
                    a.faz = 0.0;
                }
            }
        }
        if let (Some(tut), Some(f)) = (a.tut.filter(|_| ic.dragged()), ic.interact_pointer_pos()) {
            // Kenara dayanınca şerit kayar.
            let tas = if f.x < q.left() { f.x - q.left() } else if f.x > q.right() { f.x - q.right() } else { 0.0 };
            if tas != 0.0 && uzun {
                let d = (tas as f64 * 0.02).clamp(-1.5, 1.5) * en * ui.input(|i| i.stable_dt).min(0.05) as f64 * 2.0;
                let b = (a.gor[0] + d).clamp(0.0, sure - en);
                a.gor = [b, b + en];
                c.request_repaint();
            }
            let t = an(f.x.clamp(q.left(), q.right()), a.gor);
            match tut {
                Tut::Bas => {
                    a.b.bas = t.clamp((a.b.son - EN_UZUN).max(0.0), a.b.son - EN_KISA);
                    a.bak = Some(a.b.bas);
                }
                Tut::Son => {
                    a.b.son = t.clamp(a.b.bas + EN_KISA, (a.b.bas + EN_UZUN).min(sure));
                    a.bak = Some(a.b.son - p.adim().min(a.b.son - a.b.bas));
                }
                Tut::Orta(d) => {
                    let u = a.b.son - a.b.bas;
                    a.b.bas = (t - d).clamp(0.0, sure - u);
                    a.b.son = a.b.bas + u;
                    a.bak = Some(a.b.bas);
                }
            }
            c.set_cursor_icon(if matches!(tut, Tut::Orta(_)) { CursorIcon::Grabbing } else { CursorIcon::ResizeHorizontal });
        } else if a.tut.take().is_some() {
            a.bak = None;
            a.faz = 0.0;
            a.oynuyor = true;
        }
        // Tekerlek: yakınlaş, uzaklaş.
        if ic.contains_pointer() {
            let (d, f) = ui.input(|i| (i.smooth_scroll_delta.y + i.smooth_scroll_delta.x, i.pointer.hover_pos()));
            if let (true, Some(f)) = (d != 0.0, f) {
                let yeni = (en * (-d as f64 * 0.004).exp()).clamp(1.0f64.min(sure), sure);
                let t = an(f.x, a.gor);
                let o = (t - a.gor[0]) / en;
                let b = (t - o * yeni).clamp(0.0, sure - yeni);
                a.gor = [b, b + yeni];
            }
        }
        // Resimler
        let g = a.gor;
        let en = g[1] - g[0];
        let x = |t: f64| q.left() + ((t - g[0]) / en) as f32 * q.width();
        let pt = ui.painter_at(q.expand(6.0));
        let ry = Rect::from_min_max(q.min + vec2(0.0, 4.0), q.max - vec2(0.0, 4.0));
        pt.rect_filled(ry, 6.0, ton::kart());
        let kw = (ry.height() * ky.en as f32 / ky.boy as f32).clamp(24.0, 160.0);
        let yuva = en * kw as f64 / q.width() as f64;
        let duzey = (yuva / 0.05).log2().floor().max(0.0) as i32;
        let da = duzey_adim(duzey);
        let no = |m: i64| ((m as f64 * yuva).min(sure) / da).round() as i64;
        let (m0, m1) = ((g[0] / yuva).floor() as i64, (g[1] / yuva).ceil() as i64);
        let ip = ui.painter_at(ry);
        for m in m0..m1 {
            let n = no(m);
            if !a.kucuk.contains_key(&(duzey, n)) {
                if let Some(r) = a.on.kucuk(duzey, n) {
                    if a.kucuk.len() > 400 {
                        a.kucuk.clear();
                    }
                    a.kucuk.insert((duzey, n), doku(&c, "kucuk", &r));
                }
            }
            if let Some(d) = a.kucuk.get(&(duzey, n)) {
                let x0 = x(m as f64 * yuva);
                let k = Rect::from_min_max(pos2(x0, ry.top()), pos2((x0 + kw).min(x(sure)), ry.bottom()));
                // Resim yuvayı doldurur, oranı bozulmaz.
                let o = (ky.en as f32 / ky.boy as f32) / (kw / ry.height());
                let (w, h) = if o > 1.0 { (0.5 / o, 0.5) } else { (0.5, 0.5 * o) };
                ip.image(d.id(), k, Rect::from_min_max(pos2(0.5 - w, 0.5 - h), pos2(0.5 - w + 2.0 * w * k.width() / kw, 0.5 + h)), Color32::WHITE);
            }
        }
        // Seçim
        let sr = Rect::from_min_max(pos2(x(a.b.bas), q.top() + 1.0), pos2(x(a.b.son), q.bottom() - 1.0));
        let los = ton::zemin().gamma_multiply(0.66);
        ip.rect_filled(Rect::from_min_max(ry.min, pos2(sr.left(), ry.bottom())), 0.0, los);
        ip.rect_filled(Rect::from_min_max(pos2(sr.right(), ry.top()), ry.max), 0.0, los);
        let an = a.bak.unwrap_or_else(|| a.film_ani(&p));
        let ix = x(an).clamp(sr.left(), sr.right());
        pt.vline(ix, ry.y_range(), Stroke::new(2.0_f32, Color32::WHITE));
        pt.rect_stroke(sr, 7.0, Stroke::new(4.0_f32, ton::bakir()));
        if sr.width() > 26.0 {
            for x in [sr.left(), sr.right()] {
                pt.rect_filled(Rect::from_center_size(pos2(x, sr.center().y), vec2(8.0, 24.0)), 4.0, ton::bakir());
            }
        }
        // Bütün film
        if uzun {
            let b = Rect::from_min_max(pos2(r.left(), r.bottom() - 12.0), pos2(r.right(), r.bottom() - 4.0));
            let br = ui.interact(b.expand2(vec2(0.0, 5.0)), Id::new("butun"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
            ad_ver(&br, iki("Bütün film", "Whole film"));
            let p = ui.painter();
            let y = |t: f64| b.left() + (t / sure) as f32 * b.width();
            p.rect_filled(b, 4.0, ton::kart());
            p.rect_filled(Rect::from_min_max(pos2(y(g[0]), b.top()), pos2(y(g[1]).max(y(g[0]) + 6.0), b.bottom())), 4.0, ton::kenar());
            p.rect_filled(Rect::from_min_max(pos2(y(a.b.bas), b.top()), pos2(y(a.b.son).max(y(a.b.bas) + 3.0), b.bottom())), 3.0, ton::bakir());
            if let Some(f) = br.interact_pointer_pos().filter(|_| br.clicked() || br.dragged()) {
                // Seçim de oraya gider: uzun filmde tek hareketle yer bulunur.
                a.degis("butun");
                let t = ((f.x - b.left()) / b.width()).clamp(0.0, 1.0) as f64 * sure;
                let u = a.b.son - a.b.bas;
                a.b.bas = (t - u / 2.0).clamp(0.0, sure - u);
                a.b.son = a.b.bas + u;
                let gb = (t - en / 2.0).clamp(0.0, sure - en);
                a.gor = [gb, gb + en];
                a.faz = 0.0;
                if br.dragged() {
                    a.bak = Some(a.b.bas);
                }
            }
            if br.drag_stopped() {
                a.bak = None;
                a.oynuyor = true;
            }
            if let Some(f) = br.hover_pos() {
                let t = ((f.x - b.left()) / b.width()).clamp(0.0, 1.0) as f64 * sure;
                br.on_hover_text_at_pointer(saat(t));
            }
        }
        // İstek: şimdi gereken kareler
        let ad = p.adim();
        let bas = (a.b.bas / ad).round() as i64;
        let acil = a.bak.is_some() || !a.oynuyor;
        a.on.iste(Istek { adim: ad, bas, son: bas + p.kare() as i64 - 1, simdi: (an / ad).round() as i64, acil, duzey, k_bas: no(m0), k_son: no(m1 - 1) });
    }

    /// Yaklaşık boyut: ayar durulunca, eldeki karelerden arka planda hesaplanır.
    fn tahmin_et(&mut self, ctx: &egui::Context) {
        let s = self.d.clone();
        let Some(a) = self.a.as_mut().filter(|a| a.kunye.is_some()) else { return };
        if let Some((p, i)) = a.tahminci.take() {
            let mut i = Some(i);
            match depo::bitti(&mut i, ctx) {
                Some(t) => a.tahmin = t.map(|t| (p, t)),
                None => a.tahminci = i.map(|i| (p, i)),
            }
        }
        let mut p = a.plan(&s);
        // Yazının yeri sonucu değiştirmez sayılır; sınır da yalnız üst değerdir.
        p.sinir = 0;
        if a.degisen.0.as_ref() != Some(&p) {
            a.degisen = (Some(p.clone()), Instant::now());
        }
        if a.tahminci.is_some() || a.tahmin.as_ref().is_some_and(|t| t.0 == p) {
            return;
        }
        if a.tut.is_some() || a.degisen.1.elapsed().as_millis() < 250 {
            ctx.request_repaint_after(std::time::Duration::from_millis(260));
            return;
        }
        let (ad, n) = (p.adim(), p.kare() as i64);
        let bas = (p.bas / ad).round() as i64;
        let mut l: Vec<Vec<Arc<RgbImage>>> = vec![];
        for g in 0..3 {
            let b = bas + (n - 9).max(0) * g / 2;
            let v: Option<Vec<_>> = (b..(b + 9).min(bas + n)).map(|i| a.on.kare(ad, i)).collect();
            match v {
                Some(v) => l.push(v.into_iter().flatten().collect()),
                None => return,
            }
            if n <= 9 {
                break;
            }
        }
        let plan = p.clone();
        a.tahminci = Some((
            p,
            Is::basla(ctx, move |_| {
                let k = plan.kirp;
                let l: Vec<Vec<RgbImage>> = l
                    .iter()
                    .map(|l| {
                        l.iter()
                            .map(|r| {
                                let (w, h) = (r.width() as f32, r.height() as f32);
                                let mut r = corseus_ortak::image::imageops::crop_imm(&**r, (k[0] * w) as u32, (k[1] * h) as u32, (((k[2] - k[0]) * w) as u32).max(2), (((k[3] - k[1]) * h) as u32).max(2)).to_image();
                                if let Some(u) = yazi::ciz(&plan.yazilar, [r.width(), r.height()]) {
                                    yazi::bas(&mut r, &u);
                                }
                                r
                            })
                            .collect()
                    })
                    .collect();
                gifle::tahmin(&l, &plan)
            }),
        ));
    }

    fn alt_sira(&mut self, ui: &mut Ui, k: &mut Kabuk) {
        let s = self.d.clone();
        let Some(a) = &self.a else { return };
        let hazir = a.kunye.is_some();
        let mut m = String::new();
        if hazir {
            let p = a.plan(&s);
            m = format!("{}  ·  {} × {}", sn(p.sure()), p.cik[0], p.cik[1]);
            let mut q = p.clone();
            q.sinir = 0;
            if let Some((tp, t)) = &a.tahmin {
                let t = if p.sinir > 0 && *t > p.sinir { p.sinir } else { *t };
                m += &if *tp == q { ikif!("  ·  yaklaşık {}", "  ·  about {}", boyut(t)) } else { "  ·  …".into() };
            } else {
                m += "  ·  …";
            }
        }
        let r = ui.max_rect();
        let l = ui.painter().text(r.left_center(), Align2::LEFT_CENTER, m, kalin(16.0), ton::yazi());
        ui.interact(l, Id::new("ozet"), Sense::hover());
        ui.allocate_new_ui(UiBuilder::new().max_rect(r).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
            if tema::dugme(ui, "\u{E8B9}", iki("GIF yap", "Make GIF"), Tur::Ana, 46.0, 160.0).on_hover_text("Ctrl+S").clicked() {
                self.gif_yap(k);
            }
            let Some(a) = &mut self.a else { return };
            ui.add_space(8.0);
            let (i, m) = if a.oynuyor { (tema::ikon::DURAKLAT, iki("Duraklat (boşluk)", "Pause (space)")) } else { (tema::ikon::OYNAT, iki("Oynat (boşluk)", "Play (space)")) };
            if tema::ikon_dugme(ui, i, m, Tur::Yan, 46.0, false).clicked() {
                a.oynuyor = !a.oynuyor;
            }
            if tema::ikon_dugme(ui, "\u{E7A6}", iki("Yinele (Ctrl+Y)", "Redo (Ctrl+Y)"), Tur::Sade, 40.0, false).clicked() {
                a.geri_al(true);
            }
            if tema::ikon_dugme(ui, "\u{E7A7}", iki("Geri al (Ctrl+Z)", "Undo (Ctrl+Z)"), Tur::Sade, 40.0, false).clicked() {
                a.geri_al(false);
            }
        });
    }

    fn pencereler(&mut self, k: &mut Kabuk) {
        let c = k.ctx.clone();
        if let Some((i, z)) = self.uret.as_ref().filter(|u| u.1.elapsed().as_millis() > 250) {
            perde(&c, "uretim", 340.0, |ui| {
                ui.label(egui::RichText::new(iki("GIF hazırlanıyor", "Making your GIF")).font(kalin(19.0)));
                ui.add_space(10.0);
                kabuk::ilerleme(ui, 340.0, i.pay.oran());
                ui.add_space(8.0);
                let not = if z.elapsed().as_secs() > 3 && self.d.sinir > 0 { iki("Boyut sınırına sığana kadar yeniden deniyor.", "Trying again until it fits the size limit.") } else { iki("Her şey bu bilgisayarda yapılıyor.", "Everything happens on this computer.") };
                ui.label(egui::RichText::new(not).font(harf(14.0)).color(ton::sonuk()));
                ui.add_space(12.0);
                if tema::dugme(ui, tema::ikon::KAPAT, iki("Durdur", "Stop"), Tur::Yan, 38.0, 120.0).clicked() {
                    i.pay.dursun();
                }
            });
            c.request_repaint_after(std::time::Duration::from_millis(50));
        }
        let mut kapat = false;
        if let Some(b) = &self.biten {
            perde(&c, "biten", 420.0, |ui| {
                ui.label(egui::RichText::new(iki("GIF hazır", "Your GIF is ready")).font(kalin(21.0)));
                ui.add_space(4.0);
                ui.label(egui::RichText::new(dosya::ad(&b.yol)).font(harf(15.0)).color(ton::acik()));
                ui.label(egui::RichText::new(format!("{}  ·  {} × {}  ·  {}", boyut(b.bayt), b.cik[0], b.cik[1], sn(b.sure))).font(harf(15.0)).color(ton::sonuk()));
                if b.cik != b.istenen {
                    ui.label(egui::RichText::new(ikif!("Boyut sınırına sığsın diye {} piksele küçültüldü.", "Shrunk to {} pixels to fit the size limit.", b.cik[0].max(b.cik[1]))).font(harf(14.0)).color(ton::sonuk()));
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if tema::dugme(ui, "\u{E8C8}", iki("Kopyala", "Copy"), Tur::Ana, 42.0, 0.0).on_hover_text(iki("Sohbet penceresine yapıştırabilirsin", "Paste it into any chat window")).clicked() {
                        let tamam = pano::dosya(&b.yol);
                        k.soyle(if tamam { iki("Kopyalandı. Sohbete yapıştır (Ctrl+V).", "Copied. Paste it into a chat (Ctrl+V).") } else { iki("Pano şu an meşgul, yeniden dene.", "The clipboard is busy, try again.") });
                    }
                    if tema::dugme(ui, "\u{E838}", iki("Klasörde göster", "Show in folder"), Tur::Yan, 42.0, 0.0).clicked() {
                        dosya::goster(&b.yol);
                    }
                    if tema::dugme(ui, "", iki("Tamam", "OK"), Tur::Yan, 42.0, 90.0).clicked() {
                        kapat = true;
                    }
                });
            });
        }
        if kapat {
            self.biten = None;
        }
    }
}
fn oran(i: usize) -> Option<f32> {
    [None, Some(1.0), Some(9.0 / 16.0), Some(16.0 / 9.0)][i.min(3)]
}

impl Uygulama for Program {
    fn her_kare(&mut self, k: &mut Kabuk) {
        let ctx = k.ctx.clone();
        self.d.tik(&ctx);
        let mesgul = self.uret.is_some() || self.kayit.is_some() || self.biten.is_some();
        let mut v = k.birakilan();
        v.extend(depo::bitti(&mut self.sec, &ctx).unwrap_or_default());
        if let Some(y) = v.into_iter().next().filter(|_| !mesgul) {
            self.film_ac(y, k);
        }
        if k.cevap(1) {
            if let Some(a) = &mut self.a {
                a.cikarildi = true;
            }
            match self.sirada.take() {
                Some(Sirada::Film(y)) => self.film_ac(y, k),
                Some(Sirada::Kayit) => self.kaydi_baslat(k),
                None => {}
            }
        }
        if let Some(a) = self.a.as_mut().filter(|a| a.kunye.is_none()) {
            match a.on.kunye() {
                Some(Some(ky)) => {
                    a.kunye = Some(ky);
                    let (sure, kayit) = (a.sure(), matches!(a.girdi, Girdi::Kayit(_)));
                    a.b.son = if kayit { sure } else { sure.min(3.0) };
                    a.gor = [0.0, if kayit { sure } else { sure.min(20.0) }];
                    a.saat = Instant::now();
                }
                Some(None) => {
                    let ad = std::mem::take(&mut a.ad);
                    self.a = None;
                    k.soyle(ikif!("Windows {} dosyasını açamıyor.", "Windows can't open {}.", ad));
                }
                None => {}
            }
        }
        if let Some(Some(y)) = depo::bitti(&mut self.yer, &ctx) {
            self.uretmeye_basla(y, k);
        }
        if let Some((i, z)) = self.uret.take() {
            let mut i = Some(i);
            match depo::bitti(&mut i, &ctx) {
                Some(Ok(b)) => {
                    if let Some(a) = &mut self.a {
                        a.cikarildi = true;
                    }
                    self.biten = Some(b);
                }
                Some(Err(e)) if e == "durdu" => k.soyle(iki("Durduruldu, dosya yazılmadı.", "Stopped, nothing was written.")),
                Some(Err(e)) => k.soyle(ikif!("GIF yazılamadı: {e}", "Couldn't write the GIF: {e}")),
                None => self.uret = i.map(|i| (i, z)),
            }
        }
        match depo::bitti(&mut self.kayit, &ctx) {
            Some(kayit::Sonuc::Tamam(ks, yer)) => {
                self.d.yaz().son_yer = Some(yer);
                self.a = None;
                self.a = Some(Acik::yeni(iki("Ekran kaydı", "Screen recording").into(), None, Girdi::Kayit(Arc::new(ks)), &ctx));
            }
            Some(kayit::Sonuc::Olmadi) => k.soyle(iki("Ekran kaydedilemedi, yeniden dene.", "The screen couldn't be recorded, try again.")),
            _ => {}
        }
        self.tahmin_et(&ctx);
    }
    fn ciz(&mut self, ui: &mut Ui, k: &mut Kabuk) {
        self.tuslar(k);
        let r = ui.max_rect();
        let ust = Rect::from_min_size(r.min, vec2(r.width(), 50.0)).shrink2(vec2(10.0, 0.0));
        ui.allocate_new_ui(UiBuilder::new().max_rect(ust).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
            k.ayar_dugmesi(ui, 34.0);
        });
        if self.a.is_none() {
            ui.allocate_new_ui(UiBuilder::new().max_rect(r.with_min_y(ust.bottom())), |ui| self.karsila(ui, k));
        } else {
            ui.allocate_new_ui(UiBuilder::new().max_rect(ust.with_max_x(ust.right() - 44.0)).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                let ad = self.a.as_ref().map_or("", |a| &a.ad);
                let ad = if ad.chars().count() > 44 { format!("{}…", ad.chars().take(42).collect::<String>()) } else { ad.to_string() };
                if tema::dugme(ui, "\u{E8B2}", &ad, Tur::Sade, 34.0, 0.0).on_hover_text(iki("Başka video aç", "Open another video")).clicked() {
                    self.film_sec(k);
                }
                if tema::dugme(ui, "\u{E7C8}", iki("Ekranı kaydet", "Record screen"), Tur::Sade, 34.0, 0.0).clicked() {
                    self.kaydi_baslat(k);
                }
            });
            let alt = Rect::from_min_max(pos2(r.left() + 16.0, r.bottom() - 64.0), pos2(r.right() - 16.0, r.bottom() - 4.0));
            let uzun = self.a.as_ref().is_some_and(|a| a.sure() > a.gor[1] - a.gor[0] + 0.01);
            let serit = Rect::from_min_max(pos2(alt.left() + 6.0, alt.top() - if uzun { 88.0 } else { 68.0 }), pos2(alt.right() - 6.0, alt.top()));
            let ayar = Rect::from_min_max(pos2(alt.left(), serit.top() - 58.0), pos2(alt.right(), serit.top() - 8.0));
            self.ekran(ui, Rect::from_min_max(pos2(r.left(), ust.bottom()), pos2(r.right(), ayar.top() - 4.0)));
            ui.allocate_new_ui(UiBuilder::new().max_rect(ayar).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| self.ayar_sirasi(ui));
            self.serit(ui, serit);
            ui.allocate_new_ui(UiBuilder::new().max_rect(alt), |ui| self.alt_sira(ui, k));
        }
        self.pencereler(k);
    }
    fn ayarlar(&mut self, ui: &mut Ui, _k: &mut Kabuk) {
        let mut f = self.d.fare;
        if kabuk::satir_anahtar(ui, &mut f, iki("Kayıtta fare görünsün", "Show the mouse in recordings"), iki("Ekran kaydına fare oku da girer.", "The pointer is part of the recording.")) {
            self.d.yaz().fare = f;
        }
    }
    fn birak(&mut self) {
        self.d.simdi();
    }
}