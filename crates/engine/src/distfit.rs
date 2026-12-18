//! Dağılım uydurma: normal, lognormal ve iki parametreli Weibull, en çok
//! olabilirlik (EÇO) kestirimiyle; Anderson-Darling uyum iyiliği testiyle.
//!
//! - Normal: ortalama ve örneklem std sapması (n − 1); AD p değeri
//!   [`hypothesis::anderson_darling`] ile.
//! - Lognormal: ln x'in ortalaması ve EÇO std sapması (payda n); AD testi ln x
//!   üzerinde normallik testi olarak.
//! - Weibull: biçim k ve ölçek λ, olabilirlik denkleminin kökü olarak. AD testi
//!   ln x üzerinde en küçük uç değer (Gumbel) dağılımına karşı yapılır (iki
//!   parametre kestirilmiş); p değeri Stephens (1977) kritik değer tablosundan
//!   doğrusal ara değerlemeyle bulunur ve tablonun dışında [0,01; 0,25]
//!   aralığına kırpılır (SciPy `anderson(..., "gumbel_l", method="interpolate")`
//!   ile aynı).

use serde::{Deserialize, Serialize};

use crate::distributions::normal;
use crate::error::{StatError, StatResult};
use crate::hypothesis;
use crate::numeric::{NeumaierSum, sum};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Distribution {
    Normal,
    Lognormal,
    Weibull,
    /// Üstel (konum 0).
    Exponential,
    /// En küçük uç değer (Gumbel, sola çarpık).
    SmallestExtremeValue,
    /// En büyük uç değer (Gumbel, sağa çarpık).
    LargestExtremeValue,
}

/// Uydurulmuş dağılımın parametreleri.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DistParams {
    Normal {
        mean: f64,
        std_dev: f64,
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
    Exponential {
        scale: f64,
    },
    SmallestExtremeValue {
        location: f64,
        scale: f64,
    },
    LargestExtremeValue {
        location: f64,
        scale: f64,
    },
}

/// p değeri tablo sınırına kırpıldıysa hangi yönde.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PBound {
    /// Gerçek p en az bu kadar (p ≥ 0,25).
    AtLeast,
    /// Gerçek p en çok bu kadar (p ≤ 0,01).
    AtMost,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FittedDistribution {
    pub distribution: Distribution,
    pub params: DistParams,
    pub n: usize,
    pub ad_statistic: f64,
    pub p_value: f64,
    pub p_bound: Option<PBound>,
}

impl DistParams {
    pub fn cdf(&self, x: f64) -> f64 {
        match *self {
            DistParams::Normal { mean, std_dev } => normal::cdf((x - mean) / std_dev),
            DistParams::Lognormal { location, scale } => {
                if x <= 0.0 {
                    0.0
                } else {
                    normal::cdf((x.ln() - location) / scale)
                }
            }
            DistParams::Weibull { shape, scale } => {
                if x <= 0.0 {
                    0.0
                } else {
                    -(-(x / scale).powf(shape)).exp_m1()
                }
            }
            DistParams::Exponential { scale } => {
                if x <= 0.0 {
                    0.0
                } else {
                    -(-x / scale).exp_m1()
                }
            }
            DistParams::SmallestExtremeValue { location, scale } => {
                -(-((x - location) / scale).exp()).exp_m1()
            }
            DistParams::LargestExtremeValue { location, scale } => {
                (-(-(x - location) / scale).exp()).exp()
            }
        }
    }

    /// 1 − F(x), kuyrukta doğrulukla.
    pub fn sf(&self, x: f64) -> f64 {
        match *self {
            DistParams::Normal { mean, std_dev } => normal::sf((x - mean) / std_dev),
            DistParams::Lognormal { location, scale } => {
                if x <= 0.0 {
                    1.0
                } else {
                    normal::sf((x.ln() - location) / scale)
                }
            }
            DistParams::Weibull { shape, scale } => {
                if x <= 0.0 {
                    1.0
                } else {
                    (-(x / scale).powf(shape)).exp()
                }
            }
            DistParams::Exponential { scale } => {
                if x <= 0.0 {
                    1.0
                } else {
                    (-x / scale).exp()
                }
            }
            DistParams::SmallestExtremeValue { location, scale } => {
                (-((x - location) / scale).exp()).exp()
            }
            DistParams::LargestExtremeValue { location, scale } => {
                -(-(-(x - location) / scale).exp()).exp_m1()
            }
        }
    }

