//! Temel hipotez testleri ve normallik testi.
//!
//! Tüm testler aynı sonuç yapısını ([`TestResult`]) döndürür; arayüz tek bir
//! görünümle hepsini gösterebilir. Güven aralığı, seçilen alternatif
//! hipotezle tutarlıdır: iki yönlü testte iki sınır, tek yönlü testte tek
//! sınır verilir (diğer uç `None`, yani sonsuz).
//!
//! Tanımlar (`docs/SAYISAL-DOGRULAMA.md` "Tanımlar"):
//! - İki örneklem t: `equal_variances = true` ise birleştirilmiş varyans,
//!   aksi halde Welch–Satterthwaite serbestlik derecesi.
//! - Tek varyans testi: istatistik `(n − 1)s²/σ₀²`; tahmin ve aralık
//!   standart sapma ölçeğinde.
//! - İki varyans testi: istatistik `s₁²/s₂²`; tahmin ve aralık varyans oranı
//!   ölçeğinde.
//! - Anderson-Darling: tahmin edilmiş ortalama ve std sapma ile; p değeri
//!   D'Agostino ve Stephens (1986) düzeltilmiş A² parçalı formülünden.

use serde::{Deserialize, Serialize};

use crate::descriptive;
use crate::distributions::{chi_squared, fisher_f, normal, students_t};
use crate::error::{StatError, StatResult};
use crate::numeric::NeumaierSum;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Alternative {
    #[default]
    TwoSided,
    /// Gerçek değer hipotez değerinden küçük.
    Less,
    /// Gerçek değer hipotez değerinden büyük.
    Greater,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatisticKind {
    T,
    Z,
    ChiSquared,
    F,
    AndersonDarling,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SampleStats {
    pub n: usize,
    pub mean: f64,
    pub std_dev: f64,
    pub se_mean: f64,
}

impl SampleStats {
    pub fn of(x: &[f64]) -> StatResult<Self> {
        if x.len() < 2 {
            return Err(StatError::NotEnoughData {
                needed: 2,
                got: x.len(),
            });
        }
        let mean = descriptive::mean(x)?;
        let std_dev = descriptive::std_dev(x)?;
        Ok(SampleStats {
            n: x.len(),
            mean,
            std_dev,
            se_mean: std_dev / (x.len() as f64).sqrt(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfidenceInterval {
    pub level: f64,
    pub lower: Option<f64>,
    pub upper: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestResult {
    pub kind: StatisticKind,
    pub alternative: Alternative,
    pub samples: Vec<SampleStats>,
    /// Test edilen büyüklüğün nokta tahmini (ortalama, fark, σ, varyans oranı).
    pub estimate: f64,
    /// Sıfır hipotezindeki değer.
    pub hypothesized: f64,
    pub statistic: f64,
    pub df: Option<f64>,
    pub df2: Option<f64>,
    pub p_value: f64,
    pub ci: Option<ConfidenceInterval>,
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

/// Simetrik (t, z) istatistikler için p değeri; `sf` sağ kuyruk olasılığı.
fn symmetric_p(
    stat: f64,
    alt: Alternative,
    sf: impl Fn(f64) -> StatResult<f64>,
) -> StatResult<f64> {
    Ok(match alt {
        Alternative::TwoSided => (2.0 * sf(stat.abs())?).min(1.0),
        Alternative::Greater => sf(stat)?,
        Alternative::Less => sf(-stat)?,
    })
}

/// `estimate ± crit·se` biçimli aralık; `quantile(p)` sol kuyruk ters fonksiyonu.
fn location_ci(
    estimate: f64,
    se: f64,
    confidence: f64,
    alt: Alternative,
    quantile: impl Fn(f64) -> StatResult<f64>,
) -> StatResult<ConfidenceInterval> {
    let alpha = 1.0 - confidence;
    let (lower, upper) = match alt {
        Alternative::TwoSided => {
            let c = quantile(1.0 - alpha / 2.0)?;
            (Some(estimate - c * se), Some(estimate + c * se))
        }
        Alternative::Greater => (Some(estimate - quantile(confidence)? * se), None),
        Alternative::Less => (None, Some(estimate + quantile(confidence)? * se)),
    };
    Ok(ConfidenceInterval {
        level: confidence,
        lower,
        upper,
    })
}

/// Tek örneklem t testi, H₀: μ = `mu0`.
pub fn one_sample_t(
    x: &[f64],
    mu0: f64,
    alt: Alternative,
    confidence: f64,
) -> StatResult<TestResult> {
    check_confidence(confidence)?;
    let s = SampleStats::of(x)?;
    let df = s.n as f64 - 1.0;
    let t = (s.mean - mu0) / s.se_mean;
    let p = symmetric_p(t, alt, |v| students_t::sf(v, df))?;
    let ci = location_ci(s.mean, s.se_mean, confidence, alt, |q| {
        students_t::quantile(q, df)
    })?;
    Ok(TestResult {
        kind: StatisticKind::T,
        alternative: alt,
        estimate: s.mean,
        samples: vec![s],
        hypothesized: mu0,
        statistic: t,
        df: Some(df),
        df2: None,
        p_value: p,
        ci: Some(ci),
    })
}

/// Tek örneklem Z testi (σ biliniyor), H₀: μ = `mu0`.
pub fn one_sample_z(
    x: &[f64],
    mu0: f64,
    sigma: f64,
    alt: Alternative,
    confidence: f64,
) -> StatResult<TestResult> {
    check_confidence(confidence)?;
    if !(sigma > 0.0 && sigma.is_finite()) {
        return Err(StatError::InvalidArgument {
            name: "sigma".into(),
        });
    }
    let s = SampleStats::of(x)?;
    let se = sigma / (s.n as f64).sqrt();
    let z = (s.mean - mu0) / se;
    let p = symmetric_p(z, alt, |v| Ok(normal::sf(v)))?;
    let ci = location_ci(s.mean, se, confidence, alt, normal::quantile)?;
    Ok(TestResult {
        kind: StatisticKind::Z,
        alternative: alt,
        estimate: s.mean,
        samples: vec![s],
        hypothesized: mu0,
        statistic: z,
        df: None,
        df2: None,
        p_value: p,
        ci: Some(ci),
    })
}

/// İki bağımsız örneklem t testi, H₀: μ₁ − μ₂ = `diff0`.
pub fn two_sample_t(
    x: &[f64],
    y: &[f64],
    diff0: f64,
    equal_variances: bool,
    alt: Alternative,
    confidence: f64,
) -> StatResult<TestResult> {
    check_confidence(confidence)?;
    let a = SampleStats::of(x)?;
    let b = SampleStats::of(y)?;
    let (n1, n2) = (a.n as f64, b.n as f64);
    let (v1, v2) = (a.std_dev * a.std_dev, b.std_dev * b.std_dev);
    let (se, df) = if equal_variances {
        let df = n1 + n2 - 2.0;
        let sp2 = ((n1 - 1.0) * v1 + (n2 - 1.0) * v2) / df;
        ((sp2 * (1.0 / n1 + 1.0 / n2)).sqrt(), df)
    } else {
        let (q1, q2) = (v1 / n1, v2 / n2);
        let df = (q1 + q2).powi(2) / (q1 * q1 / (n1 - 1.0) + q2 * q2 / (n2 - 1.0));
        ((q1 + q2).sqrt(), df)
    };
    let diff = a.mean - b.mean;
    let t = (diff - diff0) / se;
    let p = symmetric_p(t, alt, |v| students_t::sf(v, df))?;
    let ci = location_ci(diff, se, confidence, alt, |q| students_t::quantile(q, df))?;
    Ok(TestResult {
        kind: StatisticKind::T,
        alternative: alt,
        samples: vec![a, b],
        estimate: diff,
        hypothesized: diff0,
        statistic: t,
        df: Some(df),
        df2: None,
        p_value: p,
        ci: Some(ci),
    })
}

/// Eşleştirilmiş t testi, H₀: μ(x − y) = `diff0`. `samples`: x, y ve fark.
pub fn paired_t(
    x: &[f64],
    y: &[f64],
    diff0: f64,
    alt: Alternative,
    confidence: f64,
) -> StatResult<TestResult> {
    if x.len() != y.len() {
        return Err(StatError::LengthMismatch {
            expected: x.len(),
            got: y.len(),
        });
    }
    let d: Vec<f64> = x.iter().zip(y).map(|(a, b)| a - b).collect();
    let mut r = one_sample_t(&d, diff0, alt, confidence)?;
    let ds = r.samples.pop().expect("one sample");
    r.samples = vec![SampleStats::of(x)?, SampleStats::of(y)?, ds];
    Ok(r)
}

/// Tek varyans (ki-kare) testi, H₀: σ = `sigma0`. Tahmin ve aralık σ ölçeğinde.
pub fn one_variance(
    x: &[f64],
    sigma0: f64,
    alt: Alternative,
    confidence: f64,
) -> StatResult<TestResult> {
    check_confidence(confidence)?;
    if !(sigma0 > 0.0 && sigma0.is_finite()) {
        return Err(StatError::InvalidArgument {
            name: "sigma0".into(),
        });
    }
    let s = SampleStats::of(x)?;
    let df = s.n as f64 - 1.0;
    let ss = df * s.std_dev * s.std_dev;
    let stat = ss / (sigma0 * sigma0);
    let p = match alt {
        Alternative::TwoSided => {
            (2.0 * chi_squared::cdf(stat, df)?.min(chi_squared::sf(stat, df)?)).min(1.0)
        }
        Alternative::Greater => chi_squared::sf(stat, df)?,
        Alternative::Less => chi_squared::cdf(stat, df)?,
    };
    let alpha = 1.0 - confidence;
    let bound = |q_upper: f64| -> StatResult<f64> {
        Ok((ss / chi_squared::quantile_upper(q_upper, df)?).sqrt())
    };
    let (lower, upper) = match alt {
        Alternative::TwoSided => (Some(bound(alpha / 2.0)?), Some(bound(1.0 - alpha / 2.0)?)),
        Alternative::Greater => (Some(bound(alpha)?), None),
        Alternative::Less => (None, Some(bound(confidence)?)),
    };
    Ok(TestResult {
        kind: StatisticKind::ChiSquared,
        alternative: alt,
        estimate: s.std_dev,
        samples: vec![s],
        hypothesized: sigma0,
        statistic: stat,
        df: Some(df),
        df2: None,
        p_value: p,
        ci: Some(ConfidenceInterval {
            level: confidence,
            lower,
            upper,
        }),
    })
}

/// İki varyans (F) testi, H₀: σ₁²/σ₂² = 1. Tahmin ve aralık varyans oranı ölçeğinde.
pub fn two_variances(
    x: &[f64],
    y: &[f64],
    alt: Alternative,
    confidence: f64,
) -> StatResult<TestResult> {
    check_confidence(confidence)?;
    let a = SampleStats::of(x)?;
    let b = SampleStats::of(y)?;
    let (d1, d2) = (a.n as f64 - 1.0, b.n as f64 - 1.0);
    if b.std_dev == 0.0 {
        return Err(StatError::InvalidArgument {
            name: "zero variation".into(),
        });
    }
    let f = (a.std_dev * a.std_dev) / (b.std_dev * b.std_dev);
    let p = match alt {
        Alternative::TwoSided => {
            (2.0 * fisher_f::cdf(f, d1, d2)?.min(fisher_f::sf(f, d1, d2)?)).min(1.0)
        }
        Alternative::Greater => fisher_f::sf(f, d1, d2)?,
        Alternative::Less => fisher_f::cdf(f, d1, d2)?,
    };
    let alpha = 1.0 - confidence;
    let q = |p: f64| fisher_f::quantile(p, d1, d2);
    let (lower, upper) = match alt {
        Alternative::TwoSided => (Some(f / q(1.0 - alpha / 2.0)?), Some(f / q(alpha / 2.0)?)),
        Alternative::Greater => (Some(f / q(confidence)?), None),
        Alternative::Less => (None, Some(f / q(alpha)?)),
    };
    Ok(TestResult {
        kind: StatisticKind::F,
        alternative: alt,
        samples: vec![a, b],
        estimate: f,
        hypothesized: 1.0,
        statistic: f,
        df: Some(d1),
        df2: Some(d2),
        p_value: p,
        ci: Some(ConfidenceInterval {
            level: confidence,
            lower,
            upper,
        }),
    })
}

/// Anderson-Darling normallik testi. `statistic` düzeltilmemiş A²'dir; p değeri
/// `A²·(1 + 0.75/n + 2.25/n²)` üzerinden hesaplanır.
pub fn anderson_darling(x: &[f64]) -> StatResult<TestResult> {
    if x.len() < 3 {
        return Err(StatError::NotEnoughData {
            needed: 3,
            got: x.len(),
        });
    }
    let s = SampleStats::of(x)?;
    if s.std_dev <= 0.0 {
        return Err(StatError::InvalidArgument {
            name: "zero variation".into(),
        });
    }
    let mut z: Vec<f64> = x.iter().map(|v| (v - s.mean) / s.std_dev).collect();
    z.sort_by(f64::total_cmp);
    let n = z.len();
    let nf = n as f64;
    let mut acc = NeumaierSum::new();
    for i in 0..n {
        // ln F(z_i) + ln(1 − F(z_{n+1−i})); kuyruklarda doğruluk için cdf/sf ayrı.
        let lo = normal::cdf(z[i]).ln();
        let hi = normal::sf(z[n - 1 - i]).ln();
        acc.add((2.0 * (i as f64) + 1.0) * (lo + hi));
    }
    let a2 = -nf - acc.value() / nf;
    let a = a2 * (1.0 + 0.75 / nf + 2.25 / (nf * nf));
    let p = if a >= 0.6 {
        (1.2937 - 5.709 * a + 0.0186 * a * a).exp()
    } else if a > 0.34 {
        (0.9177 - 4.279 * a - 1.38 * a * a).exp()
    } else if a > 0.2 {
        1.0 - (-8.318 + 42.796 * a - 59.938 * a * a).exp()
    } else {
        1.0 - (-13.436 + 101.14 * a - 223.73 * a * a).exp()
    };
    Ok(TestResult {
        kind: StatisticKind::AndersonDarling,
        alternative: Alternative::TwoSided,
        estimate: s.mean,
        samples: vec![s],
        hypothesized: 0.0,
        statistic: a2,
        df: None,
        df2: None,
        p_value: p.clamp(0.0, 1.0),
        ci: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Referans değerler SciPy 1.18 (scipy.stats.ttest_1samp, ttest_ind,
    // ttest_rel, chi2, f) ve statsmodels (ztest, normal_ad) ile hesaplandı.
    const X: [f64; 12] = [
        24.98, 25.02, 25.01, 24.97, 25.03, 25.00, 24.99, 25.04, 25.01, 24.96, 25.02, 25.00,
    ];
    const Y: [f64; 10] = [
        25.05, 25.03, 25.08, 25.02, 25.06, 25.04, 25.07, 25.01, 25.05, 25.03,
    ];

    fn close(a: f64, b: f64, rel: f64) {
        assert!(((a - b) / b).abs() < rel, "{a} != {b}");
    }

    #[test]
    fn one_sample_t_matches_scipy() {
        let r = one_sample_t(&X, 25.0, Alternative::TwoSided, 0.95).unwrap();
        close(r.statistic, 0.3583359726022927, 1e-9);
        close(r.p_value, 0.7268739804689753, 1e-9);
        let ci = r.ci.unwrap();
        close(ci.lower.unwrap(), 24.987144402680894, 1e-12);
        close(ci.upper.unwrap(), 25.01785559731911, 1e-12);

        let g = one_sample_t(&X, 25.0, Alternative::Greater, 0.95).unwrap();
        close(g.p_value, 0.36343699023448767, 1e-9);
        close(
            g.ci.as_ref().unwrap().lower.unwrap(),
            24.98997066331589,
            1e-12,
        );
        assert!(g.ci.unwrap().upper.is_none());
    }

    #[test]
    fn two_sample_t_matches_scipy() {
        let r = two_sample_t(&X, &Y, 0.0, true, Alternative::TwoSided, 0.95).unwrap();
        close(r.statistic, -4.158411965709884, 1e-9);
        close(r.p_value, 0.00048572769094195933, 1e-8);
        assert_eq!(r.df, Some(20.0));
        let ci = r.ci.unwrap();
        close(ci.lower.unwrap(), -0.06231743794875562, 1e-8);
        close(ci.upper.unwrap(), -0.02068256205124279, 1e-8);

        let w = two_sample_t(&X, &Y, 0.0, false, Alternative::TwoSided, 0.95).unwrap();
        close(w.statistic, -4.191971035694639, 1e-9);
        close(w.p_value, 0.0004587122773087249, 1e-8);
        close(w.df.unwrap(), 19.77251217915314, 1e-10);
        let ci = w.ci.unwrap();
        close(ci.lower.unwrap(), -0.06216602472979059, 1e-8);
        close(ci.upper.unwrap(), -0.020833975270207816, 1e-8);
    }

    #[test]
    fn paired_t_matches_scipy() {
        let r = paired_t(&X[..10], &Y, 0.0, Alternative::Less, 0.95).unwrap();
        close(r.statistic, -4.03716815831249, 1e-9);
        close(r.p_value, 0.0014705468218131163, 1e-8);
        assert_eq!(r.samples.len(), 3);
        let ci = r.ci.unwrap();
        assert!(ci.lower.is_none());
        close(ci.upper.unwrap(), -0.023475458783672232, 1e-8);
    }

    #[test]
    fn z_test_matches_statsmodels() {
        let r = one_sample_z(&X, 25.0, 0.02, Alternative::TwoSided, 0.95).unwrap();
        close(r.statistic, 0.43301270189244084, 1e-9);
        close(r.p_value, 0.6650055421018681, 1e-9);
    }

    #[test]
    fn variance_tests_match_scipy() {
        let r = one_variance(&X, 0.03, Alternative::TwoSided, 0.95).unwrap();
        close(r.statistic, 7.138888888888931, 1e-9);
        close(r.p_value, 0.4245459850438433, 1e-9);
        let ci = r.ci.unwrap();
        close(ci.lower.unwrap(), 0.01712047473519048, 1e-9);
        close(ci.upper.unwrap(), 0.04103426974407814, 1e-9);

        let f = two_variances(&X, &Y, Alternative::TwoSided, 0.95).unwrap();
        close(f.statistic, 1.183968058968139, 1e-9);
        close(f.p_value, 0.812839478532957, 1e-9);
        let ci = f.ci.unwrap();
        close(ci.lower.unwrap(), 0.30264456080129226, 1e-9);
        close(ci.upper.unwrap(), 4.247957423036447, 1e-9);
    }

    #[test]
    fn anderson_darling_matches_statsmodels() {
        let r = anderson_darling(&X).unwrap();
        close(r.statistic, 0.17164471348060673, 1e-9);
        close(r.p_value, 0.9075659714261349, 1e-9);

        let w = [
            2.1, 2.3, 2.2, 2.8, 3.5, 2.0, 2.4, 6.0, 2.2, 2.6, 2.1, 3.9, 2.3, 2.5, 2.2, 4.4, 2.0,
            2.7, 2.1, 5.2,
        ];
        let r = anderson_darling(&w).unwrap();
        close(r.statistic, 2.0825762771910874, 1e-9);
        close(r.p_value, 1.635983712158995e-05, 1e-6);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(one_sample_t(&[1.0], 0.0, Alternative::TwoSided, 0.95).is_err());
        assert!(one_sample_t(&X, 0.0, Alternative::TwoSided, 1.5).is_err());
        assert!(paired_t(&X, &Y, 0.0, Alternative::TwoSided, 0.95).is_err());
    }
}
