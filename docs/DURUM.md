# Proje durumu ve devir notu

Bu belge yeni bir çalışma oturumunun kaldığı yerden devam etmesi için tutulur.
Her oturumun sonunda güncellenir. Ayrıntılı kurallar `CLAUDE.md`,
mimari `docs/MIMARI.md`, sayısal doğrulama ve tanımlar
`docs/SAYISAL-DOGRULAMA.md` içindedir.

## Vizyon

- **Masaüstü istatistik programı (F1):** kalite bölümleri için (IATF 16949,
  ISO 9001) Türkçe öncelikli istatistik ve kalite aracı. Tauri 2 + React/TS
  arayüz, Rust istatistik motoru (`crates/engine`).
- **Y6S proje uygulaması (F2):** DMAIC/DFSS projelerini yürütmek için
  proje planlama tarzında **web** uygulaması. İstatistik programıyla birlikte
  paket olarak satılacak; masaüstünden dışa aktarma/bağlantı kancası eklenecek.
- **Tanıtım sitesi:** sonra yapılacak, tasarımı ve metni özgün olacak.
- Ürün adı henüz yok; kodda "İstatistik Platformu (çalışma adı)" geçer. İç
  çalışma adı ürünün hiçbir yerinde görünmez.

## Alınan kararlar

- Her istatistik hesabı motorda yapılır; motor G/Ç, ağ, iş parçacığı ve
  Tauri'den bağımsızdır (WebAssembly'e derlenebilir).
- Her yöntem referans değerli testle gelir (NIST StRD, R, SciPy,
  statsmodels ya da ders kitabı); p değerleri her testte gösterilir.
- Her araç için **kendi örnek verimizle ve kendi ekran görüntülerimizle**
  Türkçe yardım sayfası yazılacak. Başka ürünlerin metni, örnek verisi,
  görünümü ve menü yerleşimi kullanılmaz.
- İş küçük PR'lar halinde ilerler. Kullanıcının kalıcı onayı var: PR'ın dört
  CI işi (Motor ve NIST doğrulaması, Arayüz, Bağımlılık lisansları, Masaüstü
  kabuğu) yeşil olunca `main`'e birleştirilir.
- Ekran görüntüleri proje dosyalarında `ekran-goruntuleri/` altında toplanır
  (yardım sayfalarında kullanılacak).

## Biten araçlar (main)

- **Veri işlemleri (Düzen, Veri, Hesap menüleri):** geri al/yinele, sırala,
  sıra numarası, satır/sütun silme, koşula göre satır seçme, yığma/ayırma,
  yeniden kodlama, metni sayıya çevirme, metin birleştirme, sayı dizisi ve
  tekrarlı liste, satır istatistikleri, standartlaştırma, gösterge
  değişkenleri (`crates/engine/src/manipulate.rs`), formülle sütun hesaplama
  (`crates/engine/src/formula.rs`), say tablosu, veriyi CSV/Excel olarak
  kaydetme.
