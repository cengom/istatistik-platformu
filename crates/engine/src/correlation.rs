//! Korelasyon: Pearson ve Spearman, eksik değerlerde ikili (pairwise) silme.
//!
//! - Pearson r iki geçişli merkezlenmiş toplamlarla hesaplanır.
//! - Test: t = r·√((n−2)/(1−r²)), sd = n−2, iki yönlü.
//! - Pearson güven aralığı Fisher z dönüşümüyle: tanh(atanh r ± z·1/√(n−3)).
//! - Spearman ρ, ortalama sıralar (bağlarda ortalama) üzerinde Pearson r'dir;
//!   p değeri aynı t yaklaşımıyla, güven aralığı Fieller–Hartley–Pearson
//!   (1957) standart hatasıyla: √(1,06/(n−3)).

use serde::{Deserialize, Serialize};

use crate::distributions::{normal, students_t};
use crate::error::{StatError, StatResult};
use crate::numeric::sum;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CorrelationMethod {
    #[default]
    Pearson,
    Spearman,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorrelationPair {
    /// Sütun sıraları (i < j).
    pub i: usize,
    pub j: usize,
    pub n: usize,
    pub r: f64,
    /// n < 3 ise `None`.
    pub p_value: Option<f64>,
    /// n < 4 ise `None`.
    pub lower: Option<f64>,
    pub upper: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorrelationResult {
    pub method: CorrelationMethod,
    pub confidence: f64,
    pub pairs: Vec<CorrelationPair>,
    /// Tam iki sütunda saçılım grafiği için ortak tam gözlemler (x, y).
    pub points: Option<Vec<(f64, f64)>>,
}

/// Ortalama sıralar (bağlarda ortalama).
fn ranks(values: &[f64]) -> Vec<f64> {
    let mut idx: Vec<usize> = (0..values.len()).collect();
    idx.sort_by(|&a, &b| values[a].total_cmp(&values[b]));
    let mut out = vec![0.0; values.len()];
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && values[idx[j + 1]] == values[idx[i]] {
            j += 1;
        }
        let r = (i + j) as f64 / 2.0 + 1.0;
        for &k in &idx[i..=j] {
            out[k] = r;
        }
        i = j + 1;
    }
    out
}

/// Pearson r; sabit sütunda tanımsızdır.
pub fn pearson_r(x: &[f64], y: &[f64]) -> StatResult<f64> {
    let n = x.len() as f64;
    let mx = sum(x.iter().copied()) / n;
    let my = sum(y.iter().copied()) / n;
    let sxy = sum(x.iter().zip(y).map(|(a, b)| (a - mx) * (b - my)));
    let sxx = sum(x.iter().map(|a| (a - mx) * (a - mx)));
    let syy = sum(y.iter().map(|b| (b - my) * (b - my)));
    if sxx <= 0.0 || syy <= 0.0 {
        return Err(StatError::InvalidArgument {
            name: "correlation is undefined for a constant column".into(),
        });
    }
    Ok((sxy / (sxx * syy).sqrt()).clamp(-1.0, 1.0))
}

/// (r, p, alt sınır, üst sınır).
type PairStats = (f64, Option<f64>, Option<f64>, Option<f64>);

fn pair(x: &[f64], y: &[f64], method: CorrelationMethod, confidence: f64) -> StatResult<PairStats> {
    let n = x.len();
    if n < 2 {
        return Err(StatError::NotEnoughData { needed: 2, got: n });
    }
    let r = match method {
        CorrelationMethod::Pearson => pearson_r(x, y)?,
        CorrelationMethod::Spearman => pearson_r(&ranks(x), &ranks(y))?,
    };
    let nf = n as f64;
    let p = if n >= 3 {
        let df = nf - 2.0;
        if r.abs() >= 1.0 {
            Some(0.0)
        } else {
            let t = r * (df / (1.0 - r * r)).sqrt();
            Some((2.0 * students_t::sf(t.abs(), df)?).min(1.0))
        }
    } else {
        None
    };
    let (lo, hi) = if n >= 4 {
        if r.abs() >= 1.0 {
            (Some(r), Some(r))
        } else {
            let z = normal::quantile(0.5 + confidence / 2.0)?;
            let var = match method {
                CorrelationMethod::Pearson => 1.0,
                CorrelationMethod::Spearman => 1.06,
            } / (nf - 3.0);
            let c = r.atanh();
            let d = z * var.sqrt();
            (Some((c - d).tanh()), Some((c + d).tanh()))
        }
    } else {
        (None, None)
    };
    Ok((r, p, lo, hi))
}

/// Tüm sütun çiftleri için korelasyon. Her çift kendi ortak tam gözlemleriyle
/// hesaplanır.
pub fn correlation(
    columns: &[Vec<Option<f64>>],
    method: CorrelationMethod,
    confidence: f64,
) -> StatResult<CorrelationResult> {
    if columns.len() < 2 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: columns.len(),
        });
    }
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(StatError::InvalidArgument {
            name: "confidence".into(),
        });
    }
    let mut pairs = Vec::new();
    let mut points = None;
    for i in 0..columns.len() {
        for j in i + 1..columns.len() {
            let (x, y): (Vec<f64>, Vec<f64>) = columns[i]
                .iter()
                .zip(&columns[j])
                .filter_map(|(a, b)| Some(((*a)?, (*b)?)))
                .unzip();
            let (r, p_value, lower, upper) = pair(&x, &y, method, confidence)?;
            if columns.len() == 2 {
                points = Some(x.iter().copied().zip(y.iter().copied()).collect());
            }
            pairs.push(CorrelationPair {
                i,
                j,
                n: x.len(),
                r,
                p_value,
                lower,
                upper,
            });
        }
    }
    Ok(CorrelationResult {
        method,
        confidence,
        pairs,
        points,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1e-300), "{a} != {b}");
    }

    fn col(v: &[f64]) -> Vec<Option<f64>> {
        v.iter().map(|x| Some(*x)).collect()
    }

    const X: [f64; 12] = [2.1, 3.4, 1.9, 5.6, 4.4, 3.3, 6.1, 2.8, 4.9, 5.2, 3.9, 4.1];
    const Y: [f64; 12] = [
        11.2, 13.9, 10.8, 17.5, 15.1, 13.0, 18.9, 12.4, 16.6, 16.0, 14.6, 13.1,
    ];
    const Z: [f64; 12] = [7., 5., 8., 3., 4., 6., 2., 7., 3., 3., 5., 4.];

    /// Referans: SciPy 1.18 `pearsonr(...)` (statistic, pvalue,
    /// confidence_interval(0.95)) ve `spearmanr(...)` (statistic, pvalue).
    #[test]
    fn matches_scipy_matrix() {
        let cols = [col(&X), col(&Y), col(&Z)];
        let p = correlation(&cols, CorrelationMethod::Pearson, 0.95).unwrap();
        let s = correlation(&cols, CorrelationMethod::Spearman, 0.95).unwrap();
        // (r, p, alt, üst, ρ, p_ρ) sırasıyla (x,y), (x,z), (y,z)
        let refs = [
            (
                0.9708976888803894,
                1.5656889297107005e-07,
                0.8965579289930116,
                0.9920367006990433,
                0.9720279720279721,
                1.2868115751495027e-07,
            ),
            (
                -0.9756500938338204,
                6.471870004177213e-08,
                -0.993348756361047,
                -0.9129136048157902,
                -0.9876864257062945,
                2.1839234614997737e-09,
            ),
            (
                -0.9348637757990995,
                8.272234525157815e-06,
                -0.9819368164231669,
                -0.7788082083975093,
                -0.9593656679799492,
                8.148438191859018e-07,
            ),
        ];
        for (k, (r, pv, lo, hi, rho, prho)) in refs.iter().enumerate() {
            let a = &p.pairs[k];
            close(a.r, *r, 1e-12);
            close(a.p_value.unwrap(), *pv, 1e-7);
            close(a.lower.unwrap(), *lo, 1e-9);
            close(a.upper.unwrap(), *hi, 1e-9);
            let b = &s.pairs[k];
            close(b.r, *rho, 1e-12);
            close(b.p_value.unwrap(), *prho, 1e-7);
        }
        assert_eq!((p.pairs[2].i, p.pairs[2].j), (1, 2));
        assert!(p.points.is_none());
    }

    /// Eksik değer ikili silinir (x[3] eksik, n = 11). Referans: SciPy 1.18
    /// pearsonr/spearmanr 11 ortak gözlemde. Spearman aralığı Fieller,
    /// Hartley ve Pearson (1957, Biometrika 44) SH'si √(1,06/(n−3)) ile
    /// elle hesaplandı: tanh(atanh ρ ± 1,959964·SH).
    #[test]
    fn pairwise_deletion_and_spearman_interval() {
        let w = [1.0, 0.4, 2.2, 1.5, 0.9, 1.8, 1.1, 0.7, 2.0, 1.3, 1.6, 0.5];
        let mut x = col(&X);
        x[3] = None;
        let cols = [x, col(&w)];
        let p = correlation(&cols, CorrelationMethod::Pearson, 0.95).unwrap();
        let a = &p.pairs[0];
        assert_eq!(a.n, 11);
        close(a.r, -0.07727976562558475, 1e-12);
        close(a.p_value.unwrap(), 0.8213245368842427, 1e-9);
        close(a.lower.unwrap(), -0.6471538894832691, 1e-9);
        close(a.upper.unwrap(), 0.5479995195421805, 1e-9);
        assert_eq!(p.points.as_ref().unwrap().len(), 11);
        let s = correlation(&cols, CorrelationMethod::Spearman, 0.95).unwrap();
        let b = &s.pairs[0];
        close(b.r, -0.045454545454545456, 1e-12);
        close(b.p_value.unwrap(), 0.8944269969053026, 1e-9);
        close(b.lower.unwrap(), -0.6404424717161021, 1e-9);
        close(b.upper.unwrap(), 0.5836309459559224, 1e-9);
    }

    #[test]
    fn rejects_constant_and_single_column() {
        assert!(correlation(&[col(&X)], CorrelationMethod::Pearson, 0.95).is_err());
        let c = col(&[1.0; 12]);
        assert!(correlation(&[col(&X), c], CorrelationMethod::Pearson, 0.95).is_err());
    }
}
