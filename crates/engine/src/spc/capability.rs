//! Normal dağılım varsayımıyla süreç yeterliliği.
//!
//! İki ayrı σ kullanılır:
//! - **Süreç içi (within)** σ: kısa dönem değişkenlik; Cp, Cpk buradan.
//!   Alt grup büyüklüğü 1 ise MR̄/d2(2), aksi halde seçilen yöntem
//!   (varsayılan: birleştirilmiş std sapma / c4).
//! - **Genel (overall)** σ: tüm verinin örneklem std sapması (payda n − 1);
//!   Pp, Ppk buradan.
//!
//! %95 güven aralıkları (Montgomery, *Introduction to Statistical Quality
//! Control*, 8.3.5):
//! - Cp, Pp: `Ĉ·√(χ²_{α/2,ν}/ν)` … `Ĉ·√(χ²_{1−α/2,ν}/ν)` (ki-kare sol kuyruk).
//! - Cpk, Ppk: Bissell yaklaşımı `Ĉ ± z_{1−α/2}·√(1/(9n) + Ĉ²/(2ν))`.
//!
//! ν: genel σ için `n − 1`; süreç içi σ için birleştirilmiş std sapmada
//! `Σ(nᵢ − 1)`, diğer yöntemlerde (MR̄, R̄, S̄) yaklaşık olarak `n − 1`.
//!
//! Normal olmayan veri (Box-Cox, Johnson, dağılım uydurma) sonraki adımlarda
//! eklenecek.

use serde::{Deserialize, Serialize};

use super::charts::{SigmaMethod, within_sigma};
use super::constants::d2;
use crate::descriptive;
use crate::distfit;
use crate::distributions::{chi_squared, normal};
use crate::error::{StatError, StatResult};
use crate::numeric::sum;
use crate::transform::{self, BoxCoxEstimate};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpecLimits {
    pub lsl: Option<f64>,
    pub usl: Option<f64>,
    pub target: Option<f64>,
}

/// Yeterlilik grafiği için süreç yayılımı: ortalama ± 3σ aralıkları.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CapabilitySpread {
    pub mean: f64,
    /// σ_içi ile [ortalama − 3σ, ortalama + 3σ].
    pub within: [f64; 2],
    /// σ_genel ile [ortalama − 3σ, ortalama + 3σ].
    pub overall: [f64; 2],
}

/// Yeterlilik sonucundan ±3σ yayılım aralıkları.
pub fn capability_spread(r: &CapabilityResult) -> CapabilitySpread {
    let span = |s: f64| [r.mean - 3.0 * s, r.mean + 3.0 * s];
    CapabilitySpread {
        mean: r.mean,
        within: span(r.sigma_within),
        overall: span(r.sigma_overall),
    }
}

/// Beklenen ve gözlenen spesifikasyon dışı oranlar, milyonda parça (ppm).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ppm {
    pub below_lsl: Option<f64>,
    pub above_usl: Option<f64>,
    pub total: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapabilityResult {
    pub n: usize,
    pub subgroup_count: usize,
    pub mean: f64,
    pub sigma_within: f64,
    pub sigma_within_method: SigmaMethod,
    pub sigma_overall: f64,
    /// Gruplar arası/içi yönteminde σ bileşenleri (σ_within toplamdır).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub between_within: Option<super::charts::BetweenWithinSigma>,
    pub spec: SpecLimits,

    pub cp: Option<f64>,
    pub cpl: Option<f64>,
    pub cpu: Option<f64>,
    pub cpk: f64,

    pub pp: Option<f64>,
    pub ppl: Option<f64>,
    pub ppu: Option<f64>,
    pub ppk: f64,
    /// Taguchi Cpm (hedef verildiyse).
    pub cpm: Option<f64>,

    pub ppm_observed: Ppm,
    pub ppm_expected_within: Ppm,
    pub ppm_expected_overall: Ppm,

    /// İndekslerin güven aralıkları (düzey: [`CAPABILITY_CONFIDENCE`]).
    #[serde(default)]
    pub intervals: Option<CapabilityIntervals>,
    /// Verinin histogramı ve genel σ ile normal eğri.
    #[serde(default)]
    pub histogram: Option<descriptive::Histogram>,
    /// Veri dönüştürüldüyse (Box-Cox): tüm değerler ve sınırlar dönüştürülmüş
    /// ölçektedir; özgün sınırlar burada.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform: Option<TransformInfo>,
}

