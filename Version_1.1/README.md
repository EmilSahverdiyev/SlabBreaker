# SLABBREAKER: FLOOR -09 — Version 1.1

100% **pure Rust** (`0` xarici crate, `0` C/C++ kod, Rust 2021) ilə yazılmış, **Soviet Brutalism × dağılan beton × bullet-time parkour** 3D FPS indie oyunu.

## Version 1.1 Yenilikləri
### 1. Qlobal İnternet Multiplayer (`slab-net`)
- **4 Parçalı Hex Otaq Kodu (`00-FF`, `0–255`, `0-9 / A-F`):** `XX-XX-XX-XX` formatında (məsələn `B4-0F-E9-3C`) otaq kodu generasiya edir və yoxlayır.
- **LAN tələb etmədən qlobal bağlantı:**
  - Pure-Rust **RFC 5389 STUN** (`stun.l.google.com`, `stun.cloudflare.com`) ilə açıq NAT IP:port aşkarlaması.
  - Pure-Rust **MQTT 3.1.1** (`TcpStream`, `broker.emqx.io` → `broker.hivemq.com` → `test.mosquitto.org` failover) üzərindən qlobal otaq kəşfi, UDP hole-punch koordinasiyası və sərt NAT / CGNAT şəbəkələrində avtomatik **Internet Relay** tuneli.
  - Eyni vaxtda **UDP Hole Punching** ilə avtomatik **Direct P2P** yüksəltməsi + oflayn LAN broadcast fallback.
- **Canlı 1v1 Duel Sinxronizasiyası:** Ortaq `floor_seed`, rəqibə atəş/kick/bomba ziyanı (`PlayerHit`), uzaq atəş tracer-ləri (`RemoteShot`), dağılan sütun/Core Relay sinxronizasiyası, real RTT ping göstəricisi (`DIRECT P2P` / `INET RELAY`), Win32 Clipboard Copy (`C`) və Paste (`Ctrl+V`).

### 2. Qrafika və Diegetik Optik UI Yeniləməsi (`slab-assets`, `slab-gfx`, `slab-game`)
- **HDR Linear Render + Multi-Pass Bloom:** Offscreen `RGBA16F` FBO, 1/4-rezolyusiyalı 2-pass separable Gaussian bloom, radial xromatik aberasiya, ACES filmic tone mapping, kinematoqrafik vignette və film grain.
- **Triplanar Bump-Mapped Beton & 9-Tap PCF Kölgələr:** Formwork tikişləri və beton fakturasında ekran-fəzası normal relief, artırılmış revolver (ventilyasiyalı lülə, tritium nişangah, 16-seqmentli fırlanan silindr) və düşmən optik vizorları.
- **Yüksək Dəqiqlikli SDF Geometrik Font (768×384):** Köhnə 5×7 piksel şrifti əvəzinə pure-Rust Signed Distance Field (`fwidth` anti-aliasing + optik parıltı + proporsional aralıq) şrift mühərriki.
- **3B Bunker Müşahidə Zalı & Optik Menyu:** Başlıq, Multiplayer və Settings ekranlarında mouse-parallax ilə 3B idarəetmə konsolu, parlayan status diodları, yuxarı dairəvi proyektor halosu, CRT monitorlar, prizmatik optik xətlər, animasiyalı `[| ... |]` aktiv seçim paneli, mouse klik + klaviatura naviqasiyası.

## Build & Yoxlama
```powershell
# Release build (dist\slabbreaker.exe)
cargo build --release --manifest-path "D:\AveBrain\projects\slabbreaker\Version_1.1\Cargo.toml"

# Headless yoxlama dəsti (9/9)
.\dist\slabbreaker.exe --headless-test

# Canlı İnternet Multiplayer testi (STUN + Broker + P2P)
.\dist\slabbreaker.exe --net-test

# GPU ekran görüntüləri (--capture)
.\dist\slabbreaker.exe --capture captures

# Oyunu başlat
.\dist\slabbreaker.exe
```
