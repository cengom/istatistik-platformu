//! Johnson dönüşümü (Chou, Polansky ve Mason, 1998, "Transforming
//! non-normal data to normality in statistical process control", Journal of
//! Quality Technology 30(2), 133–141).
//!
//! Bir `z` için örneklem yüzdelikleri `x₋₃z, x₋z, x_z, x₃z` (Φ(±z), Φ(±3z)
//! olasılıklarında, Hyndman-Fan tür 6) alınır ve
//! `m = x₃z − x_z`, `n = x₋z − x₋₃z`, `p = x_z − x₋z`, `QR = mn/p²` bulunur:
//!
//! - `QR < 1`: sınırlı **SB**, `γ + η·ln((x − ε)/(λ + ε − x))`
//! - `QR > 1`: sınırsız **SU**, `γ + η·asinh((x − ε)/λ)`
//! - `QR = 1`: lognormal **SL**, `γ + η·ln(x − ε)`
//!
//! Parametreler dört noktayı tam olarak `−3z, −z, z, 3z`'ye götürecek
//! biçimde kapalı formüllerle bulunur. `z` 0,25'ten 1,25'e 0,01 adımla
//! taranır; dönüştürülmüş verinin Anderson-Darling p değeri en büyük olan
//! seçilir.

use serde::{Deserialize, Serialize};