/// Yeterlilikten önce uygulanacak dönüşüm.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CapabilityTransform {
    #[default]
    None,
    /// Box-Cox; `lambda` verilmezse veriden tahmin edilir.
    BoxCox {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lambda: Option<f64>,
    },
    /// Johnson dönüşümü (aile ve parametreler veriden seçilir).
    Johnson,
}

impl CapabilityTransform {
    pub fn is_none(&self) -> bool {
        matches!(self, CapabilityTransform::None)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransformInfo {
    /// Box-Cox λ (Johnson'da 1, kullanılmaz).
    pub lambda: f64,
    /// Johnson dönüşümüyse seçilen aile ve parametreler.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub johnson: Option<crate::johnson::JohnsonFit>,
    /// λ veriden tahmin edildiyse ayrıntılar.
    pub estimate: Option<BoxCoxEstimate>,
    pub original_spec: SpecLimits,
    /// Anderson-Darling normallik p değeri: dönüşümden önce ve sonra.
    #[serde(default)]
    pub normality_p_before: Option<f64>,
    #[serde(default)]
    pub normality_p_after: Option<f64>,
}

/// Dönüşüm uygulayıp normal yeterlilik hesaplar. Dönüşüm artan olduğu için
/// gözlenen ppm değişmez; beklenen ppm dönüştürülmüş ölçekteki normal
/// dağılımdan gelir.
pub fn transformed_capability(
    subgroups: &[Vec<f64>],
    spec: SpecLimits,
    method: SigmaMethod,
    transform: CapabilityTransform,
) -> StatResult<CapabilityResult> {
    let x: Vec<f64> = subgroups.iter().flatten().copied().collect();
    if transform == CapabilityTransform::Johnson {
        let jf = crate::johnson::fit(&x)?;
        let t = |v: f64, what: &str| {
            jf.apply(v).ok_or(StatError::InvalidArgument {
                name: format!("{what} outside johnson range"),
            })
        };
        return finish_transformed(subgroups, spec, method, &x, t, 1.0, None, Some(jf));
    }
    let CapabilityTransform::BoxCox { lambda } = transform else {
        return normal_capability(subgroups, spec, method);
    };
    let (lambda, estimate) = match lambda {
        Some(l) if l.is_finite() => (l, None),
        Some(_) => {
            return Err(StatError::InvalidArgument {
                name: "lambda".into(),
            });
        }
        None => {
            let e = transform::estimate_lambda(&x)?;
            (transform::chosen_lambda(&e), Some(e))
        }
    };
    let t = |v: f64, what: &str| transform::box_cox_checked(v, lambda, what);
    finish_transformed(subgroups, spec, method, &x, t, lambda, estimate, None)
}

#[allow(clippy::too_many_arguments)]
fn finish_transformed(
    subgroups: &[Vec<f64>],
    spec: SpecLimits,
    method: SigmaMethod,
    x: &[f64],
    t: impl Fn(f64, &str) -> StatResult<f64>,
    lambda: f64,
    estimate: Option<BoxCoxEstimate>,
    johnson: Option<crate::johnson::JohnsonFit>,
) -> StatResult<CapabilityResult> {
    let groups = subgroups
        .iter()
        .map(|g| {
            g.iter()
                .map(|&v| t(v, "data"))
                .collect::<StatResult<Vec<f64>>>()
        })
        .collect::<StatResult<Vec<_>>>()?;
    let tspec = SpecLimits {
        lsl: spec.lsl.map(|v| t(v, "LSL")).transpose()?,
        usl: spec.usl.map(|v| t(v, "USL")).transpose()?,
        target: spec.target.map(|v| t(v, "target")).transpose()?,
    };
    let mut r = normal_capability(&groups, tspec, method)?;
    let flat: Vec<f64> = groups.iter().flatten().copied().collect();
    let ad = |v: &[f64]| {
        crate::hypothesis::anderson_darling(v)
            .ok()
            .map(|t| t.p_value)
    };
    r.transform = Some(TransformInfo {
        lambda,
        johnson,
        estimate,
        original_spec: spec,
        normality_p_before: ad(x),
        normality_p_after: ad(&flat),
    });
    Ok(r)
}

/// Yeterlilik indeksleri için kullanılan güven düzeyi.
pub const CAPABILITY_CONFIDENCE: f64 = 0.95;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    pub lower: f64,
    pub upper: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapabilityIntervals {
    pub level: f64,
    pub df_within: f64,
    pub df_overall: f64,
    pub cp: Option<Bounds>,
    pub cpk: Bounds,
    pub pp: Option<Bounds>,
    pub ppk: Bounds,
}

/// Cp/Pp tipi indeks için ki-kare aralığı.
pub fn ratio_index_interval(c: f64, df: f64, level: f64) -> StatResult<Bounds> {
    let a = 1.0 - level;
    Ok(Bounds {
        lower: c * (chi_squared::quantile(a / 2.0, df)? / df).sqrt(),
        upper: c * (chi_squared::quantile_upper(a / 2.0, df)? / df).sqrt(),
    })
}

/// Cpk/Ppk tipi indeks için Bissell normal yaklaşımı.
pub fn bissell_interval(c: f64, n: usize, df: f64, level: f64) -> StatResult<Bounds> {
    let z = normal::quantile(1.0 - (1.0 - level) / 2.0)?;
    let h = z * (1.0 / (9.0 * n as f64) + c * c / (2.0 * df)).sqrt();
    Ok(Bounds {
        lower: c - h,
        upper: c + h,
    })
}

/// `subgroups`: tek gözlemli alt gruplar bireysel veri anlamına gelir.
/// `method`: alt grup büyüklüğü > 1 iken süreç içi σ yöntemi.
pub fn normal_capability(
    subgroups: &[Vec<f64>],
    spec: SpecLimits,
    method: SigmaMethod,
) -> StatResult<CapabilityResult> {
    if spec.lsl.is_none() && spec.usl.is_none() {
        return Err(StatError::InvalidArgument {
            name: "spec limits".into(),
        });
    }
    if let (Some(l), Some(u)) = (spec.lsl, spec.usl)
        && l >= u
    {
        return Err(StatError::InvalidArgument {
            name: "lsl >= usl".into(),
        });
    }
    let x: Vec<f64> = subgroups.iter().flatten().copied().collect();
    if x.len() < 2 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: x.len(),
        });
    }
    let n = x.len();
    let mean = descriptive::mean(&x)?;
    let sigma_overall = descriptive::std_dev(&x)?;

    let individuals = subgroups.iter().all(|g| g.len() == 1);
    let (sigma_within, sigma_within_method) = if individuals {
        let mr: Vec<f64> = x.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
        (
            sum(mr.iter().copied()) / mr.len() as f64 / d2(2)?,
            SigmaMethod::AverageMovingRange,
        )
    } else {
        (within_sigma(subgroups, method)?, method)
    };
    let between_within = if !individuals && method == SigmaMethod::BetweenWithin {
        Some(super::charts::between_within_sigma(
            subgroups,
            SigmaMethod::Pooled,
        )?)
    } else {
        None
    };
    if sigma_within <= 0.0 || sigma_overall <= 0.0 {
        return Err(StatError::InvalidArgument {
            name: "zero variation".into(),
        });
    }

    let idx = |s: f64| {
        let lower = spec.lsl.map(|l| (mean - l) / (3.0 * s));
        let upper = spec.usl.map(|u| (u - mean) / (3.0 * s));
        let two = match (spec.lsl, spec.usl) {
            (Some(l), Some(u)) => Some((u - l) / (6.0 * s)),
            _ => None,
        };
        let k = match (lower, upper) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => unreachable!(),
        };
        (two, lower, upper, k)
    };
    let (cp, cpl, cpu, cpk) = idx(sigma_within);
    let (pp, ppl, ppu, ppk) = idx(sigma_overall);

    let cpm = match (spec.target, spec.lsl, spec.usl) {
        (Some(t), Some(l), Some(u)) => {
            let msd = sum(x.iter().map(|v| (v - t) * (v - t))) / (n as f64 - 1.0);
            Some((u - l) / (6.0 * msd.sqrt()))
        }
        _ => None,
    };

    let expected = |s: f64| {
        let below = spec.lsl.map(|l| 1e6 * normal::cdf((l - mean) / s));
        let above = spec.usl.map(|u| 1e6 * normal::sf((u - mean) / s));
        Ppm {
            below_lsl: below,
            above_usl: above,
            total: below.unwrap_or(0.0) + above.unwrap_or(0.0),
        }
    };
    let observed = {
        let below = spec
            .lsl
            .map(|l| 1e6 * x.iter().filter(|v| **v < l).count() as f64 / n as f64);
        let above = spec
            .usl
            .map(|u| 1e6 * x.iter().filter(|v| **v > u).count() as f64 / n as f64);
        Ppm {
            below_lsl: below,
            above_usl: above,
            total: below.unwrap_or(0.0) + above.unwrap_or(0.0),
        }
    };

    let df_overall = n as f64 - 1.0;
    let df_within = if sigma_within_method == SigmaMethod::Pooled {
        subgroups
            .iter()
            .map(|g| g.len().saturating_sub(1))
            .sum::<usize>() as f64
    } else {
        df_overall
    };
    let level = CAPABILITY_CONFIDENCE;
    let intervals = if df_within >= 1.0 {
        Some(CapabilityIntervals {
            level,
            df_within,
            df_overall,
            cp: cp
                .map(|c| ratio_index_interval(c, df_within, level))
                .transpose()?,
            cpk: bissell_interval(cpk, n, df_within, level)?,
            pp: pp
                .map(|c| ratio_index_interval(c, df_overall, level))
                .transpose()?,
            ppk: bissell_interval(ppk, n, df_overall, level)?,
        })
    } else {
        None
    };

    Ok(CapabilityResult {
        n,
        subgroup_count: subgroups.len(),
        mean,
        sigma_within,
        sigma_within_method,
        sigma_overall,
        between_within,
        spec,
        cp,
        cpl,
        cpu,
        cpk,
        pp,
        ppl,
        ppu,
        ppk,
        cpm,
        ppm_observed: observed,
        ppm_expected_within: expected(sigma_within),
        ppm_expected_overall: expected(sigma_overall),
        intervals,
        histogram: descriptive::histogram(&x, None).ok(),
        transform: None,
    })
}

