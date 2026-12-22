# SLABBREAKER: FLOOR -09 — Version 1.2

100% **pure Rust** (`0` xarici crate, `0` C/C++ kod, Rust 2021) ilə yazılmış, **Soviet Brutalism × dağılan beton × bullet-time parkour** 3D FPS indie oyunu.

## Version 1.2 Yenilikləri
### 1. Artikulyasiyalı Çox-Materiallı 3B Düşmən Modelləri (`slab-assets`, `slab-gfx`)
- **Per-Vertex PBR + HDR Emissive Mühərrik (`RICH_ENTITY_VERT`/`FRAG`):** Hər vertex üçün ayrıca albedo, HDR emissive parıltı, metallik faktura, AO və diegetik hücum charge-up / hit-flash dəstəyi.
- **Enemy 1 (`Stalker` — Zirehli Reptilian Brute Juggernaut):** İstinad modelinə uyğun tünd firuzəyi-polad (`teal`) çoxqatlı zireh, zeytun-yaşıl tikanlı reptilian baş, qabarıq V-qaşlar, sinədə parlayan narıncı **almaz reaktor nüvəsi**, arxa stabilizator qanadlı və dairəvi narıncı sensorlu nəhəng çiyinliklər, sağ qolda **4-lüləli parlayan narıncı plazma topu** (oyunçuya doğru pitch izləmə + atəş recoil animasiyası), 3-caynaqlı zirehli əl və ayaq çəkmələri (addım animasiyalı).
- **Enemy 2 (`Drone` — Qızılı-Obsidian Qanadlı Seraf Konstruktu):** İstinad modelinə uyğun iynə-taclı **qızılı dəbilqə** və şaquli parlayan **qırmızı yaqut göz**, tünd obsidian gövdədə qızılı haşiyəli yan qalxanlar və **qırmızı xaçvari sinə rünü**, gövdədən ayrı havada üzən yaqut oynaqlı qızılı-haşiyəli quyruq, ayrıca faza-sürüşməli üzən qanad seqmentləri, bürünc-qızıl qanad halqalarında parlayan yaqut nüvələr və hər tərəfdə 4 ədəd dinamik çırpınan/dalışda geriyə yığılan **gümüşü-mirvari lələk bıçağı**.
- **Rəng-Kodlu Düşmən Mərmiləri & Telegraph:** Enemy 1 narıncı plazma boltları, Enemy 2 kəskin qırmızı yaqut enerji nizələri, Mimic/Parry isə elektrik firuzəyi (cyan) boltlar atır.

### 2. Hər Səviyyədə Güclənən Taktiki Düşmən Süni İntellekti (`slab-game/src/ai.rs`)
- **Mərtəbəyə Görə İntellekt Pillələri (`AI TIER I → V`, HUD-da göstərilir):**
  - **Ballistik Hədəf Qabaqlama (Lead Aim):** Floor 1 (`0.30`) → Floor 5 (`0.98`), 3-cü mərtəbədən etibarən havadakı oyunçunun parabolik düşüşünü (qravitasiya) hesablayır.
  - **Artan Hücum Naxışları:** Enemy 1 (`1` → `2` → `3` → `4-lüləli` quad-volley + son cüt bracket atəşi); Enemy 2 (`1` nizə → hündürlükdən sığınacaq qırma → `2` qanad nizəsi → kor nöqtədən dalış → `3`-lü seraf hilal yelpazəsi); Monolith (`3` → `4` → `5` plazma dalğası).
  - **Dəstə Koordinatoru (Squad Director):** Mühasirə/çarpaz atəş bucaqları (pincer flanking), toqquşmama ayrılması (anti-clumping), 5/7-şüalı maneə ətrafı yönləndirmə (multi-ray steering) və reload zamanı sinxron hücum (Floor 3+).
  - **Sığınacaq & Təhlükədən Yayınma:** Beton sütun/divar arxasına çəkilmə + atəş öncəsi yana çıxış (`TakeCover → PeekFire`), aktiv **Molten Cylinder** bombası, zədələnmiş **WeakPillar** çökmə zonası, nişan alınan partlayıcı barellər və geri qaytarılmış (parried) mərmilərdən qaçış, həmçinin oyunçunun nişangahına düşəndə ani yan/şaquli yayınma (jink-dodge).
  - **Duel Mimic Struktur Tələsi:** Oyunçu zəif sütun altında qalanda Mimic sütuna atəş açıb tavanı başınıza uçurmağa çalışır!

## Build & Yoxlama
```powershell
# Release build (dist\slabbreaker.exe)
cargo build --release --manifest-path "D:\AveBrain\projects\slabbreaker\Version_1.2\Cargo.toml"

# Headless yoxlama dəsti (12/12)
.\dist\slabbreaker.exe --headless-test

# Canlı İnternet Multiplayer testi (STUN + Broker + P2P)
.\dist\slabbreaker.exe --net-test

# GPU ekran görüntüləri (10 kadr, Enemy 1 & Enemy 2 yaxın plan daxil)
.\dist\slabbreaker.exe --capture captures

# Oyunu başlat
.\dist\slabbreaker.exe
```
