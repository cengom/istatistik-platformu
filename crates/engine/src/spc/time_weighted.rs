//! Zaman ağırlıklı kontrol grafikleri: EWMA ve CUSUM. Shewhart grafiklerinin
//! kaçırdığı küçük, kalıcı kaymaları (≈ 0,5–2σ) yakalamak için.
//!
//! Her nokta bir alt grup ortalamasıdır (alt grup büyüklüğü 1 ise bireysel
//! değer); σ_x̄ᵢ = σ/√nᵢ.
//!
//! - EWMA: zᵢ = λ·x̄ᵢ + (1 − λ)·zᵢ₋₁, z₀ = μ₀. Sınırlar kesin varyansla:
//!   Var(zᵢ) = λ²σ²/nᵢ + (1 − λ)²·Var(zᵢ₋₁) (sabit n'de
//!   σ²λ/(2 − λ)·[1 − (1 − λ)^{2i}]), μ₀ ± L·√Var(zᵢ).
//! - CUSUM (tablo yöntemi, Montgomery): standartlaştırılmış yᵢ =
//!   (x̄ᵢ − μ₀)/σ_x̄ᵢ ile C⁺ᵢ = max(0, yᵢ − k + C⁺ᵢ₋₁),
//!   C⁻ᵢ = max(0, −yᵢ − k + C⁻ᵢ₋₁); C > h sinyaldir. Alt grup büyüklüğü
//!   sabitse değerler ve sınırlar σ_x̄ ile ölçeklenerek ölçüm biriminde
//!   verilir (K = kσ_x̄, H = hσ_x̄); değişkense standart birimde kalır.
//!
//! σ verilmezse süreç içi tahmin: n = 1 için MR̄/d2(2), aksi hâlde
//! birleştirilmiş SD / c4. μ₀ verilmezse genel ortalama.

use serde::{Deserialize, Serialize};

use super::charts::{KnownParameters, SigmaMethod, within_sigma};
use super::constants::d2;
use crate::error::{StatError, StatResult};