// ------------------------------------------------- normal dışı yeterlilik

/// Normal dışı dağılımla süreç yeterliliği (yüzdelik yöntemi, ISO 22514-2):
/// 6σ yerine dağılımın %0,135 ve %99,865 yüzdelikleri arası, ortalama yerine
/// medyan kullanılır.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DistributionCapability {
    pub n: usize,
    pub spec: SpecLimits,
    pub fit: distfit::FittedDistribution,
    pub mean: f64,
    pub std_dev: f64,
    /// X₀.₀₀₁₃₅, X₀.₅, X₀.₉₉₈₆₅
    pub lower_percentile: f64,
    pub median: f64,
    pub upper_percentile: f64,
    pub pp: Option<f64>,
    pub ppl: Option<f64>,
    pub ppu: Option<f64>,
    pub ppk: f64,
    pub ppm_observed: Ppm,
    pub ppm_expected: Ppm,
    /// Histogram; eğri uydurulan dağılımın yoğunluğudur (frekans ölçeğinde).
    pub histogram: Option<descriptive::Histogram>,
}

pub fn distribution_capability(
    x: &[f64],
    spec: SpecLimits,
    distribution: distfit::Distribution,
) -> StatResult<DistributionCapability> {
    if spec.lsl.is_none() && spec.usl.is_none() {
        return Err(StatError::InvalidArgument {
            name: "spec: at least one limit".into(),
        });
    }
    if let (Some(l), Some(u)) = (spec.lsl, spec.usl)
        && l >= u
    {
        return Err(StatError::InvalidArgument {
            name: "spec: lsl >= usl".into(),
        });
    }
    let fit = distfit::fit(x, distribution)?;
    let d = fit.params;
    let n = x.len();
    let lo = d.quantile(0.00135)?;
    let med = d.quantile(0.5)?;
    let hi = d.quantile(0.99865)?;
    let pp = match (spec.lsl, spec.usl) {
        (Some(l), Some(u)) => Some((u - l) / (hi - lo)),
        _ => None,
    };
    let ppl = spec.lsl.map(|l| (med - l) / (med - lo));
    let ppu = spec.usl.map(|u| (u - med) / (hi - med));
    let ppk = match (ppl, ppu) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => unreachable!(),
    };
    let below = spec.lsl.map(|l| 1e6 * d.cdf(l));
    let above = spec.usl.map(|u| 1e6 * d.sf(u));
    let ppm_expected = Ppm {
        below_lsl: below,
        above_usl: above,
        total: below.unwrap_or(0.0) + above.unwrap_or(0.0),
    };
    let ob = spec
        .lsl
        .map(|l| 1e6 * x.iter().filter(|v| **v < l).count() as f64 / n as f64);
    let oa = spec
        .usl
        .map(|u| 1e6 * x.iter().filter(|v| **v > u).count() as f64 / n as f64);
    let ppm_observed = Ppm {
        below_lsl: ob,
        above_usl: oa,
        total: ob.unwrap_or(0.0) + oa.unwrap_or(0.0),
    };
    let histogram = descriptive::histogram(x, None).ok().map(|mut h| {
        let width = h.edges[1] - h.edges[0];
        // Eğri yüzdeliklere kadar uzar ama histogram aralığının en çok %25 dışına.
        let (e0, e1) = (h.edges[0], h.edges[h.edges.len() - 1]);
        let room = 0.25 * (e1 - e0);
        let a = e0.min(lo).max(e0 - room);
        let b = e1.max(hi).min(e1 + room);
        h.normal_curve = (0..=160)
            .map(|i| {
                let t = a + (b - a) * i as f64 / 160.0;
                (t, n as f64 * width * d.pdf(t))
            })
            .collect();
        h
    });
    Ok(DistributionCapability {
        n,
        spec,
        mean: descriptive::mean(x)?,
        std_dev: descriptive::std_dev(x)?,
        fit,
        lower_percentile: lo,
        median: med,
        upper_percentile: hi,
        pp,
        ppl,
        ppu,
        ppk,
        ppm_observed,
        ppm_expected,
        histogram,
    })
}

