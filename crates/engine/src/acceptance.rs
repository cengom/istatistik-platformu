//! Niteliklere göre kabul örneklemesi (tek örneklemli plan).
//!
//! Lottan `n` birim alınır; kusurlu sayısı `c` ya da daha azsa lot kabul
//! edilir. Kusurlu sayısı binom dağılımıyla modellenir (lot büyük ya da süreç
//! sürekli kabul edilir):
//!
//! `Pa(p) = P(X ≤ c) = Σ_{k=0}^{c} C(n,k) pᵏ (1−p)ⁿ⁻ᵏ = I_{1−p}(n − c, c + 1)`
//!
//! - **Plan oluşturma:** üretici riski α'yı AQL'de, tüketici riski β'yı
//!   LTPD'de sağlayan en küçük `n` (ve onunla birlikte en küçük `c`) bulunur:
//!   `Pa(AQL) ≥ 1 − α`, `Pa(LTPD) ≤ β`.
//! - **Lot büyüklüğü** `N` verilirse reddedilen lotların tamamen kontrol
//!   edildiği (düzeltici kontrol) varsayımıyla
//!   ortalama çıkış kalitesi `AOQ = Pa·p·(N − n)/N`, en büyüğü AOQL ve
//!   ortalama toplam kontrol `ATI = n + (1 − Pa)(N − n)` hesaplanır.

use serde::{Deserialize, Serialize};

use crate::distributions::special::beta_inc;
use crate::error::{StatError, StatResult};

/// Plan aranırken denenecek en büyük örneklem (yanlış girişte döngü sonsuz
/// olmasın).
pub const MAX_SAMPLE: u64 = 100_000;

