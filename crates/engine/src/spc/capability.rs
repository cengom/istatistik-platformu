//! Normal dağılım varsayımıyla süreç yeterliliği.
//!
//! İki ayrı σ kullanılır:
//! - **Süreç içi (within)** σ: kısa dönem değişkenlik; Cp, Cpk buradan.
//!   Alt grup büyüklüğü 1 ise MR̄/d2(2), aksi halde seçilen yöntem
//!   (varsayılan: birleştirilmiş std sapma / c4).
//! - **Genel (overall)** σ: tüm verinin örneklem std sapması (payda n − 1);
//!   Pp, Ppk buradan.
//!
//! Normal olmayan veri (Box-Cox, Johnson, dağılım uydurma) ve güven
//! aralıkları sonraki adımlarda eklenecek.

use serde::{Deserialize, Serialize};

use super::charts::{SigmaMethod, within_sigma};
use super::constants::d2;
use crate::descriptive;
use crate::distributions::normal;
use crate::error::{StatError, StatResult};
use crate::numeric::sum;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpecLimits {
    pub lsl: Option<f64>,
    pub usl: Option<f64>,
    pub target: Option<f64>,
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

    Ok(CapabilityResult {
        n,
        subgroup_count: subgroups.len(),
        mean,
        sigma_within,
        sigma_within_method,
        sigma_overall,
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
    })
}

#[cfg(test)]
mod unit_tests {
    use super::*;
    use crate::numeric::lre;
    use crate::spc::constants::c4;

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
}
