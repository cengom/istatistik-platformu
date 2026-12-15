//! Güç ve örneklem büyüklüğü: tek örneklem, eşleştirilmiş ve iki örneklem
//! t testleri.
//!
//! Güç merkezi olmayan t dağılımıyla kesin olarak hesaplanır:
//! - Tek örneklem / eşleştirilmiş: SD = n − 1, δ = (fark/σ)·√n
//! - İki örneklem (gruplar eşit büyüklükte n, birleştirilmiş varyans):
//!   SD = 2n − 2, δ = (fark/σ)·√(n/2)
//!
//! İki yönlü güç iki kuyruğu da içerir: P(T > t₁₋α/₂) + P(T < −t₁₋α/₂).
//! Örneklem büyüklüğü, hedef güce ulaşan en küçük tam sayı n'dir; gerçek güç
//! ayrıca verilir.

use serde::{Deserialize, Serialize};

use crate::distributions::special::{beta_inc, ln_gamma};
use crate::distributions::{normal, students_t};
use crate::error::{StatError, StatResult};
use crate::hypothesis::Alternative;

/// Merkezi olmayan t dağılımının birikimli dağılım fonksiyonu, P(T ≤ t).
/// Lenth (1989), Algoritma AS 243.
pub fn noncentral_t_cdf(t: f64, df: f64, delta: f64) -> f64 {
    if t < 0.0 {
        // F(t; ν, δ) = 1 − F(−t; ν, −δ)
        return 1.0 - noncentral_t_cdf_nonneg(-t, df, -delta);
    }
    noncentral_t_cdf_nonneg(t, df, delta)
}

fn noncentral_t_cdf_nonneg(t: f64, df: f64, delta: f64) -> f64 {
    const ERRMAX: f64 = 1e-15;
    const ITRMAX: usize = 10_000;
    let base = normal::cdf(-delta);
    if t == 0.0 {
        return base;
    }
    let x = t * t / (t * t + df);
    let lambda = delta * delta;
    let mut p = 0.5 * (-0.5 * lambda).exp();
    let mut q = (2.0 / std::f64::consts::PI).sqrt() * p * delta;
    let mut s = 0.5 - p;
    let mut a = 0.5;
    let b = 0.5 * df;
    let rxb = (1.0 - x).powf(b);
    let albeta = 0.5 * std::f64::consts::PI.ln() + ln_gamma(b) - ln_gamma(0.5 + b);
    let mut xodd = beta_inc(a, b, x);
    let mut godd = 2.0 * rxb * (a * x.ln() - albeta).exp();
    let mut xeven = 1.0 - rxb;
    let mut geven = b * x * rxb;
    let mut tnc = p * xodd + q * xeven;
    let mut en = 1.0;
    for _ in 0..ITRMAX {
        a += 1.0;
        xodd -= godd;
        xeven -= geven;
        godd *= x * (a + b - 1.0) / a;
        geven *= x * (a + b - 0.5) / (a + 0.5);
        p *= lambda / (2.0 * en);
        q *= lambda / (2.0 * en + 1.0);
        s -= p;
        en += 1.0;
        tnc += p * xodd + q * xeven;
        if 2.0 * s * (xodd - godd) < ERRMAX && en > lambda / 2.0 {
            break;
        }
    }
    (tnc + base).clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerTest {
    OneSampleT,
    PairedT,
    TwoSampleT,
}

/// t testinin gücü. `n`: tek/eşleştirilmişte gözlem, iki örneklemde grup başına.
pub fn t_power(
    test: PowerTest,
    n: f64,
    difference: f64,
    sigma: f64,
    alpha: f64,
    alt: Alternative,
) -> StatResult<f64> {
    if sigma.is_nan() || sigma <= 0.0 || !(0.0..1.0).contains(&alpha) || alpha == 0.0 {
        return Err(StatError::InvalidArgument {
            name: "sigma/alpha".into(),
        });
    }
    let (df, delta) = match test {
        PowerTest::OneSampleT | PowerTest::PairedT => (n - 1.0, difference / sigma * n.sqrt()),
        PowerTest::TwoSampleT => (2.0 * n - 2.0, difference / sigma * (n / 2.0).sqrt()),
    };
    if df.is_nan() || df < 1.0 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: n.max(0.0) as usize,
        });
    }
    Ok(match alt {
        Alternative::TwoSided => {
            let c = students_t::quantile(1.0 - alpha / 2.0, df)?;
            1.0 - noncentral_t_cdf(c, df, delta) + noncentral_t_cdf(-c, df, delta)
        }
        Alternative::Greater => {
            1.0 - noncentral_t_cdf(students_t::quantile(1.0 - alpha, df)?, df, delta)
        }
        Alternative::Less => noncentral_t_cdf(-students_t::quantile(1.0 - alpha, df)?, df, delta),
    })
}

