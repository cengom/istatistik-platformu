//! Güç ve örneklem büyüklüğü: tek örneklem, eşleştirilmiş ve iki örneklem
//! t testleri; tek ve iki oran testleri; tek yönlü ANOVA.
//!
//! Güç merkezi olmayan t dağılımıyla kesin olarak hesaplanır:
//! - Tek örneklem / eşleştirilmiş: SD = n − 1, δ = (fark/σ)·√n
//! - İki örneklem (gruplar eşit büyüklükte n, birleştirilmiş varyans):
//!   SD = 2n − 2, δ = (fark/σ)·√(n/2)
//!
//! İki yönlü güç iki kuyruğu da içerir: P(T > t₁₋α/₂) + P(T < −t₁₋α/₂).
//! Oran testleri normal yaklaşımlı z testiyle, ANOVA merkezi olmayan F
//! dağılımıyla hesaplanır (bkz. [`PowerSetup`]).
//!
//! Örneklem büyüklüğü, hedef güce ulaşan en küçük tam sayı n'dir; gerçek güç
//! ayrıca verilir.

use serde::{Deserialize, Serialize};

use crate::distributions::continuous::{fisher_f, students_t};
use crate::distributions::normal;
use crate::distributions::special::{beta_inc, ln_gamma};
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
    OneProportion,
    TwoProportions,
    OneWayAnova,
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
        _ => {
            return Err(StatError::InvalidArgument {
                name: "test: not a t test".into(),
            });
        }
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

/// Merkezi olmayan F dağılımının sağ kuyruğu, P(F' > x). Poisson ağırlıklı
/// tamamlanmamış beta serisi (Johnson, Kotz ve Balakrishnan, *Continuous
/// Univariate Distributions* Cilt 2, Böl. 30); terimler Poisson modundan iki
/// yöne toplanır.
pub fn noncentral_f_sf(x: f64, d1: f64, d2: f64, lambda: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    // P(F' > x) = Σ w_j · I_{1−y}(d2/2, d1/2 + j), y = d1·x/(d1·x + d2),
    // w_j = Poisson(j; λ/2)
    let one_minus_y = d2 / (d1 * x + d2);
    let half = lambda / 2.0;
    let weight = |j: f64| -> f64 {
        if half > 0.0 {
            (-half + j * half.ln() - ln_gamma(j + 1.0)).exp()
        } else if j == 0.0 {
            1.0
        } else {
            0.0
        }
    };
    let term = |j: f64| weight(j) * beta_inc(d2 / 2.0, d1 / 2.0 + j, one_minus_y);
    let mode = half.floor();
    let mut sum = 0.0;
    let mut j = mode;
    while j <= mode + 100_000.0 {
        sum += term(j);
        if weight(j) < 1e-17 {
            break;
        }
        j += 1.0;
    }
    let mut j = mode - 1.0;
    while j >= 0.0 {
        sum += term(j);
        if weight(j) < 1e-17 {
            break;
        }
        j -= 1.0;
    }
    sum.clamp(0.0, 1.0)
}

/// Güç sorusunun sabit girdileri.
///
/// Etki (`effect`) teste göre yorumlanır:
/// - t testleri: ortalama farkı (σ ile ölçeklenir)
/// - tek oran: gerçek oran p (`baseline` = hipotez oranı p₀)
/// - iki oran: birinci grubun oranı p₁ (`baseline` = karşılaştırma oranı p₂)
/// - tek yönlü ANOVA: en büyük ve en küçük grup ortalaması arasındaki fark
///   (`levels` grup; σ ile ölçeklenir)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PowerSetup {
    pub test: PowerTest,
    pub sigma: f64,
    pub baseline: f64,
    pub levels: usize,
    pub alpha: f64,
    pub alternative: Alternative,
}

impl PowerSetup {
    fn is_proportion(&self) -> bool {
        matches!(
            self.test,
            PowerTest::OneProportion | PowerTest::TwoProportions
        )
    }

    fn validate(&self) -> StatResult<()> {
        if !(0.0..1.0).contains(&self.alpha) || self.alpha == 0.0 {
            return Err(StatError::InvalidArgument {
                name: "alpha".into(),
            });
        }
        if self.is_proportion() {
            if !(0.0..1.0).contains(&self.baseline) || self.baseline == 0.0 {
                return Err(StatError::InvalidArgument {
                    name: "baseline proportion".into(),
                });
            }
        } else if self.sigma.is_nan() || self.sigma <= 0.0 {
            return Err(StatError::InvalidArgument {
                name: "sigma".into(),
            });
        }
        if self.test == PowerTest::OneWayAnova && self.levels < 2 {
            return Err(StatError::InvalidArgument {
                name: "levels".into(),
            });
        }
        Ok(())
    }

