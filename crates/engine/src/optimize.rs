//! Yanıt optimizasyonu: Derringer–Suich istenebilirlik fonksiyonu.
//!
//! Her yanıt için tam ikinci derece yanıt yüzeyi modeli (`rsm::analyze_rsm`)
//! kurulur, sonra bileşik istenebilirlik D = (∏ dᵢ^rᵢ)^(1/Σrᵢ) deney
//! bölgesinde (kodlu verinin en küçük–en büyük kutusu) en büyüklenir.
//! Arama: ızgara taraması + en iyi başlangıçlardan kutuya kırpılmış
//! Nelder–Mead. Kaynak: Derringer, G. ve Suich, R. (1980), "Simultaneous
//! Optimization of Several Response Variables", *J. Quality Technology* 12(4).

use serde::{Deserialize, Serialize};

use crate::error::{StatError, StatResult};
use crate::rsm::{self, RsmResult};

fn invalid(name: &str) -> StatError {
    StatError::InvalidArgument { name: name.into() }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    Maximize,
    Minimize,
    Target,
}

fn one() -> f64 {
    1.0
}

/// Bir yanıtın hedefi. En büyüklemede `lower` ve `target`, en küçüklemede
/// `target` ve `upper`, hedefte üçü de gerekir.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResponseGoal {
    pub goal: Goal,
    #[serde(default)]
    pub lower: Option<f64>,
    pub target: f64,
    #[serde(default)]
    pub upper: Option<f64>,
    /// Eğrinin biçimi (0,1–10); 1 doğrusal.
    #[serde(default = "one")]
    pub weight: f64,
    /// Bileşik D'deki önem (0,1–10).
    #[serde(default = "one")]
    pub importance: f64,
}

impl ResponseGoal {
    fn validate(&self) -> StatResult<()> {
        let w_ok = |v: f64| (0.1..=10.0).contains(&v);
        if !(w_ok(self.weight) && w_ok(self.importance)) {
            return Err(invalid("weight/importance (0.1..=10)"));
        }
        let ok = match self.goal {
            Goal::Maximize => self.lower.is_some_and(|l| l < self.target),
            Goal::Minimize => self.upper.is_some_and(|u| self.target < u),
            Goal::Target => {
                self.lower.is_some_and(|l| l < self.target)
                    && self.upper.is_some_and(|u| self.target < u)
            }
        };
        if ok && self.target.is_finite() {
            Ok(())
        } else {
            Err(invalid("goal bounds"))
        }
    }
}

/// Tek yanıtın istenebilirliği dᵢ ∈ [0, 1].
pub fn desirability(g: &ResponseGoal, y: f64) -> f64 {
    let t = g.target;
    let up = |l: f64| {
        if y <= l {
            0.0
        } else if y >= t {
            1.0
        } else {
            ((y - l) / (t - l)).powf(g.weight)
        }
    };
    let down = |u: f64| {
        if y >= u {
            0.0
        } else if y <= t {
            1.0
        } else {
            ((u - y) / (u - t)).powf(g.weight)
        }
    };
    match g.goal {
        Goal::Maximize => up(g.lower.unwrap_or(f64::NEG_INFINITY)),
        Goal::Minimize => down(g.upper.unwrap_or(f64::INFINITY)),
        Goal::Target => {
            if y <= t {
                up(g.lower.unwrap_or(f64::NEG_INFINITY))
            } else {
                down(g.upper.unwrap_or(f64::INFINITY))
            }
        }
    }
}

/// Bileşik istenebilirlik: önemlerle ağırlıklı geometrik ortalama.
pub fn composite(goals: &[ResponseGoal], d: &[f64]) -> f64 {
    let total: f64 = goals.iter().map(|g| g.importance).sum();
    if d.iter().any(|&v| v <= 0.0) {
        return 0.0;
    }
    (goals
        .iter()
        .zip(d)
        .map(|(g, v)| g.importance * v.ln())
        .sum::<f64>()
        / total)
        .exp()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResponseOutcome {
    pub name: String,
    pub fit: f64,
    pub desirability: f64,
}

/// Bir faktörün aralığı boyunca, diğerleri en iyi noktada tutularak.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub factor: usize,
    /// Kodsuz faktör değerleri.
    pub x: Vec<f64>,
    /// `fits[r][i]`: r yanıtının x[i]'deki tahmini.
    pub fits: Vec<Vec<f64>>,
    pub composite: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizerResult {
    pub n: usize,
    pub factor_names: Vec<String>,
    /// Arama bölgesi (kodsuz).
    pub lower: Vec<f64>,
    pub upper: Vec<f64>,
    /// En iyi ayarlar (kodsuz ve kodlu).
    pub settings: Vec<f64>,
    pub coded: Vec<f64>,
    pub responses: Vec<ResponseOutcome>,
    pub composite: f64,
    /// Her yanıtın modelinin R²'si; model uygunluğunu göstermek için.
    pub r_squared: Vec<f64>,
    pub profiles: Vec<Profile>,
}

/// Kodlu noktada tahmin.
fn predict(m: &RsmResult, z: &[f64]) -> f64 {
    m.coefficients
        .iter()
        .map(|c| c.coded * c.term.iter().map(|&i| z[i]).product::<f64>())
        .sum()
}

struct Problem<'a> {
    models: &'a [RsmResult],
    goals: &'a [ResponseGoal],
    lo: Vec<f64>,
    hi: Vec<f64>,
}