/// Grafik türü ve parametreleri.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TimeWeighted {
    Ewma { lambda: f64, l: f64 },
    Cusum { k: f64, h: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeWeightedPoint {
    /// Alt grup ortalaması (ya da bireysel değer).
    pub raw: f64,
    pub size: usize,
    /// EWMA: zᵢ; CUSUM: C⁺ᵢ.
    pub value: f64,
    /// CUSUM: −C⁻ᵢ (grafikte aşağı doğru çizilir); EWMA'da `None`.
    pub lower_value: Option<f64>,
    pub center: f64,
    pub lcl: f64,
    pub ucl: f64,
    /// Sınır dışı (EWMA) ya da C > H (CUSUM).
    pub signal: bool,
    /// CUSUM: C⁺ ve C⁻'nin sıfırdan beri ardışık sayıları (kaymanın
    /// başladığı noktayı kestirmek için).
    pub run_upper: usize,
    pub run_lower: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeWeightedResult {
    pub chart: TimeWeighted,
    pub mean: f64,
    pub sigma: f64,
    pub mean_given: bool,
    pub sigma_given: bool,
    /// CUSUM standart birimde mi (alt grup büyüklüğü değişken)?
    pub standardized: bool,
    pub points: Vec<TimeWeightedPoint>,
}

pub fn time_weighted_chart(
    subgroups: &[Vec<f64>],
    chart: TimeWeighted,
    known: KnownParameters,
) -> StatResult<TimeWeightedResult> {
    let k = subgroups.len();
    if k < 2 {
        return Err(StatError::NotEnoughData { needed: 2, got: k });
    }
    if subgroups.iter().any(|g| g.is_empty()) {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    match chart {
        TimeWeighted::Ewma { lambda, l } => {
            if !(lambda > 0.0 && lambda <= 1.0) || !(l > 0.0 && l.is_finite()) {
                return Err(StatError::InvalidArgument {
                    name: "ewma lambda/L".into(),
                });
            }
        }
        TimeWeighted::Cusum { k, h } => {
            if !(k >= 0.0 && k.is_finite()) || !(h > 0.0 && h.is_finite()) {
                return Err(StatError::InvalidArgument {
                    name: "cusum k/h".into(),
                });
            }
        }
    }
    if known.sigma.is_some_and(|s| !(s > 0.0 && s.is_finite()))
        || known.mean.is_some_and(|m| !m.is_finite())
    {
        return Err(StatError::InvalidArgument {
            name: "known parameters".into(),
        });
    }

    let means: Vec<f64> = subgroups
        .iter()
        .map(|g| g.iter().sum::<f64>() / g.len() as f64)
        .collect();
    let sizes: Vec<usize> = subgroups.iter().map(Vec::len).collect();
    let total: usize = sizes.iter().sum();
    let mean = match known.mean {
        Some(m) => m,
        None => subgroups.iter().flatten().sum::<f64>() / total as f64,
    };
    let sigma = match known.sigma {
        Some(s) => s,
        None => {
            if sizes.iter().all(|&n| n == 1) {
                let mr: f64 =
                    means.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (k - 1) as f64;
                mr / d2(2)?
            } else {
                within_sigma(subgroups, SigmaMethod::Pooled)?
            }
        }
    };
    if sigma <= 0.0 {
        return Err(StatError::InvalidArgument {
            name: "no variation (sigma = 0)".into(),
        });
    }
    let constant = sizes.iter().all(|&n| n == sizes[0]);

    let mut points = Vec::with_capacity(k);
    match chart {
        TimeWeighted::Ewma { lambda, l } => {
            let (mut z, mut var) = (mean, 0.0);
            for (&x, &n) in means.iter().zip(&sizes) {
                z = lambda * x + (1.0 - lambda) * z;
                var = lambda * lambda * sigma * sigma / n as f64 + (1.0 - lambda).powi(2) * var;
                let half = l * var.sqrt();
                points.push(TimeWeightedPoint {
                    raw: x,
                    size: n,
                    value: z,
                    lower_value: None,
                    center: mean,
                    lcl: mean - half,
                    ucl: mean + half,
                    signal: (z - mean).abs() > half,
                    run_upper: 0,
                    run_lower: 0,
                });
            }
        }
        TimeWeighted::Cusum { k: kk, h } => {
            let (mut cp, mut cm) = (0.0f64, 0.0f64);
            let (mut np, mut nm) = (0usize, 0usize);
            for (&x, &n) in means.iter().zip(&sizes) {
                let se = sigma / (n as f64).sqrt();
                let y = (x - mean) / se;
                cp = (y - kk + cp).max(0.0);
                cm = (-y - kk + cm).max(0.0);
                np = if cp > 0.0 { np + 1 } else { 0 };
                nm = if cm > 0.0 { nm + 1 } else { 0 };
                // Sabit n'de ölçüm birimine çevir
                let scale = if constant { se } else { 1.0 };
                points.push(TimeWeightedPoint {
                    raw: x,
                    size: n,
                    value: cp * scale,
                    lower_value: Some(-cm * scale),
                    center: 0.0,
                    lcl: -h * scale,
                    ucl: h * scale,
                    signal: cp > h || cm > h,
                    run_upper: np,
                    run_lower: nm,
                });
            }
        }
    }
    Ok(TimeWeightedResult {
        chart,
        mean,
        sigma,
        mean_given: known.mean.is_some(),
        sigma_given: known.sigma.is_some(),
        standardized: matches!(chart, TimeWeighted::Cusum { .. }) && !constant,
        points,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) {
        assert!(((a - b) / b).abs() < rel, "{a} != {b}");
    }

    const X: [f64; 30] = [
        9.45, 7.99, 9.29, 11.66, 12.16, 10.18, 8.04, 11.46, 9.20, 10.34, 9.03, 11.47, 10.51, 9.40,
        10.08, 9.37, 10.62, 10.31, 8.52, 10.84, 10.90, 9.33, 12.29, 11.50, 10.60, 11.08, 10.38,
        11.62, 11.31, 10.52,
    ];

    fn singles() -> Vec<Vec<f64>> {
        X.iter().map(|&v| vec![v]).collect()
    }

    /// Kendi örnek verimiz; referans: Montgomery, *Introduction to Statistical
    /// Quality Control*, Böl. 9 formüllerinin NumPy ile bağımsız hesabı.
    #[test]
    fn ewma_matches_reference() {
        let known = KnownParameters {
            mean: Some(10.0),
            sigma: Some(1.0),
        };
        let r = time_weighted_chart(
            &singles(),
            TimeWeighted::Ewma {
                lambda: 0.2,
                l: 3.0,
            },
            known,
        )
        .unwrap();
        close(r.points[0].value, 9.89, 1e-14);
        close(r.points[9].value, 10.057523251200003, 1e-13);
        close(r.points[29].value, 10.86483206298594, 1e-13);
        close(r.points[0].ucl, 10.6, 1e-14);
        close(r.points[9].ucl, 10.994218680650254, 1e-13);
        close(r.points[29].ucl, 10.999999233751936, 1e-13);
        assert!(r.points.iter().all(|p| !p.signal));
    }

    #[test]
    fn cusum_matches_reference() {
        let known = KnownParameters {
            mean: Some(10.0),
            sigma: Some(1.0),
        };
        let r =
            time_weighted_chart(&singles(), TimeWeighted::Cusum { k: 0.5, h: 5.0 }, known).unwrap();
        assert!(!r.standardized);
        assert_eq!(r.points[0].value, 0.0);
        close(r.points[4].value, 2.8200000000000003, 1e-12);
        close(r.points[29].value, 5.299999999999999, 1e-12);
        close(r.points[1].lower_value.unwrap(), -1.5600000000000005, 1e-12);
        close(
            r.points[18].lower_value.unwrap(),
            -0.9800000000000004,
            1e-12,
        );
        let signals: Vec<usize> = (0..30)
            .filter(|&i| r.points[i].signal)
            .map(|i| i + 1)
            .collect();
        assert_eq!(signals, vec![29, 30]);
        assert_eq!(r.points[0].ucl, 5.0);
        assert!(r.points[29].run_upper > 0);
    }

    /// Değişken alt grup büyüklüğü: EWMA varyans özyinelemesi ve standart
    /// birimde CUSUM (NumPy referansı).
    #[test]
    fn variable_subgroups() {
        let g = vec![
            vec![10.2, 9.8, 10.5, 10.1],
            vec![9.9, 10.4, 10.0, 10.3],
            vec![10.6, 10.2, 10.9],
            vec![10.8, 11.0, 10.4, 10.7, 10.9],
        ];
        let known = KnownParameters {
            mean: Some(10.0),
            sigma: Some(0.4),
        };
        let e = time_weighted_chart(
            &g,
            TimeWeighted::Ewma {
                lambda: 0.2,
                l: 3.0,
            },
            known,
        )
        .unwrap();
        close(e.points[3].value, 10.27722666666667, 1e-13);
        close(e.points[3].ucl, 10.182978451190298, 1e-13);
        assert!(e.points[3].signal);
        let c = time_weighted_chart(&g, TimeWeighted::Cusum { k: 0.5, h: 4.0 }, known).unwrap();
        assert!(c.standardized);
        close(c.points[3].value, 6.2022678013055135, 1e-12);
        assert!(c.points[3].signal);
    }

    /// σ tahmini: MR̄/d2(2) (d2(2) = 2/√π).
    #[test]
    fn estimates_sigma_from_moving_range() {
        let r = time_weighted_chart(
            &singles(),
            TimeWeighted::Ewma {
                lambda: 0.2,
                l: 3.0,
            },
            KnownParameters::default(),
        )
        .unwrap();
        let mr: f64 = X.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / 29.0;
        close(r.sigma, mr * std::f64::consts::PI.sqrt() / 2.0, 1e-6);
        close(r.mean, 10.315, 1e-13);
        assert!(!r.sigma_given);
    }
}
