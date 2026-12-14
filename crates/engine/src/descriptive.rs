//! Tanımlayıcı istatistikler.

use serde::{Deserialize, Serialize};

use crate::error::{StatError, StatResult};
use crate::numeric::{NeumaierSum, sum};

/// Doğru ortalama: telafili toplam ve bir düzeltme geçişi.
///
/// İlk tahmin `m0 = Σx/n`; ardından `m = m0 + Σ(x - m0)/n`. İkinci adım,
/// büyük bir sabit etrafında küçük değişkenlik gösteren verilerde (NIST NumAcc
/// setleri gibi) kalan yuvarlama hatasını giderir.
pub fn mean(x: &[f64]) -> StatResult<f64> {
    if x.is_empty() {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    let n = x.len() as f64;
    let m0 = sum(x.iter().copied()) / n;
    let correction = sum(x.iter().map(|v| v - m0)) / n;
    Ok(m0 + correction)
}

/// Örneklem varyansı (payda n - 1), düzeltilmiş iki geçişli algoritma
/// (Chan, Golub ve LeVeque, 1983): `(Σd² - (Σd)²/n) / (n - 1)`, `d = x - x̄`.
pub fn variance(x: &[f64]) -> StatResult<f64> {
    if x.len() < 2 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: x.len(),
        });
    }
    let m = mean(x)?;
    Ok(centered_ss(x, m) / (x.len() as f64 - 1.0))
}

/// Örneklem standart sapması (payda n - 1).
pub fn std_dev(x: &[f64]) -> StatResult<f64> {
    variance(x).map(f64::sqrt)
}

/// Ortalama etrafındaki kareler toplamı, düzeltme terimiyle.
fn centered_ss(x: &[f64], m: f64) -> f64 {
    let mut s1 = NeumaierSum::new();
    let mut s2 = NeumaierSum::new();
    for &v in x {
        let d = v - m;
        s1.add(d);
        s2.add(d * d);
    }
    let n = x.len() as f64;
    let c = s1.value();
    (s2.value() - c * c / n).max(0.0)
}

/// Gecikme 1 öz ilişki katsayısı (NIST StRD tanımı):
/// `r₁ = Σ_{t=1}^{n-1} (x_t - x̄)(x_{t+1} - x̄) / Σ_{t=1}^{n} (x_t - x̄)²`.
pub fn autocorrelation_lag1(x: &[f64]) -> StatResult<f64> {
    if x.len() < 2 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: x.len(),
        });
    }
    let m = mean(x)?;
    let num = sum(x.windows(2).map(|w| (w[0] - m) * (w[1] - m)));
    let den = centered_ss(x, m);
    if den == 0.0 {
        return Err(StatError::InvalidArgument {
            name: "constant data".into(),
        });
    }
    Ok(num / den)
}

/// Sıralı veriden yüzdelik. Konum `p·(n+1)` (1 tabanlı) ve komşu iki değer
/// arasında doğrusal ara değerleme kullanılır (Hyndman ve Fan, 1996, tür 6).
/// Kalite yazılımlarında çeyreklikler için yaygın olarak bu tanım kullanılır.
/// Konum 1'in altındaysa en küçük, n'nin üstündeyse en büyük değer döner.
pub fn percentile_sorted(sorted: &[f64], p: f64) -> StatResult<f64> {
    if sorted.is_empty() {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    if !(0.0..=1.0).contains(&p) {
        return Err(StatError::InvalidArgument { name: "p".into() });
    }
    let n = sorted.len();
    let pos = p * (n as f64 + 1.0);
    if pos <= 1.0 {
        return Ok(sorted[0]);
    }
    if pos >= n as f64 {
        return Ok(sorted[n - 1]);
    }
    let lo = pos.floor() as usize; // 1 tabanlı
    let frac = pos - lo as f64;
    let a = sorted[lo - 1];
    let b = sorted[lo];
    Ok(a + frac * (b - a))
}

/// Tanımlayıcı istatistik özeti.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    /// Eksik olmayan gözlem sayısı.
    pub n: usize,
    /// Eksik gözlem sayısı.
    pub n_missing: usize,
    pub mean: f64,
    /// Ortalamanın standart hatası (n ≥ 2).
    pub se_mean: Option<f64>,
    /// Standart sapma, payda n - 1 (n ≥ 2).
    pub std_dev: Option<f64>,
    pub variance: Option<f64>,
    /// Değişim katsayısı, yüzde (ortalama sıfır değilse).
    pub cv_percent: Option<f64>,
    pub min: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub max: f64,
    pub range: f64,
    pub iqr: f64,
    /// Düzeltilmiş çarpıklık katsayısı G1 (n ≥ 3).
    pub skewness: Option<f64>,
    /// Düzeltilmiş basıklık (fazlalık) katsayısı G2 (n ≥ 4).
    pub kurtosis: Option<f64>,
}