impl Problem<'_> {
    fn clamp(&self, z: &mut [f64]) {
        for (j, v) in z.iter_mut().enumerate() {
            *v = v.clamp(self.lo[j], self.hi[j]);
        }
    }

    fn d(&self, z: &[f64]) -> f64 {
        let d: Vec<f64> = self
            .models
            .iter()
            .zip(self.goals)
            .map(|(m, g)| desirability(g, predict(m, z)))
            .collect();
        composite(self.goals, &d)
    }

    /// Kutuya kırpılmış Nelder–Mead; en büyüklemek için −D en küçüklenir.
    fn nelder_mead(&self, start: &[f64]) -> (Vec<f64>, f64) {
        let k = start.len();
        let f = |z: &[f64]| -> f64 {
            let mut c = z.to_vec();
            self.clamp(&mut c);
            -self.d(&c)
        };
        let mut simplex: Vec<Vec<f64>> = vec![start.to_vec()];
        for j in 0..k {
            let mut p = start.to_vec();
            let step = 0.1 * (self.hi[j] - self.lo[j]);
            p[j] += if p[j] + step <= self.hi[j] {
                step
            } else {
                -step
            };
            simplex.push(p);
        }
        let mut vals: Vec<f64> = simplex.iter().map(|p| f(p)).collect();
        for _ in 0..4000 {
            let mut idx: Vec<usize> = (0..=k).collect();
            idx.sort_by(|&a, &b| vals[a].total_cmp(&vals[b]));
            simplex = idx.iter().map(|&i| simplex[i].clone()).collect();
            vals = idx.iter().map(|&i| vals[i]).collect();
            let spread = (vals[k] - vals[0]).abs();
            let size = simplex
                .iter()
                .skip(1)
                .map(|p| {
                    p.iter()
                        .zip(&simplex[0])
                        .map(|(a, b)| (a - b).abs())
                        .fold(0.0, f64::max)
                })
                .fold(0.0, f64::max);
            if spread < 1e-14 && size < 1e-10 {
                break;
            }
            let centroid: Vec<f64> = (0..k)
                .map(|j| simplex[..k].iter().map(|p| p[j]).sum::<f64>() / k as f64)
                .collect();
            let along = |t: f64| -> Vec<f64> {
                centroid
                    .iter()
                    .zip(&simplex[k])
                    .map(|(c, w)| c + t * (w - c))
                    .collect()
            };
            let xr = along(-1.0);
            let fr = f(&xr);
            if fr < vals[0] {
                let xe = along(-2.0);
                let fe = f(&xe);
                if fe < fr {
                    simplex[k] = xe;
                    vals[k] = fe;
                } else {
                    simplex[k] = xr;
                    vals[k] = fr;
                }
            } else if fr < vals[k - 1] {
                simplex[k] = xr;
                vals[k] = fr;
            } else {
                let (xc, fc) = if fr < vals[k] {
                    let x = along(-0.5);
                    let v = f(&x);
                    (x, v)
                } else {
                    let x = along(0.5);
                    let v = f(&x);
                    (x, v)
                };
                if fc < vals[k].min(fr) {
                    simplex[k] = xc;
                    vals[k] = fc;
                } else {
                    let best = simplex[0].clone();
                    for i in 1..=k {
                        simplex[i] = simplex[i]
                            .iter()
                            .zip(&best)
                            .map(|(p, b)| b + 0.5 * (p - b))
                            .collect();
                        vals[i] = f(&simplex[i]);
                    }
                }
            }
        }
        let i = (0..=k)
            .min_by(|&a, &b| vals[a].total_cmp(&vals[b]))
            .unwrap_or(0);
        let mut best = simplex[i].clone();
        self.clamp(&mut best);
        let d = self.d(&best);
        (best, d)
    }
}