#[cfg(test)]
mod unit_tests {
    use super::*;
    use crate::numeric::lre;
    use crate::spc::constants::c4;

    const LOGNORMAL: [f64; 40] = [
        2.751, 4.375, 4.173, 2.274, 2.449, 2.26, 3.318, 2.665, 3.53, 1.424, 4.703, 2.628, 3.449,
        2.591, 2.381, 3.197, 3.628, 2.532, 2.577, 3.456, 2.004, 1.6, 3.121, 2.15, 1.388, 2.044,
        2.308, 1.79, 1.612, 2.753, 3.721, 2.505, 2.095, 3.11, 3.494, 2.447, 3.289, 3.916, 2.528,
        2.045,
    ];

    // Referans: NumPy ile dönüştürülmüş veride Pp/Ppk (s payda n − 1).
    // λ = 0,5 (SciPy tahmini 0,3025, yuvarlanmış değer güven aralığında) ve
    // elle verilen λ = 0 (ln).
    /// Weibull ve lognormal yüzdelik yöntemi; referans SciPy 1.18
    /// `weibull_min(k, scale=λ)` / `lognorm(σ, scale=e^μ)` `ppf`, `cdf`, `sf`
    /// ile (parametreler EÇO, bkz. distfit testleri).
    #[test]
    fn distribution_capability_percentile_method() {
        use crate::distfit::Distribution;
        let close = |a: f64, b: f64, rel: f64| assert!(((a - b) / b).abs() < rel, "{a} != {b}");
        let x = crate::distfit::tests::X;
        let spec = SpecLimits {
            lsl: Some(0.2),
            usl: Some(6.0),
            target: None,
        };
        let r = distribution_capability(&x, spec, Distribution::Weibull).unwrap();
        close(r.lower_percentile, 0.05227163114398634, 1e-11);
        close(r.median, 2.118171288801365, 1e-12);
        close(r.upper_percentile, 8.069326173172625, 1e-12);
        close(r.pp.unwrap(), 0.723457719988564, 1e-11);
        close(r.ppl.unwrap(), 0.9284919921892383, 1e-11);
        close(r.ppu.unwrap(), 0.6522815800665808, 1e-11);
        assert_eq!(r.ppk, r.ppu.unwrap());
        close(r.ppm_expected.below_lsl.unwrap(), 12888.935707143259, 1e-10);
        close(r.ppm_expected.above_usl.unwrap(), 18138.732849747554, 1e-10);
        // Gözlenen: 0,136 < AŞS ve 6,383 > ÜŞS → 1/30 her biri
        close(r.ppm_observed.total, 2e6 / 30.0, 1e-12);

        let r = distribution_capability(&x, spec, Distribution::Lognormal).unwrap();
        close(r.ppu.unwrap(), 0.22897612772919865, 1e-11);
        close(r.ppl.unwrap(), 0.9848696477819987, 1e-11);
        close(r.ppm_expected.above_usl.unwrap(), 69422.35774159316, 1e-10);
        close(r.ppm_expected.below_lsl.unwrap(), 2351.026047398011, 1e-9);

        let one_sided = SpecLimits {
            lsl: None,
            usl: Some(6.0),
            target: None,
        };
        let r = distribution_capability(&x, one_sided, Distribution::Weibull).unwrap();
        assert!(r.pp.is_none() && r.ppl.is_none());
    }

