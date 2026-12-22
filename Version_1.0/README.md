# SLABBREAKER: FLOOR -09

100% **pure Rust** (`0` xarici crate, `0` C/C++ kod) ilə yazılmış, **sun-bleached Soviet Brutalism × destructible concrete × bullet-time parkour** 3D FPS indie oyunu.

## Quruluş (8 Custom Rust Crate)
- `crates/slab-math` — `Vec2/3/4`, `Mat3/4`, `Quat`, `Ray`, `Aabb`, `Transform`, `SplitMix64 + Xoshiro128++` deterministik RNG, brutalist linear rəng palitrası.
- `crates/slab-ecs` — Generational `EntityId`, `SparseSet<T>`, dinamik `World`, `EventQueue<E>`, `CommandBuffer`.
- `crates/slab-physics` — `SpatialGrid` broadphase, `StructuralGraph` (load-bearing DAG + BFS grounding & chain-collapse), `CharacterState` (coyote time, slide, step-up, wall-kick, minimum-overlap resolution), per-axis `RigidBody` dağılan plitələr & daş parçaları.
- `crates/slab-assets` — Prosedural chamfered slab, 6-gülləli revolver + fırlanan silindr, Core Relay, Drone, Stalker, Mimic, rubble mesh generatorları; 512×512 packed RGBA8 beton tekstura (grain + formwork seam/tie-rod AO + Voronoi crack distance + roughness); 8×10 stencil font atlas; `I1–I5` invariantlı prosedural floor generator; Blueprint upgrade kartları; Daily ghost replay kodeki.
- `crates/slab-audio` — Pure-Rust `winmm` `waveOut` triple-buffer stereo DSP sintezator (`#[link(name = "winmm", kind = "raw-dylib")]`), faza-davamlı prosedural SFX (revolver, molten throw, hydraulic kick, cyan parry ring, concrete crack, slab collapse, relay shatter, elevator plunge) və bullet-time low-pass adaptive industrial pulse BGM.
- `crates/slab-gfx` — Pure-Rust Win32 + WGL (`3.3 Core → 3.2 → 3.1 → 3.0` fallback + `NvOptimusEnablement` GeForce 610M seçimi), Raw Input mouse, GLSL 140/330 swim-free anchored triplanar konkret + Voronoi emissive crack shader, 1024×1024 hardware PCF shadow map, additive VFX halo, orthographic HUD & zero-dependency PNG writer.
- `crates/slab-net` — Non-blocking `std::net::UdpSocket` 1v1 LAN Duel protokolu: 20-bayt little-endian header, CRC-16/CCITT (zero-alloc), wraparound-təhlükəsiz `seq/ack/ack_bits`, 250ms retransmit timer və receiver deduplication.
- `crates/slab-game` — 120 Hz fixed-timestep FPS oyunu (`--headless-test` və `--capture <dir>` test/QA rejimləri ilə).

## İdarəetmə
- `WASD` — Hərəkət
- `Mouse` — Baxış (Raw Input)
- `SPACE` — Tullanma / brutalist divarlardan **Wall-Kick**
- `SHIFT` / `C` — **Slide** sürət təkanı
- `LMB` — Ağır 6-gülləli revolver (aşağı və ya havada atdıqda **Recoil-Jump!**)
- `RMB` — **Hydraulic Kick & Parry** (qırmızı düşmən güllələrini mavi hiper-güllə kimi geri qaytarır + `0.32×` slow-mo, yerdəki beton parçalarını düşmənlərə çırpır, çatlamış divarları sındırır)
- `R` / `Q` / `E` — İstilik `>= 55%` olduqda ərimiş silindri **bomba kimi atır**; sərin olduqda normal reload
- `F` — `3/3` Core Relay sındırıldıqdan sonra mərkəzi **Freight Elevator** ilə növbəti mərtəbəyə eniş
- `1` / `2` / `3` / `4` — Menyu rejimləri və ya **Blueprint Upgrade** kart seçimi

## Oyun Rejimləri
1. **BREACH RUN (`[1]`)** — 5 dərinləşən prosedural mərtəbə, dağılan tavanlar, Blueprint upgrade kartları.
2. **DAILY SEED (`[2]`)** — Tarix-seed-li 60s time-trial (`2026-12-22`) + avtomatik Blueprint Cyan Ghost replay.
3. **DUEL VS MIMIC (`[3]`)** — Simmetrik 1v1 arena, ağıllı Mimic rəqib botu.
4. **DUEL LAN UDP (`[4]`)** — Real 1v1 UDP LAN host/join (`47909`/`47910`).

## Build & Run
```powershell
# Release build (dist\slabbreaker.exe)
cargo build --release --manifest-path "D:\AveBrain\projects\slabbreaker\Version_1.0\Cargo.toml"

# Headless verification suite
.\dist\slabbreaker.exe --headless-test

# Play
.\dist\slabbreaker.exe
```
