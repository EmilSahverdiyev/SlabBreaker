# Changelog

Bütün buraxılışlar `Version_<major>.<minor>/` qovluqlarında saxlanılır.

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
