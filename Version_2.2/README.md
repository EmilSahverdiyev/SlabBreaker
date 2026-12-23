# SLABBREAKER: FLOOR -09 — Version 2.2

100% **pure Rust** (`0` xarici crate, `0` C/C++ kod, Rust 2021) ilə yazılmış, **Soviet Brutalism × dağılan beton × bullet-time parkour** 3D FPS indie oyunu.

## Version 2.2 — Reaper Yeniləməsi, Performans Optimizasiyası & Balans
### 1. Performans, Qrafika Presetləri & FPS Limiti (`slab-gfx`, `slab-physics`, `slab-math`, `slab-game`)
- **Settings → FPS Cap & Fokus Limiti (`60 / 120 / Unlimited`):** QPC + `thread::sleep` (`winmm` `timeBeginPeriod(1)`) ilə dəqiq kadr ritmi; pəncərə fokusdan çıxdıqda avtomatik **30 FPS**, menyularda **≤ 60 FPS** qənaət rejimi.
- **Settings → Graphics Preset (`Low / Medium / High`):**
  - `Low`: Kölgə bağlı (`OFF`), Bloom bağlı (`OFF`), sadə UV beton shaderi (triplanar yerinə), maksimum `4` nöqtəvi işıq, `RGBA8` kadr buferi.
  - `Medium`: `512×512` 4-tap PCF kölgə, `1`-pass Bloom, `4` nöqtəvi işıq, `R11G11B10F` HDR kadr buferi.
  - `High`: `1024×1024` 9-tap PCF kölgə, `2`-pass Bloom, triplanar bump beton, `8` nöqtəvi işıq, `R11G11B10F` HDR (`RGBA16F` əvəzinə yarı yaddaş/bant genişliyi).
- **Optimus Async Double-Buffered PBO Present:** NVIDIA GeForce 610M Optimus laptop-larda `gdi_present` tıxacını aradan qaldırmaq üçün qoşa `GL_PIXEL_PACK_BUFFER` (PBO) asinxron DMA oxuması + zero-copy GDI blit (digər GPU-larda birbaşa `SwapBuffers`).
- **Instanced VFX & Tək-Batch HUD:** Bütün VFX hissəcik/halqa qutuları `glDrawElementsInstanced` ilə cəmi **2 draw call** (`1` normal + `1` additive); bütün HUD mətn və panelləri `HudVert` vahid buferdə **1 `glBufferSubData` + 1 `glDrawArrays`** (hər sətirdə 768 KB VBO realloc ləğv edildi).
- **Frustum Culling & Menyu/Early-Z Optimizasiyası:** `Frustum::from_view_proj` bütün slab, düşmən, gear və VFX obyektlərini kəsir; menyularda kölgə ötürülür, bloom 1-pass-a endirilir və `bunker_deck` Early-Z (`glDepthRange(0.0, 0.05)`) + instanced diodlarla overdraw yükü azaldılır.
- **SpatialGrid 3D DDA Raycast & 60 Hz Fizika:** `raycast_slabs` artıq 3D Amanatides-Woo DDA ilə `SpatialGrid` üzərindən işləyir; `SpatialGrid` duplikat yoxlaması `O(1)` stamp massividir (`Vec::contains` ləğv edildi); `FIXED_DT = 1/60` və `MAX_SUBSTEPS = 3`.

### 2. Crimson-Edge Reaper Scythe Yenidən Dizaynı & Combat
- **Yeni 3B Scythe Modeli (`1,196` tris, `weapons.rs`):** Köhnə sümük modeli yerinə qırmızı sarğılı tutacaqlı, nizə-uclu əks-çəkili, arxa qartal-dimdiyi tikanlı, tünd titan-obsidian gövdəli və parlayan qırmızı plazma aypara tiyəli brutalist **Crimson-Edge Reaper Scythe** + tutacaqdan bərk yapışan zirehli sağ ekzo-qol.
- **3-Zərbəli İrəli Dash Kombo (`LMB`):** Normal vuruşda qabağa iti dash (`15.2–17.5 m/s`) ataraq 3 mərhələli aypara kombo vurur (Diaqonal Kəsim → Aşağı Əks Fırlanma → Yuxarıdan Zərbə) və kəsintisiz qırmızı + tünd mürəkkəb aypara slash VFX yaradır.
- **İlişmədən Geri Çağırılmayan Ulti (`R`):** Atılan Scythe havada və ya divardan sekərkən `R` / `LMB` ilə erkən geri çağırıla bilməz — yalnız yerə və ya divara saplandıqdan (`StuckInFloor`) sonra geri çağırılır.

