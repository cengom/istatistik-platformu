# Sayısal doğrulama

Bir istatistik yazılımında tek yanlış değer güveni yok eder. Bu yüzden her
yöntem, sertifikalı referans değerlerle otomatik olarak test edilir ve testler
her değişiklikte CI'da çalışır.

## Ölçü: LRE

LRE (log relative error), hesaplanan değerin sertifikalı değerle kaç anlamlı
basamakta uyuştuğunu gösterir:

    LRE = -log10( |hesaplanan - sertifikalı| / |sertifikalı| )

Çift duyarlıklı sayılarda üst sınır yaklaşık 15'tir.

**Hedefler:** düşük ve orta zorlukta en az 9, yüksek zorlukta en az 6 basamak.
Testler bu hedeflerin üstünde, bugünkü başarıya yakın eşiklerle yazıldı; böylece
bir değişiklik doğruluğu düşürürse test hemen kırılır.

## NIST StRD sonuçları

Kaynak: [NIST Statistical Reference Datasets](https://www.itl.nist.gov/div898/strd/).
Veri dosyaları `crates/engine/tests/data/nist/` altında değiştirilmeden duruyor.
Testi çalıştırıp tabloyu görmek için:

    cargo test -p stat-engine --test nist_univariate --test nist_linear_regression -- --nocapture

### Tek değişkenli özet istatistikler

| Veri seti | Zorluk | Ortalama | Std. sapma | Öz ilişki (gecikme 1) |
|---|---|---|---|---|
| PiDigits | düşük | 15,0 | 15,0 | 14,9 |
| Lottery | düşük | 15,0 | 15,0 | 15,0 |
| Lew | düşük | 15,0 | 15,0 | 14,8 |
| Mavro | düşük | 15,0 | 13,1 | 13,7 |
| Michelso | düşük | 15,0 | 13,8 | 13,4 |
| NumAcc1 | düşük | 15,0 | 15,0 | 15,0 |
| NumAcc2 | orta | 15,0 | 15,0 | 15,0 |
| NumAcc3 | orta | 15,0 | 9,5 | 15,0 |
| NumAcc4 | yüksek | 15,0 | 8,3 | 15,0 |

NumAcc3 ve NumAcc4'te standart sapmadaki sınır, verinin kendisinden gelir:
1000000,1 ve 10000000,1 gibi değerler ikili sayı sisteminde tam
gösterilemez; okuma anındaki yuvarlama ~1e-9 mertebesindedir ve 0,1'lik
sapmalarda 8-9 basamağa izin verir. Bu, çift duyarlıklı aritmetik kullanan
tüm yazılımlar için geçerlidir.

### Doğrusal regresyon

Tüm katsayılar, standart hatalar, artık standart sapması, R², regresyon ve hata
kareler toplamı ile F değerinin en düşük LRE'si:

| Veri seti | Zorluk | Model | En düşük LRE |
|---|---|---|---|
| Norris | düşük | doğrusal | 13,7 |
| Pontius | düşük | 2. derece | 13,5 |
| NoInt1 | orta | sabitsiz | 14,7 |
| NoInt2 | orta | sabitsiz | 14,9 |
| Longley | yüksek | 6 tahminci | 14,6 |
| Wampler1 | yüksek | 5. derece | 14,7 |
| Wampler2 | yüksek | 5. derece | 13,2 |
| Wampler3 | yüksek | 5. derece | 14,5 |
| Wampler4 | yüksek | 5. derece | 14,5 |
| Wampler5 | yüksek | 5. derece | 13,7 |
| Filip | yüksek | 10. derece | 7,6 |

Filip, NIST'in en zor doğrusal regresyon setidir; çift duyarlıklı aritmetikte
neredeyse rank eksiktir ve birçok paket bu veride bir terimi düşürür. Motor bu
seti çözüyor; Filip testi, motorun bir gün çözemezse sessizce yanlış sonuç
vermek yerine açık hata döndürmesini de güvence altına alır.

## Kontrol grafiği sabitleri

d2(n) ve d3(n), açıklık dağılımının integrallerinden sayısal olarak hesaplanıp
`crates/engine/src/spc/d2_d3_table.in` dosyasına yazıldı (n = 2-50; betik:
`docs/scripts/d2_d3.py`). Testler n = 2 ve 3 için kesin değerlerle (2/√π, 3/√π,
√(2 − 4/π)) en az 9 basamak, n = 2-25 için yayımlanmış 3 basamaklı tablolarla
tam uyumu denetler. c4(n) kapalı formülle (gamma fonksiyonu) hesaplanır.

Kontrol grafiği ve yeterlilik hesaplarının testleri elle çözülmüş örneklere ve
yayımlanmış A2, A3, D4, B4 sabitlerine dayanır. Montgomery ve AIAG el
kitaplarındaki çözümlü örneklerle karşılaştırma uzman incelemesiyle
eklenecek.

## Diğer referanslar

- **Normal dağılım:** Φ ve Φ⁻¹ değerleri 50 basamak duyarlıkla (mpmath)
  hesaplanan referanslarla karşılaştırılır; Φ⁻¹(Φ(x)) dönüşü 1e-15'ten 0,5'e
  kadar test edilir.
- **Ki-kare, t, F dağılımları:** cdf, sağ kuyruk ve ters fonksiyonlar SciPy 1.18
  değerleriyle karşılaştırılır (LRE ≥ 12).
- **Hipotez testleri:** t (tek, iki, eşleştirilmiş), Z, tek/iki varyans ve
  Anderson-Darling sonuçları SciPy 1.18 ve statsmodels 0.14 ile; regresyon p
  değerleri statsmodels OLS ile karşılaştırılır.
- **Yeterlilik güven aralıkları:** Montgomery'nin çözümlü örnekleri (Cp ve
  Cpk) ve SciPy ki-kare yüzdelikleri.
- **Kabul örneklemesi:** Pa değerleri SciPy `binom.cdf` (nitelikler) ve
  `norm` (değişkenler) ile; plan arama
  sonuçları (n, c) ve AOQ/ATI/AOQL SciPy ile bağımsız hesaplanan değerlerle
  karşılaştırılır.
- **ANOVA ve Gage R&R:** tek yönlü ANOVA SciPy `f_oneway` ile; Gage R&R
  kareler toplamları statsmodels `anova_lm` ile, F/p değerleri SciPy ile,
  varyans bileşenleri AIAG formülleriyle bağımsız olarak hesaplanan
  değerlerle karşılaştırılır (hem etkileşimli hem indirgenmiş model).
- **Nitelik grafikleri:** Montgomery'nin çözümlü P (Örnek 7.1) ve C
  (Örnek 7.3) grafiği örnekleri: merkez, sınırlar ve sınır dışı noktalar.
