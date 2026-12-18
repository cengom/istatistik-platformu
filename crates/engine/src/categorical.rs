//! Oran testleri ve ki-kare testleri.
//!
//! Tanımlar (`docs/SAYISAL-DOGRULAMA.md` "Tanımlar"):
//! - Tek oran, kesin yöntem: binom testi. İki yönlü p değeri, olasılığı
//!   gözlenenin olasılığından büyük olmayan tüm sonuçların toplamıdır
//!   (göreli tolerans 1e-7). Aralık Clopper-Pearson.
//! - Tek oran, normal yaklaşım: `z = (p̂ − p₀)/√(p₀(1−p₀)/n)`; aralık
//!   `p̂ ± z·√(p̂(1−p̂)/n)` (Wald).
//! - İki oran: `z` testi, varsayılan olarak birleştirilmiş oranla (fark
//!   hipotezi 0 iken); aralık birleştirilmemiş Wald. Ayrıca Fisher kesin testi.
//! - Ki-kare bağımsızlık: Pearson istatistiği, süreklilik (Yates) düzeltmesi
//!   yok; olabilirlik oranı (G) istatistiği de verilir.
//! - Uyum iyiliği: Pearson ki-kare, `df = k − 1`.

use serde::{Deserialize, Serialize};

use crate::distributions::special::{beta_inc, beta_inc_complement, ln_gamma};
use crate::distributions::{chi_squared, fisher_f, normal};
use crate::error::{StatError, StatResult};
use crate::hypothesis::{Alternative, ConfidenceInterval};
use crate::numeric::{NeumaierSum, sum};

/// Kesin testlerde "olasılığı gözlenenden büyük değil" karşılaştırmasının
/// göreli toleransı (SciPy `binomtest` ve R `binom.test` ile aynı).
const RELATIVE_TOLERANCE: f64 = 1.0 + 1e-7;