    /// Güç. `n`: tek örneklemli testlerde gözlem, diğerlerinde grup başına.
    pub fn power(&self, n: f64, effect: f64) -> StatResult<f64> {
        self.validate()?;
        let alt = self.alternative;
        match self.test {
            PowerTest::OneSampleT | PowerTest::PairedT | PowerTest::TwoSampleT => {
                t_power(self.test, n, effect, self.sigma, self.alpha, alt)
            }
            PowerTest::OneProportion | PowerTest::TwoProportions => {
                if !(0.0..=1.0).contains(&effect) {
                    return Err(StatError::InvalidArgument {
                        name: "proportion".into(),
                    });
                }
                if n.is_nan() || n < 1.0 {
                    return Err(StatError::NotEnoughData { needed: 1, got: 0 });
                }
                let p0 = self.baseline;
                // H₀ altında ve gerçek oranda z istatistiğinin payı ve SH'leri
                let (d, se0, se1) = if self.test == PowerTest::OneProportion {
                    (
                        effect - p0,
                        (p0 * (1.0 - p0) / n).sqrt(),
                        (effect * (1.0 - effect) / n).sqrt(),
                    )
                } else {
                    let pbar = (effect + p0) / 2.0;
                    (
                        effect - p0,
                        (2.0 * pbar * (1.0 - pbar) / n).sqrt(),
                        ((effect * (1.0 - effect) + p0 * (1.0 - p0)) / n).sqrt(),
                    )
                };
                // Reddetme: d̂ > z·se0 (üst) ya da d̂ < −z·se0 (alt); d̂ ~ N(d, se1²)
                let upper = |z: f64| -> f64 {
                    if se1 == 0.0 {
                        if d > z * se0 { 1.0 } else { 0.0 }
                    } else {
                        normal::sf((z * se0 - d) / se1)
                    }
                };
                let lower = |z: f64| -> f64 {
                    if se1 == 0.0 {
                        if d < -z * se0 { 1.0 } else { 0.0 }
                    } else {
                        normal::cdf((-z * se0 - d) / se1)
                    }
                };
                Ok(match alt {
                    Alternative::TwoSided => {
                        let z = normal::quantile(1.0 - self.alpha / 2.0)?;
                        upper(z) + lower(z)
                    }
                    Alternative::Greater => upper(normal::quantile(1.0 - self.alpha)?),
                    Alternative::Less => lower(normal::quantile(1.0 - self.alpha)?),
                })
            }
            PowerTest::OneWayAnova => {
                let k = self.levels as f64;
                let (d1, d2) = (k - 1.0, k * (n - 1.0));
                if n.is_nan() || n < 2.0 {
                    return Err(StatError::NotEnoughData {
                        needed: 2,
                        got: n.max(0.0) as usize,
                    });
                }
                // En elverişsiz durum: iki ortalama ±Δ/2'de, diğerleri ortada
                let lambda = n * effect * effect / (2.0 * self.sigma * self.sigma);
                let crit = fisher_f::quantile(1.0 - self.alpha, d1, d2)?;
                Ok(noncentral_f_sf(crit, d1, d2, lambda))
            }
        }
    }