    #[test]
    fn box_cox_capability() {
        let g: Vec<Vec<f64>> = LOGNORMAL.iter().map(|&v| vec![v]).collect();
        let lim = spec(0.8, 9.0);
        let r = transformed_capability(
            &g,
            lim,
            SigmaMethod::Pooled,
            CapabilityTransform::BoxCox { lambda: None },
        )
        .unwrap();
        let tr = r.transform.as_ref().unwrap();
        assert_eq!(tr.lambda, 0.5);
        assert_eq!(tr.original_spec, lim);
        assert!(tr.normality_p_after.unwrap() > tr.normality_p_before.unwrap());
        assert!(lre(r.mean, 1.2859619483230522) >= 12.0);
        assert!(lre(r.sigma_overall, 0.48627740755712895) >= 12.0);
        assert!(lre(r.pp.unwrap(), 1.4433275987998113) >= 12.0);
        assert!(lre(r.ppk, 1.0262369743806075) >= 12.0);
        let r = transformed_capability(
            &g,
            lim,
            SigmaMethod::Pooled,
            CapabilityTransform::BoxCox { lambda: Some(0.0) },
        )
        .unwrap();
        assert!(lre(r.pp.unwrap(), 1.3445045066510064) >= 12.0);
        assert!(lre(r.ppk, 1.3270528624084958) >= 12.0);
        assert!(r.transform.unwrap().estimate.is_none());
        // Sınır sıfır ya da negatifse dönüşüm tanımsız.
        assert!(
            transformed_capability(
                &g,
                spec(-1.0, 9.0),
                SigmaMethod::Pooled,
                CapabilityTransform::BoxCox { lambda: Some(0.5) },
            )
            .is_err()
        );
        // Dönüşümsüz yol normal_capability ile aynı.
        assert_eq!(
            transformed_capability(&g, lim, SigmaMethod::Pooled, CapabilityTransform::None)
                .unwrap(),
            normal_capability(&g, lim, SigmaMethod::Pooled).unwrap()
        );
    }