/// Hedef güce ulaşan en küçük tam sayı n (en çok 10⁷).
pub fn t_sample_size(
    test: PowerTest,
    difference: f64,
    sigma: f64,
    alpha: f64,
    alt: Alternative,
    target: f64,
) -> StatResult<(usize, f64)> {
    if !(target > 0.0 && target < 1.0) {
        return Err(StatError::InvalidArgument {
            name: "power".into(),
        });
    }
    let pw = |n: usize| t_power(test, n as f64, difference, sigma, alpha, alt);
    let mut lo = 2usize;
    if pw(lo)? >= target {
        return Ok((lo, pw(lo)?));
    }
    let mut hi = 4usize;
    while pw(hi)? < target {
        lo = hi;
        hi *= 2;
        if hi > 10_000_000 {
            return Err(StatError::InvalidArgument {
                name: "power: unreachable (difference too small or wrong direction)".into(),
            });
        }
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if pw(mid)? >= target {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Ok((hi, pw(hi)?))
}

/// Verilen n ve hedef güç için saptanabilen fark (yönü alternatife göre;
/// iki yönlüde pozitif).
pub fn t_detectable_difference(
    test: PowerTest,
    n: usize,
    sigma: f64,
    alpha: f64,
    alt: Alternative,
    target: f64,
) -> StatResult<f64> {
    if !(target > alpha && target < 1.0) {
        return Err(StatError::InvalidArgument {
            name: "power".into(),
        });
    }
    let sign = if alt == Alternative::Less { -1.0 } else { 1.0 };
    let pw = |d: f64| t_power(test, n as f64, sign * d, sigma, alpha, alt);
    let (mut lo, mut hi) = (0.0, sigma);
    while pw(hi)? < target {
        lo = hi;
        hi *= 2.0;
        if hi > 1e6 * sigma {
            return Err(StatError::InvalidArgument {
                name: "power: unreachable".into(),
            });
        }
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if pw(mid)? >= target {
            hi = mid;
        } else {
            lo = mid;
        }
        if hi - lo <= 1e-14 * hi {
            break;
        }
    }
    Ok(sign * 0.5 * (lo + hi))
}

/// Ne çözülecek: verilmeyen büyüklük hesaplanır.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "solve_for", rename_all = "snake_case")]
pub enum PowerSolve {
    Power {
        sample_sizes: Vec<usize>,
        differences: Vec<f64>,
    },
    SampleSize {
        differences: Vec<f64>,
        powers: Vec<f64>,
    },
    Difference {
        sample_sizes: Vec<usize>,
        powers: Vec<f64>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerRow {
    pub sample_size: usize,
    pub difference: f64,
    /// Örneklem büyüklüğü çözülüyorsa hedef güç.
    pub target_power: Option<f64>,
    /// Gerçek (hesaplanan) güç.
    pub power: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerCurve {
    pub sample_size: usize,
    /// (fark, güç)
    pub points: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerResult {
    pub test: PowerTest,
    pub alternative: Alternative,
    pub alpha: f64,
    pub sigma: f64,
    pub rows: Vec<PowerRow>,
    /// Her n için güç eğrisi (fark ekseni).
    pub curves: Vec<PowerCurve>,
}

/// Bir güç/örneklem büyüklüğü sorusunu çözer ve güç eğrilerini hazırlar.
pub fn solve(
    test: PowerTest,
    sigma: f64,
    alpha: f64,
    alt: Alternative,
    what: &PowerSolve,
) -> StatResult<PowerResult> {
    let mut rows = Vec::new();
    match what {
        PowerSolve::Power {
            sample_sizes,
            differences,
        } => {
            for &n in sample_sizes {
                for &d in differences {
                    rows.push(PowerRow {
                        sample_size: n,
                        difference: d,
                        target_power: None,
                        power: t_power(test, n as f64, d, sigma, alpha, alt)?,
                    });
                }
            }
        }
        PowerSolve::SampleSize {
            differences,
            powers,
        } => {
            for &d in differences {
                for &p in powers {
                    let (n, actual) = t_sample_size(test, d, sigma, alpha, alt, p)?;
                    rows.push(PowerRow {
                        sample_size: n,
                        difference: d,
                        target_power: Some(p),
                        power: actual,
                    });
                }
            }
        }
        PowerSolve::Difference {
            sample_sizes,
            powers,
        } => {
            for &n in sample_sizes {
                for &p in powers {
                    let d = t_detectable_difference(test, n, sigma, alpha, alt, p)?;
                    rows.push(PowerRow {
                        sample_size: n,
                        difference: d,
                        target_power: Some(p),
                        power: p,
                    });
                }
            }
        }
    }
    if rows.is_empty() {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    // Eğriler: fark ekseni, en büyük |fark|'ın 1,5 katına kadar
    let dmax = rows
        .iter()
        .map(|r| r.difference.abs())
        .fold(0.0, f64::max)
        .max(1e-12)
        * 1.5;
    let (lo, hi) = match alt {
        Alternative::TwoSided => (-dmax, dmax),
        Alternative::Greater => (0.0, dmax),
        Alternative::Less => (-dmax, 0.0),
    };
    let mut sizes: Vec<usize> = rows.iter().map(|r| r.sample_size).collect();
    sizes.sort_unstable();
    sizes.dedup();
    let curves = sizes
        .into_iter()
        .take(8)
        .map(|n| {
            let points = (0..=80)
                .map(|i| {
                    let d = lo + (hi - lo) * i as f64 / 80.0;
                    Ok((d, t_power(test, n as f64, d, sigma, alpha, alt)?))
                })
                .collect::<StatResult<Vec<_>>>()?;
            Ok(PowerCurve {
                sample_size: n,
                points,
            })
        })
        .collect::<StatResult<Vec<_>>>()?;
    Ok(PowerResult {
        test,
        alternative: alt,
        alpha,
        sigma,
        rows,
        curves,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) {
        assert!(((a - b) / b).abs() < rel, "{a} != {b}");
    }

    /// Referans: SciPy 1.18 `nct.cdf`.
    #[test]
    fn noncentral_t_matches_scipy() {
        for (t, df, nc, expected) in [
            (1.5, 10.0, 1.0, 0.6695168482153548),
            (-0.7, 5.0, 2.0, 0.00453333805779688),
            (2.2, 30.0, 3.5, 0.10235787065017453),
            (0.3, 3.0, -1.2, 0.9287574267021007),
            (4.0, 60.0, 8.0, 8.300558946450803e-05),
        ] {
            close(noncentral_t_cdf(t, df, nc), expected, 1e-9);
        }
    }

    /// Referans: statsmodels 0.15 `TTestPower` / `TTestIndPower` (etki
    /// büyüklüğü = fark/σ; σ = 1 alınarak).
    #[test]
    fn t_power_matches_statsmodels() {
        let a = Alternative::TwoSided;
        close(
            t_power(PowerTest::OneSampleT, 20.0, 0.5, 1.0, 0.05, a).unwrap(),
            0.5645044184390203,
            1e-10,
        );
        close(
            t_power(
                PowerTest::OneSampleT,
                20.0,
                0.5,
                1.0,
                0.05,
                Alternative::Greater,
            )
            .unwrap(),
            0.6951493382443411,
            1e-10,
        );
        close(
            t_power(PowerTest::PairedT, 20.0, -0.5, 1.0, 0.05, Alternative::Less).unwrap(),
            0.6951493382443412,
            1e-10,
        );
        // Ölçek değişmezliği: fark 4, σ 5 = etki 0,8
        close(
            t_power(PowerTest::TwoSampleT, 15.0, 4.0, 5.0, 0.05, a).unwrap(),
            0.5617848517410415,
            1e-10,
        );

        // statsmodels solve_power: 63,77 → 64; 67,62 → 68
        let (n, p) = t_sample_size(PowerTest::TwoSampleT, 0.5, 1.0, 0.05, a, 0.8).unwrap();
        assert_eq!(n, 64);
        close(p, 0.8014595579222542, 1e-10);
        let (n, p) = t_sample_size(PowerTest::OneSampleT, 0.4, 1.0, 0.05, a, 0.9).unwrap();
        assert_eq!(n, 68);
        close(p, 0.9016280347584137, 1e-10);

        // statsmodels solve_power gevşek toleransla 0,58402614 verir; referans
        // aynı güç fonksiyonunun SciPy brentq (xtol 1e-15) ile kökü.
        let d = t_detectable_difference(PowerTest::OneSampleT, 25, 1.0, 0.05, a, 0.8).unwrap();
        close(d, 0.584026671550085, 1e-10);
        let d =
            t_detectable_difference(PowerTest::OneSampleT, 25, 2.0, 0.05, Alternative::Less, 0.8)
                .unwrap();
        assert!(d < 0.0);
    }

    #[test]
    fn solve_builds_rows_and_curves() {
        let r = solve(
            PowerTest::TwoSampleT,
            1.0,
            0.05,
            Alternative::TwoSided,
            &PowerSolve::SampleSize {
                differences: vec![0.5, 1.0],
                powers: vec![0.8, 0.9],
            },
        )
        .unwrap();
        assert_eq!(r.rows.len(), 4);
        assert_eq!(r.rows[0].sample_size, 64);
        assert!(r.curves.len() == 4 && r.curves[0].points.len() == 81);
        // Eğri sıfır farkta α'ya eşit
        let mid = r.curves[0].points[40];
        assert!(mid.0.abs() < 1e-12);
        close(mid.1, 0.05, 1e-9);
    }
}