    /// Hedef güce ulaşan en küçük tam sayı n (en çok 10⁷).
    pub fn sample_size(&self, effect: f64, target: f64) -> StatResult<(usize, f64)> {
        if !(target > 0.0 && target < 1.0) {
            return Err(StatError::InvalidArgument {
                name: "power".into(),
            });
        }
        let pw = |n: usize| self.power(n as f64, effect);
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
                    name: "power: unreachable (effect too small or wrong direction)".into(),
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

    /// Verilen n ve hedef güç için saptanabilen etki(ler). Oranlarda iki yönlü
    /// alternatifte ulaşılabilen her iki taraf (p₀'ın altı ve üstü) verilir.
    pub fn detectable(&self, n: usize, target: f64) -> StatResult<Vec<f64>> {
        if !(target > self.alpha && target < 1.0) {
            return Err(StatError::InvalidArgument {
                name: "power".into(),
            });
        }
        match self.test {
            PowerTest::OneSampleT | PowerTest::PairedT | PowerTest::TwoSampleT => {
                Ok(vec![t_detectable_difference(
                    self.test,
                    n,
                    self.sigma,
                    self.alpha,
                    self.alternative,
                    target,
                )?])
            }
            PowerTest::OneWayAnova => {
                let pw = |d: f64| self.power(n as f64, d);
                let (mut lo, mut hi) = (0.0, self.sigma);
                while pw(hi)? < target {
                    lo = hi;
                    hi *= 2.0;
                    if hi > 1e6 * self.sigma {
                        return Err(StatError::InvalidArgument {
                            name: "power: unreachable".into(),
                        });
                    }
                }
                Ok(vec![bisect(lo, hi, |d| Ok(pw(d)? >= target))?])
            }
            PowerTest::OneProportion | PowerTest::TwoProportions => {
                let p0 = self.baseline;
                let pw = |p: f64| self.power(n as f64, p);
                let mut out = Vec::new();
                let eps = 1e-12;
                if self.alternative != Alternative::Greater && pw(eps)? >= target {
                    // p₀'ın altı: güç p azaldıkça artar
                    out.push(bisect(p0, eps, |p| Ok(pw(p)? >= target))?);
                }
                if self.alternative != Alternative::Less && pw(1.0 - eps)? >= target {
                    out.push(bisect(p0, 1.0 - eps, |p| Ok(pw(p)? >= target))?);
                }
                if out.is_empty() {
                    return Err(StatError::InvalidArgument {
                        name: "power: unreachable".into(),
                    });
                }
                Ok(out)
            }
        }
    }

    /// Güç eğrisinin etki ekseni aralığı.
    fn curve_range(&self, rows: &[PowerRow]) -> (f64, f64) {
        if self.is_proportion() {
            let p0 = self.baseline;
            return match self.alternative {
                Alternative::TwoSided => (0.0, 1.0),
                Alternative::Greater => (p0, 1.0),
                Alternative::Less => (0.0, p0),
            };
        }
        let dmax = rows
            .iter()
            .map(|r| r.difference.abs())
            .fold(0.0, f64::max)
            .max(1e-12)
            * 1.5;
        if self.test == PowerTest::OneWayAnova {
            return (0.0, dmax);
        }
        match self.alternative {
            Alternative::TwoSided => (-dmax, dmax),
            Alternative::Greater => (0.0, dmax),
            Alternative::Less => (-dmax, 0.0),
        }
    }
}

/// `ok(lo)` yanlış, `ok(hi)` doğru olacak biçimde sınırı ikiye bölmeyle bulur
/// (lo > hi olabilir).
fn bisect(mut lo: f64, mut hi: f64, ok: impl Fn(f64) -> StatResult<bool>) -> StatResult<f64> {
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if ok(mid)? {
            hi = mid;
        } else {
            lo = mid;
        }
        if (hi - lo).abs() <= 1e-14 * hi.abs().max(1e-300) {
            break;
        }
    }
    Ok(0.5 * (lo + hi))
}