    fn spec(l: f64, u: f64) -> SpecLimits {
        SpecLimits {
            lsl: Some(l),
            usl: Some(u),
            target: None,
        }
    }

    #[test]
    fn individuals_hand_computed() {
        // x: 10, 12, 11, 13, 12 → x̄ = 11.6, s = √1.3, σw = 1.5/d2(2)
        let g: Vec<Vec<f64>> = [10.0, 12.0, 11.0, 13.0, 12.0]
            .iter()
            .map(|v| vec![*v])
            .collect();
        let r = normal_capability(&g, spec(8.0, 16.0), SigmaMethod::Pooled).unwrap();
        let sw = 1.5 / d2(2).unwrap();
        let so = 1.3f64.sqrt();
        assert_eq!(r.sigma_within_method, SigmaMethod::AverageMovingRange);
        assert!(lre(r.sigma_within, sw) >= 13.0);
        assert!(lre(r.sigma_overall, so) >= 14.0);
        assert!(lre(r.cp.unwrap(), 8.0 / (6.0 * sw)) >= 13.0);
        assert!(lre(r.cpk, (11.6f64 - 8.0).min(16.0 - 11.6) / (3.0 * sw)) >= 13.0);
        assert!(lre(r.pp.unwrap(), 8.0 / (6.0 * so)) >= 14.0);
        assert!(lre(r.ppk, 3.6 / (3.0 * so)) >= 13.0);
        assert_eq!(r.ppm_observed.total, 0.0);
    }

    #[test]
    fn subgroups_pooled() {
        let g = vec![vec![1.0, 2.0, 3.0], vec![2.0, 4.0, 6.0]];
        let r = normal_capability(&g, spec(-10.0, 15.0), SigmaMethod::Pooled).unwrap();
        assert!(lre(r.sigma_within, 2.5f64.sqrt() / c4(5).unwrap()) >= 14.0);
    }