/// Binom birikimli olasılığı `P(X ≤ c)`, X ~ Bin(n, p).
pub fn prob_accept(n: u64, c: u64, p: f64) -> f64 {
    if c >= n || p <= 0.0 {
        return 1.0;
    }
    if p >= 1.0 {
        return 0.0;
    }
    beta_inc((n - c) as f64, (c + 1) as f64, 1.0 - p)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub n: u64,
    pub c: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum AcceptanceSpec {
    /// AQL/LTPD ve risklerden plan oluştur.
    Create {
        aql: f64,
        ltpd: f64,
        alpha: f64,
        beta: f64,
        #[serde(default)]
        lot_size: Option<u64>,
    },
    /// Verilen planları karşılaştır (işletim karakteristiği eğrileri).
    Compare {
        plans: Vec<Plan>,
        #[serde(default)]
        aql: Option<f64>,
        #[serde(default)]
        ltpd: Option<f64>,
        #[serde(default)]
        lot_size: Option<u64>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurvePoint {
    pub p: f64,
    pub pa: f64,
    /// Lot büyüklüğü verildiyse.
    pub aoq: Option<f64>,
    pub ati: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanResult {
    pub plan: Plan,
    pub pa_aql: Option<f64>,
    pub pa_ltpd: Option<f64>,
    /// AOQ'nun en büyük değeri ve görüldüğü kusur oranı.
    pub aoql: Option<f64>,
    pub aoql_at: Option<f64>,
    pub curve: Vec<CurvePoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcceptanceResult {
    pub plans: Vec<PlanResult>,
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

/// `Pa(ltpd) ≤ beta` ve `Pa(aql) ≥ 1 − alpha` koşullarını sağlayan plan.
/// `c` sıfırdan başlayarak artırılır; her `c` için tüketici koşulunu
/// sağlayan en küçük `n` bulunur; üretici koşulu da sağlanırsa plan budur.
pub fn find_plan(aql: f64, ltpd: f64, alpha: f64, beta: f64) -> StatResult<Plan> {
    check_rate("aql", aql)?;
    check_rate("ltpd", ltpd)?;
    check_rate("alpha", alpha)?;
    check_rate("beta", beta)?;
    if aql >= ltpd {
        return Err(StatError::InvalidArgument { name: "aql".into() });
    }
    for c in 0..MAX_SAMPLE {
        // Pa(ltpd), n'de azalan: ikiye katlayıp ikili aramayla en küçük n.
        let ok = |n: u64| prob_accept(n, c, ltpd) <= beta;
        let mut hi = c + 1;
        while !ok(hi) {
            hi *= 2;
            if hi > MAX_SAMPLE {
                return Err(StatError::InvalidArgument {
                    name: "plan_too_large".into(),
                });
            }
        }
        let mut lo = c; // ok(lo) yanlış (c ≥ n iken Pa = 1)
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if ok(mid) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        if prob_accept(hi, c, aql) >= 1.0 - alpha {
            return Ok(Plan { n: hi, c });
        }
    }
    Err(StatError::InvalidArgument {
        name: "plan_too_large".into(),
    })
}

fn aoq(pa: f64, p: f64, n: u64, lot: u64) -> f64 {
    pa * p * (lot.saturating_sub(n)) as f64 / lot as f64
}

/// AOQ'yu en büyükleyen kusur oranı: kaba tarama + altın oran araması.
fn aoql(plan: Plan, lot: u64) -> (f64, f64) {
    let f = |p: f64| aoq(prob_accept(plan.n, plan.c, p), p, plan.n, lot);
    // AOQ tek tepelidir; tepe (c+1)/n civarındadır.
    let top = ((plan.c as f64 + 3.0) / plan.n as f64).min(1.0);
    let steps = 400;
    let mut best = 0;
    for i in 1..steps {
        if f(top * i as f64 / steps as f64) > f(top * best as f64 / steps as f64) {
            best = i;
        }
    }
    let (mut a, mut b) = (
        top * (best.max(1) - 1) as f64 / steps as f64,
        top * (best + 1) as f64 / steps as f64,
    );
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

fn evaluate(plan: Plan, aql: Option<f64>, ltpd: Option<f64>, lot: Option<u64>) -> PlanResult {
    let hi = ltpd
        .map(|l| l * 2.0)
        .unwrap_or(((plan.c as f64 + 4.0) / plan.n as f64).max(0.05))
        .min(1.0);
    let curve = (0..=100)
        .map(|i| {
            let p = hi * i as f64 / 100.0;
            let pa = prob_accept(plan.n, plan.c, p);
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
            let (v, at) = aoql(plan, l);
            (Some(v), Some(at))
        }
        None => (None, None),
    };
    PlanResult {
        plan,
        pa_aql: aql.map(|p| prob_accept(plan.n, plan.c, p)),
        pa_ltpd: ltpd.map(|p| prob_accept(plan.n, plan.c, p)),
        aoql,
        aoql_at,
        curve,
    }
}

pub fn run(spec: &AcceptanceSpec) -> StatResult<AcceptanceResult> {
    let check_lot = |lot: &Option<u64>, n: u64| match lot {
        Some(l) if *l < n => Err(StatError::InvalidArgument {
            name: "lot_size".into(),
        }),
        _ => Ok(()),
    };
    match spec {
        AcceptanceSpec::Create {
            aql,
            ltpd,
            alpha,
            beta,
            lot_size,
        } => {
            let plan = find_plan(*aql, *ltpd, *alpha, *beta)?;
            check_lot(lot_size, plan.n)?;
            Ok(AcceptanceResult {
                plans: vec![evaluate(plan, Some(*aql), Some(*ltpd), *lot_size)],
                aql: Some(*aql),
                ltpd: Some(*ltpd),
                alpha: Some(*alpha),
                beta: Some(*beta),
                lot_size: *lot_size,
            })
        }
        AcceptanceSpec::Compare {
            plans,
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
                if p.n == 0 || p.c >= p.n {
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
            // Eğriler aynı eksende çizilsin diye ortak üst sınır.
            let common = ltpd.or_else(|| {
                plans
                    .iter()
                    .map(|p| (p.c as f64 + 4.0) / p.n as f64 / 2.0)
                    .reduce(f64::max)
            });
            Ok(AcceptanceResult {
                plans: plans
                    .iter()
                    .map(|p| {
                        let mut r = evaluate(*p, *aql, common, *lot_size);
                        if ltpd.is_none() {
                            r.pa_ltpd = None;
                        }
                        r
                    })
                    .collect(),
                aql: *aql,
                ltpd: *ltpd,
                alpha: None,
                beta: None,
                lot_size: *lot_size,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oc_values_match_scipy() {
        // Referans: scipy.stats.binom.cdf(2, 89, p)
        //   p = 0,01 → 0,9396899183135595; p = 0,05 → 0,1720768642287349
        assert!((prob_accept(89, 2, 0.01) - 0.9396899183135595).abs() < 1e-13);
        assert!((prob_accept(89, 2, 0.05) - 0.1720768642287349).abs() < 1e-13);
        assert_eq!(prob_accept(10, 10, 0.3), 1.0);
        assert_eq!(prob_accept(10, 0, 0.0), 1.0);
    }

    #[test]
    fn plan_search_matches_brute_force() {
        // Referans: SciPy ile kaba arama (her c için Pa(LTPD) ≤ β olan en küçük
        // n, ardından Pa(AQL) ≥ 1 − α denetimi):
        //   AQL 0,01, α 0,05, LTPD 0,05, β 0,10 → n = 132, c = 3
        //   AQL 0,015, α 0,05, LTPD 0,08, β 0,10 → n = 82, c = 3
        assert_eq!(
            find_plan(0.01, 0.05, 0.05, 0.10).unwrap(),
            Plan { n: 132, c: 3 }
        );
        assert_eq!(
            find_plan(0.015, 0.08, 0.05, 0.10).unwrap(),
            Plan { n: 82, c: 3 }
        );
        assert!(find_plan(0.05, 0.01, 0.05, 0.10).is_err());
    }

    #[test]
    fn aoq_ati_and_aoql() {
        // n = 89, c = 2, N = 1000. Referans (SciPy):
        //   p = 0,02: Pa = 0,7365775756966718, AOQ = 0,01342044342919336,
        //             ATI = 328,977828540332
        //   AOQL = 0,014014144292651912, p = 0,025276991949815593
        //   (minimize_scalar, bounded, xatol 1e-12)
        let r = run(&AcceptanceSpec::Compare {
            plans: vec![Plan { n: 89, c: 2 }],
            aql: Some(0.02),
            ltpd: Some(0.05),
            lot_size: Some(1000),
        })
        .unwrap();
        let pr = &r.plans[0];
        assert!((pr.pa_aql.unwrap() - 0.7365775756966718).abs() < 1e-13);
        let pt = pr
            .curve
            .iter()
            .find(|c| (c.p - 0.02).abs() < 1e-12)
            .unwrap();
        assert!((pt.aoq.unwrap() - 0.01342044342919336).abs() < 1e-13);
        assert!((pt.ati.unwrap() - 328.977828540332).abs() < 1e-9);
        assert!((pr.aoql.unwrap() - 0.014014144292651912).abs() < 1e-12);
        assert!((pr.aoql_at.unwrap() - 0.025276991949815593).abs() < 1e-6);
    }

    #[test]
    fn create_reports_risks() {
        let r = run(&AcceptanceSpec::Create {
            aql: 0.01,
            ltpd: 0.05,
            alpha: 0.05,
            beta: 0.10,
            lot_size: None,
        })
        .unwrap();
        // Referans (SciPy): Pa(0,01) = 0,9557474941740338, Pa(0,05) = 0,0992283044257829
        let p = &r.plans[0];
        assert!((p.pa_aql.unwrap() - 0.9557474941740338).abs() < 1e-13);
        assert!((p.pa_ltpd.unwrap() - 0.0992283044257829).abs() < 1e-13);
        assert_eq!(p.curve.len(), 101);
        assert!(p.aoql.is_none());
        let bad = run(&AcceptanceSpec::Create {
            aql: 0.01,
            ltpd: 0.05,
            alpha: 0.05,
            beta: 0.10,
            lot_size: Some(50),
        });
        assert!(bad.is_err());
    }
}