/// Ne çözülecek: verilmeyen büyüklük hesaplanır. `differences` teste göre
/// etki değerleridir (bkz. [`PowerSetup`]).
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
    /// Etki: fark, oran ya da en büyük fark (bkz. [`PowerSetup`]).
    pub difference: f64,
    /// Örneklem büyüklüğü çözülüyorsa hedef güç.
    pub target_power: Option<f64>,
    /// Gerçek (hesaplanan) güç.
    pub power: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerCurve {
    pub sample_size: usize,
    /// (etki, güç)
    pub points: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerResult {
    pub test: PowerTest,
    pub alternative: Alternative,
    pub alpha: f64,
    pub sigma: f64,
    /// Oran testlerinde p₀ ya da p₂.
    #[serde(default)]
    pub baseline: Option<f64>,
    /// ANOVA'da grup sayısı.
    #[serde(default)]
    pub levels: Option<usize>,
    pub rows: Vec<PowerRow>,
    /// Her n için güç eğrisi (etki ekseni).
    pub curves: Vec<PowerCurve>,
}

/// Bir güç/örneklem büyüklüğü sorusunu çözer ve güç eğrilerini hazırlar.
pub fn solve(setup: &PowerSetup, what: &PowerSolve) -> StatResult<PowerResult> {
    setup.validate()?;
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
                        power: setup.power(n as f64, d)?,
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
                    let (n, actual) = setup.sample_size(d, p)?;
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
                    for d in setup.detectable(n, p)? {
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
    }
    if rows.is_empty() {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    let (lo, hi) = setup.curve_range(&rows);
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
                    Ok((d, setup.power(n as f64, d)?))
                })
                .collect::<StatResult<Vec<_>>>()?;
            Ok(PowerCurve {
                sample_size: n,
                points,
            })
        })
        .collect::<StatResult<Vec<_>>>()?;
    let prop = setup.is_proportion();
    Ok(PowerResult {
        test: setup.test,
        alternative: if setup.test == PowerTest::OneWayAnova {
            Alternative::Greater
        } else {
            setup.alternative
        },
        alpha: setup.alpha,
        sigma: setup.sigma,
        baseline: prop.then_some(setup.baseline),
        levels: (setup.test == PowerTest::OneWayAnova).then_some(setup.levels),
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

    fn setup(test: PowerTest, sigma: f64, alternative: Alternative) -> PowerSetup {
        PowerSetup {
            test,
            sigma,
            baseline: 0.5,
            levels: 3,
            alpha: 0.05,
            alternative,
        }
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
        let (n, p) = setup(PowerTest::TwoSampleT, 1.0, a)
            .sample_size(0.5, 0.8)
            .unwrap();
        assert_eq!(n, 64);
        close(p, 0.8014595579222542, 1e-10);
        let (n, p) = setup(PowerTest::OneSampleT, 1.0, a)
            .sample_size(0.4, 0.9)
            .unwrap();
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
            &setup(PowerTest::TwoSampleT, 1.0, Alternative::TwoSided),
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

    /// Referans: SciPy 1.18 `ncf.sf` (λ = 0 için `f.sf`).
    #[test]
    fn noncentral_f_matches_scipy() {
        for (x, d1, d2, l, expected) in [
            (2.5, 3.0, 20.0, 4.0, 0.4080693507638391),
            (1.2, 2.0, 10.0, 0.5, 0.41939735472429046),
            (3.0, 4.0, 45.0, 12.0, 0.666579776698517),
            (0.8, 1.0, 5.0, 0.0, 0.41207480483116055),
            (5.0, 5.0, 100.0, 60.0, 0.9980805725829087),
        ] {
            close(noncentral_f_sf(x, d1, d2, l), expected, 1e-9);
        }
    }

    /// Referans: statsmodels 0.15 `FTestAnovaPower` (f = Δ/(σ·√(2k)),
    /// nobs = k·n) ve aynı güç fonksiyonunun SciPy `ncf`/`brentq` ile çözümü.
    #[test]
    fn anova_power_matches_statsmodels() {
        let s = |k: usize, sigma: f64| PowerSetup {
            levels: k,
            ..setup(PowerTest::OneWayAnova, sigma, Alternative::TwoSided)
        };
        close(
            s(4, 1.5).power(10.0, 2.0).unwrap(),
            0.6526401896679954,
            1e-9,
        );
        let (n, p) = s(3, 1.0).sample_size(1.0, 0.8).unwrap();
        assert_eq!(n, 21);
        close(p, 0.814769692771219, 1e-9);
        let d = s(5, 2.0).detectable(8, 0.9).unwrap();
        close(d[0], 4.200219894200006, 1e-8);
    }

    /// Oran gücü: z testinin reddetme bölgesi H₀ SH'siyle (tek oranda
    /// √(p₀q₀/n), iki oranda birleştirilmiş √(2p̄q̄/n)), test istatistiği
    /// gerçek oranda N(d, SH₁²) (Fleiss, *Statistical Methods for Rates and
    /// Proportions*, 2. bas., 3.2). Referans değerler bu formülün SciPy
    /// `norm` ve `brentq` ile hesabı. 0,30 ile 0,20 için grup başına 294
    /// ders kitabı değeriyle de aynıdır.
    #[test]
    fn proportion_power_matches_reference() {
        let one = |p0: f64, alt| PowerSetup {
            baseline: p0,
            ..setup(PowerTest::OneProportion, 1.0, alt)
        };
        let two = |p2: f64, alpha: f64, alt| PowerSetup {
            baseline: p2,
            alpha,
            ..setup(PowerTest::TwoProportions, 1.0, alt)
        };
        let ts = Alternative::TwoSided;
        close(
            one(0.5, ts).power(50.0, 0.65).unwrap(),
            0.5671690727638015,
            1e-10,
        );
        close(
            one(0.1, Alternative::Less).power(80.0, 0.04).unwrap(),
            0.5872416831202183,
            1e-10,
        );
        close(
            two(0.2, 0.05, ts).power(100.0, 0.3).unwrap(),
            0.3711615200049032,
            1e-10,
        );
        close(
            two(0.05, 0.01, Alternative::Greater)
                .power(150.0, 0.12)
                .unwrap(),
            0.4388763371614913,
            1e-10,
        );
        let (n, p) = two(0.2, 0.05, ts).sample_size(0.3, 0.8).unwrap();
        assert_eq!(n, 294);
        close(p, 0.8011387796046541, 1e-10);
        let (n, p) = one(0.5, ts).sample_size(0.6, 0.9).unwrap();
        assert_eq!(n, 259);
        close(p, 0.9005492839935512, 1e-10);
        // İki yönlüde p₀'ın iki yanı
        let d = one(0.5, ts).detectable(100, 0.8).unwrap();
        assert_eq!(d.len(), 2);
        close(d[0], 0.36156585106199085, 1e-9);
        close(d[1], 0.6384341489380091, 1e-9);
        let d = one(0.5, Alternative::Greater).detectable(100, 0.8).unwrap();
        assert_eq!(d.len(), 1);
        assert!(d[0] > 0.5);
    }
}
