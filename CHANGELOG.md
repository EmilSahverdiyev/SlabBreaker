# Changelog

Bütün buraxılışlar `Version_<major>.<minor>/` qovluqlarında saxlanılır.

## Version_2.2 (2026-12-23)
- **Performans & Qrafika Mühərriki Optimizasiyası (`slab-gfx`, `slab-math`, `slab-physics`, `slab-game`):**
  - **Settings → FPS Cap & Fokus Limiti:** `60 / 120 / Unlimited` (QPC + `thread::sleep` + `timeBeginPeriod(1)`); fokus itəndə avtomatik **30 FPS**, menyularda **≤ 60 FPS**.
  - **Settings → Graphics Preset (`Low / Medium / High`):** `Low`-da kölgə və bloom bağlı, sadə UV beton shaderi, `4` nöqtəvi işıq və `RGBA8`; `Medium`-da `512` 4-tap PCF + `1`-pass bloom + `4` işıq + `R11G11B10F`; `High`-da `1024` 9-tap PCF + `2`-pass bloom + triplanar + `8` işıq + `R11G11B10F` (`RGBA16F` əvəzinə).
  - **Optimus Async PBO Present:** `gdi_present` tıxacını aradan qaldıran qoşa `GL_PIXEL_PACK_BUFFER` (PBO) asinxron DMA oxuması + zero-copy GDI prezentasiyası (digər GPU-larda birbaşa `SwapBuffers`).
  - **Instanced VFX & Tək-Batch HUD:** Bütün VFX qutuları cəmi `2` draw call (`1` normal + `1` additive `glDrawElementsInstanced`); bütün HUD mətn və panelləri `1` vahid `glBufferSubData` + `1` `glDrawArrays` (hər sətirdə 768 KB VBO realloc ləğv edildi).
  - **Frustum Culling & Menyu/Early-Z:** `Frustum::from_view_proj` slab/düşmən/gear/VFX kəsimi; menyularda kölgə söndürülür, bloom `1`-pass-a düşür və `bunker_deck` Early-Z (`glDepthRange(0.0, 0.05)`) + instanced diodlarla overdraw yükünü azaldır.
  - **SpatialGrid 3D DDA & 60 Hz Fizika:** `raycast_slabs` 3D Amanatides-Woo DDA ilə `SpatialGrid` üzərindən işləyir, `SpatialGrid` duplikat yoxlaması `O(1)` stamp massividir, `FIXED_DT = 1/60` (`MAX_SUBSTEPS = 3`).
- **Crimson-Edge Reaper Scythe, Universal Parry & Breach Axını (`slab-assets`, `slab-gfx`, `slab-game`, `slab-audio`):**
  - **Yeni 3B Scythe Modeli (`1,196` tris):** Qırmızı sarğılı tutacaq, nizə-uclu pommel, arxa qartal-dimdiyi, tünd titan gövdə, parlayan qırmızı aypara tiyə və tutacağa invers-kinematika ilə kilidlənmiş zirehli sağ ekzo-qol.
  - **3-Zərbəli İrəli Dash Kombo (`LMB`):** Normal vuruşda qabağa dash (`15.2–17.5 m/s`) ataraq kəsintisiz qırmızı + tünd mürəkkəb aypara slash VFX ilə 3-mərhələli kombo vurur (`ScytheDash` SFX + düz yerdə təsadüfi Ground Slam qoruması).
  - **İlişmədən Geri Çağırılmayan Scythe Ultisi (`R`):** Atılan Scythe yalnız yerə/divara saplandıqdan (`StuckInFloor`) sonra geri çağırıla bilər.
  - **Universal Parry & Boş Parry Delay:** Parry bütün 4 silahda (Mimic bank-shot rikoşetləri daxil) tam aktiv pəncərə + firuzəyi enerji halqası + silaha özəl bonusla işləyir; boşuna parry atanda **`1.15s`** recovery delay + `ParryWhiff` SFX + `PARRY DELAY` HUD barı girir (aktiv izləmə pəncərəsində hücum tutularsa geri qaytarılır).
  - **Breach Ölüm Axını:** Breach Run `GameOver`-da `[R]` ilə 1-ci səviyyədən yenidən başlama tam ləğv edildi — Breach Run yalnız rejimdən çıxıldıqda sıfırlanır.
