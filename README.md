# İstatistik Platformu (çalışma adı)

Kalite birimleri için Türkçe istatistik ve süreç iyileştirme masaüstü yazılımı.
Ürün adı henüz seçilmedi.

- **Çekirdek:** çalışma sayfası, tanımlayıcı istatistik, SPC, yeterlilik, MSA,
  regresyon/ANOVA, DOE.
- **İsteğe bağlı modüller (F2):** DMAIC/DFSS/8D proje yürütme, matematiksel
  modelleme ve optimizasyon.

Ayrıntılar: [docs/MIMARI.md](docs/MIMARI.md),
[docs/SAYISAL-DOGRULAMA.md](docs/SAYISAL-DOGRULAMA.md).

## Klasörler

| Yol | İçerik |
|---|---|
| `crates/engine` | İstatistik motoru (saf Rust, arayüzden bağımsız) |
| `apps/desktop` | Masaüstü uygulaması: React/TypeScript arayüz |
| `apps/desktop/src-tauri` | Tauri 2 kabuğu |
| `docs` | Mimari ve doğrulama belgeleri |

## Geliştirme (macOS)

Gerekenler: [Rust](https://rustup.rs), Node.js 22, Xcode komut satırı araçları
(`xcode-select --install`).

```sh
# Motor testleri (NIST doğrulaması dahil)
cargo test -p stat-engine

# Uygulamayı geliştirme modunda açmak
cd apps/desktop
npm ci
npm run tauri dev

# Arayüz testleri
npm test
```
