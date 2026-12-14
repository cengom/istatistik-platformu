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
}
