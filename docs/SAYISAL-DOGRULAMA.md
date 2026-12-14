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

## Diğer referanslar

- **Normal dağılım:** Φ ve Φ⁻¹ değerleri 50 basamak duyarlıkla (mpmath)
  hesaplanan referanslarla karşılaştırılır; Φ⁻¹(Φ(x)) dönüşü 1e-15'ten 0,5'e
  kadar test edilir.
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