    pub fn pdf(&self, x: f64) -> f64 {
        match *self {
            DistParams::Normal { mean, std_dev } => normal::pdf((x - mean) / std_dev) / std_dev,
            DistParams::Lognormal { location, scale } => {
                if x <= 0.0 {
                    0.0
                } else {
                    normal::pdf((x.ln() - location) / scale) / (x * scale)
                }
            }
            DistParams::Weibull { shape, scale } => {
                if x <= 0.0 {
                    0.0
                } else {
                    let z = x / scale;
                    shape / scale * z.powf(shape - 1.0) * (-z.powf(shape)).exp()
                }
            }
            DistParams::Exponential { scale } => {
                if x < 0.0 {
                    0.0
                } else {
                    (-x / scale).exp() / scale
                }
            }
            DistParams::SmallestExtremeValue { location, scale } => {
                let z = (x - location) / scale;
                (z - z.exp()).exp() / scale
            }
            DistParams::LargestExtremeValue { location, scale } => {
                let z = (x - location) / scale;
                (-z - (-z).exp()).exp() / scale
            }
        }
    }

    /// Ters dağılım fonksiyonu, 0 < p < 1.
    pub fn quantile(&self, p: f64) -> StatResult<f64> {
        if !(p > 0.0 && p < 1.0) {
            return Err(StatError::InvalidArgument {
                name: "probability".into(),
            });
        }
        Ok(match *self {
            DistParams::Normal { mean, std_dev } => mean + std_dev * normal::quantile(p)?,
            DistParams::Lognormal { location, scale } => {
                (location + scale * normal::quantile(p)?).exp()
            }
            DistParams::Weibull { shape, scale } => scale * (-(-p).ln_1p()).powf(1.0 / shape),
            DistParams::Exponential { scale } => -scale * (-p).ln_1p(),
            DistParams::SmallestExtremeValue { location, scale } => {
                location + scale * (-(-p).ln_1p()).ln()
            }
            DistParams::LargestExtremeValue { location, scale } => {
                location - scale * (-p.ln()).ln()
            }
        })
    }
}

/// Stephens (1977): en küçük uç değer, iki parametre kestirilmiş; değiştirilmiş
/// istatistik A²(1 + 0,2/√n) için üst kuyruk kritik değerleri.
const GUMBEL_CRITICAL: [f64; 5] = [0.474, 0.637, 0.757, 0.877, 1.038];
const GUMBEL_SIGNIFICANCE: [f64; 5] = [0.25, 0.10, 0.05, 0.025, 0.01];

/// Stephens (1974): üstel, ölçek kestirilmiş; A²(1 + 0,6/n) için.
const EXPON_CRITICAL: [f64; 5] = [0.916, 1.062, 1.321, 1.591, 1.959];
const EXPON_SIGNIFICANCE: [f64; 5] = [0.15, 0.10, 0.05, 0.025, 0.01];

/// Tablo ara değerlemesi (SciPy ile aynı: kritik değerler 3 basamağa yuvarlanır).
fn table_p_value(
    a2: f64,
    critical: &[f64; 5],
    sig: &[f64; 5],
    factor: f64,
) -> (f64, Option<PBound>) {
    let crit: Vec<f64> = critical
        .iter()
        .map(|c| (c / factor * 1000.0).round() / 1000.0)
        .collect();
    if a2 <= crit[0] {
        return (sig[0], Some(PBound::AtLeast));
    }
    if a2 >= crit[4] {
        return (sig[4], Some(PBound::AtMost));
    }
    for i in 0..4 {
        if a2 <= crit[i + 1] {
            let t = (a2 - crit[i]) / (crit[i + 1] - crit[i]);
            return (sig[i] + t * (sig[i + 1] - sig[i]), None);
        }
    }
    (sig[4], Some(PBound::AtMost))
}

fn gumbel_p_value(a2: f64, n: usize) -> (f64, Option<PBound>) {
    table_p_value(
        a2,
        &GUMBEL_CRITICAL,
        &GUMBEL_SIGNIFICANCE,
        1.0 + 0.2 / (n as f64).sqrt(),
    )
}

