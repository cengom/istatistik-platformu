//! Genel doğrusal model: kategorik faktörler, iki faktörlü etkileşimler ve
//! sürekli ortak değişkenler (kovaryatlar).
//!
//! Faktörler etki (toplamı sıfır) kodlamasıyla girer: L düzeyli faktör için
//! L − 1 sütun; i. düzey i. sütunda 1, son düzey tüm sütunlarda −1. Bu
//! kodlamayla düzeltilmiş (Tip III) kareler toplamı, terimin sütunları
//! modelden çıkarıldığında artan hata kareler toplamıdır; dengesiz verilerde
//! de geçerlidir. En küçük kareler ortalamaları, diğer faktörlerin etkileri
//! 0'da (düzeylerin eşit ağırlıklı ortalaması), kovaryatlar ortalamalarında
//! hesaplanır.

use serde::{Deserialize, Serialize};

use crate::distributions::{fisher_f, students_t};
use crate::error::{StatError, StatResult};
use crate::numeric::sum;
use crate::regression::Qr;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlmFactor {
    pub name: String,
    pub levels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlmCoefficient {
    /// Terim adı ("Sabit" için boş).
    pub term: String,
    /// Faktör düzeyi ya da etkileşimde "a1 × b1"; kovaryatta boş.
    pub level: String,
    pub estimate: f64,
    pub se: f64,
    pub t: f64,
    pub p_value: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlmRowKind {
    Term,
    Error,
    Total,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlmAnovaRow {
    pub kind: GlmRowKind,
    /// Terim satırında terim adı.
    pub term: String,
    pub df: usize,
    /// Terimlerde düzeltilmiş (Tip III) KT.
    pub ss: f64,
    pub ms: f64,
    pub f: Option<f64>,
    pub p_value: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LsMean {
    pub factor: usize,
    pub level: String,
    pub mean: f64,
    pub se: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlmResult {
    pub n: usize,
    pub factors: Vec<GlmFactor>,
    pub covariates: Vec<String>,
    pub interactions: bool,
    pub coefficients: Vec<GlmCoefficient>,
    pub anova: Vec<GlmAnovaRow>,
    pub s: f64,
    pub r_squared: f64,
    pub adj_r_squared: f64,
    pub pred_r_squared: Option<f64>,
    pub means: Vec<LsMean>,
}

/// Sayı gibi okunan düzeyler sayısal, diğerleri alfabetik sıralanır.
pub fn sorted_levels(values: &[String]) -> Vec<String> {
    let mut levels = values.to_vec();
    levels.sort_by(|a, b| match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => x.total_cmp(&y),
        _ => a.cmp(b),
    });
    levels.dedup();
    levels
}

/// Modeldeki bir terim ve tasarım matrisindeki sütunları.
struct Term {
    name: String,
    columns: Vec<usize>,
}

/// `factors`: (ad, düzey etiketleri); `covariates`: (ad, değerler).
pub fn fit_glm(
    y: &[f64],
    factors: &[(String, Vec<String>)],
    covariates: &[(String, Vec<f64>)],
    interactions: bool,
) -> StatResult<GlmResult> {
    let n = y.len();
    if factors.is_empty() && covariates.is_empty() {
        return Err(StatError::InvalidArgument {
            name: "empty model".into(),
        });
    }
    for len in factors
        .iter()
        .map(|f| f.1.len())
        .chain(covariates.iter().map(|c| c.1.len()))
    {
        if len != n {
            return Err(StatError::LengthMismatch {
                expected: n,
                got: len,
            });
        }
    }
    let infos: Vec<GlmFactor> = factors
        .iter()
        .map(|(name, v)| GlmFactor {
            name: name.clone(),
            levels: sorted_levels(v),
        })
        .collect();
    for f in &infos {
        if f.levels.len() < 2 {
            return Err(StatError::InvalidArgument {
                name: format!("factor {} has a single level", f.name),
            });
        }
    }
    // Her faktörün etki kodlu sütunları ve sütun etiketleri.
    let coded: Vec<Vec<Vec<f64>>> = factors
        .iter()
        .zip(&infos)
        .map(|((_, v), info)| {
            let last = info.levels.len() - 1;
            (0..last)
                .map(|j| {
                    v.iter()
                        .map(|lab| {
                            let i = info.levels.iter().position(|l| l == lab).unwrap_or(0);
                            if i == j {
                                1.0
                            } else if i == last {
                                -1.0
                            } else {
                                0.0
                            }
                        })
                        .collect()
                })
                .collect()
        })
        .collect();

    let mut cols: Vec<Vec<f64>> = vec![vec![1.0; n]];
    let mut labels: Vec<(String, String)> = vec![(String::new(), String::new())];
    let mut terms: Vec<Term> = Vec::new();
    for (fi, info) in infos.iter().enumerate() {
        let start = cols.len();
        for (j, c) in coded[fi].iter().enumerate() {
            cols.push(c.clone());
            labels.push((info.name.clone(), info.levels[j].clone()));
        }
        terms.push(Term {
            name: info.name.clone(),
            columns: (start..cols.len()).collect(),
        });
    }
    if interactions {
        for a in 0..infos.len() {
            for b in a + 1..infos.len() {
                let start = cols.len();
                for (ja, ca) in coded[a].iter().enumerate() {
                    for (jb, cb) in coded[b].iter().enumerate() {
                        cols.push(ca.iter().zip(cb).map(|(p, q)| p * q).collect());
                        labels.push((
                            format!("{} × {}", infos[a].name, infos[b].name),
                            format!("{} × {}", infos[a].levels[ja], infos[b].levels[jb]),
                        ));
                    }
                }
                terms.push(Term {
                    name: format!("{} × {}", infos[a].name, infos[b].name),
                    columns: (start..cols.len()).collect(),
                });
            }
        }
    }
    for (name, v) in covariates {
        if v.iter().any(|x| !x.is_finite()) {
            return Err(StatError::InvalidArgument {
                name: "non-finite value".into(),
            });
        }
        terms.push(Term {
            name: name.clone(),
            columns: vec![cols.len()],
        });
        cols.push(v.clone());
        labels.push((name.clone(), String::new()));
    }
    let p = cols.len();
    if n <= p {
        return Err(StatError::NotEnoughData {
            needed: p + 1,
            got: n,
        });
    }

    let sse_of = |cs: &[Vec<f64>]| -> StatResult<(Qr, Vec<f64>, f64)> {
        let qr = Qr::new(cs)?;
        let b = qr.solve(y);
        let sse = sum((0..n).map(|r| {
            let e = y[r] - sum(cs.iter().zip(&b).map(|(c, bi)| c[r] * bi));
            e * e
        }));
        Ok((qr, b, sse))
    };
    let (qr, b, sse) = sse_of(&cols)?;
    let df_e = n - p;
    let mse = sse / df_e as f64;
    let ybar = sum(y.iter().copied()) / n as f64;
    let sst = sum(y.iter().map(|v| (v - ybar) * (v - ybar)));
    let inv_diag = qr.xtx_inv_diag();
    let two_sided = |t: f64| {
        students_t::sf(t.abs(), df_e as f64)
            .map(|q| (2.0 * q).min(1.0))
            .unwrap_or(f64::NAN)
    };
    let coefficients = b
        .iter()
        .enumerate()
        .map(|(j, &est)| {
            let se = (mse * inv_diag[j]).sqrt();
            let t = est / se;
            GlmCoefficient {
                term: labels[j].0.clone(),
                level: labels[j].1.clone(),
                estimate: est,
                se,
                t,
                p_value: two_sided(t),
            }
        })
        .collect();

    let mut anova = Vec::with_capacity(terms.len() + 2);
    for term in &terms {
        let reduced: Vec<Vec<f64>> = cols
            .iter()
            .enumerate()
            .filter(|(j, _)| !term.columns.contains(j))
            .map(|(_, c)| c.clone())
            .collect();
        let (_, _, sse_r) = sse_of(&reduced)?;
        let df = term.columns.len();
        let ss = (sse_r - sse).max(0.0);
        let ms = ss / df as f64;
        let f = ms / mse;
        anova.push(GlmAnovaRow {
            kind: GlmRowKind::Term,
            term: term.name.clone(),
            df,
            ss,
            ms,
            f: Some(f),
            p_value: fisher_f::sf(f, df as f64, df_e as f64).ok(),
        });
    }
    anova.push(GlmAnovaRow {
        kind: GlmRowKind::Error,
        term: String::new(),
        df: df_e,
        ss: sse,
        ms: mse,
        f: None,
        p_value: None,
    });
    anova.push(GlmAnovaRow {
        kind: GlmRowKind::Total,
        term: String::new(),
        df: n - 1,
        ss: sst,
        ms: sst / (n - 1) as f64,
        f: None,
        p_value: None,
    });

    // c'(XᵀX)⁻¹c = ‖R⁻ᵀc‖².
    let quad = |c: &[f64]| sum(qr.forward_substitute_rt(c).iter().map(|v| v * v));
    let fitted: Vec<f64> = (0..n)
        .map(|r| sum(cols.iter().zip(&b).map(|(c, bi)| c[r] * bi)))
        .collect();
    let mut press = 0.0;
    let mut press_ok = true;
    for r in 0..n {
        let row: Vec<f64> = cols.iter().map(|c| c[r]).collect();
        let h = quad(&row);
        if h >= 1.0 - 1e-10 {
            press_ok = false;
            break;
        }
        let e = (y[r] - fitted[r]) / (1.0 - h);
        press += e * e;
    }

    let cov_start = p - covariates.len();
    let cov_means: Vec<f64> = covariates
        .iter()
        .map(|(_, v)| sum(v.iter().copied()) / n as f64)
        .collect();
    let mut means = Vec::new();
    for (fi, info) in infos.iter().enumerate() {
        let term_cols = &terms[fi].columns;
        let last = info.levels.len() - 1;
        for (li, level) in info.levels.iter().enumerate() {
            let mut c = vec![0.0; p];
            c[0] = 1.0;
            for (k, &col) in term_cols.iter().enumerate() {
                c[col] = if li == last {
                    -1.0
                } else if k == li {
                    1.0
                } else {
                    0.0
                };
            }
            for (k, m) in cov_means.iter().enumerate() {
                c[cov_start + k] = *m;
            }
            means.push(LsMean {
                factor: fi,
                level: level.clone(),
                mean: sum(c.iter().zip(&b).map(|(ci, bi)| ci * bi)),
                se: (mse * quad(&c)).sqrt(),
            });
        }
    }

    Ok(GlmResult {
        n,
        factors: infos,
        covariates: covariates.iter().map(|c| c.0.clone()).collect(),
        interactions,
        coefficients,
        anova,
        s: mse.sqrt(),
        r_squared: 1.0 - sse / sst,
        adj_r_squared: 1.0 - mse / (sst / (n - 1) as f64),
        pred_r_squared: press_ok.then(|| 1.0 - press / sst),
        means,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1e-300), "{a} != {b}");
    }

    /// Dengesiz iki faktörlü veri (3 × 2 düzey, hücre sayıları 2–4) ve bir
    /// kovaryat. Beklenen değerler statsmodels 0.15:
    /// `ols("y ~ C(A,Sum)*C(B,Sum) + x")` parametreleri, `bse`, `pvalues`,
    /// `anova_lm(typ=3)`, PRESS (hat köşegeni) ve `cov_params` ile
    /// c'b ± √(c'Σc) en küçük kareler ortalamaları.
    type Data = (
        Vec<f64>,
        Vec<(String, Vec<String>)>,
        Vec<(String, Vec<f64>)>,
    );

    fn data() -> Data {
        let a = "a1 a2 a3 a1 a2 a3 a1 a2 a3 a1 a2 a3 a1 a2 a1 a3 a2 a1";
        let b = "b1 b1 b1 b2 b2 b2 b1 b1 b1 b2 b2 b2 b1 b2 b2 b1 b1 b1";
        let x = vec![
            5.1, 4.8, 6.2, 5.5, 5.0, 4.4, 6.1, 5.7, 5.2, 4.9, 6.3, 5.8, 5.3, 4.6, 6.0, 5.4, 5.9,
            4.7,
        ];
        let y = vec![
            12.3, 14.1, 15.8, 13.0, 15.2, 16.9, 13.5, 15.0, 15.1, 12.4, 17.3, 18.0, 12.9, 14.6,
            14.2, 15.5, 15.7, 11.6,
        ];
        let split = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        (
            y,
            vec![("A".into(), split(a)), ("B".into(), split(b))],
            vec![("x".into(), x)],
        )
    }

    #[test]
    fn matches_statsmodels_type3() {
        let (y, f, c) = data();
        let r = fit_glm(&y, &f, &c, true).unwrap();
        // Sütun sırası: sabit, A[a1], A[a2], B[b1], A×B[a1×b1], A×B[a2×b1], x.
        let est = [
            8.096695870687292,
            -2.014045096441187,
            0.4151215702254828,
            -0.6678382233088833,
            0.46067644661776785,
            0.17916666666666492,
            1.264058679706554,
        ];
        let se = [
            0.7355131743702124,
            0.10377414008706433,
            0.10710393855552974,
            0.07733223400906554,
            0.10621596211485816,
            0.1070932516727895,
            0.1361679553621273,
        ];
        let p = [
            2.8086266360342094e-07,
            7.375460120733438e-10,
            0.002581648669311188,
            3.1337479853255627e-06,
            0.001180360881530048,
            0.12249615724794996,
            1.5466331875069113e-06,
        ];
        for (k, coef) in r.coefficients.iter().enumerate() {
            close(coef.estimate, est[k], 1e-9);
            close(coef.se, se[k], 1e-9);
            close(coef.p_value, p[k], 1e-6);
        }
        assert_eq!(r.coefficients[4].level, "a1 × b1");
        let ss = [
            40.35283965893295,
            7.541075838490418,
            3.357593075397737,
            8.713577832109555,
        ];
        let fv = [
            199.54103879926345,
            74.57983721565904,
            16.602985460076898,
            86.17566381812108,
        ];
        let pv = [
            2.2744187567802755e-09,
            3.1337479853255593e-06,
            0.00047589882578783307,
            1.546633187506912e-06,
        ];
        for k in 0..4 {
            close(r.anova[k].ss, ss[k], 1e-9);
            close(r.anova[k].f.unwrap(), fv[k], 1e-9);
            close(r.anova[k].p_value.unwrap(), pv[k], 1e-6);
        }
        assert_eq!(r.anova[2].term, "A × B");
        close(r.anova[4].ss, 1.1122555012224906, 1e-9);
        assert_eq!(r.anova[4].df, 11);
        close(r.s, 0.3179844909343408, 1e-10);
        close(r.r_squared, 0.9796159534276094, 1e-12);
        close(r.adj_r_squared, 0.9684973825699419, 1e-12);
        close(r.pred_r_squared.unwrap(), 0.9320589078174042, 1e-9);
        let lsm = [
            (12.88749999999972, 0.12143233329405007),
            (15.31666666666639, 0.12981662481796552),
            (16.500468622656612, 0.1452103543181688),
            (14.233706873132025, 0.10195771934552034),
            (15.569383319749791, 0.11520753254447609),
        ];
        for (m, (mean, s)) in r.means.iter().zip(lsm) {
            close(m.mean, mean, 1e-10);
            close(m.se, s, 1e-9);
        }
    }

    #[test]
    fn numeric_levels_sort_numerically() {
        let v: Vec<String> = ["10", "9", "100", "9"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(sorted_levels(&v), vec!["9", "10", "100"]);
    }

    #[test]
    fn rejects_single_level() {
        let y = vec![1.0, 2.0, 3.0];
        let f = vec![("A".to_string(), vec!["a".to_string(); 3])];
        assert!(fit_glm(&y, &f, &[], false).is_err());
    }
}