- **Düşmən Balansı, Dron Divar Fixi & Repair Gear Drop (`slab-assets`, `slab-game`, `slab-audio`):**
  - **Daily Seed & Floor 3–8 Nerfləri:** Daily Seed Tier 6 APEX → **Tier 3** (`<= 8` düşmən, `0.78×` HP, `90s`, real `best_time_ms` hesabı); Breach Floor 3–8 düşmən büdcəsi (`6..13`), HP və zərər yumşaldıldı.
  - **Yüksək Səviyyə Anti-Aimbot:** `lead_accuracy` `0.18..0.60` limitləndi, yüksək sürətli strafe/dash zamanı hədəf izləmə gecikməsi və burst inersiyası əlavə edildi.
  - **Dron Divar Keçmə / Divardan Görmə Fixi (`ai.rs`):** 3B raycast steering, bütün slab-lara qarşı swept + 2-keçidli 3-oxlu AABB toqquşması, nazik divar LOS + qanad lüləsi maneə yoxlaması və fog-of-war yaddaşı.
  - **Düşən Repair Gear Dişliləri (`872` tris):** Öldürülən düşmənlər fırlanan 10-dişli bürünc-polad + zümrüd nüvəli Gear Cog salır; yaralı oyunçuya maqnitlə çəkilib **`+15..+24` can** bərpa edir (`SoundCue::GearPickup`).
- **İkiqat `dist/` Build & Yoxlama:** `0` compiler warning, `cargo test` OK, `--headless-test` **40/40 OK** (8-mərtəbəli canlı playthrough: 3,150 dron-tick 0 divar-clipping daxil — həm `slabbreaker.exe`, həm `+crt-static` `slabbreaker-static.exe`), **12/12 GPU `--capture`** (Low `RGBA8` / Med `R11G11B10F` / High `R11G11B10F`) + real GeForce 610M Async PBO donanım yoxlaması (`glGetError=0x0`).

## Version_2.1 (2026-12-23)
- **Core Qalxan Sistemi (`slab-game`, `slab-audio`):**
  - İstənilən oyun rejimində (`Breach Run`, `Daily Seed`, `Duel vs Mimic`, `Online 1v1`) bütün aktiv və gözləmədə olan düşmənlər öldürülüb bitənə qədər Core Relay-lər fırlanan firuzəyi 3B enerji qalxanı ilə qorunur və məhv edilə bilmir (`SoundCue::ShieldDeflect`, HUD `CLEAR HOSTILES (N)`).
  - Son düşmən öldükdə qalxanlar avtomatik enir (`SoundCue::ShieldDown` + şok halqaları) və Core-lar dağıdıla bilən olur.
- **4 Silahlı Arsenal & Settings Silah Sırası (`slab-assets/src/weapons.rs`, `slab-gfx`, `slab-game`, `slab-audio`):**
  - **`[1]` Breacher Revolver:** Mövcud varsayılan silah olduğu kimi qorundu (6 kamera, recoil-jump, hit-only heat, top-break reload, molten silindr bombası).
  - **`[2]` Ricochet Deagle (`876` tris, 3 hissəli: çərçivə + geri çəkilən xrom sürgü + 7-gülləli maqazin):** Divarlardan dəymə bucağı `x`-ə uyğun dəqiq spekulyar **`180° - 2x`** dönmə bucağı ilə 4 dəfəyədək sekir (`+25%` zərər bonusu/sekmə, qızılı→firuzəyi tracer izləri, `DeagleShot` + yüksələn `RicochetPing` SFX).
  - **`[3]` Bone-Spine Reaper Scythe (`1,602` tris, `scythe.webp` əsasında):** Onurğa-qabırğa tikanlı, kəllə başlı, paslı aypara tiyəli 3B silah; `LMB` geniş yaxın mənzil kəsimi (`ScytheSlash`), `R` isə fırlanan atış (`ScytheThrow`): qarşısına düşmən çıxarsa düşməndən sekir, divara dəydikdə sekərək beton yerə saplanır (`ScytheEmbed`); üstündən keçməklə və ya `R` ilə geri çağırılır.
  - **`[4]` Edged Boomerang (`536` tris, `EdgedBoomerang.webp` əsasında):** Qırmızı sarğılı, qoşa asimmetrik xrom tiyəli bumeranq; `LMB` qövslü bumeranq atışı (həm gedişdə, həm də fırlanıb geri qayıtdıqda bonus hasar vurur), `R` isə 3 bumeranqı birdən atır — ortadakı dümdüz gedib düşmənə dəydikdə yoxa çıxır, qalan 2-si sağa və sola qövslə gedərək geri qayıdır.
  - **Settings → Weapon Slot Loadout (`[1-4]`):** Bütün 4 silahın `[1]`–`[4]` düymələrinə təyinatı (avtomatik swap, dublikatsız), HUD alt-mərkəz dinamik slot paneli və 3B Debug Lab-da 8 modelin (`Player`..`Edged Boomerang`) 360° incələnməsi.
