# Changelog

Bütün buraxılışlar `Version_<major>.<minor>/` qovluqlarında saxlanılır.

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
