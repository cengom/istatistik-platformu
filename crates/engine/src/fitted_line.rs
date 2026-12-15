//! Uydurulmuş doğru grafiği: tek tahminci, doğrusal / ikinci / üçüncü derece
//! polinom, ortalama için güven ve yeni gözlem için tahmin bantları.
//!
//! Sayısal kararlılık için x ortalamasına göre merkezlenmiş kuvvetlerle
//! Householder QR ile çözülür; katsayılar sonra binom açılımıyla ham x
//! cinsine çevrilir. Bant: ŷ ± t·s·√(h) (güven), ŷ ± t·s·√(1 + h) (tahmin);
//! h = x₀ᵀ(XᵀX)⁻¹x₀ = ‖R⁻ᵀx₀‖².

use serde::{Deserialize, Serialize};

use crate::distributions::{fisher_f, students_t};
use crate::error::{StatError, StatResult};
use crate::numeric::sum;
use crate::regression::Qr;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BandPoint {
    pub x: f64,
    pub fit: f64,
    pub ci_lower: f64,
    pub ci_upper: f64,
    pub pi_lower: f64,
    pub pi_upper: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FittedLineResult {
    pub order: usize,
    pub n: usize,
    pub confidence: f64,
    /// Ham x cinsinden katsayılar: b₀ + b₁x + b₂x² + b₃x³.
    pub coefficients: Vec<f64>,
    pub s: f64,
    pub r_squared: f64,
    pub adj_r_squared: f64,
    pub f: f64,
    pub df_regression: usize,
    pub df_error: usize,
    pub p_value: f64,
    pub points: Vec<(f64, f64)>,
    pub band: Vec<BandPoint>,
}

struct Fit {
    qr: Qr,
    beta_c: Vec<f64>,
    xm: f64,
    order: usize,
    s: f64,
    t: f64,
}

impl Fit {
    fn row(&self, x0: f64) -> Vec<f64> {
        let d = x0 - self.xm;
        (0..=self.order).map(|j| d.powi(j as i32)).collect()
    }

    fn band(&self, x0: f64) -> BandPoint {
        let row = self.row(x0);
        let fit = sum(row.iter().zip(&self.beta_c).map(|(a, b)| a * b));
        let v = self.qr.forward_substitute_rt(&row);
        let h = sum(v.iter().map(|t| t * t));
        let ci = self.t * self.s * h.sqrt();
        let pi = self.t * self.s * (1.0 + h).sqrt();
        BandPoint {
            x: x0,
            fit,
            ci_lower: fit - ci,
            ci_upper: fit + ci,
            pi_lower: fit - pi,
            pi_upper: fit + pi,
        }
    }
}

fn binom(n: usize, k: usize) -> f64 {
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

/// `x`, `y`: eşleşmiş tam gözlemler; `order`: 1–3.
pub fn fitted_line(
    x: &[f64],
    y: &[f64],
    order: usize,
    confidence: f64,
) -> StatResult<FittedLineResult> {
    if !(1..=3).contains(&order) {
        return Err(StatError::InvalidArgument {
            name: "order".into(),
        });
    }
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(StatError::InvalidArgument {
            name: "confidence".into(),
        });
    }
    if x.len() != y.len() {
        return Err(StatError::LengthMismatch {
            expected: x.len(),
            got: y.len(),
        });
    }
    let n = x.len();
    let p = order + 1;
    if n < p + 1 {
        return Err(StatError::NotEnoughData {
            needed: p + 1,
            got: n,
        });
    }
    let xm = sum(x.iter().copied()) / n as f64;
    let cols: Vec<Vec<f64>> = (0..p)
        .map(|j| x.iter().map(|v| (v - xm).powi(j as i32)).collect())
        .collect();
    let qr = Qr::new(&cols)?;
    let beta_c = qr.solve(y);
    let fitted: Vec<f64> = (0..n)
        .map(|i| sum((0..p).map(|j| cols[j][i] * beta_c[j])))
        .collect();
    let sse = sum(y.iter().zip(&fitted).map(|(a, b)| (a - b) * (a - b)));
    let ym = sum(y.iter().copied()) / n as f64;
    let sst = sum(y.iter().map(|v| (v - ym) * (v - ym)));
    let df_error = n - p;
    let s = (sse / df_error as f64).sqrt();
    let r_squared = 1.0 - sse / sst;
    let adj_r_squared = 1.0 - (sse / df_error as f64) / (sst / (n - 1) as f64);
    let ssr = sst - sse;
    let f = (ssr / order as f64) / (sse / df_error as f64);
    let p_value = fisher_f::sf(f, order as f64, df_error as f64)?;
    // Merkezli katsayıları ham x'e çevir: (x − m)^j = Σ C(j,k) x^k (−m)^(j−k).
    let mut coefficients = vec![0.0; p];
    for (j, b) in beta_c.iter().enumerate() {
        for (k, c) in coefficients.iter_mut().enumerate().take(j + 1) {
            *c += b * binom(j, k) * (-xm).powi((j - k) as i32);
        }
    }
    let t = students_t::quantile(0.5 + confidence / 2.0, df_error as f64)?;
    let model = Fit {
        qr,
        beta_c,
        xm,
        order,
        s,
        t,
    };
    let lo = x.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = x.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let steps = 100;
    let band = (0..=steps)
        .map(|i| model.band(lo + (hi - lo) * i as f64 / steps as f64))
        .collect();
    Ok(FittedLineResult {
        order,
        n,
        confidence,
        coefficients,
        s,
        r_squared,
        adj_r_squared,
        f,
        df_regression: order,
        df_error,
        p_value,
        points: x.iter().copied().zip(y.iter().copied()).collect(),
        band,
    })
}

/// Tek noktada uyum ve bantlar (testler ve dışa açık kullanım için).
pub fn predict(
    x: &[f64],
    y: &[f64],
    order: usize,
    confidence: f64,
    x0: f64,
) -> StatResult<BandPoint> {
    let r = fitted_line(x, y, order, confidence)?;
    let n = x.len();
    let xm = sum(x.iter().copied()) / n as f64;
    let cols: Vec<Vec<f64>> = (0..=order)
        .map(|j| x.iter().map(|v| (v - xm).powi(j as i32)).collect())
        .collect();
    let qr = Qr::new(&cols)?;
    let beta_c = qr.solve(y);
    let t = students_t::quantile(0.5 + confidence / 2.0, r.df_error as f64)?;
    Ok(Fit {
        qr,
        beta_c,
        xm,
        order,
        s: r.s,
        t,
    }
    .band(x0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1e-300), "{a} != {b}");
    }

    const X: [f64; 15] = [
        1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0, 5.5, 6.0, 6.5, 7.0, 7.5, 8.0,
    ];
    const Y: [f64; 15] = [
        2.9, 3.6, 4.1, 5.2, 5.4, 6.6, 6.9, 7.3, 8.4, 8.3, 8.9, 9.6, 9.4, 10.1, 10.0,
    ];

    /// Referans: statsmodels 0.15 `OLS(y, [1, x]).fit()` (params, √scale,
    /// rsquared, rsquared_adj, fvalue, f_pvalue) ve
    /// `get_prediction([1, 4.2]).summary_frame(alpha=0.05)`.
    #[test]
    fn linear_matches_statsmodels() {
        let r = fitted_line(&X, &Y, 1, 0.95).unwrap();
        close(r.coefficients[0], 2.3497619047619045, 1e-12);
        close(r.coefficients[1], 1.0585714285714287, 1e-12);
        close(r.s, 0.44697190379696444, 1e-12);
        close(r.r_squared, 0.9679506917446632, 1e-12);
        close(r.adj_r_squared, 0.9654853603404066, 1e-12);
        close(r.f, 392.62497937331545, 1e-10);
        close(r.p_value, 4.271351195030633e-11, 1e-6);
        let b = predict(&X, &Y, 1, 0.95, 4.2).unwrap();
        close(b.fit, 6.795761904761905, 1e-12);
        close(b.ci_lower, 6.5440461309174776, 1e-10);
        close(b.ci_upper, 7.047477678606333, 1e-10);
        close(b.pi_lower, 5.797868765960368, 1e-10);
        close(b.pi_upper, 7.793655043563442, 1e-10);
        assert_eq!(r.band.len(), 101);
    }

    /// Referans: statsmodels 0.15 `OLS(y, [1, x, x²])`, aynı çıktılar.
    #[test]
    fn quadratic_matches_statsmodels() {
        let r = fitted_line(&X, &Y, 2, 0.95).unwrap();
        close(r.coefficients[0], 1.0120329670329613, 1e-10);
        close(r.coefficients[1], 1.8311635423400108, 1e-11);
        close(r.coefficients[2], -0.08584356819650907, 1e-10);
        close(r.s, 0.24103702460659468, 1e-12);
        close(r.r_squared, 0.9913967286669387, 1e-12);
        close(r.f, 691.409132842612, 1e-10);
        close(r.p_value, 4.0549146773586335e-13, 1e-6);
        let b = predict(&X, &Y, 2, 0.95, 4.2).unwrap();
        close(b.fit, 7.188639301874588, 1e-12);
        close(b.ci_lower, 6.985789695661243, 1e-10);
        close(b.ci_upper, 7.391488908087933, 1e-10);
        close(b.pi_lower, 6.625650596008989, 1e-10);
        close(b.pi_upper, 7.7516280077401865, 1e-10);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(fitted_line(&X, &Y, 4, 0.95).is_err());
        assert!(fitted_line(&X[..2], &Y[..2], 1, 0.95).is_err());
    }
}
