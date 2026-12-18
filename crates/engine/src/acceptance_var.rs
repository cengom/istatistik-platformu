//! Değişkenlere göre kabul örneklemesi (tek örneklemli k yöntemi).
//!
//! Ölçülen karakteristiğin normal dağıldığı varsayılır. Lottan `n` birim
//! ölçülür; alt sınır için `Z_LSL = (x̄ − LSL)/σ̂`, üst sınır için
//! `Z_USL = (USL − x̄)/σ̂` hesaplanır ve her biri kabul sabiti `k`'dan büyük ya
//! da ona eşitse lot kabul edilir. σ biliniyorsa σ̂ = σ, bilinmiyorsa örneklem
//! standart sapması `s` kullanılır.
//!
//! Kusur oranı `p` olan lotun kabul olasılığı (tek sınır),
//! `z_p = Φ⁻¹(1 − p)` ile:
//!
//! - σ biliniyorsa (kesin): `Pa(p) = Φ(√n (z_p − k))`
//! - σ bilinmiyorsa (Wallis yaklaşımı, `x̄ + k·s`'nin varyansı
//!   `σ²(1/n + k²/(2n))`): `Pa(p) = Φ(√n (z_p − k) / √(1 + k²/2))`
//!
//! Plan, OC eğrisinin (AQL, 1 − α) ve (LTPD, β) noktalarından geçmesi
//! istenerek bulunur:
//!
//! `k = (z_AQL·z_β + z_LTPD·z_α)/(z_α + z_β)`,
//! `n = ((z_α + z_β)/(z_AQL − z_LTPD))²`, σ bilinmiyorsa `(1 + k²/2)` ile
//! çarpılır; `n` yukarı yuvarlanır.

use serde::{Deserialize, Serialize};

