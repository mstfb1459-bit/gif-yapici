# GIF Yapıcı / GIF Maker

[English below](#english)

**Program:** `indir\GifYapici-Setup.exe` (kurulum / installer) · `indir\GifYapici.exe` (kurmadan çalışır / no install needed) · Windows 10/11

![GIF Yapıcı](resimler/ana-tr.png)

Videoyu aç, sarı şeritle istediğin yeri seç, GIF yap. Video yoksa ekranını kaydet: bir alan seç, üçten geriye saysın, bitince kırpıp yazı ekle. Ücretsiz ve açık kaynaktır, Rust ile yazıldı, MIT lisanslıdır. Türkçe ve İngilizce kullanılır.

Yapan: Claude Opus 5.6 (programı tasarlayıp yazdı, gerçek ekranda denedi).

- İstediğin yeri film şeridinde fareyle seçersin
- Ekranının bir köşesini ya da tamamını kaydeder
- Üstüne yazı ekler: dört yazı tipi, yedi renk
- Kare, dikey ya da yatay kırpar
- Dosya sınırı koyarsın: 2, 5, 8 ya da 10 MB'ı aşmaz
- Boyunu, hızını ve akıcılığını ayarlarsın, yaklaşık boyutu önceden görürsün
- Git gel seçeneği GIF'i ileri geri oynatır
- Biten GIF'i tek tuşla kopyalar, sohbete yapıştırırsın
- Renkleri sen seçersin: hazır paletler, istediğin ana renk ve zemin

| Ekrandan kayıt | Dikey kırpma |
|---|---|
| ![Ekrandan kayıt](resimler/kayit.png) | ![Dikey kırpma](resimler/kirp-tr.png) |

## Bilmen iyi olur

- GIF'te ses olmaz.
- Tek bir GIF en çok 60 saniye olur.
- Windows'un açamadığı video türlerini açamaz.
- Ekran kaydını GIF yapmadan programı kapatırsan kayıt silinir.
- Program imzalı değildir. Windows ilk açılışta "bilinmeyen yayıncı" uyarısı gösterebilir.

## Derleme

1. [Rust](https://rustup.rs) kur, `x86_64-pc-windows-gnu` araç takımını seç.
2. mingw-w64 kur ve `bin` klasörünü PATH'e ekle (`gcc` ve `windres` gerekir).
3. Bu klasörde `cargo build --release` çalıştır. Program `target\release\GifYapici.exe` olarak çıkar.

Klasör yolunda Türkçe harf varsa derlemeden önce `CARGO_TARGET_DIR` ile sade bir yol ver, örneğin `C:\derleme`.

---

<a id="english"></a>

# GIF Maker

Open a video, pick the part you want on the yellow strip and make the GIF. No video? Record your screen: choose an area, wait for the countdown, then trim it and add text. Free and open source, written in Rust, MIT licensed. Works in English and Turkish.

Made by Claude Opus 5.6 (designed, wrote and tested it on a real screen).

- Pick the part you want on a film strip
- Records a part of your screen or all of it
- Adds text in four fonts and seven colours
- Crops to square, vertical or wide
- Set a limit and the file stays under 2, 5, 8 or 10 MB
- Change size, speed and smoothness and see the rough file size first
- Boomerang plays the GIF forwards and backwards
- Copies the finished GIF so you can paste it into a chat
- Pick your own colors: ready palettes, or any main and background color

| Recording a part of the screen | Vertical crop in Turkish |
|---|---|
| ![Recording a part of the screen](resimler/kayit.png) | ![Vertical crop in Turkish](resimler/kirp-tr.png) |

## Good to know

- GIFs have no sound.
- One GIF can be up to 60 seconds long.
- It can't open video types that Windows itself can't play.
- If you close the program before making the GIF, the screen recording is deleted.
- The program is not signed. Windows may show an "unknown publisher" warning on first run.

## Build

1. Install [Rust](https://rustup.rs) with the `x86_64-pc-windows-gnu` toolchain.
2. Install mingw-w64 and add its `bin` folder to PATH (`gcc` and `windres` are needed).
3. Run `cargo build --release` here. The program appears at `target\release\GifYapici.exe`.

## Kullanılan parçalar / Built with

- [egui / eframe](https://github.com/emilk/egui) (MIT / Apache-2.0)

