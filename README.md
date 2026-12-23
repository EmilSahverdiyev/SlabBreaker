# SLABBREAKER: FLOOR -09

100% **pure Rust** (`0` xarici crate, `0` C/C++ kod, Rust 2021) ilə yazılmış, **Soviet Brutalism × dağılan beton × bullet-time parkour** janrında 3D FPS indie oyunu.

## Versiya Strukturu
Bu repoda hər buraxılış öz ayrıca qovluğunda saxlanılır (asan geri dönüş və versiya müqayisəsi üçün):
- `Version_1.x` (`Version_1.0`, `Version_1.1`, `Version_1.2`, ...) — kiçik yeniləmələr və yeni funksiyalar
- `Version_2.0`, `Version_3.0`, ... — böyük memarlıq və ya kontent yeniləmələri

**Cari son versiya:** [`Version_2.0/`](./Version_2.0/README.md) (bax: [CHANGELOG.md](./CHANGELOG.md))

## Sürətli Başlanğıc (`Version_2.0`)
```powershell
# Release build
cargo build --release --manifest-path ".\Version_2.0\Cargo.toml"

# Headless yoxlama testləri (18/18)
.\Version_2.0\dist\slabbreaker.exe --headless-test

# Canlı qlobal İnternet Multiplayer testi (4-parçalı hex kod + STUN + Relay/P2P)
.\Version_2.0\dist\slabbreaker.exe --net-test

# Oyunu başlat
.\Version_2.0\dist\slabbreaker.exe
```

## Lisenziya
[MIT](./LICENSE)