/// Beklenen frekansı bunun altında kalan hücreler ki-kare yaklaşımını zayıflatır.
pub const LOW_EXPECTED: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProportionMethod {
    /// Binom dağılımına dayalı kesin test.
    #[default]
    Exact,
    /// Normal yaklaşım (z testi).
    Normal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProportionSample {
    pub events: u64,
    pub trials: u64,
    pub proportion: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProportionTestResult {
    pub method: ProportionMethod,
    pub alternative: Alternative,
    pub samples: Vec<ProportionSample>,
    /// Tek oranda p̂, iki oranda p̂₁ − p̂₂.
    pub estimate: f64,
    pub hypothesized: f64,
    /// z istatistiği; kesin testte yok.
    pub statistic: Option<f64>,
    pub p_value: f64,
    pub ci: ConfidenceInterval,
    /// İki oranda, fark hipotezi 0 iken Fisher kesin testinin p değeri.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fisher_p_value: Option<f64>,
    /// İki oranda z testinde birleştirilmiş oran kullanıldı mı.
    #[serde(default)]
    pub pooled: bool,
}

fn check_confidence(c: f64) -> StatResult<()> {
    if c > 0.0 && c < 1.0 {
        Ok(())
    } else {
        Err(StatError::InvalidArgument {
            name: "confidence".into(),
        })
    }
}

fn sample(events: u64, trials: u64) -> StatResult<ProportionSample> {
    if trials == 0 {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    if events > trials {
        return Err(StatError::InvalidArgument {
            name: "events > trials".into(),
        });
    }
    Ok(ProportionSample {
        events,
        trials,
        proportion: events as f64 / trials as f64,
    })
}

// ------------------------------------------------------------ binom

fn binom_ln_pmf(k: u64, n: u64, p: f64) -> f64 {
    let (k, n) = (k as f64, n as f64);
    ln_gamma(n + 1.0) - ln_gamma(k + 1.0) - ln_gamma(n - k + 1.0)
        + k * p.ln()
        + (n - k) * (-p).ln_1p()
}

/// P(X ≤ k), X ~ Binom(n, p).
fn binom_cdf(k: u64, n: u64, p: f64) -> f64 {
    if k >= n {
        return 1.0;
    }
    // P(X ≤ k) = I_{1−p}(n − k, k + 1) = 1 − I_p(k + 1, n − k)
    beta_inc_complement((k + 1) as f64, (n - k) as f64, p, 1.0 - p)
}

/// P(X ≥ k).
fn binom_sf_incl(k: u64, n: u64, p: f64) -> f64 {
    if k == 0 {
        return 1.0;
    }
    if k > n {
        return 0.0;
    }
    beta_inc(k as f64, (n - k + 1) as f64, p)
}

pub(crate) fn exact_binomial_p(k: u64, n: u64, p0: f64, alt: Alternative) -> f64 {
    match alt {
        Alternative::Less => binom_cdf(k, n, p0),
        Alternative::Greater => binom_sf_incl(k, n, p0),
        Alternative::TwoSided => {
            let mode = n as f64 * p0;
            let d = binom_ln_pmf(k, n, p0);
            let limit = d + RELATIVE_TOLERANCE.ln();
            if (k as f64 - mode).abs() < 1e-12 * n as f64 {
                return 1.0;
            }
            let p = if (k as f64) < mode {
                // Üst bölgede (mod'dan n'e azalan) olasılığı ≤ d olan ilk nokta.
                let start = mode.ceil() as u64;
                let ix = (start..=n).find(|&i| binom_ln_pmf(i, n, p0) <= limit);
                binom_cdf(k, n, p0) + ix.map_or(0.0, |i| binom_sf_incl(i, n, p0))
            } else {
                // Alt bölgede (0'dan mod'a artan) olasılığı ≤ d olan son nokta.
                let end = mode.floor() as u64;
                let ix = (0..=end).rev().find(|&i| binom_ln_pmf(i, n, p0) <= limit);
                ix.map_or(0.0, |i| binom_cdf(i, n, p0)) + binom_sf_incl(k, n, p0)
            };
            p.min(1.0)
        }
    }
}

/// Beta(a, b) dağılımının q-ninci yüzdeliği, F dağılımı üzerinden:
/// X = aF / (b + aF), F ~ F(2a, 2b).
fn beta_quantile(q: f64, a: f64, b: f64) -> StatResult<f64> {
    let f = fisher_f::quantile(q, 2.0 * a, 2.0 * b)?;
    Ok(a * f / (b + a * f))
}

pub(crate) fn clopper_pearson(
    k: u64,
    n: u64,
    confidence: f64,
    alt: Alternative,
) -> StatResult<ConfidenceInterval> {
    let alpha = 1.0 - confidence;
    let tail = if alt == Alternative::TwoSided {
        alpha / 2.0
    } else {
        alpha
    };
    let (kf, nf) = (k as f64, n as f64);
    let lower = if k == 0 {
        0.0
    } else {
        beta_quantile(tail, kf, nf - kf + 1.0)?
    };
    let upper = if k == n {
        1.0
    } else {
        beta_quantile(1.0 - tail, kf + 1.0, nf - kf)?
    };
    Ok(match alt {
        Alternative::TwoSided => ConfidenceInterval {
            level: confidence,
            lower: Some(lower),
            upper: Some(upper),
        },
        Alternative::Greater => ConfidenceInterval {
            level: confidence,
            lower: Some(lower),
            upper: None,
        },
        Alternative::Less => ConfidenceInterval {
            level: confidence,
            lower: None,
            upper: Some(upper),
        },
    })
}

fn z_p_value(z: f64, alt: Alternative) -> f64 {
    match alt {
        Alternative::TwoSided => (2.0 * normal::sf(z.abs())).min(1.0),
        Alternative::Greater => normal::sf(z),
        Alternative::Less => normal::cdf(z),
    }
}

fn wald_ci(
    estimate: f64,
    se: f64,
    confidence: f64,
    alt: Alternative,
) -> StatResult<ConfidenceInterval> {
    let alpha = 1.0 - confidence;
    let (lower, upper) = match alt {
        Alternative::TwoSided => {
            let c = normal::quantile(1.0 - alpha / 2.0)?;
            (Some(estimate - c * se), Some(estimate + c * se))
        }
        Alternative::Greater => (Some(estimate - normal::quantile(confidence)? * se), None),
        Alternative::Less => (None, Some(estimate + normal::quantile(confidence)? * se)),
    };
    Ok(ConfidenceInterval {
        level: confidence,
        lower,
        upper,
    })
}

/// Tek oran testi: H₀ p = p₀.
pub fn one_proportion(
    events: u64,
    trials: u64,
    p0: f64,
    method: ProportionMethod,
    alt: Alternative,
    confidence: f64,
) -> StatResult<ProportionTestResult> {
    check_confidence(confidence)?;
    if !(p0 > 0.0 && p0 < 1.0) {
        return Err(StatError::InvalidArgument { name: "p0".into() });
    }
    let s = sample(events, trials)?;
    let p_hat = s.proportion;
    let (statistic, p_value, ci) = match method {
        ProportionMethod::Exact => (
            None,
            exact_binomial_p(events, trials, p0, alt),
            clopper_pearson(events, trials, confidence, alt)?,
        ),
        ProportionMethod::Normal => {
            let n = trials as f64;
            let z = (p_hat - p0) / (p0 * (1.0 - p0) / n).sqrt();
            let se = (p_hat * (1.0 - p_hat) / n).sqrt();
            (
                Some(z),
                z_p_value(z, alt),
                wald_ci(p_hat, se, confidence, alt)?,
            )
        }
    };
    Ok(ProportionTestResult {
        method,
        alternative: alt,
        samples: vec![s],
        estimate: p_hat,
        hypothesized: p0,
        statistic,
        p_value,
        ci,
        fisher_p_value: None,
        pooled: false,
    })
}

/// İki oran testi: H₀ p₁ − p₂ = `diff0`. `pooled` yalnız `diff0 = 0` iken
/// kullanılabilir.
#[allow(clippy::too_many_arguments)]
pub fn two_proportions(
    events1: u64,
    trials1: u64,
    events2: u64,
    trials2: u64,
    diff0: f64,
    pooled: bool,
    alt: Alternative,
    confidence: f64,
) -> StatResult<ProportionTestResult> {
    check_confidence(confidence)?;
    if !diff0.is_finite() || diff0.abs() >= 1.0 {
        return Err(StatError::InvalidArgument {
            name: "diff0".into(),
        });
    }
    if pooled && diff0 != 0.0 {
        return Err(StatError::InvalidArgument {
            name: "pooled with nonzero diff0".into(),
        });
    }
    let s1 = sample(events1, trials1)?;
    let s2 = sample(events2, trials2)?;
    let (n1, n2) = (trials1 as f64, trials2 as f64);
    let (p1, p2) = (s1.proportion, s2.proportion);
    let d = p1 - p2;
    let se_unpooled = (p1 * (1.0 - p1) / n1 + p2 * (1.0 - p2) / n2).sqrt();
    let se_test = if pooled {
        let pp = (events1 + events2) as f64 / (n1 + n2);
        (pp * (1.0 - pp) * (1.0 / n1 + 1.0 / n2)).sqrt()
    } else {
        se_unpooled
    };
    if se_test == 0.0 {
        return Err(StatError::InvalidArgument {
            name: "zero variance (all or no events)".into(),
        });
    }
    let z = (d - diff0) / se_test;
    let fisher = if diff0 == 0.0 {
        Some(fisher_exact(
            [events1, trials1 - events1, events2, trials2 - events2],
            alt,
        ))
    } else {
        None
    };
    Ok(ProportionTestResult {
        method: ProportionMethod::Normal,
        alternative: alt,
        samples: vec![s1, s2],
        estimate: d,
        hypothesized: diff0,
        statistic: Some(z),
        p_value: z_p_value(z, alt),
        ci: wald_ci(d, se_unpooled, confidence, alt)?,
        fisher_p_value: fisher,
        pooled,
    })
}

fn ln_choose(n: u64, k: u64) -> f64 {
    ln_gamma(n as f64 + 1.0) - ln_gamma(k as f64 + 1.0) - ln_gamma((n - k) as f64 + 1.0)
}

/// 2×2 tablo `[a, b, c, d]` (satırlar örneklemler, sütunlar olay/olay değil)
/// için Fisher kesin testi. `Greater`: ilk satırın oranı daha büyük.
fn fisher_exact(t: [u64; 4], alt: Alternative) -> f64 {
    let [a, b, c, d] = t;
    let r1 = a + b;
    let r2 = c + d;
    let c1 = a + c;
    let total = r1 + r2;
    let lo = c1.saturating_sub(r2);
    let hi = r1.min(c1);
    let ln_den = ln_choose(total, r1);
    let ln_pmf = |x: u64| ln_choose(c1, x) + ln_choose(total - c1, r1 - x) - ln_den;
    let mut s = NeumaierSum::new();
    match alt {
        Alternative::Less => (lo..=a).for_each(|x| s.add(ln_pmf(x).exp())),
        Alternative::Greater => (a..=hi).for_each(|x| s.add(ln_pmf(x).exp())),
        Alternative::TwoSided => {
            let limit = ln_pmf(a) + RELATIVE_TOLERANCE.ln();
            (lo..=hi)
                .map(ln_pmf)
                .filter(|&l| l <= limit)
                .for_each(|l| s.add(l.exp()));
        }
    }
    s.value().min(1.0)
}

// ------------------------------------------------------------ ki-kare

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChiSquareStatistic {
    pub statistic: f64,
    pub df: f64,
    pub p_value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContingencyResult {
    pub row_labels: Vec<String>,
    pub column_labels: Vec<String>,
    pub observed: Vec<Vec<f64>>,
    pub expected: Vec<Vec<f64>>,
    /// Hücrelerin Pearson istatistiğine katkısı, (O − E)²/E.
    pub contributions: Vec<Vec<f64>>,
    pub row_totals: Vec<f64>,
    pub column_totals: Vec<f64>,
    pub total: f64,
    pub pearson: ChiSquareStatistic,
    pub likelihood_ratio: ChiSquareStatistic,
    /// Beklenen frekansı 5'in altında kalan hücre sayısı.
    pub low_expected: usize,
    pub min_expected: f64,
}

fn check_counts<'a>(values: impl IntoIterator<Item = &'a f64>) -> StatResult<()> {
    for &v in values {
        if !v.is_finite() || v < 0.0 {
            return Err(StatError::InvalidArgument {
                name: "counts must be non-negative".into(),
            });
        }
    }
    Ok(())
}

/// Ki-kare bağımsızlık testi. `observed[i][j]`: i satırı, j sütunu.
pub fn chi_square_independence(
    observed: Vec<Vec<f64>>,
    row_labels: Vec<String>,
    column_labels: Vec<String>,
) -> StatResult<ContingencyResult> {
    let r = observed.len();
    let c = observed.first().map_or(0, Vec::len);
    if r < 2 || c < 2 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: r.min(c),
        });
    }
    for row in &observed {
        if row.len() != c {
            return Err(StatError::LengthMismatch {
                expected: c,
                got: row.len(),
            });
        }
        check_counts(row)?;
    }
    if row_labels.len() != r || column_labels.len() != c {
        return Err(StatError::InvalidArgument {
            name: "labels".into(),
        });
    }
    let row_totals: Vec<f64> = observed
        .iter()
        .map(|row| sum(row.iter().copied()))
        .collect();
    let column_totals: Vec<f64> = (0..c)
        .map(|j| sum(observed.iter().map(|row| row[j])))
        .collect();
    if row_totals.iter().chain(&column_totals).any(|&t| t <= 0.0) {
        return Err(StatError::InvalidArgument {
            name: "empty row or column".into(),
        });
    }
    let total = sum(row_totals.iter().copied());
    let expected: Vec<Vec<f64>> = row_totals
        .iter()
        .map(|rt| column_totals.iter().map(|ct| rt * ct / total).collect())
        .collect();
    let contributions: Vec<Vec<f64>> = observed
        .iter()
        .zip(&expected)
        .map(|(o, e)| o.iter().zip(e).map(|(o, e)| (o - e).powi(2) / e).collect())
        .collect();
    let chi2 = sum(contributions.iter().flatten().copied());
    let g = 2.0
        * sum(observed
            .iter()
            .zip(&expected)
            .flat_map(|(o, e)| o.iter().zip(e))
            .map(|(&o, &e)| if o > 0.0 { o * (o / e).ln() } else { 0.0 }));
    let df = ((r - 1) * (c - 1)) as f64;
    let flat_e = expected.iter().flatten();
    let low_expected = flat_e.clone().filter(|&&e| e < LOW_EXPECTED).count();
    let min_expected = flat_e.copied().fold(f64::INFINITY, f64::min);
    Ok(ContingencyResult {
        row_labels,
        column_labels,
        observed,
        expected,
        contributions,
        row_totals,
        column_totals,
        total,
        pearson: ChiSquareStatistic {
            statistic: chi2,
            df,
            p_value: chi_squared::sf(chi2, df)?,
        },
        likelihood_ratio: ChiSquareStatistic {
            statistic: g,
            df,
            p_value: chi_squared::sf(g, df)?,
        },
        low_expected,
        min_expected,
    })
}

