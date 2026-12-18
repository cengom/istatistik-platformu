//! Olasılık dağılımı hesaplayıcı: yoğunluk (ya da olasılık kütlesi),
//! birikimli olasılık P(X ≤ x) ve ters birikimli (yüzdelik).
//!
//! Kesikli dağılımlarda ters birikimli, F(x) ≥ p olan en küçük tamsayıdır;
//! o noktadaki F(x) de verilir.

use serde::{Deserialize, Serialize};

use crate::distfit::DistParams;
use crate::distributions::special::{beta_inc_complement, gamma_q, ln_gamma};
use crate::distributions::{chi_squared, fisher_f, students_t};
use crate::error::{StatError, StatResult};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CalcDistribution {
    Normal {
        mean: f64,
        std_dev: f64,
    },
    StudentT {
        df: f64,
    },
    ChiSquare {
        df: f64,
    },
    F {
        df1: f64,
        df2: f64,
    },
    Exponential {
        scale: f64,
    },
    /// ln X ~ N(location, scale²).
    Lognormal {
        location: f64,
        scale: f64,
    },
    Weibull {
        shape: f64,
        scale: f64,
    },
    Uniform {
        lower: f64,
        upper: f64,
    },
    Binomial {
        trials: u64,
        p: f64,
    },
    Poisson {
        mean: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalcMode {
    /// Yoğunluk (sürekli) ya da P(X = x) (kesikli).
    Density,
    /// P(X ≤ x).
    Cumulative,
    /// P(X ≤ x) = p olan x.
    Inverse,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalcRow {
    pub input: f64,
    pub output: f64,
    /// Kesikli ters birikimlide bulunan x'teki F(x).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cumulative_at: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalcResult {
    pub distribution: CalcDistribution,
    pub mode: CalcMode,
    pub discrete: bool,
    pub rows: Vec<CalcRow>,
}

fn bad(name: &str) -> StatError {
    StatError::InvalidArgument { name: name.into() }
}

impl CalcDistribution {
    fn check(&self) -> StatResult<()> {
        let pos = |v: f64| v > 0.0 && v.is_finite();
        let ok = match *self {
            Self::Normal { mean, std_dev } => mean.is_finite() && pos(std_dev),
            Self::StudentT { df } | Self::ChiSquare { df } => pos(df),
            Self::F { df1, df2 } => pos(df1) && pos(df2),
            Self::Exponential { scale } => pos(scale),
            Self::Lognormal { location, scale } => location.is_finite() && pos(scale),
            Self::Weibull { shape, scale } => pos(shape) && pos(scale),
            Self::Uniform { lower, upper } => {
                lower.is_finite() && upper.is_finite() && lower < upper
            }
            Self::Binomial { trials, p } => trials > 0 && (0.0..=1.0).contains(&p),
            Self::Poisson { mean } => pos(mean),
        };
        if ok {
            Ok(())
        } else {
            Err(bad("distribution parameters"))
        }
    }

    fn discrete(&self) -> bool {
        matches!(self, Self::Binomial { .. } | Self::Poisson { .. })
    }

    fn params(&self) -> Option<DistParams> {
        Some(match *self {
            Self::Normal { mean, std_dev } => DistParams::Normal { mean, std_dev },
            Self::Exponential { scale } => DistParams::Exponential { scale },
            Self::Lognormal { location, scale } => DistParams::Lognormal { location, scale },
            Self::Weibull { shape, scale } => DistParams::Weibull { shape, scale },
            _ => return None,
        })
    }

    /// Yoğunluk ya da olasılık kütlesi.
    pub fn density(&self, x: f64) -> f64 {
        if let Some(d) = self.params() {
            return d.pdf(x);
        }
        match *self {
            Self::StudentT { df } => students_t::pdf(x, df),
            Self::ChiSquare { df } => chi_squared::pdf(x, df),
            Self::F { df1, df2 } => fisher_f::pdf(x, df1, df2),
            Self::Uniform { lower, upper } => {
                if (lower..=upper).contains(&x) {
                    1.0 / (upper - lower)
                } else {
                    0.0
                }
            }
            Self::Binomial { trials, p } => match whole(x) {
                Some(k) if k <= trials => binom_pmf(k, trials, p),
                _ => 0.0,
            },
            Self::Poisson { mean } => match whole(x) {
                Some(k) => (k as f64 * mean.ln() - mean - ln_gamma(k as f64 + 1.0)).exp(),
                None => 0.0,
            },
            _ => unreachable!("handled by params()"),
        }
    }

    /// P(X ≤ x).
    pub fn cumulative(&self, x: f64) -> StatResult<f64> {
        if let Some(d) = self.params() {
            return Ok(d.cdf(x));
        }
        Ok(match *self {
            Self::StudentT { df } => students_t::cdf(x, df)?,
            Self::ChiSquare { df } => chi_squared::cdf(x.max(0.0), df)?,
            Self::F { df1, df2 } => fisher_f::cdf(x.max(0.0), df1, df2)?,
            Self::Uniform { lower, upper } => ((x - lower) / (upper - lower)).clamp(0.0, 1.0),
            Self::Binomial { trials, p } => {
                if x < 0.0 {
                    0.0
                } else {
                    binom_cdf(x.floor() as u64, trials, p)
                }
            }
            Self::Poisson { mean } => {
                if x < 0.0 {
                    0.0
                } else {
                    gamma_q(x.floor() + 1.0, mean)
                }
            }
            _ => unreachable!("handled by params()"),
        })
    }

    /// P(X ≤ x) = p olan x (kesiklide F(x) ≥ p olan en küçük tamsayı).
    pub fn inverse(&self, p: f64) -> StatResult<f64> {
        if !(0.0..=1.0).contains(&p) || (!self.discrete() && (p == 0.0 || p == 1.0)) {
            return Err(bad("probability"));
        }
        if let Some(d) = self.params() {
            return d.quantile(p);
        }
        match *self {
            Self::StudentT { df } => students_t::quantile(p, df),
            Self::ChiSquare { df } => chi_squared::quantile(p, df),
            Self::F { df1, df2 } => fisher_f::quantile(p, df1, df2),
            Self::Uniform { lower, upper } => Ok(lower + p * (upper - lower)),
            Self::Binomial { trials, .. } => {
                // F(k) ≥ p olan en küçük k: [0, n] üzerinde ikiye bölme.
                let (mut lo, mut hi) = (0u64, trials);
                while lo < hi {
                    let mid = lo + (hi - lo) / 2;
                    if self.cumulative(mid as f64)? >= p {
                        hi = mid;
                    } else {
                        lo = mid + 1;
                    }
                }
                Ok(lo as f64)
            }
            Self::Poisson { mean } => {
                let mut hi = (mean + 10.0 * mean.sqrt() + 10.0).ceil() as u64;
                while self.cumulative(hi as f64)? < p {
                    hi *= 2;
                }
                let mut lo = 0u64;
                while lo < hi {
                    let mid = lo + (hi - lo) / 2;
                    if self.cumulative(mid as f64)? >= p {
                        hi = mid;
                    } else {
                        lo = mid + 1;
                    }
                }
                Ok(lo as f64)
            }
            _ => unreachable!("handled by params()"),
        }
    }
}

/// x negatif olmayan bir tamsayıysa değeri.
fn whole(x: f64) -> Option<u64> {
    (x >= 0.0 && x.fract() == 0.0 && x < 9.0e15).then_some(x as u64)
}

fn binom_pmf(k: u64, n: u64, p: f64) -> f64 {
    if p == 0.0 {
        return if k == 0 { 1.0 } else { 0.0 };
    }
    if p == 1.0 {
        return if k == n { 1.0 } else { 0.0 };
    }
    let (kf, nf) = (k as f64, n as f64);
    (ln_gamma(nf + 1.0) - ln_gamma(kf + 1.0) - ln_gamma(nf - kf + 1.0)
        + kf * p.ln()
        + (nf - kf) * (-p).ln_1p())
    .exp()
}

fn binom_cdf(k: u64, n: u64, p: f64) -> f64 {
    if k >= n {
        return 1.0;
    }
    if p == 0.0 {
        return 1.0;
    }
    if p == 1.0 {
        return 0.0;
    }
    // P(X ≤ k) = 1 − I_p(k + 1, n − k)
    beta_inc_complement((k + 1) as f64, (n - k) as f64, p, 1.0 - p)
}

/// Her giriş değeri için seçilen hesabı yapar.
pub fn calculate(dist: CalcDistribution, mode: CalcMode, values: &[f64]) -> StatResult<CalcResult> {
    dist.check()?;
    if values.is_empty() {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    if values.iter().any(|v| !v.is_finite()) {
        return Err(bad("non-finite value"));
    }
    let discrete = dist.discrete();
    let rows = values
        .iter()
        .map(|&x| {
            Ok(match mode {
                CalcMode::Density => CalcRow {
                    input: x,
                    output: dist.density(x),
                    cumulative_at: None,
                },
                CalcMode::Cumulative => CalcRow {
                    input: x,
                    output: dist.cumulative(x)?,
                    cumulative_at: None,
                },
                CalcMode::Inverse => {
                    let q = dist.inverse(x)?;
                    CalcRow {
                        input: x,
                        output: q,
                        cumulative_at: if discrete {
                            Some(dist.cumulative(q)?)
                        } else {
                            None
                        },
                    }
                }
            })
        })
        .collect::<StatResult<Vec<_>>>()?;
    Ok(CalcResult {
        distribution: dist,
        mode,
        discrete,
        rows,
    })
}

// ---------------------------------------------------- dağılım grafiği

/// Taranacak bölge. Kesikli dağılımda sağ kuyruk P(X ≥ x), sürekli
/// dağılımda P(X > x).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Shade {
    Left { x: f64 },
    Right { x: f64 },
    Between { lower: f64, upper: f64 },
    Outside { lower: f64, upper: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DistPlot {
    pub distribution: CalcDistribution,
    pub discrete: bool,
    /// (x, yoğunluk ya da P(X = x)).
    pub points: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shade: Option<Shade>,
    /// Taranan bölgenin olasılığı.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub probability: Option<f64>,
}

/// Dağılımın yoğunluk (kesiklide kütle) eğrisi, %0,05 ve %99,95
/// yüzdelikleri arasında; isteğe bağlı taralı bölge olasılığı.
pub fn distribution_plot(dist: CalcDistribution, shade: Option<Shade>) -> StatResult<DistPlot> {
    dist.check()?;
    let discrete = dist.discrete();
    let (lo, hi) = match dist {
        CalcDistribution::Uniform { lower, upper } => {
            let d = (upper - lower) * 0.1;
            (lower - d, upper + d)
        }
        _ => (dist.inverse(0.0005)?, dist.inverse(0.9995)?),
    };
    let points = if discrete {
        let (a, b) = (lo.max(0.0) as u64, hi as u64);
        (a..=b)
            .map(|k| [k as f64, dist.density(k as f64)])
            .collect()
    } else {
        let m = 240;
        (0..=m)
            .map(|i| {
                let x = lo + (hi - lo) * i as f64 / m as f64;
                [x, dist.density(x)]
            })
            .collect()
    };
    // Kesiklide "x'ten küçük" = F(x − 1); süreklide F(x).
    let below = |x: f64| -> StatResult<f64> {
        if discrete {
            dist.cumulative(x.ceil() - 1.0)
        } else {
            dist.cumulative(x)
        }
    };
    let probability = match shade {
        None => None,
        Some(Shade::Left { x }) => Some(dist.cumulative(x)?),
        Some(Shade::Right { x }) => Some(1.0 - below(x)?),
        Some(Shade::Between { lower, upper }) | Some(Shade::Outside { lower, upper })
            if lower > upper =>
        {
            return Err(bad("lower bound above upper bound"));
        }
        Some(Shade::Between { lower, upper }) => Some(dist.cumulative(upper)? - below(lower)?),
        Some(Shade::Outside { lower, upper }) => {
            Some(dist.cumulative(lower)? + 1.0 - below(upper)?)
        }
    };
    Ok(DistPlot {
        distribution: dist,
        discrete,
        points,
        shade,
        probability: probability.map(|p| p.clamp(0.0, 1.0)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) {
        assert!(((a - b) / b).abs() < rel, "{a} != {b}");
    }

    fn one(d: CalcDistribution, mode: CalcMode, x: f64) -> CalcRow {
        calculate(d, mode, &[x]).unwrap().rows.remove(0)
    }

    /// Referans: SciPy 1.18 `stats.<dağılım>.pdf / cdf / ppf` (ve kesiklide
    /// `pmf`, ppf noktasındaki `cdf`).
    #[test]
    fn calculator_matches_scipy() {
        use CalcMode::*;
        let cases: [(CalcDistribution, f64, [f64; 3], f64); 4] = [
            (
                CalcDistribution::StudentT { df: 7.0 },
                1.5,
                [0.12626306128596107, 0.911350756505015, 2.364624251592784],
                0.975,
            ),
            (
                CalcDistribution::ChiSquare { df: 4.0 },
                3.2,
                [0.1615172143957243, 0.47506905321389586, 9.487729036781154],
                0.95,
            ),
            (
                CalcDistribution::F {
                    df1: 3.0,
                    df2: 12.0,
                },
                2.1,
                [0.13455581115978393, 0.8463157302291369, 3.490294819497605],
                0.95,
            ),
            (
                CalcDistribution::Weibull {
                    shape: 2.5,
                    scale: 1.7,
                },
                1.3,
                [0.5897217415825098, 0.4003271237461532, 2.373204684129485],
                0.9,
            ),
        ];
        for (d, x, [pdf, cdf, q], p) in cases {
            close(one(d, Density, x).output, pdf, 1e-9);
            close(one(d, Cumulative, x).output, cdf, 1e-9);
            close(one(d, Inverse, p).output, q, 1e-8);
        }
        let n = CalcDistribution::Normal {
            mean: 10.0,
            std_dev: 2.0,
        };
        close(one(n, Inverse, 0.95).output, 13.289707253902945, 1e-10);
        let u = CalcDistribution::Uniform {
            lower: 1.0,
            upper: 5.0,
        };
        assert_eq!(one(u, Cumulative, 2.5).output, 0.375);
        assert_eq!(one(u, Density, 6.0).output, 0.0);

        let b = CalcDistribution::Binomial {
            trials: 20,
            p: 0.15,
        };
        close(one(b, Density, 3.0).output, 0.24282889614926756, 1e-10);
        assert_eq!(one(b, Density, 3.5).output, 0.0);
        close(one(b, Cumulative, 3.0).output, 0.6477251741567033, 1e-10);
        close(one(b, Cumulative, 3.7).output, 0.6477251741567033, 1e-10);
        let r = one(b, Inverse, 0.9);
        assert_eq!(r.output, 5.0);
        close(r.cumulative_at.unwrap(), 0.932692025814226, 1e-10);

        let po = CalcDistribution::Poisson { mean: 2.7 };
        close(one(po, Density, 4.0).output, 0.14881568706635562, 1e-10);
        close(one(po, Cumulative, 4.0).output, 0.8629078626825668, 1e-10);
        let r = one(po, Inverse, 0.99);
        assert_eq!(r.output, 7.0);
        close(r.cumulative_at.unwrap(), 0.9933788274104141, 1e-10);
    }

    #[test]
    fn calculator_rejects_bad_input() {
        let t = CalcDistribution::StudentT { df: 0.0 };
        assert!(calculate(t, CalcMode::Cumulative, &[1.0]).is_err());
        let n = CalcDistribution::Normal {
            mean: 0.0,
            std_dev: 1.0,
        };
        assert!(calculate(n, CalcMode::Inverse, &[1.0]).is_err());
        assert!(calculate(n, CalcMode::Cumulative, &[]).is_err());
    }

    /// Referans: SciPy 1.18 `norm.cdf`, `binom.cdf` / `binom.sf`.
    #[test]
    fn distribution_plot_shading() {
        let n = CalcDistribution::Normal {
            mean: 0.0,
            std_dev: 1.0,
        };
        let r = distribution_plot(
            n,
            Some(Shade::Outside {
                lower: -1.96,
                upper: 1.96,
            }),
        )
        .unwrap();
        assert!((r.probability.unwrap() - 0.04999579029644087).abs() < 1e-12);
        assert_eq!(r.points.len(), 241);
        assert!((r.points[0][0] - -3.2905267314918945).abs() < 1e-8);
        let r = distribution_plot(
            n,
            Some(Shade::Between {
                lower: -1.0,
                upper: 1.0,
            }),
        )
        .unwrap();
        assert!((r.probability.unwrap() - 0.6826894921370859).abs() < 1e-12);
        // Binom(20; 0,15): P(X ≥ 5) = 1 − F(4), P(2 ≤ X ≤ 4) = F(4) − F(1).
        let b = CalcDistribution::Binomial {
            trials: 20,
            p: 0.15,
        };
        let r = distribution_plot(b, Some(Shade::Right { x: 5.0 })).unwrap();
        assert!((r.probability.unwrap() - 0.1701531537313461).abs() < 1e-12);
        assert!(r.discrete && r.points[0][0] == 0.0);
        let r = distribution_plot(
            b,
            Some(Shade::Between {
                lower: 2.0,
                upper: 4.0,
            }),
        )
        .unwrap();
        assert!((r.probability.unwrap() - 0.6542889701799713).abs() < 1e-12);
        assert!(
            distribution_plot(
                n,
                Some(Shade::Between {
                    lower: 1.0,
                    upper: -1.0
                })
            )
            .is_err()
        );
    }
}