/// Izgara taraması + yeniden başlatmalı Nelder–Mead.
fn search(p: &Problem) -> (Vec<f64>, f64) {
    let k = p.lo.len();
    let m: usize = match k {
        1 | 2 => 41,
        3 => 21,
        4 => 11,
        _ => 7,
    };
    let total = m.pow(k as u32);
    let mut scored: Vec<(f64, Vec<f64>)> = Vec::with_capacity(total);
    for idx in 0..total {
        let mut rest = idx;
        let z: Vec<f64> = (0..k)
            .map(|j| {
                let i = rest % m;
                rest /= m;
                p.lo[j] + (p.hi[j] - p.lo[j]) * i as f64 / (m - 1) as f64
            })
            .collect();
        scored.push((p.d(&z), z));
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut best = scored[0].clone();
    for (_, start) in scored.iter().take(8) {
        let mut point = start.clone();
        // Kıvrımlı (hedef tepesi) yüzeylerde takılmamak için yeniden başlat.
        for _ in 0..4 {
            let (z, d) = p.nelder_mead(&point);
            let improved = d > best.0 + 1e-15;
            if improved {
                best = (d, z.clone());
            }
            if (z
                .iter()
                .zip(&point)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f64::max))
                < 1e-12
            {
                break;
            }
            point = z;
        }
    }
    (best.1, best.0)
}