    #[test]
    fn expected_ppm_symmetric_cpk_1() {
        // Ortalama tam ortada, σ öyle ki Cp = Cpk = 1 → her iki kuyruk Φ(−3).
        // Φ(−3) = 1.349898031630094e-3 (mpmath)
        let g: Vec<Vec<f64>> = [-1.0, 1.0, -1.0, 1.0].iter().map(|v| vec![*v]).collect();
        let s = 4.0f64 / 3.0;
        let so = s.sqrt(); // genel σ
        let r = normal_capability(&g, spec(-3.0 * so, 3.0 * so), SigmaMethod::Pooled).unwrap();
        assert!(lre(r.ppk, 1.0) >= 14.0);
        let tail = 1e6 * 1.349_898_031_630_094e-3;
        assert!(lre(r.ppm_expected_overall.below_lsl.unwrap(), tail) >= 12.0);
        assert!(lre(r.ppm_expected_overall.total, 2.0 * tail) >= 12.0);
    }

    #[test]
    fn one_sided_spec() {
        let g: Vec<Vec<f64>> = [10.0, 12.0, 11.0, 13.0, 12.0]
            .iter()
            .map(|v| vec![*v])
            .collect();
        let r = normal_capability(
            &g,
            SpecLimits {
                lsl: None,
                usl: Some(16.0),
                target: None,
            },
            SigmaMethod::Pooled,
        )
        .unwrap();
        assert!(r.cp.is_none() && r.cpl.is_none());
        assert!(lre(r.cpk, r.cpu.unwrap()) >= 15.0);
        assert!(r.ppm_observed.below_lsl.is_none());
    }

    #[test]
    fn observed_ppm_counts_out_of_spec() {
        let g: Vec<Vec<f64>> = [1.0, 2.0, 3.0, 4.0].iter().map(|v| vec![*v]).collect();
        let r = normal_capability(&g, spec(1.5, 3.5), SigmaMethod::Pooled).unwrap();
        assert_eq!(r.ppm_observed.below_lsl, Some(250_000.0));
        assert_eq!(r.ppm_observed.above_usl, Some(250_000.0));
    }

    #[test]
    fn cpm_with_target() {
        let g: Vec<Vec<f64>> = [9.0, 11.0, 10.0, 12.0].iter().map(|v| vec![*v]).collect();
        let r = normal_capability(
            &g,
            SpecLimits {
                lsl: Some(4.0),
                usl: Some(16.0),
                target: Some(10.0),
            },
            SigmaMethod::Pooled,
        )
        .unwrap();
        // Σ(x−T)² = 1 + 1 + 0 + 4 = 6, /(n−1) = 2
        assert!(lre(r.cpm.unwrap(), 12.0 / (6.0 * 2f64.sqrt())) >= 14.0);
    }

    #[test]
    fn textbook_interval_examples() {
        // Montgomery, Introduction to SQC, Örnek 8.5: n = 20, Ĉp = 2.29 →
        // %95 aralık 1.57 ≤ Cp ≤ 3.01 (kitapta iki ondalık).
        let b = ratio_index_interval(2.29, 19.0, 0.95).unwrap();
        assert!((b.lower - 1.57).abs() < 0.005 && (b.upper - 3.01).abs() < 0.005);
        // Aynı kitap, Örnek 8.6: n = 20, Ĉpk = 1.33 → 0.88 ≤ Cpk ≤ 1.78.
        let b = bissell_interval(1.33, 20, 19.0, 0.95).unwrap();
        assert!((b.lower - 0.88).abs() < 0.005 && (b.upper - 1.78).abs() < 0.005);
        // Tam değerler: χ²(0.025; 19) = 8.906516481987971,
        // χ²(0.975; 19) = 32.85232686172969 (SciPy 1.18 chi2.ppf).
        let b = ratio_index_interval(1.0, 19.0, 0.95).unwrap();
        assert!(lre(b.lower, (8.906516481987971f64 / 19.0).sqrt()) >= 12.0);
        assert!(lre(b.upper, (32.85232686172969f64 / 19.0).sqrt()) >= 12.0);
    }

    #[test]
    fn intervals_attached_to_result() {
        let g = vec![vec![1.0, 2.0, 3.0], vec![2.0, 4.0, 6.0]];
        let r = normal_capability(&g, spec(-10.0, 15.0), SigmaMethod::Pooled).unwrap();
        let iv = r.intervals.unwrap();
        assert_eq!(iv.df_within, 4.0);
        assert_eq!(iv.df_overall, 5.0);
        let cp = iv.cp.unwrap();
        assert!(cp.lower < r.cp.unwrap() && r.cp.unwrap() < cp.upper);
        assert!(iv.ppk.lower < r.ppk && r.ppk < iv.ppk.upper);
    }