- **Breach Run Mərtəbə Retry Düzəlişi (`slab-game`):**
  - Breach Run-da hansı səviyyədə ölsəniz (`Floor -02`..`Floor -08`), `Enter` basdıqda **Floor 1-ə qayıtmır** — Blueprint upgrade-ləri və mərtəbə checkpoint-i qorunaraq cari səviyyə yenidən başladılır (`[R]` ilə istəyə bağlı yeni Floor-1 run).
- **8 Unikal Sektor + Random Kompleks Xəritələr (`slab-assets/src/floorgen.rs`):**
  - Breach Run **8 mərtəbəyə** genişləndirildi; 3 yeni monumental kompleks xəritə əlavə edildi:
    - `Floor 6`: `SECTOR 06 // REACTOR ZIGGURAT` (`80×80m`, 4 pilləli brutalist zikkurat)
    - `Floor 7`: `SECTOR 07 // HANGING AQUEDUCT` (`84×84m`, kəsişən ikiqat akveduk viadukları)
    - `Floor 8`: `SECTOR 08 // BRUTALIST PANOPTICON` (`88×88m`, 4 üçmərtəbəli qülləli mega qala)
  - **Daily Seed** və **Duel vs Mimic** artıq hər oyunda kompleks xəritə hovuzundan (`Sectors 3..=8`) tam təsadüfi xəritə seçir.
- **Yüksək Səviyyəli `AI:APEX` (Daily Seed & Duel vs Mimic — `slab-game/src/ai.rs`):**
  - Daily Seed və Duel vs Mimic həmişə maksimum **Tier 6 (`AI:APEX`)** süni intellektlə işləyir: `0.99` ballistik qabaqlama, silah-həssas yayınma (atılan Scythe / Boomerang / Ricochet yayınması), partlayıcı barel və zəif sütun tələləri, APEX Mimic-in künc arxası divardan sekən bank-shot atışları, parkur sıçrayışları və birbaşa atışa qarşı aktiv Parry.
- **İkiqat `dist/` Build (`slabbreaker.exe` + `slabbreaker-static.exe`):** Standart dinamik CRT build ilə yanaşı `-C target-feature=+crt-static` statik CRT build əlavə edildi (VC++ Redistributable x64 / `VCRUNTIME140.dll` asılılığı olmadan istənilən Windows x64 PC-də işləyir).
- **Yoxlama:** `0` compiler warning, `cargo test -p slab-assets` OK, `--headless-test` **26/26 OK** (həm dinamik, həm `+crt-static`), **13/13 GPU `--capture`** (GeForce 610M) vizual doğrulandı.

## Version_2.0 (2026-12-23)
- **14-Hissəli Artikulyasiyalı Hibrit Oyunçu Modeli (`slab-assets/src/player_model.rs`, `slab-gfx`):**
  - İki istinad modelin (`playermodel1.png` çevik taktiki android + `playermodel2.png` brutalist keramik-beton zireh) sintezi ilə **Breacher Exo-Droid** yaradıldı (**5,954 üçbucaq, 14 müstəqil oynaq**): qoşa bucaqlı antenna qulaqlı kamera başı, ikili firuzəyi optik linzalar, qırmızı taktiki zolaqlı monumental çiyinliklər, görünən hidravlik qabırğa/onurğa, nəhəng brutalist sol **Parry əlcəyi (gauntlet)**, 2-oynaqlı parkur ayaqları və 3-hissəli top-break revolver.
  - Hər bir parça hiyerarxik FK ilə canlı hərəkət edir (sprint, jump, slide, Ground Slam, silah recoil-i, reload, parry qol zərbəsi).
  - **Multiplayer (Online 1v1)**, **AI Duel (Mimic)** və **Daily Seed Ghost** rəqiblərinin hamısı artıq tam artikulyasiyalı oyunçu modeli ilə göstərilir (`DuelSnapshot.flags` + `pitch` sinxronizasiyası ilə).