- **Studentized range ve Tukey:** cdf, sağ kuyruk ve ters fonksiyon SciPy
  `studentized_range` ile (mutlak hata < 1e-9); Tukey aralıkları ve p
  değerleri SciPy `tukey_hsd` ile karşılaştırılır.
- **Oran ve ki-kare testleri:** kesin binom testi ve Clopper-Pearson aralığı
  SciPy `binomtest` ile; z testleri ve Wald aralıkları statsmodels
  `proportions_ztest`, `test_proportions_2indep`, `confint_proportions_2indep`
  ile; Fisher kesin testi SciPy `fisher_exact` ile; ki-kare bağımsızlık ve G
  istatistiği SciPy `chi2_contingency` ile; uyum iyiliği SciPy `chisquare` ile.
- **Faktöriyel deney:** Montgomery, *Design and Analysis of Experiments*,
  Örnek 6.2 (tekrarsız 2⁴, filtrasyon hızı) etkileri ve anlamlı terimler;
  Lenth PSE ve hata payı SciPy ile. Tekrarlı ve merkez noktalı 2³ tasarımda
  katsayılar, standart hatalar, p değerleri, eğrilik, R² ve R²(tahmin)
  statsmodels OLS ile karşılaştırılır. Kesirli tasarım: Montgomery Örnek 8.1
  (2^(4−1), I = ABCD) etkileri ve alias yapısı; üreteç ve çözünürlükler NIST
  e-Handbook tablosuyla. Kodsuz denklemin tasarım noktalarında kodlu modelle
  aynı değeri verdiği test edilir.
- **Box-Cox:** λ tahmini, güven aralığı ve log-olabilirlik SciPy `boxcox`,
  `boxcox_llf` ile; dönüştürülmüş yeterlilik NumPy ile hesaplanan Pp/Ppk ile.
- **Regresyon artık analizi:** kaldıraç, standartlaştırılmış ve silinmiş
  artıklar, Cook uzaklığı, Durbin-Watson ve VIF statsmodels `OLSInfluence`,
  `durbin_watson` ve `variance_inflation_factor` ile.
- **İki yönlü ANOVA:** Montgomery Örnek 5.1 (pil ömrü, 3 × 3, 4 tekrar) ve
  aynı verinin 4 gözlemi atılmış dengesiz hâli; KT, F ve p değerleri
  statsmodels `anova_lm(typ=3)` (Sum kodlaması) ile, etkileşimli ve
  etkileşimsiz model. Tukey farkları ve SH'leri statsmodels OLS `t_test` ile,
  q/p SciPy `studentized_range` ile.
- **Öznitelik uyuşma:** Fleiss kappa'sı Wikipedia "Fleiss' kappa" çözümlü
  örneği ve statsmodels `fleiss_kappa` ile; standart hata ve kategori
  kappaları Fleiss, Nee ve Landis (1979) formülleriyle NumPy/SciPy'de;
  uyuşma oranı güven aralıkları statsmodels `proportion_confint(method="beta")`.
- **Normal dışı yeterlilik:** Weibull EÇO parametreleri olabilirlik
  denkleminin SciPy `brentq` ile kökü (ve `weibull_min.fit(floc=0)`),
  lognormal SciPy `lognorm.fit(floc=0)`; Weibull AD istatistiği ve p SciPy
  `anderson(ln x, "gumbel_l", method="interpolate")`; yüzdelikler, Pp/Ppk ve
  beklenen ppm SciPy `ppf`/`cdf`/`sf` ile.
- **Eşit varyans testi:** SciPy `bartlett`, `levene(center="median")`;
  σ aralıkları `chi2.ppf` ile Bonferroni düzeltmeli.
- **Parametrik olmayan testler:** SciPy `mannwhitneyu` (varsayılan yöntem
  seçimi), `wilcoxon` (kesin; bağlı veride `method="asymptotic"`), `kruskal`;
  Hodges-Lehmann tahminleri NumPy medyanıyla.
- **Güç ve örneklem büyüklüğü:** merkezi olmayan t cdf'i SciPy `nct.cdf` ile
  (mutlak hata < 1e-9); güç statsmodels `TTestPower` ve `TTestIndPower`
  `power` ile; saptanabilir fark güç denkleminin SciPy `brentq` ile kökü.
  Merkezi olmayan F sağ kuyruğu SciPy `ncf.sf` ile; ANOVA gücü statsmodels
  `FTestAnovaPower` ile; oran gücü Fleiss formülünün SciPy `norm` ile hesabı
  (0,30–0,20 için grup başına 294 ders kitabı değeri).
- **Doğrusallık ve sapma:** kendi örnek verimizde (5 referans × 6 tekrar)
  regresyon katsayıları, SH, p, s, R² ve güven bandı statsmodels OLS ve
  `get_prediction` ile; referans başına sapma testleri SciPy `ttest_1samp`
  ile; genel sapma birleştirilmiş SD ile SciPy `t.sf`.
- **Nitelik yeterliliği:** binom aralığı SciPy
  `binomtest(...).proportion_ci(method="exact")`, süreç Z SciPy `norm.isf`;
  Poisson aralığı SciPy `chi2.ppf` ile.
- **Tip 1 ölçüm cihazı:** Cg/Cgk formüllerinin NumPy ile doğrudan hesabı
  (L = 6 ve 4), sapma testi SciPy `ttest_1samp` ile.
- **EWMA ve CUSUM:** kendi örnek verimizde (30 bireysel değer ve değişken
  büyüklüklü 4 alt grup) Montgomery, *Introduction to Statistical Quality
  Control* Böl. 9 formüllerinin NumPy ile bağımsız hesabı.
- **Planlanan:** R ve SciPy ile rastgele üretilmiş binlerce veri setinde
  karşılaştırma; Montgomery ve AIAG el kitaplarındaki çözümlü örnekler
  (SPC, yeterlilik, MSA).

## Tanımlar

Birden çok tanımı olan istatistiklerde seçilen tanım burada kayıtlıdır.