    #[test]
    fn invalid_specs() {
        let g = vec![vec![1.0], vec![2.0]];
        assert!(
            normal_capability(
                &g,
                SpecLimits {
                    lsl: None,
                    usl: None,
                    target: None
                },
                SigmaMethod::Pooled
            )
            .is_err()
        );
        assert!(normal_capability(&g, spec(5.0, 1.0), SigmaMethod::Pooled).is_err());
    }

    // Gruplar arası/içi yeterlilik: NumPy/SciPy ile bağımsız hesap
    // (σ_iç birleştirilmiş s / c4(25), σ_ort = MR̄/d2(2),
    // σ_arası = √(σ_ort² − σ_iç²/4), Cp = (ÜSS − ASS)/(6σ_toplam)).
    #[test]
    fn between_within_capability() {
        let g: Vec<Vec<f64>> = [
            [10.2, 10.4, 10.1, 10.3],
            [10.9, 11.0, 10.7, 10.8],
            [9.8, 9.9, 10.0, 9.7],
            [10.5, 10.6, 10.4, 10.7],
            [11.2, 11.0, 11.1, 11.3],
            [10.0, 10.2, 9.9, 10.1],
            [10.6, 10.4, 10.5, 10.7],
            [9.6, 9.8, 9.7, 9.5],
        ]
        .iter()
        .map(|r| r.to_vec())
        .collect();
        let spec = SpecLimits {
            lsl: Some(8.0),
            usl: Some(12.0),
            target: None,
        };
        let r = normal_capability(&g, spec, SigmaMethod::BetweenWithin).unwrap();
        let bw = r.between_within.unwrap();
        assert!(lre(bw.within, 0.13045086685875645) >= 12.0);
        assert!(lre(bw.between, 0.6805422049542721) >= 12.0);
        assert!(lre(r.sigma_within, 0.692932263203427) >= 12.0);
        assert!(lre(r.cp.unwrap(), 0.9620950012987785) >= 12.0);
        assert!(lre(r.cpk, 0.7877152823133745) >= 12.0);
        assert!(lre(r.pp.unwrap(), 1.3433372793923875) >= 12.0);
        assert_eq!(r.sigma_within_method, SigmaMethod::BetweenWithin);
        let plain = normal_capability(&g, spec, SigmaMethod::Pooled).unwrap();
        assert!(plain.between_within.is_none());
    }

    // Johnson dönüşümlü yeterlilik: dönüşüm parametreleri johnson.rs
    // testindeki referans; ÜSS ve Ppk aynı parametrelerle NumPy'de.
    #[test]
    fn johnson_capability() {
        let x = [
            1.12, 0.85, 2.31, 1.47, 0.62, 3.05, 1.01, 0.77, 1.88, 1.25, 0.93, 4.12, 1.36, 0.71,
            2.02, 1.15, 0.58, 1.69, 2.76, 0.98, 1.31, 0.88, 1.57, 5.40, 1.04, 0.66, 1.94, 1.21,
            0.81, 2.48,
        ];
        let groups: Vec<Vec<f64>> = x.iter().map(|v| vec![*v]).collect();
        let spec = SpecLimits {
            lsl: None,
            usl: Some(6.0),
            target: None,
        };
        let r = transformed_capability(
            &groups,
            spec,
            SigmaMethod::Pooled,
            CapabilityTransform::Johnson,
        )
        .unwrap();
        let tr = r.transform.as_ref().unwrap();
        assert!(tr.johnson.is_some());
        assert_eq!(tr.original_spec.usl, Some(6.0));
        assert!((r.spec.usl.unwrap() - 2.117161693392709).abs() < 1e-8);
        assert!((r.ppk - 0.7436690666668785).abs() < 1e-8);
        assert!(tr.normality_p_after.unwrap() > 0.99);
        // Tanım aralığı dışındaki sınır açık bir hatayla reddedilir.
        let bad = SpecLimits {
            lsl: Some(0.1),
            usl: Some(6.0),
            target: None,
        };
        assert!(
            transformed_capability(
                &groups,
                bad,
                SigmaMethod::Pooled,
                CapabilityTransform::Johnson
            )
            .is_err()
        );
    }
}