/// Çapraz tablo: `counts[i][j]`, i satır düzeyi, j sütun düzeyi.
#[derive(Debug, Clone, PartialEq)]
pub struct CrossTable {
    pub counts: Vec<Vec<f64>>,
    pub row_labels: Vec<String>,
    pub column_labels: Vec<String>,
}

/// İki kategorik değişkenin ham gözlemlerinden çapraz tablo kurar; düzeyler
/// ilk görülme sırasıyla dizilir.
pub fn cross_tabulate(rows: &[String], columns: &[String]) -> StatResult<CrossTable> {
    if rows.len() != columns.len() {
        return Err(StatError::LengthMismatch {
            expected: rows.len(),
            got: columns.len(),
        });
    }
    let mut rl: Vec<String> = Vec::new();
    let mut cl: Vec<String> = Vec::new();
    for (a, b) in rows.iter().zip(columns) {
        if !rl.contains(a) {
            rl.push(a.clone());
        }
        if !cl.contains(b) {
            cl.push(b.clone());
        }
    }
    let mut table = vec![vec![0.0; cl.len()]; rl.len()];
    for (a, b) in rows.iter().zip(columns) {
        let i = rl.iter().position(|x| x == a).unwrap_or_default();
        let j = cl.iter().position(|x| x == b).unwrap_or_default();
        table[i][j] += 1.0;
    }
    Ok(CrossTable {
        counts: table,
        row_labels: rl,
        column_labels: cl,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GoodnessOfFitResult {
    pub categories: Vec<String>,
    pub observed: Vec<f64>,
    /// Sıfır hipotezindeki oranlar (toplamı 1'e ölçeklenmiş).
    pub proportions: Vec<f64>,
    pub expected: Vec<f64>,
    pub contributions: Vec<f64>,
    pub total: f64,
    pub test: ChiSquareStatistic,
    pub low_expected: usize,
}

/// Ki-kare uyum iyiliği. `proportions` yoksa tüm kategoriler eşit olasılıklı.
pub fn chi_square_goodness_of_fit(
    observed: Vec<f64>,
    proportions: Option<Vec<f64>>,
    categories: Vec<String>,
) -> StatResult<GoodnessOfFitResult> {
    let k = observed.len();
    if k < 2 {
        return Err(StatError::NotEnoughData { needed: 2, got: k });
    }
    if categories.len() != k {
        return Err(StatError::LengthMismatch {
            expected: k,
            got: categories.len(),
        });
    }
    check_counts(&observed)?;
    let raw = match proportions {
        Some(p) => {
            if p.len() != k {
                return Err(StatError::LengthMismatch {
                    expected: k,
                    got: p.len(),
                });
            }
            if p.iter().any(|&v| !v.is_finite() || v <= 0.0) {
                return Err(StatError::InvalidArgument {
                    name: "proportions must be positive".into(),
                });
            }
            p
        }
        None => vec![1.0; k],
    };
    let ps = sum(raw.iter().copied());
    let proportions: Vec<f64> = raw.iter().map(|p| p / ps).collect();
    let total = sum(observed.iter().copied());
    if total <= 0.0 {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    let expected: Vec<f64> = proportions.iter().map(|p| p * total).collect();
    let contributions: Vec<f64> = observed
        .iter()
        .zip(&expected)
        .map(|(o, e)| (o - e).powi(2) / e)
        .collect();
    let statistic = sum(contributions.iter().copied());
    let df = (k - 1) as f64;
    Ok(GoodnessOfFitResult {
        low_expected: expected.iter().filter(|&&e| e < LOW_EXPECTED).count(),
        categories,
        observed,
        proportions,
        expected,
        contributions,
        total,
        test: ChiSquareStatistic {
            statistic,
            df,
            p_value: chi_squared::sf(statistic, df)?,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::numeric::lre;

    const TS: Alternative = Alternative::TwoSided;
    const LT: Alternative = Alternative::Less;
    const GT: Alternative = Alternative::Greater;

    // Referans: SciPy 1.18.1 `stats.binomtest(7, 50, 0.25, alternative=…)`,
    // `.proportion_ci(0.95, method="exact")`.
    #[test]
    fn exact_one_proportion() {
        let cases = [
            (
                TS,
                0.07398900632569533,
                Some(0.058191700340372084),
                Some(0.2673960024970084),
            ),
            (LT, 0.04525584649016445, None, Some(0.24693520173120923)),
            (GT, 0.9806091278396073, Some(0.0675966990035572), None),
        ];
        for (alt, p, lo, hi) in cases {
            let r = one_proportion(7, 50, 0.25, ProportionMethod::Exact, alt, 0.95).unwrap();
            assert!(lre(r.p_value, p) >= 10.0, "{alt:?} p {}", r.p_value);
            assert_eq!(r.ci.lower.is_some(), lo.is_some());
            assert_eq!(r.ci.upper.is_some(), hi.is_some());
            if let (Some(a), Some(b)) = (r.ci.lower, lo) {
                assert!(lre(a, b) >= 8.0, "{alt:?} lo {a}");
            }
            if let (Some(a), Some(b)) = (r.ci.upper, hi) {
                assert!(lre(a, b) >= 8.0, "{alt:?} hi {a}");
            }
        }
    }

    // Referans: SciPy `binomtest(0, 20, 0.1)`: p = 0.25452997802490435,
    // üst sınır 0.1684334709830853.
    #[test]
    fn exact_zero_events() {
        let r = one_proportion(0, 20, 0.1, ProportionMethod::Exact, TS, 0.95).unwrap();
        assert!(lre(r.p_value, 0.25452997802490435) >= 10.0);
        assert_eq!(r.ci.lower, Some(0.0));
        assert!(lre(r.ci.upper.unwrap(), 0.1684334709830853) >= 8.0);
    }

    // Referans: statsmodels 0.15 `proportions_ztest(37, 100, 0.3,
    // prop_var=0.3)`, `proportion_confint(37, 100, 0.05, "normal")`.
    #[test]
    fn normal_one_proportion() {
        let r = one_proportion(37, 100, 0.3, ProportionMethod::Normal, TS, 0.95).unwrap();
        assert!(lre(r.statistic.unwrap(), 1.5275252316519468) >= 12.0);
        assert!(lre(r.p_value, 0.12663045794761718) >= 10.0);
        assert!(lre(r.ci.lower.unwrap(), 0.27537209443806754) >= 10.0);
        assert!(lre(r.ci.upper.unwrap(), 0.46462790556193245) >= 10.0);
        let r = one_proportion(37, 100, 0.3, ProportionMethod::Normal, LT, 0.95).unwrap();
        assert!(lre(r.p_value, 0.9366847710261914) >= 10.0);
        let r = one_proportion(37, 100, 0.3, ProportionMethod::Normal, GT, 0.95).unwrap();
        assert!(lre(r.p_value, 0.06331522897380859) >= 10.0);
    }

    // Referans: statsmodels `proportions_ztest([45, 30], [200, 210])`
    // (birleştirilmiş), `test_proportions_2indep(…, method="wald")`
    // (birleştirilmemiş), `confint_proportions_2indep(…, method="wald")`;
    // SciPy `fisher_exact([[45, 155], [30, 180]], alternative=…)`.
    #[test]
    fn two_proportions_reference() {
        let cases = [
            (
                TS,
                0.03151807425222708,
                0.03127994952904087,
                0.04047105135353843,
            ),
            (
                LT,
                0.9842409628738864,
                0.9843600252354796,
                0.9887757095115829,
            ),
            (
                GT,
                0.01575903712611354,
                0.015639974764520434,
                0.0214160062859759,
            ),
        ];
        for (alt, pooled_p, unpooled_p, fisher_p) in cases {
            let r = two_proportions(45, 200, 30, 210, 0.0, true, alt, 0.95).unwrap();
            assert!(lre(r.statistic.unwrap(), 2.1504697756219544) >= 12.0);
            assert!(lre(r.p_value, pooled_p) >= 10.0, "{alt:?}");
            assert!(
                lre(r.fisher_p_value.unwrap(), fisher_p) >= 9.0,
                "{alt:?} fisher"
            );
            let r = two_proportions(45, 200, 30, 210, 0.0, false, alt, 0.95).unwrap();
            assert!(lre(r.statistic.unwrap(), 2.153493052425283) >= 12.0);
            assert!(lre(r.p_value, unpooled_p) >= 10.0, "{alt:?}");
        }
        let r = two_proportions(45, 200, 30, 210, 0.0, true, TS, 0.95).unwrap();
        assert!(lre(r.ci.lower.unwrap(), 0.007381974396612631) >= 10.0);
        assert!(lre(r.ci.upper.unwrap(), 0.15690373988910167) >= 10.0);
        assert!(two_proportions(45, 200, 30, 210, 0.05, true, TS, 0.95).is_err());
        assert!(
            two_proportions(45, 200, 30, 210, 0.05, false, TS, 0.95)
                .unwrap()
                .fisher_p_value
                .is_none()
        );
    }

    // Referans: SciPy `chi2_contingency(t, correction=False)` ve
    // `lambda_="log-likelihood"`, t = [[20,30,25],[15,10,30],[5,12,8]].
    #[test]
    fn independence_reference() {
        let t = vec![
            vec![20.0, 30.0, 25.0],
            vec![15.0, 10.0, 30.0],
            vec![5.0, 12.0, 8.0],
        ];
        let names = |p: &str| (1..=3).map(|i| format!("{p}{i}")).collect::<Vec<_>>();
        let r = chi_square_independence(t, names("r"), names("c")).unwrap();
        assert!(lre(r.pearson.statistic, 10.812779812779812) >= 12.0);
        assert_eq!(r.pearson.df, 4.0);
        assert!(lre(r.pearson.p_value, 0.02875067622219278) >= 10.0);
        assert!(lre(r.likelihood_ratio.statistic, 11.226628272727494) >= 12.0);
        assert!(lre(r.likelihood_ratio.p_value, 0.024131693343513515) >= 10.0);
        assert!(lre(r.expected[2][0], 6.451612903225806) >= 13.0);
        assert_eq!(r.low_expected, 0);
        assert_eq!(r.total, 155.0);
    }

    #[test]
    fn cross_tabulation() {
        let a: Vec<String> = ["x", "y", "x", "x"].map(String::from).to_vec();
        let b: Vec<String> = ["p", "q", "q", "p"].map(String::from).to_vec();
        let t = cross_tabulate(&a, &b).unwrap();
        assert_eq!(t.row_labels, ["x", "y"]);
        assert_eq!(t.column_labels, ["p", "q"]);
        assert_eq!(t.counts, vec![vec![2.0, 1.0], vec![0.0, 1.0]]);
    }

    // Referans: SciPy `chisquare([30,22,18,10,20])` → 10.4, p 0.03420269940871678;
    // `chisquare([45,25,22,8], f_exp=[.4,.3,.2,.1]·100)` → 2.0583…, p 0.5603880940389341.
    #[test]
    fn goodness_of_fit_reference() {
        let cats = |k: usize| (1..=k).map(|i| i.to_string()).collect::<Vec<_>>();
        let r =
            chi_square_goodness_of_fit(vec![30.0, 22.0, 18.0, 10.0, 20.0], None, cats(5)).unwrap();
        assert!(lre(r.test.statistic, 10.4) >= 13.0);
        assert!(lre(r.test.p_value, 0.03420269940871678) >= 10.0);
        let r = chi_square_goodness_of_fit(
            vec![45.0, 25.0, 22.0, 8.0],
            Some(vec![40.0, 30.0, 20.0, 10.0]),
            cats(4),
        )
        .unwrap();
        assert!(lre(r.test.statistic, 2.0583333333333336) >= 13.0);
        assert!(lre(r.test.p_value, 0.5603880940389341) >= 10.0);
        assert_eq!(r.proportions[0], 0.4);
    }

    #[test]
    fn invalid_inputs() {
        assert!(one_proportion(5, 4, 0.5, ProportionMethod::Exact, TS, 0.95).is_err());
        assert!(one_proportion(1, 4, 1.0, ProportionMethod::Exact, TS, 0.95).is_err());
        assert!(
            chi_square_independence(
                vec![vec![1.0, 0.0], vec![2.0, 0.0]],
                vec!["a".into(), "b".into()],
                vec!["c".into(), "d".into()]
            )
            .is_err()
        );
        assert!(
            chi_square_goodness_of_fit(vec![-1.0, 2.0], None, vec!["a".into(), "b".into()])
                .is_err()
        );
    }
}

/// Say tablosunun bir satırı. `value` sayısal düzeyde sayının kendisi,
/// metin düzeyde `None`; `label` her durumda yazılı biçimdir.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TallyRow {
    pub label: String,
    pub value: Option<f64>,
    pub count: usize,
    pub percent: f64,
    pub cumulative_count: usize,
    pub cumulative_percent: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TallyTable {
    pub column: crate::data::ColumnId,
    pub rows: Vec<TallyRow>,
    /// Dolu hücre sayısı (yüzdelerin paydası).
    pub n: usize,
    pub n_missing: usize,
}

/// Tek değişkenli say tablosu: her farklı değerin sayısı, yüzdesi ve birikimli
/// değerleri. Düzeyler küçükten büyüğe (metinde Türk alfabesi) sıralanır.
/// Boş hücreler yüzdelere katılmaz, ayrıca bildirilir.
pub fn tally(column: &crate::data::Column) -> StatResult<TallyTable> {
    use crate::data::ColumnData;
    let mut rows: Vec<TallyRow> = Vec::new();
    let mut n_missing = 0;
    let mut push = |label: String, value: Option<f64>| match rows
        .iter_mut()
        .find(|r| r.label == label && r.value == value)
    {
        Some(r) => r.count += 1,
        None => rows.push(TallyRow {
            label,
            value,
            count: 1,
            percent: 0.0,
            cumulative_count: 0,
            cumulative_percent: 0.0,
        }),
    };
    match &column.data {
        ColumnData::Numeric(v) => {
            for x in v {
                match x {
                    Some(x) => push(x.to_string(), Some(*x)),
                    None => n_missing += 1,
                }
            }
        }
        ColumnData::Date(v) => {
            for x in v {
                match x {
                    Some(x) => push(x.to_string(), Some(*x as f64)),
                    None => n_missing += 1,
                }
            }
        }
        ColumnData::Text(v) => {
            for s in v {
                match s.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    Some(s) => push(s.to_string(), None),
                    None => n_missing += 1,
                }
            }
        }
    }
    let n: usize = rows.iter().map(|r| r.count).sum();
    if n == 0 {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    rows.sort_by(|a, b| match (a.value, b.value) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        _ => crate::manipulate::compare_text(&a.label, &b.label),
    });
    let mut cum = 0;
    for r in &mut rows {
        cum += r.count;
        r.percent = 100.0 * r.count as f64 / n as f64;
        r.cumulative_count = cum;
        r.cumulative_percent = 100.0 * cum as f64 / n as f64;
    }
    Ok(TallyTable {
        column: column.id.clone(),
        rows,
        n,
        n_missing,
    })
}

#[cfg(test)]
mod tally_tests {
    use super::*;
    use crate::data::Column;

    #[test]
    fn counts_percents_and_cumulative() {
        // Elle sayılabilir örnek: 3, 1, 3, boş, 2, 3 → 1:1, 2:1, 3:3 (n = 5).
        let c = Column::numeric(
            "x",
            "X",
            vec![Some(3.0), Some(1.0), Some(3.0), None, Some(2.0), Some(3.0)],
        );
        let t = tally(&c).unwrap();
        assert_eq!((t.n, t.n_missing), (5, 1));
        let got: Vec<(&str, usize, usize)> = t
            .rows
            .iter()
            .map(|r| (r.label.as_str(), r.count, r.cumulative_count))
            .collect();
        assert_eq!(got, [("1", 1, 1), ("2", 1, 2), ("3", 3, 5)]);
        assert_eq!(t.rows[2].percent, 60.0);
        assert_eq!(t.rows[2].cumulative_percent, 100.0);
    }

    #[test]
    fn text_levels_in_turkish_order() {
        let c = Column::text(
            "t",
            "Hata",
            ["Çizik", "Ezik", "Çizik", "Boya", "  ", "Ezik", "Çizik"]
                .iter()
                .map(|s| Some(s.to_string()))
                .collect(),
        );
        let t = tally(&c).unwrap();
        let labels: Vec<&str> = t.rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["Boya", "Çizik", "Ezik"]);
        assert_eq!(t.n_missing, 1);
        assert_eq!(t.rows[1].count, 3);
    }
}
