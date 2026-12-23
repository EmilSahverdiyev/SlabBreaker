# SLABBREAKER: FLOOR -09 — Version 2.1

100% **pure Rust** (`0` xarici crate, `0` C/C++ kod, Rust 2021) ilə yazılmış, **Soviet Brutalism × dağılan beton × bullet-time parkour** 3D FPS indie oyunu.

## Version 2.1 Arsenal, Core Shields, 8 Sektor & APEX AI Yeniləməsi
### 1. Bütün Rejimlərdə Core Qalxan Sistemi
- İstənilən oyun rejimində (`Breach Run`, `Daily Seed`, `Duel vs Mimic`, `Online 1v1`) bütün aktiv və gözləmədə olan düşmənlər məhv edilənə qədər Core Relay-lər fırlanan firuzəyi enerji qalxanı ilə qorunur və zədə almır.
- Son düşmən öldükdə qalxanlar avtomatik enir (`ShieldDown` SFX + şok halqası) və Core-lar dağıdıla bilən hala keçir.

### 2. 4 Unikal Silah & Settings Silah Sırası (`[1]`–`[4]`)
- **`[1]` Breacher Revolver (Varsayılan):** 6-kameralı top-break revolver, Recoil-Jump, yalnız zərbədə artan Heat, barrel-swap reload və `R` ilə ərimiş silindr bombası.
- **`[2]` Ricochet Deagle (876 tris, 3 hissəli):** 7-gülləli `.50 AE` tapança; divarlardan dəymə bucağına (`x`) uyğun dəqiq spekulyar **`180° - 2x`** dönmə bucağı ilə 4 dəfəyədək sekir, hər sekmədə `+25%` zərər bonusu qazanır.
- **`[3]` Bone-Spine Reaper Scythe (1,602 tris):** `scythe.webp` əsasında onurğa-qabırğa tikanlı, paslı aypara tiyəli 3B kərənti; `LMB` geniş yaxın mənzil kəsimi, `R` isə fırlanan atış — düşmənlə qarşılaşdıqda düşməndən sekir, divara dəydikdə sekərək beton yerə saplanır (üstündən keçməklə və ya `R` ilə geri çağırılır).
- **`[4]` Edged Boomerang (536 tris):** `EdgedBoomerang.webp` əsasında qırmızı sarğılı, qoşa asimmetrik xrom tiyəli bumeranq; `LMB` fırlanıb qayıdarkən gedişdə və qayıdışda hasar vurur; `R` 3 bumeranqı birdən atır — ortadakı dümdüz gedib düşmənə dəydikdə yoxa çıxır, sol və sağdakı 2 bumeranq qövslə gedib geri qayıdır.
- **Settings → Weapon Slot Loadout (`[1-4]`):** İstənilən silahı `[1]`, `[2]`, `[3]`, `[4]` düymələrinə təyin etmə (avtomatik swap ilə dublikatsız düzən) + HUD alt-mərkəz slot paneli + Debug Lab-da bütün 8 modelin 360° incələnməsi.

### 3. Breach Run Mərtəbə Retry Düzəlişi
- Breach Run-da hansı səviyyədə ölsəniz (`Floor -02`..`Floor -08`), `Enter` basdıqda **Floor 1-ə qayıtmır** — qazandığınız Blueprint upgrade-ləri qorunaraq həmin cari səviyyə yenidən başlayır (`[R]` ilə istəsəniz yeni Floor-1 run başlada bilərsiniz).

### 4. 8 Unikal Sektor, Random Kompleks Xəritələr & APEX AI
- Breach Run **8 mərtəbəyə** yüksəldildi:
  - `FLOOR -01`..`05`: `Intake Atrium`, `Turbine Corridors`, `Crucible Foundry`, `Monolith Labyrinth`, `Abyssal Citadel`
  - `FLOOR -06`: `SECTOR 06 // REACTOR ZIGGURAT` (`80×80m`, 4 pilləli brutalist zikkurat)
  - `FLOOR -07`: `SECTOR 07 // HANGING AQUEDUCT` (`84×84m`, kəsişən ikiqat beton akveduk viadukları)
  - `FLOOR -08`: `SECTOR 08 // BRUTALIST PANOPTICON` (`88×88m`, 4 üçmərtəbəli qülləli nəhəng qala)
- **Daily Seed** və **Duel vs Mimic** rejimləri hər dəfə kompleks xəritə hovuzundan (`Sectors 3..=8`) tam təsadüfi xəritə seçir.
- **APEX (Tier VI) AI:** Daily Seed və Duel vs Mimic həmişə yüksək səviyyəli `AI:APEX` ilə işləyir — 0.99 ballistik qabaqlama, silah-həssas yayınma (atılan Scythe / Boomerang / Ricochet yayınması), barel/sütun tələləri, APEX Mimic-in künc arxası divardan sekən bank-shot atışları, parkur sıçrayışları və birbaşa atışa qarşı aktiv Parry.

## Build & Yoxlama
```powershell
# 1) Standart dinamik CRT build (dist\slabbreaker.exe)
cargo build --release --manifest-path "D:\AveBrain\projects\slabbreaker\Version_2.1\Cargo.toml"

# 2) Statik CRT build — VC++ Redistributable x64 tələb etmir (dist\slabbreaker-static.exe)
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --release --manifest-path "D:\AveBrain\projects\slabbreaker\Version_2.1\Cargo.toml"

# Headless yoxlama dəsti (26/26)
.\dist\slabbreaker.exe --headless-test
.\dist\slabbreaker-static.exe --headless-test

# GPU ekran görüntüləri (13 kadr)
.\dist\slabbreaker.exe --capture captures

# Oyunu başlat (VC Redist olmadan işlətmək üçün static variantı seçin)
.\dist\slabbreaker-static.exe
```
