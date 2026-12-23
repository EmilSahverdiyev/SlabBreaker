# SLABBREAKER: FLOOR -09 — Version 2.0

100% **pure Rust** (`0` xarici crate, `0` C/C++ kod, Rust 2021) ilə yazılmış, **Soviet Brutalism × dağılan beton × bullet-time parkour** 3D FPS indie oyunu.

## Version 2.0 Böyük Yeniləməsi
### 1. 14-Hissəli Artikulyasiyalı Hibrit Oyunçu Modeli (`player_model.rs`)
- İki istinad dizaynın (çevik taktiki android + monumental brutalist keramik-beton zireh) sintezi ilə **5,954 üçbucaqlı, 14 müstəqil oynaqlı** **Breacher Exo-Droid** modeli.
- Bütün oynaqlar (çanaq, gövdə, qoşa-antennalı kamera baş, sol/sağ yuxarı qol, nəhəng brutalist sol Parry əlcəyi, sağ əl, 2-oynaqlı ayaqlar və 3-hissəli revolver) hiyerarxik animasiyalıdır.
- **Multiplayer (Online 1v1)**, **AI Duel (Mimic)** və **Daily Ghost** rəqiblərinin hamısı tam artikulyasiyalı oyunçu modeli ilə göstərilir.

### 2. Birinci Şəxs Parry Qolu, İkonik Səs & Revolver Barrel-Swap Reload
- **Parry (`RMB`):** Ağır mexaniki sol qol və brutalist Parry əlcəyi ekran boyu diaqonal zərbə vurur, firuzəyi enerji halqası yaradır və çoxqatlı ikonik `ParryRing` (metal FM zindan + titan zəng akkordu + sub-bass şok) səsləndirir.
- **Reload (`R`):** Revolverin ön lüləsi `-60°` top-break mexanizmi ilə aşağı açılır, qızmış köhnə baraban çıxıb düşür, sol mexaniki əl yeni 6-kameralı silindri daxil edib fırladır və lülə kilidlənir.
- **Ground Slam (Havada `SHIFT`):** Yüksək sürətli şaquli dalış + yerə çırpıldıqda şok dalğası, düşmən qaldırma/zədələmə, zəif beton dağıdılması və qırıntı fırlatma.

### 3. Döyüş Balansı, 5s Gecikməli Orta-Uzaq Spawn & Düşmən Rolları
- **Yalnız Zərbədə Artan Heat:** Heat boşluğa/divara vurduqda artmır — yalnız düşmənə, rəqibə və ya Core Relay-lərə zərbə vurduqda yüksəlir.
- **Mərmi Knockback Ləğvi:** Oyunçuya dəyən düşmən mərmiləri geri itələmə yaratmır, ekran titrəyişi minimal saxlanılır.
- **5 Saniyəlik Gecikməli Orta-Uzaq Spawn:** Breach Run və Daily Seed-də düşmənlər 5.0 saniyə geri sayımdan sonra canlı mövqeyinizdən orta/uzaq məsafədə (`18–45m`) spawn olur.
- **Məsafə Rolları & Stalker Melee Kick:** `Stalker` orta-yaxın məsafədə (`<= 21.5m`) vuruşur və yaxında (`<= 3.7m`) parry oluna bilən hidravlik təpik atır; `Drone` isə uzaq-orta hava artilleriyası (`15.5–42m`) kimi davranır.
- **9-Hissəli Brute & 8-Hissəli Seraph:** Müstəqil izləyən başlar, 2-oynaqlı ayaqlar, 2-seqmentli dalğalanan quyruq, zərbə flinch/stun və xüsusi animasiyalar.

### 4. 5 Unikal Böyüyən Mərtəbə Xəritəsi (`floorgen.rs`)
1. `SECTOR 01 // INTAKE ATRIUM` (`40×40m`, 2 səviyyə)
2. `SECTOR 02 // TURBINE CORRIDORS` (`50×50m`, 2–3 səviyyə)
3. `SECTOR 03 // CRUCIBLE FOUNDRY` (`59×59m`, 3 səviyyə)
4. `SECTOR 04 // MONOLITH LABYRINTH` (`68×68m`, 3–4 səviyyə)
5. `SECTOR 05 // ABYSSAL CITADEL` (`76×76m`, 4 səviyyə, `12.6m` göy körpüləri)

### 5. Settings → Debug Mode & 3D Model/Mechanics Lab
- **Debug HUD Overlay:** Oyun-içi canlı mövqe, sürət, vəziyyət, Heat/Reload, spawn taymeri, düşmən məsafəsi və FPS telemetriyası.
- **Model & Mechanics Debug Lab:** 5 model (`Player`, `Stalker`, `Seraph`, `Monolith`, `Revolver + Parry Arm`), 360° orbit kamera, zoom, bütün animasiya və SFX önizləməsi, slow-mo (`[T]`), auto-spin (`[V]`), partladılmış oynaqlar (`[X]`) və məsafə/hitbox halqaları (`[H]`).

## Build & Yoxlama
```powershell
# Release build (dist\slabbreaker.exe)
cargo build --release --manifest-path "D:\AveBrain\projects\slabbreaker\Version_2.0\Cargo.toml"

# Headless yoxlama dəsti (18/18)
.\dist\slabbreaker.exe --headless-test

# Canlı İnternet Multiplayer testi (STUN + Broker + P2P)
.\dist\slabbreaker.exe --net-test

# GPU ekran görüntüləri (14 kadr)
.\dist\slabbreaker.exe --capture captures

# Oyunu başlat
.\dist\slabbreaker.exe
```