/// `responses`: (ad, değerler); `factors`: (ad, değerler); satırlar eksiksiz olmalı.
pub fn optimize_responses(
    responses: &[(String, Vec<f64>)],
    factors: &[(String, Vec<f64>)],
    goals: &[ResponseGoal],
) -> StatResult<OptimizerResult> {
    if responses.is_empty() || responses.len() > 10 || responses.len() != goals.len() {
        return Err(invalid("responses"));
    }
    for g in goals {
        g.validate()?;
    }
    let models = responses
        .iter()
        .map(|(_, y)| rsm::analyze_rsm(y, factors))
        .collect::<StatResult<Vec<_>>>()?;
    let first = &models[0];
    let k = factors.len();
    let mut lo = vec![0.0; k];
    let mut hi = vec![0.0; k];
    for (j, (_, x)) in factors.iter().enumerate() {
        let c = first.centers[j];
        let h = first.half_ranges[j];
        lo[j] = x.iter().map(|v| (v - c) / h).fold(f64::INFINITY, f64::min);
        hi[j] = x
            .iter()
            .map(|v| (v - c) / h)
            .fold(f64::NEG_INFINITY, f64::max);
    }
    let p = Problem {
        models: &models,
        goals,
        lo,
        hi,
    };
    let (z, d) = search(&p);
    let uncode = |j: usize, v: f64| first.centers[j] + v * first.half_ranges[j];
    let outcomes = models
        .iter()
        .zip(goals)
        .zip(responses)
        .map(|((m, g), (name, _))| {
            let fit = predict(m, &z);
            ResponseOutcome {
                name: name.clone(),
                fit,
                desirability: desirability(g, fit),
            }
        })
        .collect();
    const POINTS: usize = 41;
    let profiles = (0..k)
        .map(|j| {
            let zs: Vec<f64> = (0..POINTS)
                .map(|i| p.lo[j] + (p.hi[j] - p.lo[j]) * i as f64 / (POINTS - 1) as f64)
                .collect();
            let at = |v: f64| {
                let mut q = z.clone();
                q[j] = v;
                q
            };
            Profile {
                factor: j,
                x: zs.iter().map(|&v| uncode(j, v)).collect(),
                fits: models
                    .iter()
                    .map(|m| zs.iter().map(|&v| predict(m, &at(v))).collect())
                    .collect(),
                composite: zs.iter().map(|&v| p.d(&at(v))).collect(),
            }
        })
        .collect();
    Ok(OptimizerResult {
        n: responses[0].1.len(),
        factor_names: factors.iter().map(|(n, _)| n.clone()).collect(),
        lower: (0..k).map(|j| uncode(j, p.lo[j])).collect(),
        upper: (0..k).map(|j| uncode(j, p.hi[j])).collect(),
        settings: (0..k).map(|j| uncode(j, z[j])).collect(),
        coded: z,
        responses: outcomes,
        composite: d,
        r_squared: models.iter().map(|m| m.r_squared).collect(),
        profiles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn goal(goal: Goal, lower: Option<f64>, target: f64, upper: Option<f64>) -> ResponseGoal {
        ResponseGoal {
            goal,
            lower,
            target,
            upper,
            weight: 1.0,
            importance: 1.0,
        }
    }

    /// Derringer–Suich (1980) tanımından elle hesaplanan değerler.
    #[test]
    fn desirability_definitions() {
        let mx = goal(Goal::Maximize, Some(10.0), 20.0, None);
        assert_eq!(desirability(&mx, 5.0), 0.0);
        assert!((desirability(&mx, 15.0) - 0.5).abs() < 1e-15);
        assert_eq!(desirability(&mx, 25.0), 1.0);
        let mn = ResponseGoal {
            weight: 2.0,
            ..goal(Goal::Minimize, None, 2.0, Some(6.0))
        };
        assert!((desirability(&mn, 4.0) - 0.25).abs() < 1e-15);
        assert_eq!(desirability(&mn, 1.0), 1.0);
        let tg = goal(Goal::Target, Some(60.0), 64.0, Some(70.0));
        assert!((desirability(&tg, 62.0) - 0.5).abs() < 1e-15);
        assert!((desirability(&tg, 67.0) - 0.5).abs() < 1e-15);
        assert_eq!(desirability(&tg, 71.0), 0.0);
        // D = (0,5³ · 0,8)^(1/4)
        let g = [
            ResponseGoal {
                importance: 3.0,
                ..mx.clone()
            },
            mx,
        ];
        assert!((composite(&g, &[0.5, 0.8]) - (0.125f64 * 0.8).powf(0.25)).abs() < 1e-15);
    }

    /// Montgomery Örnek 11.2 verimi (`rsm` testindeki veri) ve kusursuz
    /// ikinci derece ikinci yanıt y₂ = 65 + 2x₁ − 3x₂ + 1,5x₁² + x₂².
    type Named = Vec<(String, Vec<f64>)>;

    fn data() -> (Named, Named) {
        let a = 2f64.sqrt();
        let x1 = vec![-1., 1., -1., 1., 0., 0., 0., 0., 0., a, -a, 0., 0.];
        let x2 = vec![-1., -1., 1., 1., 0., 0., 0., 0., 0., 0., 0., a, -a];
        let y1 = vec![
            76.5, 78.0, 77.0, 79.5, 79.9, 80.3, 80.0, 79.7, 79.8, 78.4, 75.6, 78.5, 77.0,
        ];
        let y2 = x1
            .iter()
            .zip(&x2)
            .map(|(a, b)| 65.0 + 2.0 * a - 3.0 * b + 1.5 * a * a + b * b)
            .collect();
        (
            vec![("y1".into(), y1), ("y2".into(), y2)],
            vec![("x1".into(), x1), ("x2".into(), x2)],
        )
    }

    /// Tek yanıt en büyüklenirken en iyi nokta durağan noktadır (rsm testi:
    /// (0,38926; 0,30586), ŷ = 80,21244).
    #[test]
    fn single_response_reaches_stationary_point() {
        let (r, f) = data();
        let res = optimize_responses(&r[..1], &f, &[goal(Goal::Maximize, Some(70.0), 85.0, None)])
            .unwrap();
        assert!((res.coded[0] - 0.38926).abs() < 1e-4, "{:?}", res.coded);
        assert!((res.coded[1] - 0.30586).abs() < 1e-4);
        assert!((res.responses[0].fit - 80.21244).abs() < 1e-4);
        assert!((res.composite - (80.21244 - 70.0) / 15.0).abs() < 1e-5);
    }

    /// Referans: SciPy 1.18 `differential_evolution` (tol 1e-12) ardından
    /// Nelder–Mead (xatol 1e-12) ile aynı D fonksiyonunun en büyüğü,
    /// arama kutusu kodlu [−√2, √2]².
    #[test]
    fn two_responses_match_scipy() {
        let (r, f) = data();
        let goals = [
            goal(Goal::Maximize, Some(78.0), 81.0, None),
            goal(Goal::Target, Some(60.0), 64.0, Some(70.0)),
        ];
        let res = optimize_responses(&r, &f, &goals).unwrap();
        assert!(
            (res.composite - 0.8293275891319571).abs() < 1e-6,
            "{}",
            res.composite
        );
        assert!((res.coded[0] - 0.15472021).abs() < 1e-3, "{:?}", res.coded);
        assert!((res.coded[1] - 0.548868).abs() < 1e-3);
        assert!((res.responses[1].fit - 64.0).abs() < 1e-3);

        let mut g2 = goals.clone();
        g2[0].importance = 3.0;
        let res = optimize_responses(&r, &f, &g2).unwrap();
        assert!(
            (res.composite - 0.7669088137494867).abs() < 1e-6,
            "{}",
            res.composite
        );
        assert!((res.coded[0] - 0.26613807).abs() < 1e-3, "{:?}", res.coded);
        assert!((res.coded[1] - 0.43169403).abs() < 1e-3);
        assert_eq!(res.profiles.len(), 2);
        assert_eq!(res.profiles[0].x.len(), 41);
    }

    #[test]
    fn rejects_bad_goals() {
        let (r, f) = data();
        assert!(
            optimize_responses(&r[..1], &f, &[goal(Goal::Maximize, Some(90.0), 85.0, None)])
                .is_err()
        );
        assert!(
            optimize_responses(&r[..1], &f, &[goal(Goal::Target, None, 85.0, Some(90.0))]).is_err()
        );
    }
}