/// A² = −n − (1/n) Σ (2i − 1)[ln F(x₍ᵢ₎) + ln(1 − F(x₍ₙ₊₁₋ᵢ₎))].
fn ad_statistic(sorted: &[f64], d: &DistParams) -> f64 {
    let n = sorted.len();
    let mut acc = NeumaierSum::new();
    for i in 0..n {
        let lc = d.cdf(sorted[i]).ln();
        let ls = d.sf(sorted[n - 1 - i]).ln();
        acc.add((2.0 * i as f64 + 1.0) * (lc + ls));
    }
    -(n as f64) - acc.value() / n as f64
}

/// En büyük uç değer (Gumbel) EÇO: β = x̄ − Σxe^{−x/β}/Σe^{−x/β},
/// μ = −β·ln(ort e^{−x/β}). Taşmayı önlemek için en küçük değerden
/// kaydırılır.
fn largest_ev_mle(x: &[f64]) -> StatResult<(f64, f64)> {
    let n = x.len() as f64;
    let xmin = x.iter().copied().fold(f64::INFINITY, f64::min);
    let y: Vec<f64> = x.iter().map(|v| v - xmin).collect();
    let mean = sum(y.iter().copied()) / n;
    let g = |b: f64| {
        let mut num = NeumaierSum::new();
        let mut den = NeumaierSum::new();
        for &v in &y {
            let w = (-v / b).exp();
            num.add(v * w);
            den.add(w);
        }
        b - mean + num.value() / den.value()
    };
    let sd = (sum(y.iter().map(|v| (v - mean) * (v - mean))) / n).sqrt();
    if sd <= 0.0 {
        return Err(StatError::InvalidArgument {
            name: "extreme value: no variation".into(),
        });
    }
    // g(0+) = −x̄ + min = −x̄ < 0, g(b) → b büyüdükçe pozitif.
    let (mut lo, mut hi) = (sd * 1e-6, sd);
    while g(hi) < 0.0 {
        hi *= 2.0;
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if g(mid) < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo <= 1e-15 * hi {
            break;
        }
    }
    let b = 0.5 * (lo + hi);
    let m = sum(y.iter().map(|v| (-v / b).exp())) / n;
    Ok((xmin - b * m.ln(), b))
}

/// Weibull EÇO: g(k) = Σxᵏ ln x / Σxᵏ − 1/k − ort(ln x) = 0 (k'da artan).
/// Taşmayı önlemek için x en büyük değere bölünür; λ sonra geri ölçeklenir.
fn weibull_mle(x: &[f64]) -> StatResult<(f64, f64)> {
    let xmax = x.iter().copied().fold(f64::MIN, f64::max);
    let lz: Vec<f64> = x.iter().map(|v| (v / xmax).ln()).collect();
    let mean_l = sum(lz.iter().copied()) / lz.len() as f64;
    let g = |k: f64| {
        let mut num = NeumaierSum::new();
        let mut den = NeumaierSum::new();
        for &l in &lz {
            let w = (k * l).exp();
            num.add(w * l);
            den.add(w);
        }
        num.value() / den.value() - 1.0 / k - mean_l
    };
    let (mut lo, mut hi) = (1e-3, 1.0);
    while g(hi) < 0.0 {
        hi *= 2.0;
        if hi > 1e6 {
            return Err(StatError::InvalidArgument {
                name: "weibull: no variation".into(),
            });
        }
    }
    // İkiye bölme: g tekdüze; 200 adım makine duyarlılığına yeter.
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if g(mid) < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo <= 1e-15 * hi {
            break;
        }
    }
    let k = 0.5 * (lo + hi);
    let m = sum(lz.iter().map(|l| (k * l).exp())) / lz.len() as f64;
    Ok((k, xmax * m.powf(1.0 / k)))
}