| İstatistik | Tanım |
|---|---|
| Standart sapma | Payda n − 1 |
| Çeyreklikler (Q1, Q3) ve medyan | Konum p·(n+1), komşu değerler arasında doğrusal ara değerleme (Hyndman-Fan tür 6). Excel'in `QUARTILE.EXC` fonksiyonuyla aynı, `QUARTILE`/`QUARTILE.INC` ile farklıdır. |
| Çarpıklık | Düzeltilmiş G1 = n / ((n−1)(n−2)) · Σ z³ |
| Basıklık | Düzeltilmiş fazlalık G2 = n(n+1) / ((n−1)(n−2)(n−3)) · Σ z⁴ − 3(n−1)² / ((n−2)(n−3)) |
| Öz ilişki (gecikme 1) | Σ (xₜ − x̄)(xₜ₊₁ − x̄) / Σ (xₜ − x̄)² |
| Sabitsiz modelde R² | Merkezlenmemiş: 1 − KT_hata / Σ y² |
| Kontrol sınırları | Merkez ± 3σ; alt grup ortalamasında σ/√nᵢ, alt grup büyüklüğüne göre noktadan noktaya değişir. Açıklık ve std sapma grafiklerinde alt sınır sıfırın altına düşerse sınır yoktur. |
| I-MR σ | Ortalama hareketli açıklık (uzunluk 2) / d2(2) |
| Xbar-R σ | Ortalama(Rᵢ / d2(nᵢ)), tek gözlemli alt gruplar hariç |
| Xbar-S σ | Ortalama(sᵢ / c4(nᵢ)), tek gözlemli alt gruplar hariç |
| Yeterlilikte alt grup içi σ | Alt grup büyüklüğü 1 ise MR̄ / d2(2); aksi halde birleştirilmiş std sapma / c4(Σ(nᵢ−1)+1) |
| Yeterlilikte genel σ | Tüm verinin örneklem std sapması (payda n − 1), c4 düzeltmesi yok |
| Box-Cox dönüşümü | (y^λ − 1)/λ, λ = 0'da ln y (artan biçim; indeksler y^λ ile aynı). λ profil log-olabilirliği ℓ(λ) = (λ − 1)Σ ln y − n/2·ln σ̂²(λ) (σ̂² payda n) en büyüklenerek, [−5, 5] aralığında Brent yöntemiyle. %95 aralık: ℓ(λ) ≥ ℓ(λ̂) − χ²₁;₀,₉₅/2. Kullanılan λ: 0,5'in katına yuvarlanmış değer aralıktaysa o, değilse λ̂ |
| Box-Cox yeterlilik | Veri, AŞS, ÜŞS ve hedef dönüştürülür, normal yeterlilik dönüştürülmüş ölçekte hesaplanır. Veri ve sınırlar pozitif olmalı. Dönüşümden önce ve sonra Anderson-Darling p değeri bildirilir |
| Normal dışı yeterlilik | Yüzdelik yöntemi (ISO 22514-2): Pp = (ÜŞS − AŞS)/(P₉₉,₈₆₅ − P₀,₁₃₅), PPU = (ÜŞS − medyan)/(P₉₉,₈₆₅ − medyan), PPL = (medyan − AŞS)/(medyan − P₀,₁₃₅), Ppk = min. Yüzdelikler ve beklenen ppm uydurulan dağılımdan. Weibull iki parametreli EÇO; lognormal ln x ortalaması ve EÇO std sapması (payda n). Uyum: Weibull için ln x üzerinde Gumbel AD, Stephens (1977) tablosu A²(1 + 0,2/√n), p doğrusal ara değerleme, [0,01; 0,25] dışında sınır olarak; lognormal için ln x'e normal AD. Alt grup içi (Cp/Cpk) verilmez |
| Olasılık grafiği konumu (dağılım tanılama) | Benard medyan sırası (i − 0,3)/(n + 0,4). Eksenler doğrusallaştırılır: normal x ve Φ⁻¹(p); lognormal ln x ve Φ⁻¹(p); Weibull ln x ve ln(−ln(1 − p)). "En iyi uyan" = en büyük AD p değeri |
| Cpm | (ÜŞS − AŞS) / (6·√(Σ(x − T)² / (n − 1))) |
| Özel neden testleri | Nelson (1984) varsayılanları: 1) 1 nokta > 3σ, 2) 9 nokta aynı tarafta, 3) 6 nokta sürekli artan/azalan, 4) 14 nokta sırayla aşağı-yukarı, 5) 3'ün 2'si aynı tarafta > 2σ, 6) 5'in 4'ü aynı tarafta > 1σ, 7) 15 nokta 1σ içinde, 8) 8 nokta 1σ dışında. Pencereyi tamamlayan son nokta işaretlenir; 5 ve 6'da son nokta da bölge dışında olmalıdır. Dağılım grafiklerinde (MR, R, S) yalnızca test 1 uygulanır. Eksik nokta pencereyi böler. |
| İki örneklem t | Varsayılan Welch (varyanslar eşit kabul edilmez), serbestlik derecesi Welch–Satterthwaite; "varyansları eşit kabul et" seçilirse birleştirilmiş varyans, SD = n₁ + n₂ − 2 |
| Eşleştirilmiş t | Fark = 1. sütun − 2. sütun; iki sütundan birinde eksik olan satır atılır |
| Tek varyans testi | İstatistik (n−1)s²/σ₀², ki-kare (n−1); iki yönlü p = 2·min(sol, sağ kuyruk). Tahmin ve aralık σ ölçeğinde |
| İki varyans testi | F = s₁²/s₂², SD (n₁−1, n₂−1); iki yönlü p = 2·min(sol, sağ kuyruk). Tahmin ve aralık σ₁²/σ₂² ölçeğinde |
| Anderson-Darling | Ortalama ve std sapma (payda n − 1) veriden tahmin edilir. p değeri düzeltilmiş A* = A²(1 + 0,75/n + 2,25/n²) üzerinden D'Agostino ve Stephens (1986) parçalı formülüyle |
| Tek yönlü güven aralığı | Alternatif hipotezle tutarlı: "büyük" seçilince yalnız alt sınır, "küçük" seçilince yalnız üst sınır |
| Regresyon p değerleri | Katsayılar: iki yönlü t, SD = artık SD. Genel F: sağ kuyruk F(regresyon SD, artık SD) |
| Sıra numarası (veri işlemi) | En küçük değer 1; eşit değerlere sıralarının ortalaması (SciPy `rankdata(method="average")`). Boş hücre sıra almaz ve diğer sıraları etkilemez |
| Standartlaştırma (veri işlemi) | z = (x − x̄)/s, s payda n − 1; "0–1 aralığı" (x − min)/(max − min). Değerler sütunun dolu hücrelerinden |
| Satır istatistikleri | Seçilen sütunlardaki dolu hücrelerden; std sapma payda n − 1, medyan Hyndman-Fan tür 6 (çift sayıda değerde ortadaki iki değerin ortalaması). Satırın tamamı boşsa sonuç boş; sayım ve boş sayısı her zaman yazılır |
| Metin sıralaması | Türk alfabesi (a b c ç d e f g ğ h ı i j k l m n o ö p r s ş t u ü v y z), büyük/küçük harf duyarsız (I → ı, İ → i); rakam ve noktalama harflerden önce. Eşitlikte özgün metin karar verir. Boş hücreler yönden bağımsız olarak sonda; sıralama kararlıdır |
| Formülde yuvarlama | `yuvarla(x; d)`: önce 15 anlamlı basamağa, sonra d basamağa; yarımlar sıfırdan uzağa (2,345 → 2,35; −2,5 → −3), elektronik tablolarla aynı |
| Formülde sütun özetleri | `ortalama`, `stdsapma` (payda n − 1), `medyan` (Hyndman-Fan tür 6) yalnız dolu hücrelerden; sonuç her satıra yazılır. Tanımsız sonuç (sıfıra bölme, negatif karekök, sıfır/negatif logaritma) boş bırakılır ve sayısı bildirilir |
| Say tablosu yüzdesi | Payda dolu hücre sayısı; boş hücreler ayrıca bildirilir. Düzeyler küçükten büyüğe, metinde Türk alfabesi |
| CSV dışa aktarma | UTF-8 (BOM'lu), satır sonu CRLF, RFC 4180 tırnaklama. Ondalık virgülde alan ayırıcı `;`, noktada `,` |
| Kabul örneklemesi (nitelikler) | Tek örneklem planı, binom model: Pa(p) = P(X ≤ c), X ~ Bin(n, p) (düzenlileştirilmiş tamamlayıcı beta ile). Plan arama: her c = 0, 1, … için Pa(LTPD) ≤ β olan en küçük n bulunur; Pa(AQL) ≥ 1 − α sağlayan ilk (en küçük c'li) plan seçilir. AOQ = Pa·p·(N − n)/N, ATI = n + (1 − Pa)(N − n) (reddedilen partiler tam kontrol edilir, kusurlular değiştirilir); parti büyüklüğü verilmezse AOQ = Pa·p. AOQL, AOQ eğrisinin en büyüğü (ızgara + altın oran araması) |
| Laney P′ ve U′ | zᵢ = (değerᵢ − merkez)/σᵢ (P ya da U'nun σᵢ'si); σ_z = MR̄(z)/d2(2), d2(2) = 2/√π (Laney'in 1,128'i yerine kesin değer). Sınırlar merkez ± 3·σᵢ·σ_z; P′ üst sınırı 1'i aşamaz, negatif alt sınır yok |
| Gruplar arası/içi (I-MR-R/S) | I grafiği alt grup ortalamalarının ağırlıksız ortalaması ± 3·MR̄/d2(2). σ_iç seçilen yöntemle (R̄, S̄, birleştirilmiş). σ²_arası = max(0, (MR̄/d2(2))² − σ²_iç·ort(1/nᵢ)); σ_toplam = √(σ²_arası + σ²_iç). |
| Üstel ve uç değer dağılımları | Üstel tek parametreli (konum 0), ölçek EÇO = ortalama; AD p Stephens (1974) üstel tablosu A²(1 + 0,6/n), kritik değerler 0,916 / 1,062 / 1,321 / 1,591 / 1,959 (α 0,15 / 0,10 / 0,05 / 0,025 / 0,01). En büyük uç değer (Gumbel) EÇO, β ikiye bölmeyle; en küçük uç değer −x üzerinde en büyük uç değer uydurularak. İkisi de Gumbel AD tablosu A²(1 + 0,2/√n). Olasılık grafiği eksenleri: üstel x ve −ln(1 − p); en küçük uç değer x ve ln(−ln(1 − p)); en büyük uç değer x ve −ln(−ln p). Pozitif olmayan veride yalnız normal ve iki uç değer dağılımı denenir |
| Johnson dönüşümü | Chou, Polansky ve Mason (1998) dört yüzdelik yöntemi: yüzdelikler Hyndman-Fan tür 6; z 0,25–1,25 arası 0,01 adımla taranır; QR = mn/p² < 1 ise SB, > 1 ise SU, |QR − 1| ≤ 1e-9 ise SL. Tüm veriyi dönüştüremeyen z'ler atlanır; dönüştürülmüş verinin Anderson-Darling p değeri en büyük olan seçilir. Spesifikasyon sınırı ailenin tanım aralığı dışındaysa hata verilir |
| Gruplar arası/içi yeterlilik | Cp, Cpk ve beklenen ppm (süreç içi) σ_toplam = √(σ²_arası + σ²_iç) ile; σ_iç birleştirilmiş s / c4(Σ(nᵢ − 1) + 1), σ_arası I-MR-R/S'deki gibi. Pp, Ppk genel σ ile. Cp/Cpk güven aralıkları yaklaşık (SD n − 1) |
| Kabul örneklemesi (değişkenler) | Tek örneklemli k yöntemi, ölçümler normal. Karar: her verilen sınır için Z = (x̄ − AÖS)/σ̂ ya da (ÜÖS − x̄)/σ̂ ≥ k; σ̂ bilinen σ ya da s (payda n − 1). Pa(p) σ biliniyorsa Φ(√n(z_p − k)) (kesin), bilinmiyorsa Φ(√n(z_p − k)/√(1 + k²/2)) (Wallis yaklaşımı); z_p = Φ⁻¹(1 − p), tek sınır. Plan: k = (z_AQL·z_β + z_LTPD·z_α)/(z_α + z_β), n = ((z_α + z_β)/(z_AQL − z_LTPD))², σ bilinmiyorsa (1 + k²/2) ile çarpılır, yukarı yuvarlanır. AOQ/ATI/AOQL nitelik planıyla aynı |
| Neden-sonuç diyagramı | Her sütun bir ana dal, dolu hücreleri o dalın nedenleri; baş/son boşluk kırpılır, aynı neden bir dalda bir kez yazılır, en çok 8 dal |
| Regresyon artıkları | Kaldıraç hᵢ = x_iᵀ(XᵀX)⁻¹x_i (QR'den). Standartlaştırılmış artık eᵢ/(s√(1−hᵢ)) (iç); silinmiş artık aynı biçimde i. gözlem çıkarılmış s₍ᵢ₎ ile (dış, t). Cook D = rᵢ²·hᵢ/(p(1−hᵢ)). Sıra dışı: \|rᵢ\| > 2 (R) ya da hᵢ > 3p/n (X). Durbin-Watson = Σ(eᵢ − eᵢ₋₁)²/Σeᵢ². VIF = 1/(1 − Rⱼ²), yalnızca sabitli modelde. Tam uyumda (SSE ≈ 0) ya da artık SD < 2 iken tanılar verilmez |
| İki yönlü ANOVA KT | Düzeltilmiş (tip III) KT: model etki (toplamı sıfır) kodlamasıyla regresyon olarak kurulur; bir terimin KT'si, o terim çıkarıldığında artan hata KT'sidir. Dengeli veride sıralı KT ile aynıdır. F testleri hata KO'suna karşı (sabit etkiler). Etkileşimli modelde boş hücreye izin verilmez. Tukey karşılaştırmaları uydurulan (en küçük kareler) düzey ortalamaları üzerinde: fark cᵀb, SH² = s²·cᵀ(XcᵀXc)⁻¹c, q = |fark|/(SH/√2), p ve aralık studentized range(k, hata SD) ile |
| Eşit varyans testi | Levene: medyandan mutlak sapmalarla tek yönlü ANOVA F'si (Brown-Forsythe biçimi). Bartlett: düzeltme faktörlü ki-kare (SD k − 1). σ aralıkları: ki-kare, her biri 1 − α/k güvenle (Bonferroni) |
| Mann-Whitney | U = birinci örneklemin sıra toplamı − n₁(n₁+1)/2. Bağ yok ve min(n₁, n₂) ≤ 8 ise kesin dağılım; değilse bağ düzeltmeli varyans ve 0,5 süreklilik düzeltmeli z (SciPy varsayılanı). Konum: tüm xᵢ − yⱼ farklarının medyanı (Hodges-Lehmann) |
| Wilcoxon işaretli sıra | Sıfır farklar atılır. W⁺ = pozitif farkların sıra toplamı. n ≤ 50 ve \|d\|'de bağ yoksa kesin dağılım; değilse bağ düzeltmeli z, süreklilik düzeltmesi yok. İki yönlü kesin p = min(1, 2·min(P(W ≤ w), P(W ≥ w))). Konum: Walsh ortalamalarının medyanı |
| Kruskal-Wallis | H bağ düzeltmeli (1 − Σ(t³ − t)/(N³ − N) ile bölünür), ki-kare (k − 1). Grup z = (R̄ᵢ − (N+1)/2)/√((N+1)(N/nᵢ − 1)/12) |
| İşaret testi | Sınanan medyana eşit değerler atılır; istatistik üstte kalan sayısı, p Binom(n; 0,5) kesin. İki yönlü p: olasılığı gözlenenden büyük olmayan sonuçların toplamı (SciPy `binomtest`; p = 0,5'te iki katı küçük kuyrukla aynı) |
| Mood medyan testi | Ortak medyana eşit değerler "altında" sayılır (SciPy `median_test(ties="below")`); 2 × k tabloda Pearson ki-kare, süreklilik düzeltmesi yok, sd k − 1 |
| Friedman testi | Blok içi ortalama sıralar; S = 12/(b k (k+1)) ΣRⱼ² − 3b(k+1), bağ düzeltmesi 1 − Σ(t³ − t)/(b k (k² − 1)) ile bölünerek (SciPy `friedmanchisquare`); ki-kare (k − 1). Her (blok, işlem) hücresinde tek gözlem |
| Fisher LSD (tek yönlü ANOVA) | Fark ± t(1 − α/2; n − k)·√(KO_hata (1/nᵢ + 1/nⱼ)); p = 2·P(T > |t|). Bireysel güven düzeyi, çoklu karşılaştırma düzeltmesi yok |
| Games-Howell | vᵢ = sᵢ²/nᵢ; q = |fark| / √((vᵢ + vⱼ)/2); Welch sd = (vᵢ + vⱼ)² / (vᵢ²/(nᵢ − 1) + vⱼ²/(nⱼ − 1)); p ve aralık (q₁₋α(k; sd)·SH) k gruplu studentized range dağılımından. Bir grupta n < 2 ya da s = 0 ise verilmez |
| Dunnett (kontrole karşı) | İki yönlü; tᵢ = (ȳᵢ − ȳ₀)/√(KO_hata (1/nᵢ + 1/n₀)), sd n − k. Kritik değer ve düzeltilmiş p, korelasyon ρᵢⱼ = λᵢλⱼ (λᵢ = √(nᵢ/(nᵢ + n₀))) yapısıyla iki katlı integrale indirgenen çok değişkenli t dağılımından, parçalı Gauss-Legendre (Hsu 1996, bölüm 3). Referans: aynı integralin SciPy `quad` ile bağımsız hesabı; SciPy `dunnett` (QMC) ile 1e-4 içinde |
| Aykırı değer testi (Grubbs) | G = max |x − x̄|/s (iki yönlü) ya da (x̄ − x_min)/s, (x_max − x̄)/s; t = √(n(n − 2)G²/((n − 1)² − nG²)), p = min(1, n·P(T_{n−2} > t)) tek yönlü, iki yönlüde 2n·P(…) (Bonferroni üst sınırı). Kritik G NIST/SEMATECH e-Handbook 1.3.5.17 formülüyle (α/(2n) iki yönlü, α/n tek yönlü). İki yönlüde |sapması| büyük olan uç sınanır |
| Olasılık dağılımı hesaplayıcı | Üstel tek parametreli (ölçek = ortalama), lognormal ln X ~ N(konum, ölçek²), Weibull iki parametreli (biçim, ölçek). Kesikli dağılımlarda yoğunluk P(X = x) (tamsayı olmayan x'te 0), birikimli P(X ≤ ⌊x⌋), ters birikimli F(x) ≥ p olan en küçük tamsayı ve o noktadaki F(x). Binom birikimli 1 − I_p(k + 1, n − k), Poisson Q(k + 1, λ) |
| Aralık grafiği | Her grup için x̄ ± t(1 − α/2; n − 1)·s/√n, grubun kendi std sapmasıyla (birleştirilmiş değil); n < 2 ise aralık yok. Serpme grafiğindeki doğru sıradan en küçük kareler (ŷ = a + b·x) |
| Grafiksel özet | Ortalama x̄ ± t(1 − α/2; n − 1)·s/√n; std sapma [√((n − 1)s²/χ²₁₋α/₂), √((n − 1)s²/χ²α/₂)]; medyan sıra istatistikleri [x₍k₎, x₍n−k+1₎], k: P(B ≤ k − 1) ≤ α/2 olan en büyük k, B ~ Binom(n; 1/2) (Conover 3.2; ara değerleme yok, gerçekleşen güven düzeyi gösterilir). Normallik Anderson-Darling |
| Olasılık dağılım grafiği (taralı bölge) | Sürekli dağılımda sınırın dahil olup olmaması fark etmez. Kesikli dağılımda sınırlar dahildir: sol kuyruk P(X ≤ x) = F(x), sağ kuyruk P(X ≥ x) = 1 − F(⌈x⌉ − 1), arası P(a ≤ X ≤ b), dışı P(X ≤ a) + P(X ≥ b). Eğri %0,05 ile %99,95 yüzdelikleri arasında çizilir (düzgün dağılımda sınırlar ±%10). |
| Güç (t testleri) | Merkezi olmayan t (AS 243). Tek örneklem/eşleştirilmiş: sd n−1, δ = d/σ·√n; iki örneklem (eşit n, eşit varyans): sd 2n−2, δ = d/σ·√(n/2). Çift yönlü güç iki kuyruğun toplamıdır. Örneklem büyüklüğü hedef güce ulaşan en küçük tam sayı (iki örneklemde grup başına); saptanabilir fark güç denkleminin ikiye bölme ile kökü, H₁ "küçük" ise negatif |
| Güç (oranlar) | Normal yaklaşımlı z testi. Reddetme sınırı H₀ standart hatasıyla: tek oranda √(p₀q₀/n), iki oranda birleştirilmiş √(2p̄q̄/n), p̄ = (p₁+p₂)/2; test istatistiği gerçek oranlarda N(d, SH₁²), SH₁ = √(pq/n) ya da √((p₁q₁+p₂q₂)/n). İki yönlü güç iki kuyruğun toplamı. Saptanabilir oran iki yönlüde p₀'ın iki yanı için ayrı verilir |
| Güç (tek yönlü ANOVA) | Merkezi olmayan F, sd₁ = k−1, sd₂ = k(n−1), λ = nΔ²/(2σ²): Δ en büyük ve en küçük ortalama farkı, diğer ortalamalar ortada (en elverişsiz durum). F sağ kuyruğu Poisson ağırlıklı tamamlanmamış beta serisiyle |
| EWMA / CUSUM | EWMA: z₀ = μ₀, kesin varyans özyinelemesi Var(zᵢ) = λ²σ²/nᵢ + (1 − λ)²Var(zᵢ₋₁), sınırlar μ₀ ± L√Var(zᵢ); varsayılan λ = 0,2, L = 3. CUSUM: tablo yöntemi, standartlaştırılmış yᵢ = (x̄ᵢ − μ₀)/(σ/√nᵢ), C⁺/C⁻ sıfırdan başlar, sinyal C > h; sabit n'de σ/√n ile ölçüm birimine çevrilir; varsayılan k = 0,5, h = 4. σ tahmini: n = 1 ise MR̄/d2(2), aksi hâlde birleştirilmiş SD/c4; μ₀ tahmini genel ortalama |
| Tip 1 ölçüm cihazı | Cg = (K/100·T)/(L·s), Cgk = (K/200·T − \|x̄ − xₘ\|)/(L/2·s); varsayılan K = %20, L = 6 (4 seçilebilir); s örneklem SD'si (n − 1). Sapma testi tek örneklem t (sd n − 1). % çözünürlük = 100·çözünürlük/T. Yorum eşiği 1,33 |
| Doğrusallık ve sapma | Sapma = ölçüm − referans; doğrusallık sapmanın referansa EKK doğrusu (sd N − 2), bant ortalama yanıtın %95 güven aralığı. % doğrusallık = 100·\|eğim\|, doğrusallık = \|eğim\|·süreç varyasyonu. Referans başına sapma o referansın tekrarlarının SD'siyle t testi (sd n − 1); genel sapma tüm sapmaların ortalaması, referans içi birleştirilmiş SD ile t testi (sd Σ(nᵢ − 1)). % sapma = 100·\|sapma\|/süreç varyasyonu |
| Nitelik yeterliliği | Binom: p̄ = Σd/Σn, Clopper-Pearson aralığı toplamlardan, ppm = 10⁶·p̄, süreç Z = Φ⁻¹(1 − p̄) (aralık p aralığının uçlarından). Poisson: ū = Σc/Σn, kesin aralık χ²_{α/2}(2C)/(2N) – χ²_{1−α/2}(2C+2)/(2N). Hedef değerlendirmesi: aralığın tamamı hedefin altında ise karşılıyor, tamamı üstünde ise karşılamıyor |
| Öznitelik uyuşma | Uyuşan parça: kendi içinde tüm denemeler aynı; standarda karşı tüm denemeler standarda eşit; değerlendiriciler arası tüm değerlendirici ve denemeler aynı. Yüzde için Clopper-Pearson kesin aralığı. Kappa: Fleiss (1971); SH sıfır hipotezi altında Fleiss, Nee ve Landis (1979); p tek yönlü (H₁: κ > 0). Standarda karşı kappa: her (parça, deneme) birimi için iki "değerlendirici" (karar ve standart) alınarak Fleiss kappa'sı; tümü standarda karşı aynı birimler tüm değerlendiricilerden birleştirilerek |
| Cp, Pp güven aralığı | Ĉ·√(χ²_{α/2,ν}/ν) … Ĉ·√(χ²_{1−α/2,ν}/ν), %95. ν: genel σ için n − 1; alt grup içi σ birleştirilmiş std sapmaysa Σ(nᵢ − 1), MR̄ ile n − 1 (yaklaşık) |
| Cpk, Ppk güven aralığı | Bissell yaklaşımı Ĉ ± z_{1−α/2}·√(1/(9n) + Ĉ²/(2ν)), ν yukarıdaki gibi (Montgomery, *Introduction to Statistical Quality Control*) |
| Tek yönlü ANOVA grup aralıkları | Ortalama ± t_{1−α/2, n−k} · s_p/√nᵢ; s_p birleştirilmiş std sapma (√KO_hata) |
| Gage R&R (çaprazlı) | AIAG MSA 4. baskı ANOVA yöntemi; dengeli tasarım (her parça × operatör hücresinde aynı sayıda, en az 2 ölçüm) zorunlu. Tam modelde parça ve operatör F testleri etkileşim KO'suna, etkileşim hata KO'suna karşı. Etkileşimin p değeri 0,05'ten büyükse etkileşim hata terimine katılır ve bileşenler indirgenmiş modelden hesaplanır (isteğe bağlı olarak etkileşim her zaman tutulabilir). Negatif varyans bileşeni sıfır alınır |
| Gage R&R çalışma varyasyonu | Varsayılan 6σ (isteğe bağlı 5,15σ). % çalışma var. = 100·σ_bileşen/σ_toplam; % tolerans = 100·k·σ_bileşen/tolerans |
| Ayırt edilebilir kategori sayısı | ⌊1,41 · σ_parça/σ_GRR⌋, en az 1 (AIAG) |
| P, NP, C, U grafikleri | Merkez ve sınırlar tüm veriden: p̄ = Σd/Σn, ū = Σc/Σn, c̄ = ortalama. Sınırlar ± 3σ, σ her noktanın örneklem büyüklüğüyle (P: √(p̄(1−p̄)/nᵢ), NP: √(nᵢp̄(1−p̄)), C: √c̄, U: √(ū/nᵢ)). Alt sınır sıfırın altına düşerse sınır yok; P'de üst sınır en çok 1. Varsayılan özel neden testleri 1–4 |
| Histogram sınıfları | Sınıf sayısı Sturges (⌈log₂ n⌉ + 1); genişlik 1, 2, 2,5, 5 × 10ᵏ dizisinden yuvarlak bir sayıya büyütülür; sınıflar [a, b), en büyük değer son sınıfta. Normal eğri frekans ölçeğinde n · genişlik · φ, örneklem ortalaması ve std sapmasıyla |
| Pareto | Kategoriler büyükten küçüğe, eşitlikte ilk görülen önce. "Diğer" birleştirmesi isteğe bağlı: birikimli yüzde verilen değere ulaştıktan sonraki kategoriler birleşir ve en sona konur; tek kategori kalacaksa birleştirilmez |
| Normal olasılık grafiği | Çizim konumu Blom (i − 3/8)/(n + 1/4); doğru x = x̄ + s·z (s payda n − 1); normallik için Anderson-Darling |
| Tukey çoklu karşılaştırma | Tukey-Kramer: fark ± q_{1−α; k, ν} · √(KO_hata/2 · (1/nᵢ + 1/nⱼ)); düzeltilmiş p = P(Q > q). Studentized range dağılımı tanımından sayısal integralle (parçalı Gauss-Legendre) |
| Tek oran testi | Varsayılan kesin binom testi; iki yönlü p, olasılığı gözlenenin olasılığından büyük olmayan sonuçların toplamı (göreli tolerans 10⁻⁷). Aralık Clopper-Pearson. Normal yaklaşım seçilirse z = (p̂ − p₀)/√(p₀(1−p₀)/n), aralık Wald p̂ ± z·√(p̂(1−p̂)/n) |
| İki oran testi | z testi; fark hipotezi 0 iken varsayılan birleştirilmiş oran p̂ = (x₁+x₂)/(n₁+n₂), aksi halde birleştirilmemiş. Aralık birleştirilmemiş Wald. Fark hipotezi 0 iken Fisher kesin testi de verilir (iki yönlü: olasılığı gözlenenden büyük olmayan tablolar) |
| Ki-kare bağımsızlık | Pearson Σ(O − E)²/E, Yates süreklilik düzeltmesi yok; SD (r−1)(c−1). Olabilirlik oranı G = 2ΣO·ln(O/E). Beklenen değeri 5'in altında kalan hücre sayısı bildirilir. Özet tabloda boş hücre 0 sayılır, tamamen boş satır atılır |
| Ki-kare uyum iyiliği | Pearson, SD k − 1; oranlar verilmezse eşit oranlar, verilirse toplamı 1'e ölçeklenir |
| Faktöriyel tasarım (oluşturma) | İki düzeyli tam faktöriyel, 2–7 faktör. Standart (Yates) sırada A en hızlı değişir; merkez noktaları köşe noktalarından sonra. Rastgele sıra SplitMix64 üreteciyle (tohum kaydedilir, aynı tohum aynı sıra) |
| Faktöriyel analiz: kodlama | Düşük düzey −1, yüksek +1; sayısal faktörde tam orta değer 0. Tüm faktörleri 0 olan satır merkez noktasıdır; yalnız bazı faktörleri 0 olan satır hatadır. Metin faktörlerde düzeyler alfabetik sıralanır (ilki düşük) |
| Faktöriyel analiz: etkiler | Kodlu katsayı b = Σxy/Σx² (köşe noktaları üzerinden), etki = 2b. Tasarım köşe noktalarında dengeli (dik) olmalı; değilse hata verilir. Merkez noktası varsa modelde eğrilik terimi bulunur: sabit = köşe ortalaması, eğrilik katsayısı = merkez ortalaması − köşe ortalaması, KT_eğrilik = n_k·n_m·(ȳ_k − ȳ_m)²/(n_k + n_m) |
| Faktöriyel analiz: hata | Hata KT'si artıklardan doğrudan. Saf hata aynı ayardaki tekrarlardan; uyum eksikliği = hata − saf hata. R²(tahmin) PRESS ile, dik tasarımda kaldıraç köşede (1 + p)/n_k, merkezde 1/n_m |
| Faktöriyel analiz: Lenth | Hata için SD yoksa: s₀ = 1,5·medyan|c|, PSE = 1,5·medyan{|c| : |c| < 2,5·s₀}, hata payı ME = t_{1−α/2; m/3}·PSE (m etki sayısı). Lenth t = etki/PSE, p değeri t(m/3) dağılımından (Lenth, 1989) |
| Kesirli faktöriyel | 2^(k−p) tasarımlar NIST/SEMATECH e-Handbook 5.3.3.4.7 üreteçleriyle (ör. 2^(4−1): D = ABC; 2^(7−4): D = AB, E = AC, F = BC, G = ABC), tümü artı işaretli. Tanım bağıntısı üreteç sözcüklerinin tüm çarpımları; çözünürlük en kısa sözcüğün uzunluğu |
| Karışık (alias) terimler | Analizde terimler derece ve sözlük sırasıyla taranır; köşe noktalarında sütunu önceki bir terimin ±1 katı olan terim ayrı tahmin edilmez, o terimin alias listesine yazılır ("−" ters işaret). Sabitle karışık terimler ayrıca listelenir. Kısmen ilişkili sütun dengesiz tasarım hatasıdır |
| Kodsuz denklem | Kodlu modelde her terim ∏(xⱼ − mⱼ)/hⱼ olarak açılır (m orta nokta, h yarı aralık); eğrilik terimi denkleme girmez; metin faktörler −1/+1 kodlu kalır |
| Veri içe aktarma | Kodlama: UTF-8, BOM'lu UTF-16, değilse Windows-1254. Ayırıcı: ilk satırda tırnak dışında en sık geçen sekme, `;`, `,` ya da dikey çizgi (eşitlikte bu sıra). Ondalık: ayırıcı virgülse nokta, değilse virgüllü sayı görünümü noktalıdan çoksa virgül; binlik ayırıcı yalnız 3'lü gruplarda kabul edilir. Boş olmayan hücrelerin tamamı sayıysa sütun sayısal; `*`, NA, N/A, #N/A eksik değer. İlk satır tamamen metinse ve altında sayı varsa (ya da dosya tamamen metinse) başlıktır. Excel tarihleri `YYYY-AA-GG` metni olur; hesap tablosunda veri içeren ilk sayfa okunur |
| Yeterlilik özet raporu | Kontrol grafiği en büyük alt grup büyüklüğüne göre seçilir: 1 → I-MR (σ = M̄R/d₂), 2–8 → X̄-R (σ = R̄/d₂), 9 ve üstü → X̄-S (σ = S̄/c₄); yeterlilik aynı alt grup içi σ ile hesaplanır, normallik Anderson–Darling ile sınanır |
| İç içe Gage R&R | Model: operatör, operatör içinde parça, tekrarlanabilirlik (dengeli). Parça kimliği (operatör, parça etiketi) çifti. F_op = KO_op/KO_parça(op), F_parça(op) = KO_parça(op)/KO_hata. σ²_tekrar = KO_hata, σ²_parça = (KO_parça(op) − KO_hata)/r, σ²_op = (KO_op − KO_parça(op))/(p·r); negatifse 0. Yeniden üretilebilirlik = σ²_op (etkileşim tahmin edilemez). %ÇV, %katkı, %tolerans ve ndc çaprazlı tasarımdaki gibi |
| Çok değişkenli grafik | Faktörler dıştan içe sıralanır (1–3). Her derinlikte yalnız gözlemi olan düzey kombinasyonlarının aritmetik ortalaması gösterilir (ağırlıksız değil, gözlem sayısıyla ağırlıklı); düzeyler sayısal okunabiliyorsa sayısal, değilse alfabetik sıralanır. Yanıtı ya da bir faktörü eksik satır atılır |
| Tolerans aralığı | Normal, iki yanlı: tam k çarpanı (Krishnamoorthy–Mathew 2009, Howe yaklaşımı değil), x̄ ± k·s; integral [0, 12/√n] üzerinde 600 aralıklı Simpson, k ikiye bölmeyle. Tek yanlı: k = t'_{n−1,γ}(z_P√n)/√n. Parametrik olmayan: simetrik sıra istatistikleri [X₍ᵣ₎, X₍ₙ₋ᵣ₊₁₎], γ'yı sağlayan en büyük r; hiçbiri sağlamıyorsa (en küçük, en büyük) ve gerçekleşen güven P(Bin(n,P) ≤ n − 2r) raporlanır. Tek yanlı X₍ᵣ₎ için güven P(Bin(n,P) ≤ n − r) |
| Genel doğrusal model | Faktörler etki (toplamı sıfır) kodlamasıyla girer: L düzey için L − 1 sütun, son düzey −1 (katsayısı diğerlerinin eksi toplamı). Düzeyler sayısal olarak okunabiliyorsa sayısal, değilse alfabetik sıralanır. ANOVA'da düzeltilmiş (Tip III) KT: terimin sütunları çıkarılınca artan hata KT'si. İki faktörlü etkileşimler isteğe bağlı (tüm faktör çiftleri). En küçük kareler ortalaması: diğer faktör etkileri 0 (düzeylerin eşit ağırlıklı ortalaması), kovaryatlar ortalamada; SE = s·√(cᵀ(XᵀX)⁻¹c). Eksik hücre (boş düzey kombinasyonu) modeli tekil yapar ve hata verir |
| Adımsal regresyon | Ölçüt, adayın sabitli modeldeki t testi p değeri (kısmi F ile aynı). İleri: en küçük p < α_giriş ise eklenir. Geri: tam modelden başlar, en büyük p > α_çıkış ise çıkarılır. Adımsal: her eklemeden sonra bir çıkarma denetimi; α_çıkış ≥ α_giriş zorunlu (döngü olmaması için). Varsayılan α = 0,15. Mallows Cp = SSEₚ/MSE_tam − n + 2p (p sabit dahil). Tüm modeller aynı eksiksiz satırlarla kurulur |
| Yanıt yüzeyi | Tam ikinci derece model (sabit, doğrusal, kare, iki faktörlü etkileşim) kodlu birimlerde QR ile çözülür. Kodlama z = (x − orta)/yarı aralık; faktörde tam 5 farklı düzey varsa (eksenli CCD) 2. ve 4. düzey ±1 alınır, yoksa en küçük/en büyük. ANOVA'da Doğrusal/Kare/Etkileşim grupları düzeltilmiş (Tip III) kareler toplamıyla verilir. Uyum eksikliği, aynı faktör kombinasyonlarındaki tekrarlardan saf hatayla test edilir. Tahmin R² = 1 − PRESS/SST. Durağan nokta xₛ = −½B⁻¹b; tür B'nin özdeğerlerinin işaretinden (hepsi < 0 en büyük, > 0 en küçük, karışık eyer). Kontur ızgarasında diğer faktörler kodlu 0'da tutulur. Merkez noktası varsayılanları: CCD k=2:5, 3:6, 4:7, 5:10; Box–Behnken k=3,4:3, 5:6 |
| Yanıt optimizasyonu | Derringer–Suich (1980) istenebilirliği: en büyükleme d = ((y − L)/(T − L))^w, en küçükleme d = ((U − y)/(U − T))^w, hedefte iki yanlı (aynı w); sınır dışı 0, hedefin ötesi 1. Bileşik D = (∏ dᵢ^rᵢ)^(1/Σrᵢ), r önem. Her yanıt için tam ikinci derece model aynı satırlarla kurulur (herhangi bir sütunu eksik satır atılır). Arama bölgesi her faktörün gözlenen en küçük–en büyük değeri; ızgara taraması (k=2: 41², 3: 21³, 4: 11⁴, 5: 7⁵) ve en iyi 8 noktadan kutuya kırpılmış Nelder–Mead. Profiller 41 noktada, diğer faktörler en iyi ayarda |
| Çalışma grafiği testleri | Medyan serilerinde medyana eşit değerler "üstte" sayılır (statsmodels `runstest_1samp` kuralı), süreklilik düzeltmesi yok; kümelenme alt, karışım üst kuyruk. Yukarı/aşağı serilerde sıfır farklar atılır; beklenen (2m−1)/3, varyans (16m−29)/90 (Wallis–Moore 1941); eğilim alt, salınım üst kuyruk. Alt grup büyüklüğü > 1 ise ardışık alt grup ortalamaları kullanılır, son eksik alt grup atılır |
| Uydurulmuş doğru | Polinom (derece 1–3) x ortalamasına göre merkezlenmiş kuvvetlerle QR ile çözülür, katsayılar binom açılımıyla ham x cinsine çevrilir. Güven bandı ŷ ± t·s·√h, tahmin bandı ŷ ± t·s·√(1+h), h = x₀ᵀ(XᵀX)⁻¹x₀, t sd = n − derece − 1. F testi tüm polinom terimleri için birlikte |
| Kutu grafiği | Çeyreklikler ve medyan tanımlayıcı istatistiklerle aynı (Hyndman-Fan tür 6). Bıyıklar [Q1 − 1,5·IQR, Q3 + 1,5·IQR] içindeki en uç gözlemlere uzanır; dışındakiler aykırı değer olarak tek tek çizilir. Ortalama ayrı işaretle gösterilir. Gruplar çalışma sayfasında ilk görüldükleri sırada |
| Korelasyon | Eksik değerde ikili silme (her çift kendi ortak gözlemleriyle). Pearson r merkezlenmiş toplamlarla; test t = r√((n−2)/(1−r²)), sd = n−2, iki yönlü; aralık Fisher z: tanh(atanh r ± z/√(n−3)). Spearman ρ ortalama sıralar üzerinde Pearson r; p aynı t yaklaşımıyla (SciPy `spearmanr` ile aynı); aralık Fieller–Hartley–Pearson (1957) SH √(1,06/(n−3)) ile |
| İkili lojistik regresyon | Logit bağlantısı, en çok olabilirlik (IRLS, Householder QR). Olay düzeyi kullanıcı seçer; seçilmezse sayısal düzeylerde büyük olan, metinde alfabetik sonuncu. SH (XᵀWX)⁻¹ köşegeninden; katsayı testi Wald z; model testi G = 2(ℓ − ℓ₀), sd = tahminci sayısı. Odds oranı exp(β), aralığı exp(β ± z·SH). Sözde R² McFadden: 1 − ℓ/ℓ₀. AIC = −2ℓ + 2(k+1). Sınıflandırma eşiği 0,5 (p̂ ≥ 0,5 olay) |
