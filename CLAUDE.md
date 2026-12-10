# Proje kuralları

- Kullanıcıyla Türkçe konuş. Kod tanımlayıcıları İngilizce, yorumlar ve belgeler Türkçe.
- Her istatistik hesabı `crates/engine` içinde yapılır; arayüz yalnızca gösterir.
- `crates/engine` G/Ç, ağ, iş parçacığı veya Tauri'ye bağımlı olamaz (WebAssembly'e derlenebilmeli).
- Yeni bir istatistik yöntemi, referans değerli testle birlikte gelir (NIST StRD, R/SciPy'den alınmış sabit değerler veya ders kitabı örneği). Referansın kaynağını test yorumuna yaz.
- Birden çok tanımı olan istatistiklerde seçilen tanımı `docs/SAYISAL-DOGRULAMA.md` "Tanımlar" tablosuna ekle.
- Bağımlılık lisansı yalnızca `deny.toml` izin listesinden olabilir. GPL/AGPL kod (R, JASP, jamovi) kopyalanmaz.
- Başka istatistik ürünlerinin adı, görünümü, menü yerleşimi, yardım metinleri ve örnek verileri kullanılmaz.
- Proje dosyası biçimi değişirse `FORMAT_VERSION` artırılır ve eski sürümü okuyan dönüşüm yazılır.
- PR açmadan önce: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `apps/desktop` içinde `npm run typecheck && npm test`.
