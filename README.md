# SLABBREAKER: FLOOR -09

100% **pure Rust** (`0` xarici crate, `0` C/C++ kod, Rust 2021) ilə yazılmış, **Soviet Brutalism × dağılan beton × bullet-time parkour** janrında 3D FPS indie oyunu.

## Versiya Strukturu
Bu repoda hər buraxılış öz ayrıca qovluğunda saxlanılır (asan geri dönüş və versiya müqayisəsi üçün):
- `Version_1.x` (`Version_1.0`, `Version_1.1`, `Version_1.2`, ...) — kiçik yeniləmələr və yeni funksiyalar
- `Version_2.x` (`Version_2.0`, `Version_2.1`, ...) — Breacher Exo-Droid, 4 silahlı Arsenal, Core Qalxanları, 8 Sektor və APEX AI

**Cari son versiya:** [`Version_2.1/`](./Version_2.1/README.md) (bax: [CHANGELOG.md](./CHANGELOG.md))

## Sürətli Başlanğıc (`Version_2.1`)
```powershell
# Release build
cargo build --release --manifest-path ".\Version_2.1\Cargo.toml"

# Headless yoxlama testləri (26/26)
.\Version_2.1\dist\slabbreaker.exe --headless-test

# Canlı qlobal İnternet Multiplayer testi (4-parçalı hex kod + STUN + Relay/P2P)
.\Version_2.1\dist\slabbreaker.exe --net-test

# Oyunu başlat
.\Version_2.1\dist\slabbreaker.exe
```

## Lisenziya
[MIT](./LICENSE)
