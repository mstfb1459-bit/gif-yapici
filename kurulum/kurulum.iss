; GIF Yapıcı kurulum programı: ISCC /DKaynak=<release klasörü> kurulum.iss
#define Ad "GIF Yapıcı"
#define Kimlik "460D9582-F6D2-52D5-85D2-F41A7E4C74C3"
#define Exe "GifYapici.exe"
#ifndef Kaynak
  #define Kaynak SourcePath + "..\target\release"
#endif
#define Surum GetStringFileInfo(Kaynak + "\" + Exe, "ProductVersion")
#define Site "https://github.com/mstfb1459-bit/gif-yapici"
#ifndef Cikti
  #define Cikti SourcePath + "..\indir"
#endif
#define CiktiAdi "GifYapici-Setup"
#define Simge SourcePath + "logo.ico"
#define Resim SourcePath + "logo.png"
#define YanResim SourcePath + "yan.png"
#define Kilit "Local\Corseus.GifYapici"
#define Veri "{localappdata}\Corseus\GifYapici"

#include "sablon.iss"

[Files]
Source: "{#Kaynak}\{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
