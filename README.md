# SLABBREAKER: FLOOR -09

100% **pure Rust** (`0` xarici crate, `0` C/C++ kod, Rust 2021) ilə yazılmış, **Soviet Brutalism × dağılan beton × bullet-time parkour** janrında 3D FPS indie oyunu.

## Versiya Strukturu
Bu repoda hər buraxılış öz ayrıca qovluğunda saxlanılır (asan geri dönüş və versiya müqayisəsi üçün):
- `Version_1.x` (`Version_1.0`, `Version_1.1`, `Version_1.2`, ...) — kiçik yeniləmələr və yeni funksiyalar
- `Version_2.x` (`Version_2.0`, `Version_2.1`, `Version_2.2`, ...) — Breacher Exo-Droid, 4 silahlı Arsenal, Core Qalxanları, 8 Sektor, Reaper Combat & Performans Mühərriki

**Cari son versiya:** [`Version_2.2/`](./Version_2.2/README.md) (bax: [CHANGELOG.md](./CHANGELOG.md))

## `dist/` İcra Faylları (Hər Versiyada 2 Build)
Hər buraxılışın `dist/` qovluğunda iki hazır Windows x64 ikili faylı təqdim olunur:
- **`slabbreaker.exe`** — standart dinamik CRT build (VC++ Redistributable x64 quraşdırılmış sistemlər üçün, daha kiçik fayl ölçüsü).
- **`slabbreaker-static.exe`** — `+crt-static` statik CRT build (**VC++ Redistributable x64 tələb etmir**; başqa PC-lərdə `VCRUNTIME140.dll` / VC Redist x64 xətasının qarşısını almaq üçün bunu işlədin).

## Sürətli Başlanğıc (`Version_2.2`)
```powershell
# 1) Standart dinamik CRT build -> dist\slabbreaker.exe
cargo build --release --manifest-path ".\Version_2.2\Cargo.toml"

# 2) Statik CRT (+crt-static, VC Redist tələb etmir) -> dist\slabbreaker-static.exe
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --release --manifest-path ".\Version_2.2\Cargo.toml"

# Headless + playtest yoxlama testləri (40/40)
.\Version_2.2\dist\slabbreaker.exe --headless-test
.\Version_2.2\dist\slabbreaker-static.exe --headless-test

# Canlı qlobal İnternet Multiplayer testi (4-parçalı hex kod + STUN + Relay/P2P)
.\Version_2.2\dist\slabbreaker-static.exe --net-test

# Oyunu başlat (VC Redist xətası olmadan istənilən Windows x64 PC-də)
.\Version_2.2\dist\slabbreaker-static.exe
```

## Lisenziya
[MIT](./LICENSE)