- **Dosya:** yeni/aç/kaydet (`.istp`), veri içe aktarma (CSV/metin,
  Excel/ODS; Türkçe Excel CSV'si dahil), çıktıyı PDF ve Word (.docx) rapor
  olarak dışa aktarma, panoya kopyalama, örnek veri setleri.
- **Kurulum:** GitHub Actions ile imzasız macOS (.dmg, Apple Silicon + Intel)
  ve Windows (Türkçe kurulum .exe, .msi) paketleri (`docs/KURULUM.md`).
- **İstatistik:** tanımlayıcı istatistikler, histogram, kutu grafiği, normal
  olasılık grafiği, dağılım tanılama, korelasyon, doğrusal regresyon,
  uydurulmuş doğru grafiği, adımsal regresyon, genel doğrusal model, ikili
  lojistik regresyon, çalışma grafiği, çok değişkenli grafik, tolerans aralığı.
- **Temel testler:** t testleri, oran testleri, ki-kare, parametrik olmayan
  testler, eşit varyans testi, tek yönlü ANOVA, güç ve örneklem büyüklüğü.
- **Kalite araçları:** kontrol grafikleri (I-MR, X̄-R, X̄-S, gruplar arası/içi I-MR-R/S), nitelik kontrol
  grafikleri (P, NP, C, U, Laney P′ ve U′), EWMA/CUSUM, süreç yeterliliği (gruplar arası/içi σ, Box-Cox ve Johnson dönüşümü), yeterlilik özet
  raporu, nitelik yeterliliği, Pareto, neden-sonuç (balık kılçığı),
  nitelik ve değişken kabul örneklemesi (plan oluşturma/karşılaştırma, OC
  ve AOQ, ölçülen lotun kararı), Gage R&R (çaprazlı ve iç içe; çalışma sayfası oluşturma), tip 1
  ölçüm sistemi çalışması, doğrusallık ve sapma, öznitelik uyuşma analizi.
- **Deney tasarımı:** faktöriyel tasarım oluşturma/analiz, yanıt yüzeyi
  (CCD, Box–Behnken) oluşturma/analiz, yanıt optimizasyonu.

## Son oturum (18 Aralık 2026)

- Minitab menüleriyle karşılaştırılan eksik listesi önerilen sırayla
  kapatılıyor. Birleşenler: PR 48 ve 50 (veri işleme: sıralama, alt küme,
  yığma, yeniden kodlama, formüller, CSV/Excel dışa aktarma, sayım tablosu,
  geri al), PR 53 (balık kılçığı, nitelik kabul örneklemesi), PR 55
  (değişkenlere göre kabul örneklemesi), 57–59 (Laney P′/U′, I-MR-R/S,
  arası/içi yeterlilik), 61 (Johnson dönüşümü), 63 (Gage R&R / öznitelik
  uyuşma çalışma sayfası oluşturma), 65 (üstel, en küçük ve en büyük
  uç değer dağılımları: uydurma, tanılama ve normal dışı yeterlilik), 66
  (yeterlilik özet raporuna son 25 alt grup ve süreç yayılımı grafikleri),
  67 (işaret, Mood medyan ve Friedman testleri), 68 (tek yönlü
  ANOVA'da Fisher LSD ve Games-Howell), 69 (Dunnett: kontrole karşı
  karşılaştırma), 70 (Grubbs aykırı değer testi), 71 (olasılık dağılımı hesaplayıcı), 72 (serpme, bireysel değer ve
  aralık grafikleri), 73 (çubuk ve pasta grafikleri), 74 (grafiksel özet), son PR (zaman serisi
  ve olasılık dağılım grafikleri).
- Görünüm ve hız işi ayrı yürüyor (koyu tema, kenar çubuğu, lib/plot ile
  hızlı çizim). Yeni grafiklerde `lib/plot.ts` (`linePath`, `maxOf`,
  `circlesPath`) kullanılır; App.css'te renk yerine değişkenler.

## Sıradaki iş (kaldığı yerden)

1. Ö2 ve Ö3 dalgaları (açık liste: Minitab eksik listesi belgesi).

## Hız ve arayüz (18 Aralık 2026)

- Birleşenler: PR 49 (Tauri komutları ana iş parçacığını kilitlemiyor,
  `#[tauri::command(async)]`), 51 (çalışma sayfası satır sanallaştırma:
  100 bin satırda tuş tepkisi ~35 ms), 52 (grafiklerde piksel başına
  seyreltme `lib/plot.ts`, `minOf`/`maxOf`; büyük dizide `Math.min(...)`
  yığın taşması giderildi), 54 (açık/koyu/sistem teması `lib/theme.ts`,
  analizleri ve sonuçları gösteren sol kenar çubuğu, Ctrl+K analiz arama).
- PR 56 (sonuç kartları, `lib/summary.ts`) ve PR 60 (çalışma sayfası
  yalnız değiştiyse motora gönderilir) birleşti. Hız dışındaki arayüz PR'ları
  için kalıcı onay yok, her biri ayrıca sorulur.
- Dosya biçimi 2: kontrol grafiği serileri sütun biçiminde. 100 bin noktalı
  I-MR çıktısı 23 MB → 2,7 MB (dosyada 38 MB → 4 MB); biçim 1 dosyaları
  açılırken dönüştürülür.
- Arayüz kuralları: renkler yalnız `App.css` değişkenlerinden (koyu tema
  değişkenleri değiştirir; grafikler beyaz çizilip ekranda `--chart-filter`
  ile çevrilir). Çok noktalı grafiklerde `lib/plot.ts` kullanın. Yeni bir
  analize özet şeridi eklemek için `lib/summary.ts`'e bir `case` yeter.
- Taslaklar ve ölçüm betikleri: proje dosyalarında `arayuz-onerisi/`.

## Kalan sıra (F1)

1. Kod imzalama (Apple Developer ID, Windows sertifikası): ürün sahibinin
   kararı bekleniyor, bkz. `docs/KURULUM.md`.
2. Her araç için ekran görüntülü Türkçe yardım sayfaları.
3. Ardından F2: Y6S web proje uygulaması ve masaüstü bağlantı kancası.

## Çalışma notları

- PR öncesi: `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, `apps/desktop` içinde
  `npm run typecheck && npm test`. CI Rust 1.100 kullanır; yerelde de aynı
  sürümle clippy çalıştırın.
- Yeni analiz eklerken arayüzde: `types.ts` birleşim üyeleri, i18n (tr ve en),
  iletişim kutusu, `OutputPane` (gözlem sayısı, başlık, görünüm), `App`
  (başlık, menü, açma/kapama).
- `main`'i güncellerken açık refspec kullanın:
  `git fetch origin +refs/heads/main:refs/remotes/origin/main`.
