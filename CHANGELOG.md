# Changelog

Bütün buraxılışlar `Version_<major>.<minor>/` qovluqlarında saxlanılır.

## Version_1.0 (2026-12-22)
- İlk stabil buraxılış: 8 custom pure-Rust crate (`slab-math`, `slab-ecs`, `slab-physics`, `slab-assets`, `slab-audio`, `slab-gfx`, `slab-net`, `slab-game`), sıfır xarici asılılıq.
- 4 oyun rejimi: Breach Run (5 prosedural mərtəbə + Blueprint upgrade), Daily Seed (60s + Ghost replay), Duel vs Mimic, Duel LAN UDP (`47909`/`47910`).
- NVIDIA Optimus (`GeForce 610M 382.05 / Intel HD`) üçün avtomatik `[Optimus GDI-Present]` fix.
- `slab-audio` `winmm` `WHDR_PREPARED` düzəlişi, alçaq tavan slide clipping fix, `ESC` Pause menyusu, revolver reload/molten throw düzəlişləri, `F12` GPU PNG screenshot.
- Headless yoxlama dəsti (`--headless-test`): 7/7 OK.