/// Eksik değerler içerebilen bir sayısal sütunun özeti.
pub fn summarize(values: &[Option<f64>]) -> StatResult<Summary> {
    let x: Vec<f64> = values.iter().flatten().copied().collect();
    let n_missing = values.len() - x.len();
    let mut s = summarize_complete(&x)?;
    s.n_missing = n_missing;
    Ok(s)
}

/// Eksik değer içermeyen verinin özeti.
pub fn summarize_complete(x: &[f64]) -> StatResult<Summary> {
    if x.is_empty() {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    if x.iter().any(|v| !v.is_finite()) {
        return Err(StatError::InvalidArgument {
            name: "non-finite value".into(),
        });
    }
    let n = x.len();
    let nf = n as f64;
    let m = mean(x)?;

    let mut sorted = x.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).expect("finite values"));

    let (variance, std_dev) = if n >= 2 {
        let v = centered_ss(x, m) / (nf - 1.0);
        (Some(v), Some(v.sqrt()))
    } else {
        (None, None)
    };

    let se_mean = std_dev.map(|s| s / nf.sqrt());
    let cv_percent = std_dev.and_then(|s| (m != 0.0).then(|| 100.0 * s / m.abs()));

    let (skewness, kurtosis) = match std_dev {
        Some(s) if s > 0.0 => {
            let z3 = sum(x.iter().map(|v| ((v - m) / s).powi(3)));
            let z4 = sum(x.iter().map(|v| ((v - m) / s).powi(4)));
            let skew = (n >= 3).then(|| nf / ((nf - 1.0) * (nf - 2.0)) * z3);
            let kurt = (n >= 4).then(|| {
                nf * (nf + 1.0) / ((nf - 1.0) * (nf - 2.0) * (nf - 3.0)) * z4
                    - 3.0 * (nf - 1.0).powi(2) / ((nf - 2.0) * (nf - 3.0))
            });
            (skew, kurt)
        }
        _ => (None, None),
    };

    let min = sorted[0];
    let max = sorted[n - 1];
    let q1 = percentile_sorted(&sorted, 0.25)?;
    let median = percentile_sorted(&sorted, 0.5)?;
    let q3 = percentile_sorted(&sorted, 0.75)?;

    Ok(Summary {
        n,
        n_missing: 0,
        mean: m,
        se_mean,
        std_dev,
        variance,
        cv_percent,
        min,
        q1,
        median,
        q3,
        max,
        range: max - min,
        iqr: q3 - q1,
        skewness,
        kurtosis,
    })
}

/// Histogram ve üstüne çizilecek normal eğri.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Histogram {
    /// Sınıf sınırları (`counts.len() + 1` adet). Sınıflar [a, b) biçimindedir;
    /// en büyük değer son sınıfa dahildir.
    pub edges: Vec<f64>,
    pub counts: Vec<usize>,
    pub n: usize,
    pub mean: f64,
    pub std_dev: f64,
    /// Normal eğri (x, beklenen frekans); frekans ölçeğinde: n · genişlik · φ.
    pub normal_curve: Vec<(f64, f64)>,
}

/// 1, 2, 2,5, 5 × 10ᵏ dizisinden `w`'ye eşit ya da büyük ilk "yuvarlak" sayı.
fn nice_width(w: f64) -> f64 {
    let e = 10f64.powf(w.log10().floor());
    for m in [1.0, 2.0, 2.5, 5.0, 10.0] {
        if m * e >= w * (1.0 - 1e-12) {
            return m * e;
        }
    }
    10.0 * e
}