use crate::descriptive::percentile_sorted;
use crate::distributions::normal;
use crate::error::{StatError, StatResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JohnsonFamily {
    Sb,
    Sl,
    Su,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct JohnsonFit {
    pub family: JohnsonFamily,
    pub gamma: f64,
    pub eta: f64,
    pub epsilon: f64,
    /// SL'de kullanılmaz (1).
    pub lambda: f64,
    /// Seçilen z.
    pub z: f64,
    /// Dönüştürülmüş verinin Anderson-Darling p değeri.
    pub p_value: f64,
}

/// QR'nin 1'e bu kadar yakınlığında SL kullanılır.
const SL_TOLERANCE: f64 = 1e-9;

impl JohnsonFit {
    /// Dönüşüm; değer dağılımın tanım aralığı dışındaysa `None`.
    pub fn apply(&self, x: f64) -> Option<f64> {
        let v = match self.family {
            JohnsonFamily::Sb => {
                let u = (x - self.epsilon) / (self.lambda + self.epsilon - x);
                if u.is_nan() || u <= 0.0 || !u.is_finite() {
                    return None;
                }
                self.gamma + self.eta * u.ln()
            }
            JohnsonFamily::Sl => {
                let u = x - self.epsilon;
                if u.is_nan() || u <= 0.0 {
                    return None;
                }
                self.gamma + self.eta * u.ln()
            }
            JohnsonFamily::Su => self.gamma + self.eta * ((x - self.epsilon) / self.lambda).asinh(),
        };
        v.is_finite().then_some(v)
    }
}

/// Bir `z` için dört nokta yöntemiyle parametreler (p değeri 0).
pub fn fit_at(sorted: &[f64], z: f64) -> Option<JohnsonFit> {
    let q = |t: f64| percentile_sorted(sorted, normal::cdf(t)).ok();
    let (a, b, c, d) = (q(-3.0 * z)?, q(-z)?, q(z)?, q(3.0 * z)?);
    let (m, n, p) = (d - c, b - a, c - b);
    if !(m > 0.0 && n > 0.0 && p > 0.0) {
        return None;
    }
    let qr = m * n / (p * p);
    let mid = (c + b) / 2.0;
    let fit = if (qr - 1.0).abs() <= SL_TOLERANCE {
        let r = m / p;
        let eta = 2.0 * z / r.ln();
        JohnsonFit {
            family: JohnsonFamily::Sl,
            gamma: eta * ((r - 1.0) / (p * r.sqrt())).ln(),
            eta,
            epsilon: mid - p / 2.0 * (r + 1.0) / (r - 1.0),
            lambda: 1.0,
            z,
            p_value: 0.0,
        }
    } else if qr < 1.0 {
        let k = p * p / (m * n) - 1.0;
        let a2 = (1.0 + p / m) * (1.0 + p / n);
        let eta = z / (0.5 * a2.sqrt()).acosh();
        let lambda = p * ((a2 - 2.0).powi(2) - 4.0).sqrt() / k;
        JohnsonFit {
            family: JohnsonFamily::Sb,
            gamma: eta * ((p / n - p / m) * (a2 - 4.0).sqrt() / (2.0 * k)).asinh(),
            eta,
            epsilon: mid - lambda / 2.0 + p * (p / n - p / m) / (2.0 * k),
            lambda,
            z,
            p_value: 0.0,
        }
    } else {
        let (mp, np) = (m / p, n / p);
        let eta = 2.0 * z / (0.5 * (mp + np)).acosh();
        JohnsonFit {
            family: JohnsonFamily::Su,
            gamma: eta * ((np - mp) / (2.0 * (mp * np - 1.0).sqrt())).asinh(),
            eta,
            epsilon: mid + p * (np - mp) / (2.0 * (mp + np - 2.0)),
            lambda: 2.0 * p * (mp * np - 1.0).sqrt() / ((mp + np - 2.0) * (mp + np + 2.0).sqrt()),
            z,
            p_value: 0.0,
        }
    };
    [fit.gamma, fit.eta, fit.epsilon, fit.lambda]
        .iter()
        .all(|v| v.is_finite())
        .then_some(fit)
        .filter(|f| f.eta > 0.0 && f.lambda > 0.0)
}

/// En iyi Johnson dönüşümü. Hiçbir `z` için tüm veriyi dönüştüren bir
/// uyum bulunamazsa hata döner.
pub fn fit(x: &[f64]) -> StatResult<JohnsonFit> {
    if x.len() < 8 {
        return Err(StatError::NotEnoughData {
            needed: 8,
            got: x.len(),
        });
    }
    if x.iter().any(|v| !v.is_finite()) {
        return Err(StatError::InvalidArgument {
            name: "data".into(),
        });
    }
    let mut sorted = x.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mut best: Option<JohnsonFit> = None;
    for i in 0..=100 {
        let z = 0.25 + i as f64 * 0.01;
        let Some(mut f) = fit_at(&sorted, z) else {
            continue;
        };
        let Some(t) = x.iter().map(|&v| f.apply(v)).collect::<Option<Vec<f64>>>() else {
            continue;
        };
        let Ok(ad) = crate::hypothesis::anderson_darling(&t) else {
            continue;
        };
        f.p_value = ad.p_value;
        if best.is_none_or(|b| f.p_value > b.p_value) {
            best = Some(f);
        }
    }
    best.ok_or(StatError::InvalidArgument {
        name: "no johnson fit".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Yöntemin tanımı: seçilen z'de dört yüzdelik tam olarak
    /// −3z, −z, z, 3z'ye gider.
    fn four_points(x: &[f64], f: &JohnsonFit) {
        let mut s = x.to_vec();
        s.sort_by(f64::total_cmp);
        for t in [-3.0, -1.0, 1.0, 3.0] {
            let q = percentile_sorted(&s, normal::cdf(t * f.z)).unwrap();
            let v = f.apply(q).unwrap();
            assert!((v - t * f.z).abs() < 1e-9, "{v} vs {}", t * f.z);
        }
    }

    // Sağa çarpık veri (lognormal benzeri); referans: Python/SciPy ile aynı
    // algoritmanın bağımsız uygulaması (z ızgarası, tür 6 yüzdelik,
    // AD p değeri statsmodels `normal_ad`).
    const SKEWED: [f64; 30] = [
        1.12, 0.85, 2.31, 1.47, 0.62, 3.05, 1.01, 0.77, 1.88, 1.25, 0.93, 4.12, 1.36, 0.71, 2.02,
        1.15, 0.58, 1.69, 2.76, 0.98, 1.31, 0.88, 1.57, 5.40, 1.04, 0.66, 1.94, 1.21, 0.81, 2.48,
    ];

    #[test]
    fn skewed_data() {
        let f = fit(&SKEWED).unwrap();
        four_points(&SKEWED, &f);
        assert_eq!(f.family, JohnsonFamily::Sb);
        assert!((f.z - 0.66).abs() < 1e-12);
        assert!((f.gamma - 3.636671159418027).abs() < 1e-9);
        assert!((f.eta - 0.9930974041674758).abs() < 1e-9);
        assert!((f.epsilon - 0.4717447994927131).abs() < 1e-9);
        assert!((f.lambda - 31.06052610430619).abs() < 1e-7);
        assert!((f.p_value - 0.9998204053369538).abs() < 1e-9);
        let raw = crate::hypothesis::anderson_darling(&SKEWED).unwrap();
        assert!(raw.p_value < 0.01);
    }

    #[test]
    fn families_by_shape() {
        // Tekdüze veri: kuyruklar normalden kısa → SB.
        let u: Vec<f64> = (0..40).map(|i| (i as f64 + 0.5) / 40.0).collect();
        let mut s = u.clone();
        s.sort_by(f64::total_cmp);
        let f = fit_at(&s, 0.7).unwrap();
        assert_eq!(f.family, JohnsonFamily::Sb);
        four_points(&u, &JohnsonFit { z: 0.7, ..f });
        // Uzun kuyruklu simetrik veri → SU.
        let mut t: Vec<f64> = (0..40)
            .map(|i| (std::f64::consts::PI * ((i as f64 + 0.5) / 40.0 - 0.5) * 0.9).tan())
            .collect();
        t.sort_by(f64::total_cmp);
        let f = fit_at(&t, 0.7).unwrap();
        assert_eq!(f.family, JohnsonFamily::Su);
    }

    #[test]
    fn sl_on_exact_lognormal_points() {
        // Yüzdelikler tam lognormal (kaydırma 2) olduğunda QR = 1 ve SL
        // kaydırmayı geri bulur. Formül sınaması için doğrudan çağrılır.
        let z: f64 = 0.7;
        let pts: Vec<f64> = [-3.0, -1.0, 1.0, 3.0]
            .iter()
            .map(|t| (0.3 + 0.5 * t * z).exp() + 2.0)
            .collect();
        let (a, b, c, d) = (pts[0], pts[1], pts[2], pts[3]);
        let (m, p) = (d - c, c - b);
        let r = m / p;
        let eps = (c + b) / 2.0 - p / 2.0 * (r + 1.0) / (r - 1.0);
        assert!((eps - 2.0).abs() < 1e-12);
        let eta = 2.0 * z / r.ln();
        let gamma = eta * ((r - 1.0) / (p * r.sqrt())).ln();
        let f = JohnsonFit {
            family: JohnsonFamily::Sl,
            gamma,
            eta,
            epsilon: eps,
            lambda: 1.0,
            z,
            p_value: 0.0,
        };
        for (v, t) in [a, b, c, d].iter().zip([-3.0, -1.0, 1.0, 3.0]) {
            assert!((f.apply(*v).unwrap() - t * z).abs() < 1e-12);
        }
    }
}
