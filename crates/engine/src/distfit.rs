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
        })
    }
}

/// Stephens (1977): en küçük uç değer, iki parametre kestirilmiş; değiştirilmiş
/// istatistik A²(1 + 0,2/√n) için üst kuyruk kritik değerleri.
const GUMBEL_CRITICAL: [f64; 5] = [0.474, 0.637, 0.757, 0.877, 1.038];
const GUMBEL_SIGNIFICANCE: [f64; 5] = [0.25, 0.10, 0.05, 0.025, 0.01];

/// Tablo ara değerlemesi (SciPy ile aynı: kritik değerler 3 basamağa yuvarlanır).
fn gumbel_p_value(a2: f64, n: usize) -> (f64, Option<PBound>) {
    let factor = 1.0 + 0.2 / (n as f64).sqrt();
    let crit: Vec<f64> = GUMBEL_CRITICAL
        .iter()
        .map(|c| (c / factor * 1000.0).round() / 1000.0)
        .collect();
    if a2 <= crit[0] {
        return (GUMBEL_SIGNIFICANCE[0], Some(PBound::AtLeast));
    }
    if a2 >= crit[4] {
        return (GUMBEL_SIGNIFICANCE[4], Some(PBound::AtMost));
    }
    for i in 0..4 {
        if a2 <= crit[i + 1] {
            let t = (a2 - crit[i]) / (crit[i + 1] - crit[i]);
            let p =
                GUMBEL_SIGNIFICANCE[i] + t * (GUMBEL_SIGNIFICANCE[i + 1] - GUMBEL_SIGNIFICANCE[i]);
            return (p, None);
        }
    }
    (GUMBEL_SIGNIFICANCE[4], Some(PBound::AtMost))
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
    if distribution != Distribution::Normal && x.iter().any(|v| *v <= 0.0) {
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

fn u_of(d: Distribution, x: f64) -> f64 {
    match d {
        Distribution::Normal => x,
        _ => x.ln(),
    }
}

fn v_of(d: Distribution, p: f64) -> StatResult<f64> {
    Ok(match d {
        Distribution::Weibull => (-(-p).ln_1p()).ln(),
        _ => normal::quantile(p)?,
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
        Distribution::Normal => linear_ticks(xmin, xmax),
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
        ]
    } else {
        &[Distribution::Normal]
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
        assert_eq!(r.rows.len(), 3);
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
        // Pozitif olmayan veride yalnız normal
        let r = identify(&[-1.0, 0.5, 2.0, 3.0]).unwrap();
        assert_eq!(r.rows.len(), 1);
    }

    #[test]
    fn rejects_nonpositive() {
        assert!(fit(&[1.0, 0.0, 2.0], Distribution::Weibull).is_err());
        assert!(fit(&[1.0, -1.0, 2.0], Distribution::Lognormal).is_err());
        assert!(fit(&[1.0, -1.0, 2.0], Distribution::Normal).is_ok());
    }
}
