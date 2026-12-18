# Mimari

Bu belge uygulamanın katmanlarını, modül yapısını ve veri modelini anlatır.
Ürün adı henüz seçilmedi; kodda ve belgelerde "İstatistik Platformu" çalışma
adı kullanılıyor.

## Katmanlar

```
┌────────────────────────────────────────────────────────────┐
│ Arayüz (apps/desktop/src)  React + TypeScript              │
│  Çalışma sayfası · Çıktı bölmesi · Analiz diyalogları      │
│  Yalnızca gösterir; hiçbir istatistik hesabı yapmaz.       │
└───────────────▲────────────────────────────────────────────┘
                │ Tauri komutları (JSON)
┌───────────────┴────────────────────────────────────────────┐
│ Masaüstü kabuğu (apps/desktop/src-tauri)  Rust + Tauri 2   │
│  Proje durumunu tutar, motoru çağırır, dosya işlemleri.    │
└───────────────▲────────────────────────────────────────────┘
                │ Rust çağrısı
┌───────────────┴────────────────────────────────────────────┐
│ İstatistik motoru (crates/engine)  saf Rust                │
│  Veri modeli · Proje dosyası · Tanımlayıcı istatistik ·    │
│  Dağılımlar · Regresyon · (SPC, yeterlilik, MSA, DOE...)   │
│  G/Ç, ağ ve iş parçacığı kullanmaz → WebAssembly'e derlenir│
└────────────────────────────────────────────────────────────┘
```

**Kural:** Her hesap motorda yapılır ve motorun testleriyle doğrulanır. Arayüz
bir sayıyı yalnızca biçimlendirir (yuvarlama, ondalık virgülü).

## Modüler ürün yapısı

Ürün tek parça değil, birbirine aynı veri modeliyle bağlı modüllerden oluşur.
Kullanıcı yalnızca istatistik kullanabilir; proje yönetimi ve optimizasyon
modülleri isteğe bağlıdır ve lisansla açılır.

| Modül | İçerik | Faz | Zorunlu mu? |
|---|---|---|---|
| **Çekirdek istatistik** | Çalışma sayfası, tanımlayıcı istatistik, testler, SPC, yeterlilik, MSA, regresyon/ANOVA, DOE | F1 | Her pakette |
| **İyileştirme projeleri** | DMAIC, DMADV/DFSS, 8D, Kaizen, A3, PDCA yol haritaları; faz kapıları; Yalın formları | F2 | İsteğe bağlı |
| **Modelleme ve optimizasyon** | Yanıt optimizasyonu, Monte Carlo, LP/MIP (HiGHS), modelleme dili, simülasyon | F2–F3 | İsteğe bağlı |

Modüller arasındaki bağ **kimliklerle** kurulur, kopyalayıp yapıştırmayla değil:

- Bir CTQ (projenin Y'si), çalışma sayfasındaki sütuna `ColumnRef` ile bağlanır.
- Bir analiz sonucu, bir faza kanıt olarak `AnalysisId` ile bağlanır.
- Bir DOE/regresyon modeli, optimizasyon modelinde amaç ya da kısıt olarak
  aynı kimlikle kullanılır (F2).

Bu sayede istatistik modülü tek başına eksiksiz çalışır; diğer modüller
yüklendiğinde mevcut veriye ve analizlere yeni bir katman ekler.

Kod düzeyinde karşılığı:

- `crates/engine` çekirdek istatistiktir ve hiçbir modüle bağımlı değildir.
- İyileştirme projeleri ve optimizasyon ileride ayrı crate'ler olacak
  (`crates/improvement`, `crates/optimize`); motoru kullanırlar, motor onları
  bilmez.
- Proje dosyasında modüllere ait bölümler isteğe bağlı alanlardır
  (`Project::improvement`; optimizasyon için ileride benzeri). Modül kapalıyken
  oluşturulan dosya, modül açıkken sorunsuz açılır; tersi de geçerlidir
  (bilinmeyen bölüm korunur ve uyarı verilir).

## Veri modeli

`crates/engine/src/data.rs`, `crates/engine/src/project.rs`

- **Sütun tabanlı çalışma sayfası.** Her sütunun tek türü var: sayı, metin,
  tarih. Eksik değer `None`; `NaN` asla eksik değer anlamında kullanılmaz.
- **Kalıcı kimlikler.** Sütun ve sayfaların kimliği vardır; ad değişse de
  analizler ve proje öğeleri bağını korur.
- **Tekrar üretilebilir analiz.** Proje dosyası her analizin tanımını
  (`AnalysisSpec`: hangi sütunlar, hangi seçenekler) ve sonucunu birlikte
  saklar. Denetimde "bu değer nasıl hesaplandı?" sorusunun cevabı dosyadadır;
  veri değişirse tanım yeniden çalıştırılır.
- **Sürümlü dosya biçimi.** `format_version` alanı var; biçim değiştiğinde
  eski sürümden dönüştürme yazılır (`project::migrate`). Daha yeni sürümün
  dosyası açılmaz, açık bir mesajla reddedilir. Biçim 2: kontrol grafiği
  serileri sütun biçiminde (`spc::charts::CompactSeries`; sabit sınırlar tek
  değer, işaretler yalnız işaretli noktalar için). Arayüz serileri
  `lib/series.ts` ile motordan gelir gelmez nokta listesine açar.
- **Dosya (`.istp`, JSON).** Okuma/yazma masaüstü kabuğundadır (motor G/Ç
  yapmaz). Yol yalnızca işletim sisteminin kaydet/aç iletişim kutusundan
  gelir; arayüz dosya yolu gönderemez. Yazma önce geçici dosyaya, sonra
  taşıma ile yapılır; yazma yarıda kalırsa eski dosya bozulmaz. Sayılar
  `float_roundtrip` ile yazılıp okunur, değerler bit düzeyinde korunur.

## Sayısal yöntem ilkeleri

Ayrıntı ve güncel sonuçlar: [SAYISAL-DOGRULAMA.md](SAYISAL-DOGRULAMA.md).

- Toplamlar telafili (Neumaier) toplama ile yapılır.
- Ortalama ve varyans düzeltmeli iki geçişli algoritmayla hesaplanır.
- Regresyon normal denklemlerle değil Householder QR ile çözülür; tahminciler
  merkezlenir ve sonuç, iki kat duyarlıklı kalıntılarla (Ogita-Rump-Oishi
  Dot2) genişletilmiş sistem üzerinden iyileştirilir.
- Dağılım fonksiyonları kuyruklarda göreli doğruluğu korur (Φ için `erfc`).

## Lisans kuralı

Ürüne yalnızca MIT, BSD, Apache-2.0, ISC, BSL-1.0, MPL-2.0, Zlib ve Unicode
lisanslı bağımlılık girer. GPL/AGPL kod (R, JASP, jamovi) koda karışamaz; R ve
Python yalnızca test ortamında referans değer üretmek için kullanılabilir.
`deny.toml` bu kuralı her derlemede denetler.

## Fikri mülkiyet

İşlevi taklit edebiliriz, ifadeyi kopyalayamayız. Başka ürünlerin adı, renkleri,
ikonları, menü yerleşimi, yardım metinleri ve örnek veri setleri
kullanılmaz. Görsel dil kendimizindir (`apps/desktop/src/App.css`).

## Platformlar

Önce macOS (geliştirici makinesi), ardından Windows (müşterilerin büyük
çoğunluğu). CI her iki platformda da kabuğu derler.