- **Birinci Şəxs Parry Qolu + İkonik Parry Səs Effekti (`slab-gfx`, `slab-audio`):**
  - `RMB` Parry zamanı xarakterin ağır zirehli mexaniki sol qolu və nəhəng Parry əlcəyi ekranın sol-mərkəzindən diaqonal keçərək firuzəyi enerji halqası parladır.
  - Yeni çoxqatlı ikonik `SoundCue::ParryRing` (metal FM zindan cingiltisi + D-maj titan zəng akkordu + sub-bass şok + slow-mo dalğası) və `SoundCue::ParrySwing` əlavə edildi.
- **Revolver Top-Break Barrel & Silindr Dəyişmə Reload Animasiyası (`slab-gfx`, `slab-audio`, `slab-game`):**
  - Reload zamanı revolverin ön lüləsi `-60°` aşağı açılır (`ReloadOpen`), qızmış köhnə baraban çıxıb düşür, sol mexaniki əl təzə 6-kameralı silindri daxil edib fırladır (`ReloadInsert`) və lülə kəskin bağlanır (`CylinderReload`).
- **Ground Slam Mexanikası (`slab-physics`, `slab-game`, `slab-audio`):**
  - Havada tullanıb `SHIFT` basdıqda yüksək sürətli şaquli **Ground Slam** dalışı başlayır (`GroundSlamDive`); yerə çırpıldıqda genişlənən şok dalğası düşmənləri yuxarı atır/zədələyir, Core-lara və yaxın zəif beton sütun/divarlara zərər verir, barelləri partladır və beton qırıntılarını dağıdıcı mərmiyə çevirir (`GroundSlamImpact`).
- **Döyüş & Balans Yeniləmələri:**
  - **Yalnız Zərbədə Artan Heat:** Boşluğa və ya divara atəş açanda Heat artmır (`0.0`); Heat yalnız düşmənə, Mimic-ə, MP rəqibinə və ya Core Relay-lərə dəydikdə yüksəlir.
  - **Mərmi Knockback Ləğvi:** Düşmən mərmiləri oyunçunu geri atmır (`0` itələmə), multiplayer `PlayerHit` itələməsi hiss edilməyəcək səviyyəyə (`3%`) və zərbə ekran silkələnməsi minimal mikro-titrəyişə (`0.035`) endirildi.
  - **5 Saniyəlik Gecikməli & Orta-Uzaq Spawn (Breach Run & Daily Seed):** Mərtəbəyə girdikdə düşmənlər dərhal yox, **5.0 saniyə** taktiki geri sayım (`HOSTILES INBOUND`) və holoqrafik xəbərdarlıq sütunlarından sonra oyunçunun canlı mövqeyindən orta/uzaq məsafədə (`Stalker >= 18m`, `Drone >= 22m`, `Monolith >= 24m`) spawn olur; çətin mərtəbələrdə əlavə dalğa bölünərək oyunçunu sıxmır.
  - **Düşmən Məsafə Rolları & Stalker Yaxın Məsafə Kick-i:** Parry spam-in qarşısını almaq üçün `Stalker` orta-yaxın məsafəyə (`<= 17.5–21.5m`) məhdudlaşdırıldı və yaxında (`<= 3.7m`) parry oluna bilən ağır hidravlik **Melee Kick** atır (parry edildikdə `1.25s` sarsılır); `Drone` isə uzaq-orta hava artilleriyası (`15.5–42.0m`, ideal `25.5m`) kimi fəaliyyət göstərir.
- **Yenilənmiş Düşmən Artikulyasiyaları (`slab-assets/src/enemy_models.rs`, `slab-gfx`):**
  - `BruteRigMeshes` **9 parçaya** (`pelvis`, `torso`, müstəqil izləyən `head`, 2-oynaqlı `thigh`+`shin_boot` ilə Melee Kick, dönən 4-lüləli top, zərbə flinch/stun) və `SeraphRigMeshes` **8 parçaya** (müstəqil izləyən qızılı dəbilqə, 2-seqmentli dalğalanan quyruq, charge qanad açılması, raptor dalışı) yüksəldildi.