use crate::acceptance::CurvePoint;
use crate::descriptive;
use crate::distributions::normal;
use crate::error::{StatError, StatResult};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VarPlan {
    pub n: u64,
    pub k: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum VarAcceptanceSpec {
    /// AQL/LTPD ve risklerden plan oluştur.
    Create {
        aql: f64,
        ltpd: f64,
        alpha: f64,
        beta: f64,
        sigma_known: bool,
        #[serde(default)]
        lot_size: Option<u64>,
    },
    /// Verilen planları karşılaştır.
    Compare {
        plans: Vec<VarPlan>,
        sigma_known: bool,
        #[serde(default)]
        aql: Option<f64>,
        #[serde(default)]
        ltpd: Option<f64>,
        #[serde(default)]
        lot_size: Option<u64>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VarPlanResult {
    pub plan: VarPlan,
    /// Yuvarlamadan önceki örneklem büyüklüğü (yalnız plan oluşturmada).
    pub n_exact: Option<f64>,
    pub pa_aql: Option<f64>,
    pub pa_ltpd: Option<f64>,
    pub aoql: Option<f64>,
    pub aoql_at: Option<f64>,
    pub curve: Vec<CurvePoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VarAcceptanceResult {
    pub plans: Vec<VarPlanResult>,
    pub sigma_known: bool,
    pub aql: Option<f64>,
    pub ltpd: Option<f64>,
    pub alpha: Option<f64>,
    pub beta: Option<f64>,
    pub lot_size: Option<u64>,
}

fn check_rate(name: &str, p: f64) -> StatResult<()> {
    if !(p > 0.0 && p < 1.0) {
        return Err(StatError::InvalidArgument { name: name.into() });
    }
    Ok(())
}

/// Tek sınırlı k yöntemiyle kabul olasılığı.
pub fn prob_accept(plan: VarPlan, p: f64, sigma_known: bool) -> f64 {
    if p <= 0.0 {
        return 1.0;
    }
    if p >= 1.0 {
        return 0.0;
    }
    // p ∈ (0, 1) olduğundan quantile hata vermez.
    let zp = normal::quantile(1.0 - p).unwrap_or(0.0);
    let scale = if sigma_known {
        1.0
    } else {
        (1.0 + plan.k * plan.k / 2.0).sqrt()
    };
    normal::cdf((plan.n as f64).sqrt() * (zp - plan.k) / scale)
}

/// Plan oluşturma: `(n, k)` ve yuvarlanmamış `n`.
pub fn find_plan(
    aql: f64,
    ltpd: f64,
    alpha: f64,
    beta: f64,
    sigma_known: bool,
) -> StatResult<(VarPlan, f64)> {
    check_rate("aql", aql)?;
    check_rate("ltpd", ltpd)?;
    check_rate("alpha", alpha)?;
    check_rate("beta", beta)?;
    if ltpd <= aql {
        return Err(StatError::InvalidArgument {
            name: "ltpd".into(),
        });
    }
    let z1 = normal::quantile(1.0 - aql)?;
    let z2 = normal::quantile(1.0 - ltpd)?;
    let za = normal::quantile(1.0 - alpha)?;
    let zb = normal::quantile(1.0 - beta)?;
    if za + zb <= 0.0 {
        return Err(StatError::InvalidArgument {
            name: "alpha".into(),
        });
    }
    let k = (z1 * zb + z2 * za) / (za + zb);
    let mut n = ((za + zb) / (z1 - z2)).powi(2);
    if !sigma_known {
        n *= 1.0 + k * k / 2.0;
    }
    if n > crate::acceptance::MAX_SAMPLE as f64 {
        return Err(StatError::InvalidArgument {
            name: "plan_too_large".into(),
        });
    }
    // Yuvarlama hatasıyla 12.000000001 → 13 olmasın.
    let mut size = (n - 1e-9).ceil().max(1.0) as u64;
    if !sigma_known {
        size = size.max(2);
    }
    Ok((VarPlan { n: size, k }, n))
}

fn aoq(pa: f64, p: f64, n: u64, lot: u64) -> f64 {
    pa * p * (lot.saturating_sub(n)) as f64 / lot as f64
}

fn aoql(plan: VarPlan, sigma_known: bool, lot: u64) -> (f64, f64) {
    let f = |p: f64| aoq(prob_accept(plan, p, sigma_known), p, plan.n, lot);
    // Tepe, Pa'nın hızla düştüğü bölgededir; 0–0,5 aralığı log ölçekte
    // taranır, sonra altın oran aramasıyla inceltilir.
    let grid: Vec<f64> = (0..=600)
        .map(|i| 10f64.powf(-6.0 + 6.0 * i as f64 / 600.0) * 0.5)
        .collect();
    let mut best = 0;
    for i in 1..grid.len() {
        if f(grid[i]) > f(grid[best]) {
            best = i;
        }
    }
    let mut a = grid[best.saturating_sub(1)];
    let mut b = grid[(best + 1).min(grid.len() - 1)];
    let g = (5f64.sqrt() - 1.0) / 2.0;
    for _ in 0..200 {
        let x1 = b - g * (b - a);
        let x2 = a + g * (b - a);
        if f(x1) < f(x2) {
            a = x1;
        } else {
            b = x2;
        }
    }
    let x = (a + b) / 2.0;
    (f(x), x)
}

fn evaluate(
    plan: VarPlan,
    n_exact: Option<f64>,
    sigma_known: bool,
    aql: Option<f64>,
    ltpd: Option<f64>,
    lot: Option<u64>,
) -> VarPlanResult {
    // Eğrinin sağ ucu: LTPD'nin iki katı, yoksa Pa'nın %1'e indiği oran.
    let hi = match ltpd {
        Some(l) => (l * 2.0).min(1.0),
        None => {
            let mut p = 0.001;
            while p < 0.5 && prob_accept(plan, p, sigma_known) > 0.01 {
                p *= 1.25;
            }
            p.min(1.0)
        }
    };
    let curve = (0..=100)
        .map(|i| {
            let p = hi * i as f64 / 100.0;
            let pa = prob_accept(plan, p, sigma_known);
            CurvePoint {
                p,
                pa,
                aoq: lot.map(|l| aoq(pa, p, plan.n, l)),
                ati: lot.map(|l| plan.n as f64 + (1.0 - pa) * l.saturating_sub(plan.n) as f64),
            }
        })
        .collect();
    let (aoql, aoql_at) = match lot {
        Some(l) => {
            let (v, at) = aoql(plan, sigma_known, l);
            (Some(v), Some(at))
        }
        None => (None, None),
    };
    VarPlanResult {
        plan,
        n_exact,
        pa_aql: aql.map(|p| prob_accept(plan, p, sigma_known)),
        pa_ltpd: ltpd.map(|p| prob_accept(plan, p, sigma_known)),
        aoql,
        aoql_at,
        curve,
    }
}

pub fn run(spec: &VarAcceptanceSpec) -> StatResult<VarAcceptanceResult> {
    let check_lot = |lot: &Option<u64>, n: u64| match lot {
        Some(l) if *l < n => Err(StatError::InvalidArgument {
            name: "lot_size".into(),
        }),
        _ => Ok(()),
    };
    match spec {
        VarAcceptanceSpec::Create {
            aql,
            ltpd,
            alpha,
            beta,
            sigma_known,
            lot_size,
        } => {
            let (plan, n_exact) = find_plan(*aql, *ltpd, *alpha, *beta, *sigma_known)?;
            check_lot(lot_size, plan.n)?;
            Ok(VarAcceptanceResult {
                plans: vec![evaluate(
                    plan,
                    Some(n_exact),
                    *sigma_known,
                    Some(*aql),
                    Some(*ltpd),
                    *lot_size,
                )],
                sigma_known: *sigma_known,
                aql: Some(*aql),
                ltpd: Some(*ltpd),
                alpha: Some(*alpha),
                beta: Some(*beta),
                lot_size: *lot_size,
            })
        }
        VarAcceptanceSpec::Compare {
            plans,
            sigma_known,
            aql,
            ltpd,
            lot_size,
        } => {
            if plans.is_empty() {
                return Err(StatError::InvalidArgument {
                    name: "plans".into(),
                });
            }
            for p in plans {
                if p.n == 0 || (!sigma_known && p.n < 2) || !p.k.is_finite() {
                    return Err(StatError::InvalidArgument {
                        name: "plan".into(),
                    });
                }
                check_lot(lot_size, p.n)?;
            }
            for (name, r) in [("aql", aql), ("ltpd", ltpd)] {
                if let Some(r) = r {
                    check_rate(name, *r)?;
                }
            }
            Ok(VarAcceptanceResult {
                plans: plans
                    .iter()
                    .map(|p| evaluate(*p, None, *sigma_known, *aql, *ltpd, *lot_size))
                    .collect(),
                sigma_known: *sigma_known,
                aql: *aql,
                ltpd: *ltpd,
                alpha: None,
                beta: None,
                lot_size: *lot_size,
            })
        }
    }
}

/// Ölçülen örneklemle lot kararı.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VarJudgement {
    pub n: usize,
    pub mean: f64,
    /// Karar için kullanılan σ (bilinen σ ya da örneklem standart sapması).
    pub sigma: f64,
    pub sigma_known: bool,
    pub k: f64,
    pub lsl: Option<f64>,
    pub usl: Option<f64>,
    pub z_lsl: Option<f64>,
    pub z_usl: Option<f64>,
    pub accept: bool,
}

/// k yöntemiyle karar. En az bir sınır verilmelidir; iki sınır verilirse
/// her biri ayrı ayrı `Z ≥ k` koşulunu sağlamalıdır.
pub fn judge(
    x: &[f64],
    k: f64,
    lsl: Option<f64>,
    usl: Option<f64>,
    sigma: Option<f64>,
) -> StatResult<VarJudgement> {
    if lsl.is_none() && usl.is_none() {
        return Err(StatError::InvalidArgument {
            name: "spec_limits".into(),
        });
    }
    if let (Some(l), Some(u)) = (lsl, usl)
        && l >= u
    {
        return Err(StatError::InvalidArgument {
            name: "spec_limits".into(),
        });
    }
    if !k.is_finite() {
        return Err(StatError::InvalidArgument { name: "k".into() });
    }
    let mean = descriptive::mean(x)?;
    let (s, known) = match sigma {
        Some(s) if s > 0.0 && s.is_finite() => (s, true),
        Some(_) => {
            return Err(StatError::InvalidArgument {
                name: "sigma".into(),
            });
        }
        None => (descriptive::std_dev(x)?, false),
    };
    if s <= 0.0 {
        return Err(StatError::InvalidArgument {
            name: "constant data".into(),
        });
    }
    let z_lsl = lsl.map(|l| (mean - l) / s);
    let z_usl = usl.map(|u| (u - mean) / s);
    let accept = z_lsl.is_none_or(|z| z >= k) && z_usl.is_none_or(|z| z >= k);
    Ok(VarJudgement {
        n: x.len(),
        mean,
        sigma: s,
        sigma_known: known,
        k,
        lsl,
        usl,
        z_lsl,
        z_usl,
        accept,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1e-300), "{a} != {b}");
    }

    // Referanslar SciPy 1.18 (scipy.stats.norm) ile aynı formüllerden
    // hesaplanmıştır:
    //   z = norm.isf; k = (z(aql)*z(b) + z(ltpd)*z(a)) / (z(a) + z(b))
    //   n = ((z(a)+z(b)) / (z(aql)-z(ltpd)))**2 * (1 + k*k/2)
    //   Pa = norm.cdf(sqrt(n)*(z(p)-k)/sqrt(1+k*k/2))
    #[test]
    fn plan_sigma_unknown() {
        // AQL %1, LTPD %5, α 0,05, β 0,10
        let (plan, n) = find_plan(0.01, 0.05, 0.05, 0.10, false).unwrap();
        close(plan.k, 1.9432982926138103, 1e-12);
        close(n, 53.2564745247502, 1e-10);
        assert_eq!(plan.n, 54);
        close(prob_accept(plan, 0.01, false), 0.9511690459984604, 1e-10);
        close(prob_accept(plan, 0.05, false), 0.09844435575318689, 1e-10);
    }

    #[test]
    fn plan_sigma_known() {
        let (plan, n) = find_plan(0.01, 0.05, 0.05, 0.10, true).unwrap();
        close(plan.k, 1.9432982926138103, 1e-12);
        close(n, 18.439304211980932, 1e-10);
        assert_eq!(plan.n, 19);
        close(prob_accept(plan, 0.01, true), 0.9525081008700651, 1e-10);
        close(prob_accept(plan, 0.05, true), 0.09664803115877663, 1e-10);
    }

    #[test]
    fn compare_with_lot() {
        // n 30, k 1,8; σ bilinmiyor; N 500.
        // AOQ(p) = Pa(p)*p*(N-n)/N; AOQL scipy.optimize.minimize_scalar ile.
        let r = run(&VarAcceptanceSpec::Compare {
            plans: vec![VarPlan { n: 30, k: 1.8 }],
            sigma_known: false,
            aql: Some(0.02),
            ltpd: None,
            lot_size: Some(500),
        })
        .unwrap();
        let p = &r.plans[0];
        close(p.pa_aql.unwrap(), 0.8047320836990215, 1e-10);
        close(p.aoql.unwrap(), 0.017156641376723306, 1e-8);
        close(p.aoql_at.unwrap(), 0.031179207095144736, 1e-4);
    }

    #[test]
    fn judgement() {
        // x̄ = 10,1; s = 0,15811388300841897 (n−1 paydalı)
        let x = [10.0, 10.2, 9.9, 10.3, 10.1];
        let j = judge(&x, 1.5, Some(9.7), Some(10.6), None).unwrap();
        close(j.mean, 10.1, 1e-14);
        close(j.sigma, 0.15811388300841897, 1e-13);
        close(j.z_lsl.unwrap(), 2.5298221281347057, 1e-12);
        close(j.z_usl.unwrap(), 3.162277660168379, 1e-12);
        assert!(j.accept);
        let j = judge(&x, 2.6, Some(9.7), None, None).unwrap();
        assert!(!j.accept);
        let j = judge(&x, 2.0, None, Some(10.6), Some(0.2)).unwrap();
        close(j.z_usl.unwrap(), 2.5, 1e-12);
        assert!(j.sigma_known && j.accept);
        assert!(judge(&x, 2.0, None, None, None).is_err());
    }
}