/// Dağılımı veriye uydurur ve uyum iyiliğini test eder.
pub fn fit(x: &[f64], distribution: Distribution) -> StatResult<FittedDistribution> {
    let n = x.len();
    if n < 3 {
        return Err(StatError::NotEnoughData { needed: 3, got: n });
    }
    if x.iter().any(|v| !v.is_finite()) {
        return Err(StatError::InvalidArgument {
            name: "non-finite value".into(),
        });
    }
    let needs_positive = matches!(
        distribution,
        Distribution::Lognormal | Distribution::Weibull | Distribution::Exponential
    );
    if needs_positive && x.iter().any(|v| *v <= 0.0) {
        return Err(StatError::InvalidArgument {
            name: "values must be positive".into(),
        });
    }
    match distribution {
        Distribution::Normal => {
            let ad = hypothesis::anderson_darling(x)?;
            let s = &ad.samples[0];
            Ok(FittedDistribution {
                distribution,
                params: DistParams::Normal {
                    mean: s.mean,
                    std_dev: s.std_dev,
                },
                n,
                ad_statistic: ad.statistic,
                p_value: ad.p_value,
                p_bound: None,
            })
        }
        Distribution::Lognormal => {
            let lx: Vec<f64> = x.iter().map(|v| v.ln()).collect();
            let ad = hypothesis::anderson_darling(&lx)?;
            let m = sum(lx.iter().copied()) / n as f64;
            let var = sum(lx.iter().map(|l| (l - m) * (l - m))) / n as f64;
            Ok(FittedDistribution {
                distribution,
                params: DistParams::Lognormal {
                    location: m,
                    scale: var.sqrt(),
                },
                n,
                ad_statistic: ad.statistic,
                p_value: ad.p_value,
                p_bound: None,
            })
        }
        Distribution::Weibull => {
            let (shape, scale) = weibull_mle(x)?;
            // ln x ~ Gumbel(min): w = k(ln x − ln λ) = ln (x/λ)ᵏ; F = 1 − exp(−eʷ).
            let mut e: Vec<f64> = x.iter().map(|v| (v / scale).powf(shape)).collect();
            e.sort_by(f64::total_cmp);
            let nf = n as f64;
            let mut acc = NeumaierSum::new();
            for i in 0..n {
                let log_cdf = (-(-e[i]).exp_m1()).ln();
                let log_sf = -e[n - 1 - i];
                acc.add((2.0 * i as f64 + 1.0) * (log_cdf + log_sf));
            }
            let a2 = -nf - acc.value() / nf;
            let (p, bound) = gumbel_p_value(a2, n);
            Ok(FittedDistribution {
                distribution,
                params: DistParams::Weibull { shape, scale },
                n,
                ad_statistic: a2,
                p_value: p,
                p_bound: bound,
            })
        }
        Distribution::Exponential => {
            let params = DistParams::Exponential {
                scale: sum(x.iter().copied()) / n as f64,
            };
            let mut s = x.to_vec();
            s.sort_by(f64::total_cmp);
            let a2 = ad_statistic(&s, &params);
            let (p, bound) = table_p_value(
                a2,
                &EXPON_CRITICAL,
                &EXPON_SIGNIFICANCE,
                1.0 + 0.6 / n as f64,
            );
            Ok(FittedDistribution {
                distribution,
                params,
                n,
                ad_statistic: a2,
                p_value: p,
                p_bound: bound,
            })
        }
        Distribution::SmallestExtremeValue | Distribution::LargestExtremeValue => {
            let largest = distribution == Distribution::LargestExtremeValue;
            let params = if largest {
                let (location, scale) = largest_ev_mle(x)?;
                DistParams::LargestExtremeValue { location, scale }
            } else {
                let neg: Vec<f64> = x.iter().map(|v| -v).collect();
                let (location, scale) = largest_ev_mle(&neg)?;
                DistParams::SmallestExtremeValue {
                    location: -location,
                    scale,
                }
            };
            let mut s = x.to_vec();
            s.sort_by(f64::total_cmp);
            let a2 = ad_statistic(&s, &params);
            let (p, bound) = gumbel_p_value(a2, n);
            Ok(FittedDistribution {
                distribution,
                params,
                n,
                ad_statistic: a2,
                p_value: p,
                p_bound: bound,
            })
        }
    }
}

// ------------------------------------------------------- dağılım tanılama

