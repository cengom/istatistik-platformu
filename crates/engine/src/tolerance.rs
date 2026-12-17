//! Tolerans aralıkları: kitlenin en az P oranını γ güvenle kapsayan aralık.
//!
//! Normal yöntem, iki yanlı: tam (exact) k çarpanı, Krishnamoorthy ve
//! Mathew (2009), *Statistical Tolerance Regions*, (2.3.4) integrali:
//! γ = 2√(n/2π) ∫₀^∞ P(χ²_ν > ν r²(z)/k²) e^(−n z²/2) dz,
//! Φ(z + r) − Φ(z − r) = P. Tek yanlı: k = t'_{ν, γ}(z_P √n)/√n
//! (merkezi olmayan t). Parametrik olmayan yöntem sıra istatistikleriyle;
//! [X₍ᵣ₎, X₍ₙ₋ᵣ₊₁₎] aralığının güveni P(Bin(n, P) ≤ n − 2r).

use serde::{Deserialize, Serialize};

use crate::descriptive;
use crate::distributions::{chi_squared, normal, special};
use crate::error::{StatError, StatResult};
use crate::hypothesis;
use crate::power::noncentral_t_cdf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalTolerance {
    pub k_two_sided: f64,
    pub lower: f64,
    pub upper: f64,
    pub k_one_sided: f64,
    /// Tek yanlı alt sınır (kitlenin en az P'si bunun üstünde).
    pub lower_one_sided: f64,
    pub upper_one_sided: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NonparametricTolerance {
    pub lower: f64,
    pub upper: f64,
    /// İki yanlı aralığın gerçekleşen güveni (sıra istatistikleri kesikli).
    pub achieved: f64,
    pub lower_one_sided: f64,
    pub upper_one_sided: f64,
    pub achieved_one_sided: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToleranceResult {
    pub n: usize,
    pub mean: f64,
    pub std_dev: f64,
    pub proportion: f64,
    pub confidence: f64,
    pub normal: NormalTolerance,
    pub nonparametric: NonparametricTolerance,
    /// Anderson–Darling normallik testi p değeri (normal yöntemin varsayımı).
    pub normality_p: Option<f64>,
    /// Sıralı gözlemler (grafik için).
    pub data: Vec<f64>,
}

/// P(Bin(n, p) ≤ k).
fn binom_cdf(k: i64, n: usize, p: f64) -> f64 {
    if k < 0 {
        return 0.0;
    }
    let k = k as usize;
    if k >= n {
        return 1.0;
    }
    special::beta_inc((n - k) as f64, (k + 1) as f64, 1.0 - p)
}

/// Φ(z + r) − Φ(z − r) = p eşitliğini sağlayan r > 0.
fn half_width(z: f64, p: f64) -> f64 {
    let f = |r: f64| normal::cdf(z + r) - normal::cdf(z - r) - p;
    let (mut lo, mut hi) = (0.0, z.abs() + 40.0);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if f(mid) < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo < 1e-14 * hi.max(1.0) {
            break;
        }
    }
    0.5 * (lo + hi)
}

/// İki yanlı normal tolerans aralığının k çarpanı için kapsama güveni.
fn two_sided_coverage(k: f64, n: usize, p: f64, nodes: &[(f64, f64)]) -> StatResult<f64> {
    let nu = (n - 1) as f64;
    let mut total = 0.0;
    for &(z, w) in nodes {
        let r = half_width(z, p);
        total += w * chi_squared::sf(nu * r * r / (k * k), nu)? * (-(n as f64) * z * z / 2.0).exp();
    }
    Ok(2.0 * (n as f64 / (2.0 * std::f64::consts::PI)).sqrt() * total)
}

/// Bileşik Simpson düğümleri, [0, 12/√n] (ağırlık fonksiyonu ötesinde ihmal edilebilir).
fn simpson_nodes(n: usize) -> Vec<(f64, f64)> {
    const M: usize = 600;
    let b = 12.0 / (n as f64).sqrt();
    let h = b / M as f64;
    (0..=M)
        .map(|i| {
            let w = if i == 0 || i == M {
                1.0
            } else if i % 2 == 1 {
                4.0
            } else {
                2.0
            };
            (i as f64 * h, w * h / 3.0)
        })
        .collect()
}

pub fn k_two_sided(n: usize, p: f64, gamma: f64) -> StatResult<f64> {
    let nodes = simpson_nodes(n);
    let (mut lo, mut hi) = (1e-6, 1.0);
    while two_sided_coverage(hi, n, p, &nodes)? < gamma {
        hi *= 2.0;
        if hi > 1e6 {
            return Err(StatError::InvalidArgument {
                name: "tolerance factor".into(),
            });
        }
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if two_sided_coverage(mid, n, p, &nodes)? < gamma {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo < 1e-12 * hi {
            break;
        }
    }
    Ok(0.5 * (lo + hi))
}

pub fn k_one_sided(n: usize, p: f64, gamma: f64) -> StatResult<f64> {
    let df = (n - 1) as f64;
    let delta = normal::quantile(p)? * (n as f64).sqrt();
    let (mut lo, mut hi) = (delta - 1.0, delta + 1.0);
    while noncentral_t_cdf(lo, df, delta) > gamma {
        lo -= (hi - lo).max(1.0);
    }
    while noncentral_t_cdf(hi, df, delta) < gamma {
        hi += (hi - lo).max(1.0);
        if hi > 1e7 {
            return Err(StatError::InvalidArgument {
                name: "tolerance factor".into(),
            });
        }
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if noncentral_t_cdf(mid, df, delta) < gamma {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo < 1e-12 * hi.abs().max(1.0) {
            break;
        }
    }
    Ok(0.5 * (lo + hi) / (n as f64).sqrt())
}

pub fn tolerance_interval(
    x: &[f64],
    proportion: f64,
    confidence: f64,
) -> StatResult<ToleranceResult> {
    let n = x.len();
    if n < 3 {
        return Err(StatError::NotEnoughData { needed: 3, got: n });
    }
    let unit = |v: f64| v > 0.0 && v < 1.0;
    if !(unit(proportion) && unit(confidence)) {
        return Err(StatError::InvalidArgument {
            name: "proportion/confidence".into(),
        });
    }
    let mean = descriptive::mean(x)?;
    let sd = descriptive::std_dev(x)?;
    let k2 = k_two_sided(n, proportion, confidence)?;
    let k1 = k_one_sided(n, proportion, confidence)?;

    let mut sorted = x.to_vec();
    sorted.sort_by(f64::total_cmp);
    // İki yanlı: güveni γ'yı sağlayan en dar simetrik sıra çifti; hiçbiri
    // sağlamıyorsa en geniş (en küçük, en büyük) ve gerçekleşen güveni.
    let mut r = 1usize;
    while 2 * (r + 1) <= n && binom_cdf(n as i64 - 2 * (r as i64 + 1), n, proportion) >= confidence
    {
        r += 1;
    }
    let achieved = binom_cdf(n as i64 - 2 * r as i64, n, proportion);
    let mut r1 = 1usize;
    while r1 < n && binom_cdf((n - (r1 + 1)) as i64, n, proportion) >= confidence {
        r1 += 1;
    }
    let achieved_one = binom_cdf((n - r1) as i64, n, proportion);

    Ok(ToleranceResult {
        n,
        mean,
        std_dev: sd,
        proportion,
        confidence,
        normal: NormalTolerance {
            k_two_sided: k2,
            lower: mean - k2 * sd,
            upper: mean + k2 * sd,
            k_one_sided: k1,
            lower_one_sided: mean - k1 * sd,
            upper_one_sided: mean + k1 * sd,
        },
        nonparametric: NonparametricTolerance {
            lower: sorted[r - 1],
            upper: sorted[n - r],
            achieved,
            lower_one_sided: sorted[r1 - 1],
            upper_one_sided: sorted[n - r1],
            achieved_one_sided: achieved_one,
        },
        normality_p: (n >= 3)
            .then(|| hypothesis::anderson_darling(x).ok().map(|t| t.p_value))
            .flatten(),
        data: sorted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs(), "{a} != {b}");
    }

    /// Referans: SciPy 1.18 ile aynı integralin `quad` + `brentq` çözümü ve
    /// `nct.ppf`. n = 10, P = 0,90, γ = 0,95 için iki yanlı 2,856 ve tek yanlı
    /// 2,355, Krishnamoorthy ve Mathew (2009) Tablo B1/B2 ile aynı.
    #[test]
    fn factors_match_reference() {
        let cases = [
            (10, 0.90, 0.95, 2.8563108485789455, 2.354640131829059),
            (30, 0.99, 0.95, 3.354575844793515, 3.06390112623817),
            (5, 0.95, 0.99, 7.869730768888178, 6.578336752624193),
            (100, 0.95, 0.90, 2.1723810903197767, 1.861251648896646),
        ];
        for (n, p, g, k2, k1) in cases {
            close(k_two_sided(n, p, g).unwrap(), k2, 1e-7);
            close(k_one_sided(n, p, g).unwrap(), k1, 1e-7);
        }
    }

    /// Sıra istatistiği güvenleri SciPy `binom.cdf` ile: n = 59, P = 0,95 için
    /// (en küçük, en büyük) güveni 0,80092; tek yanlı en küçük 0,95151 (n = 59
    /// tek yanlı %95/%95 için bilinen en küçük örneklem).
    #[test]
    fn nonparametric_confidence() {
        let x: Vec<f64> = (0..59).map(|i| ((i * 37) % 59) as f64).collect();
        let r = tolerance_interval(&x, 0.95, 0.95).unwrap();
        assert_eq!(r.nonparametric.lower, 0.0);
        assert_eq!(r.nonparametric.upper, 58.0);
        close(r.nonparametric.achieved, 0.8009172121339472, 1e-8);
        assert_eq!(r.nonparametric.lower_one_sided, 0.0);
        close(r.nonparametric.achieved_one_sided, 0.9515054747505769, 1e-8);
    }
}