/// Histogram. `bins` verilmezse sınıf sayısı Sturges kuralıyla
/// (⌈log₂ n⌉ + 1) seçilir ve genişlik yuvarlak bir sayıya büyütülür.
pub fn histogram(x: &[f64], bins: Option<usize>) -> StatResult<Histogram> {
    if x.len() < 2 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: x.len(),
        });
    }
    let n = x.len();
    let lo = x.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = x.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mean = mean(x)?;
    let sd = std_dev(x)?;
    let k = bins
        .unwrap_or_else(|| (n as f64).log2().ceil() as usize + 1)
        .max(1);
    let (start, width, count) = if hi > lo {
        let w = nice_width((hi - lo) / k as f64);
        let start = (lo / w).floor() * w;
        let count = (((hi - start) / w).floor() as usize + 1).max(1);
        (start, w, count)
    } else {
        (lo - 0.5, 1.0, 1)
    };
    let edges: Vec<f64> = (0..=count).map(|i| start + i as f64 * width).collect();
    let mut counts = vec![0usize; count];
    for &v in x {
        let i = (((v - start) / width).floor() as usize).min(count - 1);
        counts[i] += 1;
    }
    let normal_curve = if sd > 0.0 {
        let (a, b) = (
            edges[0].min(mean - 3.5 * sd),
            edges[count].max(mean + 3.5 * sd),
        );
        (0..=120)
            .map(|i| {
                let t = a + (b - a) * i as f64 / 120.0;
                let z = (t - mean) / sd;
                (
                    t,
                    n as f64 * width * (-0.5 * z * z).exp()
                        / (sd * (2.0 * std::f64::consts::PI).sqrt()),
                )
            })
            .collect()
    } else {
        vec![]
    };
    Ok(Histogram {
        edges,
        counts,
        n,
        mean,
        std_dev: sd,
        normal_curve,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol * b.abs().max(1.0)
    }

    #[test]
    fn small_sample() {
        // Referans değerler elle hesaplandı (ss = 32, s² = 32/7);
        // R karşılığı: quantile(x, type = 6).
        let x = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        let s = summarize_complete(&x).unwrap();
        assert_eq!(s.n, 8);
        assert!(close(s.mean, 5.0, 1e-15));
        assert!(close(s.std_dev.unwrap(), 2.138089935299395, 1e-14));
        assert!(close(s.q1, 4.0, 1e-15));
        assert!(close(s.median, 4.5, 1e-15));
        assert!(close(s.q3, 6.5, 1e-15));
        assert_eq!(s.range, 7.0);
    }

    #[test]
    fn quartiles_type6_interpolate() {
        // n = 5, Q1 konumu 1.5 → 1 ile 2 arası; Q3 konumu 4.5 → 4 ile 5 arası.
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let s = summarize_complete(&x).unwrap();
        assert_eq!(s.q1, 1.5);
        assert_eq!(s.median, 3.0);
        assert_eq!(s.q3, 4.5);
    }

    #[test]
    fn skewness_kurtosis_symmetric() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let s = summarize_complete(&x).unwrap();
        assert!(s.skewness.unwrap().abs() < 1e-15);
        // Düzgün dağılıma yakın küçük örnek: G2 = -1.2
        assert!(close(s.kurtosis.unwrap(), -1.2, 1e-14));
    }

    #[test]
    fn single_value_has_no_spread() {
        let s = summarize_complete(&[3.0]).unwrap();
        assert_eq!(s.std_dev, None);
        assert_eq!(s.q1, 3.0);
        assert_eq!(s.q3, 3.0);
    }

    #[test]
    fn missing_values_are_counted() {
        let s = summarize(&[Some(1.0), None, Some(3.0)]).unwrap();
        assert_eq!(s.n, 2);
        assert_eq!(s.n_missing, 1);
        assert_eq!(s.mean, 2.0);
    }

    #[test]
    fn empty_is_error() {
        assert!(matches!(
            summarize(&[None, None]),
            Err(StatError::NotEnoughData { .. })
        ));
    }

    #[test]
    fn histogram_bins_and_counts() {
        // n = 10 → Sturges 5 sınıf; açıklık 9 → genişlik 1,8 → yuvarlak 2.
        let x = [1.0, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0];
        let h = histogram(&x, None).unwrap();
        assert_eq!(h.edges, vec![0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0]);
        assert_eq!(h.counts, vec![1, 3, 2, 2, 1, 1]);
        assert_eq!(h.counts.iter().sum::<usize>(), 10);
        // Normal eğrinin alanı ≈ n · genişlik (±3,5σ dışı ihmal edilebilir).
        let area: f64 = h
            .normal_curve
            .windows(2)
            .map(|w| (w[1].0 - w[0].0) * (w[0].1 + w[1].1) / 2.0)
            .sum();
        assert!((area / (10.0 * 2.0) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn histogram_constant_data() {
        let h = histogram(&[3.0, 3.0, 3.0], None).unwrap();
        assert_eq!(h.counts, vec![3]);
        assert!(h.normal_curve.is_empty());
    }
}