/// Olasılık grafiği: veri ve olasılık eksenleri doğrusallaştırılmış ölçekte.
/// Yatay `u`: normalde x, lognormal ve Weibull'da ln x. Dikey `v`: normal ve
/// lognormalde Φ⁻¹(p), Weibull'da ln(−ln(1 − p)). Uydurulan dağılım bu
/// ölçekte doğrudur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProbabilityPlotData {
    /// (u, v) noktaları; p = Benard medyan sırası (i − 0,3)/(n + 0,4).
    pub points: Vec<(f64, f64)>,
    /// Uydurulan dağılımın doğrusu: iki uç nokta (u, v).
    pub line: [(f64, f64); 2],
    /// Yatay eksen işaretleri: (özgün birimde değer, u).
    pub x_ticks: Vec<(f64, f64)>,
    /// Dikey eksen işaretleri: (yüzde, v).
    pub p_ticks: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IdentificationRow {
    pub fit: FittedDistribution,
    pub plot: ProbabilityPlotData,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Identification {
    pub n: usize,
    /// Veri pozitif değilse yalnız normal satırı vardır.
    pub rows: Vec<IdentificationRow>,
    /// En yüksek AD p değerli dağılım (eşitlikte listede önce gelen).
    pub best: Distribution,
}

/// Yatay eksen logaritmik mi (lognormal ve Weibull).
fn log_axis(d: Distribution) -> bool {
    matches!(d, Distribution::Lognormal | Distribution::Weibull)
}

fn u_of(d: Distribution, x: f64) -> f64 {
    if log_axis(d) { x.ln() } else { x }
}

fn v_of(d: Distribution, p: f64) -> StatResult<f64> {
    Ok(match d {
        Distribution::Weibull | Distribution::SmallestExtremeValue => (-(-p).ln_1p()).ln(),
        Distribution::Exponential => -(-p).ln_1p(),
        Distribution::LargestExtremeValue => -(-p.ln()).ln(),
        Distribution::Normal | Distribution::Lognormal => normal::quantile(p)?,
    })
}

/// 1, 2, 5 × 10ᵏ dizisinden [lo, hi] içinde kalan değerler (log eksen için).
fn log_ticks(lo: f64, hi: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let mut e = 10f64.powf(lo.log10().floor());
    while e <= hi * 10.0 && out.len() < 40 {
        for m in [1.0, 2.0, 5.0] {
            let v = m * e;
            if v >= lo && v <= hi {
                out.push(v);
            }
        }
        e *= 10.0;
    }
    out
}

/// Doğrusal eksen için yaklaşık beş "yuvarlak" değer.
fn linear_ticks(lo: f64, hi: f64) -> Vec<f64> {
    if hi <= lo {
        return vec![lo];
    }
    let raw = (hi - lo) / 5.0;
    let mag = 10f64.powf(raw.log10().floor());
    let f = raw / mag;
    let step = mag
        * if f < 1.5 {
            1.0
        } else if f < 3.0 {
            2.0
        } else if f < 7.0 {
            5.0
        } else {
            10.0
        };
    let mut out = Vec::new();
    let mut v = (lo / step).ceil() * step;
    while v <= hi + step * 1e-9 {
        out.push(if v.abs() < step * 1e-9 { 0.0 } else { v });
        v += step;
    }
    out
}

fn plot_data(x: &[f64], fit: &FittedDistribution) -> StatResult<ProbabilityPlotData> {
    let d = fit.distribution;
    let mut sorted = x.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len() as f64;
    let points = sorted
        .iter()
        .enumerate()
        .map(|(i, &xi)| Ok((u_of(d, xi), v_of(d, (i as f64 + 0.7) / (n + 0.4))?)))
        .collect::<StatResult<Vec<_>>>()?;
    // Doğru: uydurulan dağılımın %0,5 ve %99,5 yüzdelikleri (veri aralığını kapsayacak biçimde)
    let (p_lo, p_hi) = (0.5 / (n + 1.0), (n + 0.5) / (n + 1.0));
    let line = [
        (u_of(d, fit.params.quantile(p_lo)?), v_of(d, p_lo)?),
        (u_of(d, fit.params.quantile(p_hi)?), v_of(d, p_hi)?),
    ];
    let (xmin, xmax) = (sorted[0], sorted[sorted.len() - 1]);
    let x_ticks = match d {
        _ if !log_axis(d) => linear_ticks(xmin, xmax),
        _ => {
            let t = log_ticks(xmin, xmax);
            if t.len() >= 2 { t } else { vec![xmin, xmax] }
        }
    }
    .into_iter()
    .map(|v| (v, u_of(d, v)))
    .collect();
    let p_ticks = [1.0, 5.0, 10.0, 20.0, 50.0, 80.0, 90.0, 95.0, 99.0]
        .iter()
        .map(|&pct| Ok((pct, v_of(d, pct / 100.0)?)))
        .collect::<StatResult<Vec<_>>>()?;
    Ok(ProbabilityPlotData {
        points,
        line,
        x_ticks,
        p_ticks,
    })
}

/// Veriye normal, lognormal ve Weibull uydurur; her biri için uyum testi ve
/// olasılık grafiği verisi döndürür.
pub fn identify(x: &[f64]) -> StatResult<Identification> {
    let positive = x.iter().all(|v| *v > 0.0);
    let dists: &[Distribution] = if positive {
        &[
            Distribution::Normal,
            Distribution::Lognormal,
            Distribution::Weibull,
            Distribution::Exponential,
            Distribution::SmallestExtremeValue,
            Distribution::LargestExtremeValue,
        ]
    } else {
        &[
            Distribution::Normal,
            Distribution::SmallestExtremeValue,
            Distribution::LargestExtremeValue,
        ]
    };
    let mut rows = Vec::new();
    for &d in dists {
        let f = fit(x, d)?;
        let plot = plot_data(x, &f)?;
        rows.push(IdentificationRow { fit: f, plot });
    }
    let best = rows
        .iter()
        .fold(None::<&IdentificationRow>, |b, r| match b {
            Some(b) if b.fit.p_value >= r.fit.p_value => Some(b),
            _ => Some(r),
        })
        .map(|r| r.fit.distribution)
        .unwrap_or(Distribution::Normal);
    Ok(Identification {
        n: x.len(),
        rows,
        best,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) {
        assert!(((a - b) / b).abs() < rel, "{a} != {b}");
    }

    /// NumPy (tohum 7) ile Weibull(k = 1,8, λ = 2,5)'ten üretilip 3 basamağa
    /// yuvarlanmış 30 değer.
    pub(crate) const X: [f64; 30] = [
        2.474, 3.947, 3.125, 1.171, 1.41, 3.743, 0.136, 3.381, 3.24, 1.936, 1.419, 1.342, 1.267,
        1.863, 2.054, 2.218, 6.383, 3.216, 2.463, 5.77, 1.138, 0.948, 2.427, 0.446, 0.396, 2.088,
        1.93, 4.151, 2.489, 2.086,
    ];

    /// Referans: EÇO denkleminin SciPy `brentq` (xtol 1e-15) ile kökü
    /// (SciPy `weibull_min.fit(floc=0)` ve `gumbel_l.fit(ln x)` ile aynı);
    /// AD ve p SciPy 1.18 `anderson(ln x, "gumbel_l", method="interpolate")`.
    #[test]
    fn weibull_fit_and_anderson_darling() {
        let f = fit(&X, Distribution::Weibull).unwrap();
        let DistParams::Weibull { shape, scale } = f.params else {
            panic!()
        };
        close(shape, 1.6857664777771675, 1e-12);
        close(scale, 2.632593032255887, 1e-12);
        close(f.ad_statistic, 0.29226990797626584, 1e-10);
        assert_eq!((f.p_value, f.p_bound), (0.25, Some(PBound::AtLeast)));

        let y: Vec<f64> = X.iter().map(|v| v + 1.5).collect();
        let f = fit(&y, Distribution::Weibull).unwrap();
        close(f.ad_statistic, 0.5595818700385813, 1e-10);
        close(f.p_value, 0.1526121486975494, 1e-9);
        assert_eq!(f.p_bound, None);
        let y: Vec<f64> = X.iter().map(|v| v + 3.0).collect();
        let f = fit(&y, Distribution::Weibull).unwrap();
        close(f.ad_statistic, 0.8074208631833493, 1e-10);
        close(f.p_value, 0.03331446914151955, 1e-9);
    }

    /// Referans: SciPy `lognorm.fit(floc=0)` (σ = 0,78971…, ölçek e^μ) ve
    /// statsmodels `normal_ad(ln x)`.
    #[test]
    fn lognormal_fit() {
        let f = fit(&X, Distribution::Lognormal).unwrap();
        let DistParams::Lognormal { location, scale } = f.params else {
            panic!()
        };
        close(location, 0.622898754042631, 1e-13);
        close(scale, 0.7897137027531875, 1e-13);
        close(f.ad_statistic, 0.9516967568802741, 1e-10);
        close(f.p_value, 0.013965504124853104, 1e-6);
    }

    #[test]
    fn quantile_inverts_cdf() {
        for p in [
            DistParams::Weibull {
                shape: 1.7,
                scale: 2.6,
            },
            DistParams::Lognormal {
                location: 0.6,
                scale: 0.8,
            },
            DistParams::Normal {
                mean: 1.0,
                std_dev: 2.0,
            },
        ] {
            for q in [0.00135, 0.3, 0.5, 0.99865] {
                close(p.cdf(p.quantile(q).unwrap()), q, 1e-12);
            }
        }
    }

    /// Olasılık grafiği konumları Benard medyan sırası; referans değerler
    /// SciPy `norm.ppf((i − 0,3)/(n + 0,4))` ve ln(−ln(1 − p)) ile.
    #[test]
    fn identification_rows_and_plot_positions() {
        let r = identify(&X).unwrap();
        assert_eq!(r.rows.len(), 6);
        // Weibull'dan üretilmiş veri: Weibull p ≥ 0,25, lognormal p ≈ 0,014.
        assert_eq!(r.best, Distribution::Weibull);
        let w = &r.rows[2].plot;
        // En küçük gözlem 0,136: p₁ = 0,7/30,4
        close(w.points[0].0, 0.136f64.ln(), 1e-15);
        close(w.points[0].1, -3.759492382748432, 1e-12);
        let nrm = &r.rows[0].plot;
        close(nrm.points[29].1, 1.9949105966812484, 1e-12);
        // Doğru, uydurulan dağılımın yüzdeliklerinden geçer.
        let DistParams::Weibull { shape, .. } = r.rows[2].fit.params else {
            panic!()
        };
        let slope = (w.line[1].1 - w.line[0].1) / (w.line[1].0 - w.line[0].0);
        close(slope, shape, 1e-12);
        // Pozitif olmayan veride normal ve uç değer dağılımları
        let r = identify(&[-1.0, 0.5, 2.0, 3.0]).unwrap();
        assert_eq!(r.rows.len(), 3);
    }

    /// Üstel ve uç değer uyumları; referans SciPy 1.18
    /// `anderson(X, d, method="interpolate")` ve `gumbel_r/gumbel_l.fit`.
    #[test]
    fn exponential_and_extreme_value() {
        let e = fit(&X, Distribution::Exponential).unwrap();
        let DistParams::Exponential { scale } = e.params else {
            panic!()
        };
        close(scale, 2.3552333333333335, 1e-15);
        close(e.ad_statistic, 2.242547863741933, 1e-12);
        assert_eq!((e.p_value, e.p_bound), (0.01, Some(PBound::AtMost)));

        let l = fit(&X, Distribution::LargestExtremeValue).unwrap();
        let DistParams::LargestExtremeValue { location, scale } = l.params else {
            panic!()
        };
        // SciPy fit sayısal eniyileme ile (yaklaşık 1e-7 duyarlık).
        close(location, 1.7096121796918529, 1e-6);
        close(scale, 1.1161806286439138, 1e-6);
        close(l.ad_statistic, 0.2038823428452261, 1e-5);
        assert_eq!((l.p_value, l.p_bound), (0.25, Some(PBound::AtLeast)));

        let s = fit(&X, Distribution::SmallestExtremeValue).unwrap();
        let DistParams::SmallestExtremeValue { location, scale } = s.params else {
            panic!()
        };
        close(location, 3.128000426720346, 1e-6);
        close(scale, 1.694287935874298, 1e-6);
        close(s.ad_statistic, 1.7541389774703369, 1e-5);
        // Uç değer dağılımları negatif veriyi kabul eder, üstel etmez.
        assert!(fit(&[-1.0, 0.5, 2.0, 3.0], Distribution::LargestExtremeValue).is_ok());
        assert!(fit(&[-1.0, 0.5, 2.0, 3.0], Distribution::Exponential).is_err());
        for d in [
            DistParams::Exponential { scale: 2.0 },
            DistParams::SmallestExtremeValue {
                location: 1.0,
                scale: 0.5,
            },
            DistParams::LargestExtremeValue {
                location: 1.0,
                scale: 0.5,
            },
        ] {
            for q in [0.001, 0.3, 0.5, 0.9, 0.999] {
                close(d.cdf(d.quantile(q).unwrap()), q, 1e-12);
                close(d.sf(d.quantile(q).unwrap()), 1.0 - q, 1e-11);
            }
        }
    }

    #[test]
    fn rejects_nonpositive() {
        assert!(fit(&[1.0, 0.0, 2.0], Distribution::Weibull).is_err());
        assert!(fit(&[1.0, -1.0, 2.0], Distribution::Lognormal).is_err());
        assert!(fit(&[1.0, -1.0, 2.0], Distribution::Normal).is_ok());
    }
}