### 3. Universal Parry, Boş Parry Delay & Breach Ölüm Axını
- **Bütün 4 Silahda Universal Parry (`RMB`):** Revolver, Ricochet Deagle, Reaper Scythe və Edged Boomerang-ın hamısında tam aktiv-pəncərə Parry (Mimic bank-shot rikoşetləri daxil), firuzəyi şok halqası və silaha özəl parry bonusu işləyir.
- **Boş Parry Recovery Delay:** Boşluğa (və ya sadəcə divara/yerə) atılan uğursuz parry **`1.15s`** recovery delay + `ParryWhiff` SFX + nişangah altında qırmızı `PARRY DELAY` barı açır (aktiv izləmə pəncərəsində hücum tutularsa dərhal geri qaytarılır).
- **Breach Run Ölüm Qaydası:** Breach Run `GameOver` ekranında `[R]` ilə 1-ci səviyyədən yenidən başlama tam ləğv edildi (`Enter` cari mərtəbəni upgrade-lərlə təkrarlayır; Breach Run yalnız rejimdən çıxdıqda sıfırlanır).

### 4. Düşmən Balansı, Anti-Aimbot, Dron Divar Fixi & Repair Gear Drop
- **Daily Seed & Floor 3–8 Nerfi:** Daily Seed düşmənləri Tier 6 APEX-dən balanslı **Tier 3**-ə, düşmən sayı `12 → 8`-ə, can `0.78×`, vaxt `90s`-ə gətirildi; Breach Run Floor 3–8 düşmən büdcəsi (`6..13`), HP və zərər əyrisi yumşaldıldı.
- **Sürətli Hərəkətlə Yayınma (Anti-Aimbot):** Yüksək səviyyəli düşmənlərin `lead_accuracy` dəyəri `0.18..0.60` aralığına endirildi, yüksək sürətli yan hərəkətdə izləmə gecikməsi və burst inersiyası əlavə edildi.
- **Dron Anti-Divar Alqoritmi (`ai.rs`):** 3B şüalı maneə steering-i, bütün slab qalınlıqlarına qarşı sızdırmaz swept + 2-keçidli 3-oxlu AABB toqquşması, nazik divar LOS yoxlaması, qanad lüləsi maneə qapısı və fog-of-war yaddaşı ilə dronlar artıq divardan/tavandan keçmir və divar arxasından görüb atəş açmır.
- **Düşən Mexaniki Repair Gear Dişliləri (`872` tris):** Öldürülən düşmənlər fırlanan 10-dişli bürünc-polad və zümrüd nüvəli **Gear Cog** salır (Drone/Stalker `1`, Monolith/Mimic `2`); yaralı olduqda maqnitlə çəkilib **`+15..+24` can** bərpa edir (`SoundCue::GearPickup`).

## Build & Yoxlama
```powershell
# 1) Standart dinamik CRT build (dist\slabbreaker.exe)
cargo build --release --manifest-path "D:\AveBrain\projects\slabbreaker\Version_2.2\Cargo.toml"

# 2) Statik CRT build — VC++ Redistributable x64 tələb etmir (dist\slabbreaker-static.exe)
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --release --manifest-path "D:\AveBrain\projects\slabbreaker\Version_2.2\Cargo.toml"

# Headless & Playtest yoxlama dəsti (40/40)
.\dist\slabbreaker.exe --headless-test
.\dist\slabbreaker-static.exe --headless-test

# GPU ekran görüntüləri (Low/Med/High preset + Async PBO yoxlaması, 12 kadr)
.\dist\slabbreaker-static.exe --capture captures

# Oyunu başlat (VC Redist olmadan işlətmək üçün static variantı seçin)
.\dist\slabbreaker-static.exe
```