- **5 Unikal & Böyüyən Mərtəbə Xəritəsi (`slab-assets/src/floorgen.rs`):**
  - `Floor 1`: `SECTOR 01 // INTAKE ATRIUM` (`40×40m`, 99 slab, 2 səviyyə)
  - `Floor 2`: `SECTOR 02 // TURBINE CORRIDORS` (`50×50m`, 162 slab, 2–3 səviyyə, qoşa turbin zalları + asma körpülər)
  - `Floor 3`: `SECTOR 03 // CRUCIBLE FOUNDRY` (`59×59m`, 188 slab, 3 səviyyə, konsentrik reaktor terasları + üst göyərtələr)
  - `Floor 4`: `SECTOR 04 // MONOLITH LABYRINTH` (`68×68m`, 199 slab, 3–4 səviyyə, asimmetrik qüllələr + daxili keçidlər)
  - `Floor 5`: `SECTOR 05 // ABYSSAL CITADEL` (`76×76m`, 270 slab, 4 səviyyə, 12.6m yüksəklikdə xaçvari göy körpülü nəhəng qala)
  - `Duel`: `SECTOR DUEL // MIRROR VAULT` (`44×44m`, 106 slab, tam 180° simmetrik)
- **Settings → Debug Mode (`Debug HUD Overlay` + `3D Model & Mechanics Debug Lab`):**
  - Settings menyusuna həm oyun-içi **Debug HUD Overlay** açarı, həm də 360° orbit kameralı, zoomlu, canlı animasiya & SFX testli, slow-mo, partladılmış oynaq görünüşlü (`[X]`) və məsafə/hitbox halqalı (`[H]`) **3B Debug Lab** əlavə edildi.
- **Yoxlama:** `0` compiler warning, `--headless-test` **18/18 OK**, **14/14 GPU `--capture`** (GeForce 610M) vizual doğrulandı.

## Version_1.2 (2026-12-23)
- **Çox-Materiallı Artikulyasiyalı 3B Düşmən Modelləri (`slab-assets`, `slab-gfx`):**
  - Yeni per-vertex PBR + HDR emissive shader (`RICH_ENTITY_VERT`/`FRAG`) və artikulyasiyalı düşmən rig mühərriki.
  - **Enemy 1 (`Stalker` / normal atəş açan düşmən — 4,526 üçbucaq):** İstinad şəklinə uyğun tünd firuzəyi-polad (`teal`) çoxqatlı güc zirehi, tikanlı zeytun-yaşıl reptilian baş, qabarıq V-qaşlar, sinədə parlayan narıncı **almaz reaktor nüvəsi**, arxa stabilizator qanadlı və narıncı sensorlu çiyinliklər, sağ qolda pitch izləyən və geri təpən **4-lüləli narıncı plazma topu**, 3-caynaqlı zirehli əl və addımlayan ayaq çəkmələri (Monolith üçün isə ağır 1.38× tünd-zirehli warlord variantı).
  - **Enemy 2 (`Drone` / uçan düşmən — 1,888 üçbucaq):** İstinad şəklinə uyğun iynə-taclı **qızılı dəbilqə** + şaquli **qırmızı yaqut göz**, tünd obsidian gövdədə qızılı haşiyəli yan qalxanlar və **qırmızı xaçvari sinə rünü**, gövdədən ayrı üzən yaqut oynaqlı qızılı quyruq, ayrıca faza-sürüşməli üzən qanad seqmentləri, bürünc-qızıl qanad halqalarında yaqut nüvələr və hər tərəfdə 4 ədəd dinamik çırpınan/dalışda geriyə yığılan **gümüşü-mirvari lələk bıçağı**.
  - Rəng-kodlu düşmən mərmiləri (`AmberPlasma`, `CrimsonLance`, `CyanMimic`) və diegetik charge-up nüvə parıltısı.
- **Mərtəbəyə Görə Güclənən Taktiki Düşmən Süni İntellekti (`slab-game/src/ai.rs`):**
  - 5 səviyyəli artan intellekt (`AI TIER I → V`, HUD-da göstərilir): 2-keçidli **ballistik hədəf qabaqlama** (`0.30 → 0.98`, Floor 3+ havadakı parabolik düşüş hesablaması ilə).
  - Artan hücum naxışları: Enemy 1 (`1` → `2` → `3` → `4`-lüləli quad-volley + cüt bracket), Enemy 2 (`1` nizə → hündürlükdən sığınacaq qırma → `2` qanad nizəsi → kor nöqtədən dalış → `3`-lü seraf hilal yelpazəsi), Monolith (`3` → `4` → `5` plazma dalğası).
  - **Dəstə Koordinatoru:** Mühasirə/çarpaz atəş bucaqları (pincer flanking), anti-clumping ayrılması, 5/7-şüalı maneə ətrafı yönləndirmə, beton sütun/divar arxasına sığınma + yana çıxıb atəş (`TakeCover → PeekFire`), reload zamanı hücum (Floor 3+), aktiv Molten Cylinder / zəif sütun / barel / parried mərmi təhlükəsindən yayınma, nişangaha düşəndə ani yayınma (jink-dodge) və Duel **Mimic** üçün zəif sütunu vurub tavan uçurma tələsi.
