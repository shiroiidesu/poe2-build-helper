# PoE2 Build Helper

Gyors in-game overlay Path of Exile 2-höz, Mobalytics buildek alapján.
Tauri 2 (Rust backend + Windows WebView2 felület): ~6 MB exe, ~30 MB RAM.

## Telepítés
Töltsd le a legújabb `PoE2-Build-Helper_x.y.z_x64-setup.exe` fájlt a
[Releases](https://github.com/shiroiidesu/poe2-build-helper/releases/latest) oldalról.
A saját felhasználódra telepít (nem kell rendszergazda), Start menü és asztali parancsikont készít,
eltávolítható a Gépház → Alkalmazások menüből.

A telepítő nincs digitálisan aláírva, ezért a Windows SmartScreen figyelmeztethet:
„További információ” → „Futtatás mindenképp”.

Az app a tálcán (system tray) fut, a bezárás csak elrejti.

1. **Buildjeim**: illeszd be a Mobalytics build linkjét, vagy válassz a **Böngészés** oldalon.
2. A PoE2-t **Windowed Fullscreen** módban futtasd.
3. Játékban:

| Billentyű | Funkció |
|---|---|
| F6 | Overlay ki/be |
| F7 | Következő fül (Passzív / Gemek / Felszerelés / Item) |
| F8 | A következő passzív kipipálása („felvettem”) |
| Shift+F8 | Utolsó passzív visszavonása |
| Ctrl+Shift+F6 | Buildkezelő |
| **Ctrl+C egy itemen** | Azonnali értékelés: % pontszám, egyező / hiányzó modok, gemeknél melyik skillhez kell |

A gyorsbillentyűk a **Beállítások** oldalon átállíthatók.

## Frissítés
Az app induláskor megnézi, van-e új kiadás a GitHubon, és a **Frissítés** menüpontnál jelzi.
Ott egy gombbal letölti és telepíti: a régi verziót lecseréli, újraindul, a buildek és a haladás megmaradnak.
A letöltött csomag aláírását (minisign) az app ellenőrzi, így csak az ebből a repóból kiadott verzió települ.

Kiadás (fejlesztőknek): írd át a verziót a `src-tauri/tauri.conf.json` és `src-tauri/Cargo.toml` fájlban, majd
`scripts/release.sh "mi változott"`. Ehhez kell a `gh` CLI és a privát aláíró kulcs (`~/.tauri/poe2-build-helper.key`, nincs a repóban).

## Miért gyors?
- A buildek importkor töltődnek le (1–2 mp), utána lemezről jönnek: játék közben nincs hálózat.
- Az overlay indításkor betöltődik és rejtve vár; megjelenítés = egy `show()` hívás.
- A vágólapot a Windows clipboard-sorszámmal figyeljük (40 ms-onként, gyakorlatilag ingyen); az item-értékelés Rustban fut, mikroszekundumos.

## Fordítás
Rust (MSVC) + Visual Studio Build Tools kell.
```
cd src-tauri
cargo test --release
cargo build --release
```
A `src-tauri/.cargo/config.toml` rövid build-mappát állít be (a nagyon hosszú útvonalak miatt a linker hibázott). Ha a projektet rövid útvonalú mappába teszed, ez a fájl törölhető.

Telepítő készítése: a projekt gyökerében `npm install`, majd `npm run build`
(eredmény: `<target>\release\bundle\nsis\`).

Parancssor: `--manager` (buildkezelő megnyitása), `--overlay` (overlay megjelenítése), `--import <link> --exit` (import felület nélkül, napló: `import.log`).

## Megjegyzések
- A Mobalytics a sima HTTP kérést blokkolja, ezért egy rejtett WebView2 ablak tölti be a nyilvános oldalt és az oldalba ágyazott JSON-t olvassa ki (`src-tauri/src/scraper.rs`, `normalize.rs`). Ha a Mobalytics átalakítja az oldalt, ezt kell igazítani.
- Az app nem olvassa a játék memóriáját és nem küld billentyűt a játéknak, csak a vágólapot figyeli (mint az Awakened PoE Trade).

## Hol vannak az adataim?

Az importált buildek, a passzív-haladás és a beállítások a `%USERPROFILE%\.poe2-build-helper` mappában vannak (`builds\*.json`, `state.json`, `config.json`).
A mentés atomikus, és minden fájlnak van `.bak` másolata, így bezárás, kilövés vagy áramszünet után is megmaradnak. Eltávolításkor a mappa megmarad.