- **Yoxlama:** `0` compiler warning, `--headless-test` **12/12 OK** (3B rig yoxlaması, Tier 1→5 ballistik qabaqlama artımı, canlı Floor-5 Molten bomba yayınması daxil), **10/10 GPU `--capture`** (Enemy 1 & Enemy 2 yaxın plan və Floor-5 döyüş kadrları) yoxlanıldı.

## Version_1.1 (2026-12-23)
- **Qlobal İnternet Multiplayer (`slab-net`):**
  - 4 parçalı hex otaq kodu (`00-FF`, hər parça `0–255` / `0-9, A-F`, məs. `B4-0F-E9-3C`) generasiyası, doğrulaması və Win32 Clipboard Copy (`C`) / Paste (`Ctrl+V`).
  - Pure-Rust **STUN** (RFC 5389) NAT kəşfi + **MQTT 3.1.1** (`broker.emqx.io` / `broker.hivemq.com` / `test.mosquitto.org`) qlobal rendezvous/relay tuneli + eyni vaxtda **UDP Hole Punching** (`Direct P2P` avtomatik yüksəltmə, LAN tələb etmədən istənilən məsafədən bağlantı) + oflayn LAN fallback.
  - Real 1v1 online duel döyüşü: ortaq xəritə seed-i, rəqibə atəş/kick/bomba ziyanı (`PlayerHit`), uzaq tracer (`RemoteShot`), real RTT ping + transport göstəricisi (`DIRECT P2P` / `INET RELAY`).
- **Qrafika və Diegetik UI Yeniləməsi (`slab-assets`, `slab-gfx`, `slab-game`):**
  - Offscreen `RGBA16F` HDR pipeline + 2-pass quarter-res Gaussian **HDR Bloom**, radial xromatik aberasiya, ACES filmic tone mapping, kinematoqrafik vignette, film grain və 9-tap PCF kölgələr.
  - Triplanar beton shader-ində real bump/normal relief, detallı revolver (tritium nişangah, ventilyasiyalı lülə) və düşmən optik vizorları.
  - 5×7 piksel şrifti əvəzinə pure-Rust yüksək dəqiqlikli **768×384 SDF geometrik font** (`fwidth` anti-aliasing + optik glow + proporsional metriklər).
  - Mouse-parallaxlı **3B Bunker Müşahidə Zalı** fonu, prizmatik optik kalibrasiya xətləri, animasiyalı braketli menyu seçimi, `Multiplayer` (Host/Join) və `Settings` (Sensitivity, FOV, Bloom, Optical FX, Grain) ekranları.
- **Yoxlama:** `--headless-test` 9/9 OK, canlı `--net-test` (`broker.emqx.io` + STUN + `DirectP2p`) OK, 7/7 GPU `--capture` yoxlanıldı, `0` compiler warning.

## Version_1.0 (2026-12-22)
- İlk stabil buraxılış: 8 custom pure-Rust crate (`slab-math`, `slab-ecs`, `slab-physics`, `slab-assets`, `slab-audio`, `slab-gfx`, `slab-net`, `slab-game`), sıfır xarici asılılıq.
- 4 oyun rejimi: Breach Run (5 prosedural mərtəbə + Blueprint upgrade), Daily Seed (60s + Ghost replay), Duel vs Mimic, Duel LAN UDP (`47909`/`47910`).
- NVIDIA Optimus (`GeForce 610M 382.05 / Intel HD`) üçün avtomatik `[Optimus GDI-Present]` fix.
- `slab-audio` `winmm` `WHDR_PREPARED` düzəlişi, alçaq tavan slide clipping fix, `ESC` Pause menyusu, revolver reload/molten throw düzəlişləri, `F12` GPU PNG screenshot.
- Headless yoxlama dəsti (`--headless-test`): 7/7 OK.
