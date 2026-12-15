//! İkili lojistik regresyon (logit bağlantısı), en çok olabilirlik.
//!
//! Tahmin yinelemeli yeniden ağırlıklı en küçük karelerle (IRLS) yapılır;
//! her adımda ağırlıklı sistem Householder QR ile çözülür. Standart hatalar
//! (XᵀWX)⁻¹'in köşegeninden, katsayı testleri Wald z testidir. Model testi
//! olabilirlik oranı G = 2(ℓ − ℓ₀), sd = tahminci sayısı. Sözde R² McFadden
//! tanımıdır: 1 − ℓ/ℓ₀. Olasılık oranı (odds ratio) exp(β), aralığı
//! exp(β ± z·SH).

use serde::{Deserialize, Serialize};

use crate::distributions::{chi_squared, normal};
use crate::error::{StatError, StatResult};
use crate::regression::Qr;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogisticCoefficient {
    /// Sabit terim için `None`, aksi hâlde tahminci sırası.
    pub predictor: Option<usize>,
    pub estimate: f64,
    pub se: f64,
    pub z: f64,
    pub p_value: f64,
    /// Sabitte `None`.
    pub odds_ratio: Option<f64>,
    pub or_lower: Option<f64>,
    pub or_upper: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogisticResult {
    pub n: usize,
    /// Olay (1) sayısı.
    pub events: usize,
    pub confidence: f64,
    pub coefficients: Vec<LogisticCoefficient>,
    pub log_likelihood: f64,
    pub null_log_likelihood: f64,
    pub deviance: f64,
    /// Olabilirlik oranı ki-kare istatistiği, sd'si ve p değeri.
    pub g: f64,
    pub g_df: usize,
    pub g_p_value: f64,
    pub mcfadden_r2: f64,
    pub aic: f64,
    pub iterations: usize,
    /// 0,5 eşiğiyle sınıflandırma: [[gerçek 0 → tahmin 0, tahmin 1],
    /// [gerçek 1 → tahmin 0, tahmin 1]].
    pub classification: [[usize; 2]; 2],
    /// Tek tahmincide uydurulan olasılık eğrisi (x, p).
    pub curve: Option<Vec<(f64, f64)>>,
    /// Tek tahmincide veri noktaları (x, y).
    pub points: Option<Vec<(f64, f64)>>,
}

fn sigmoid(eta: f64) -> f64 {
    if eta >= 0.0 {
        1.0 / (1.0 + (-eta).exp())
    } else {
        let e = eta.exp();
        e / (1.0 + e)
    }
}

/// ln(1 + e^η) kararlı biçimde.
fn log1pexp(eta: f64) -> f64 {
    if eta > 0.0 {
        eta + (-eta).exp().ln_1p()
    } else {
        eta.exp().ln_1p()
    }
}

fn log_likelihood(y: &[f64], eta: &[f64]) -> f64 {
    y.iter().zip(eta).map(|(yi, e)| yi * e - log1pexp(*e)).sum()
}

/// `y`: 0/1 yanıt; `predictors`: tahminci sütunları (sabit terim eklenir).
pub fn logistic_regression(
    y: &[f64],
    predictors: &[Vec<f64>],
    confidence: f64,
) -> StatResult<LogisticResult> {
    let n = y.len();
    let p = predictors.len() + 1;
    if predictors.iter().any(|x| x.len() != n) {
        return Err(StatError::LengthMismatch {
            expected: n,
            got: predictors
                .iter()
                .map(Vec::len)
                .find(|&l| l != n)
                .unwrap_or(0),
        });
    }
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(StatError::InvalidArgument {
            name: "confidence".into(),
        });
    }
    if y.iter().any(|v| *v != 0.0 && *v != 1.0) {
        return Err(StatError::InvalidArgument {
            name: "response must be 0/1".into(),
        });
    }
    if n < p + 1 {
        return Err(StatError::NotEnoughData {
            needed: p + 1,
            got: n,
        });
    }
    let events = y.iter().filter(|v| **v == 1.0).count();
    if events == 0 || events == n {
        return Err(StatError::InvalidArgument {
            name: "response has a single level".into(),
        });
    }

    let mut cols: Vec<Vec<f64>> = Vec::with_capacity(p);
    cols.push(vec![1.0; n]);
    cols.extend(predictors.iter().cloned());
    let linear = |beta: &[f64]| -> Vec<f64> {
        (0..n)
            .map(|i| cols.iter().zip(beta).map(|(c, b)| c[i] * b).sum())
            .collect()
    };

    let mut beta = vec![0.0; p];
    let mut ll = log_likelihood(y, &linear(&beta));
    let mut iterations = 0;
    let mut converged = false;
    for it in 1..=100 {
        iterations = it;
        let eta = linear(&beta);
        let mut wcols: Vec<Vec<f64>> = vec![Vec::with_capacity(n); p];
        let mut rhs = Vec::with_capacity(n);
        for i in 0..n {
            let mu = sigmoid(eta[i]).clamp(1e-12, 1.0 - 1e-12);
            let w = mu * (1.0 - mu);
            let sw = w.sqrt();
            for (j, c) in cols.iter().enumerate() {
                wcols[j].push(sw * c[i]);
            }
            rhs.push(sw * (eta[i] + (y[i] - mu) / w));
        }
        let new_beta = Qr::new(&wcols)?.solve(&rhs);
        let new_ll = log_likelihood(y, &linear(&new_beta));
        let step = new_beta
            .iter()
            .zip(&beta)
            .map(|(a, b)| (a - b).abs() / (1.0 + b.abs()))
            .fold(0.0, f64::max);
        beta = new_beta;
        let change = (new_ll - ll).abs();
        ll = new_ll;
        if step < 1e-12 || change < 1e-14 * (1.0 + ll.abs()) {
            converged = true;
            break;
        }
    }
    let eta = linear(&beta);
    let fitted: Vec<f64> = eta.iter().map(|e| sigmoid(*e)).collect();
    // Tam ayrışma: olasılıklar 0 ya da 1'e yapışır, katsayılar ıraksar.
    let separated = fitted.iter().all(|m| !(1e-9..=1.0 - 1e-9).contains(m));
    if !converged || separated || beta.iter().any(|b| !b.is_finite()) {
        return Err(StatError::InvalidArgument {
            name: "no convergence (complete or quasi-complete separation)".into(),
        });
    }

    // Kovaryans: (XᵀWX)⁻¹
    let mut wcols: Vec<Vec<f64>> = vec![Vec::with_capacity(n); p];
    for (i, mu) in fitted.iter().enumerate() {
        let sw = (mu * (1.0 - mu)).sqrt();
        for (j, c) in cols.iter().enumerate() {
            wcols[j].push(sw * c[i]);
        }
    }
    let var = Qr::new(&wcols)?.xtx_inv_diag();
    let zc = normal::quantile(0.5 + confidence / 2.0)?;
    let coefficients = beta
        .iter()
        .zip(&var)
        .enumerate()
        .map(|(j, (&b, &v))| {
            let se = v.sqrt();
            let z = b / se;
            let is_slope = j > 0;
            LogisticCoefficient {
                predictor: is_slope.then(|| j - 1),
                estimate: b,
                se,
                z,
                p_value: 2.0 * normal::sf(z.abs()),
                odds_ratio: is_slope.then(|| b.exp()),
                or_lower: is_slope.then(|| (b - zc * se).exp()),
                or_upper: is_slope.then(|| (b + zc * se).exp()),
            }
        })
        .collect();

    let ybar = events as f64 / n as f64;
    let ll0 = n as f64 * (ybar * ybar.ln() + (1.0 - ybar) * (1.0 - ybar).ln());
    let g = (2.0 * (ll - ll0)).max(0.0);
    let g_df = p - 1;
    let g_p_value = if g_df == 0 {
        1.0
    } else {
        chi_squared::sf(g, g_df as f64)?
    };

    let mut classification = [[0usize; 2]; 2];
    for (yi, m) in y.iter().zip(&fitted) {
        classification[*yi as usize][usize::from(*m >= 0.5)] += 1;
    }

    let (curve, points) = if predictors.len() == 1 {
        let x = &predictors[0];
        let (lo, hi) = x
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &v| {
                (l.min(v), h.max(v))
            });
        let curve = (0..=100)
            .map(|i| {
                let xv = lo + (hi - lo) * i as f64 / 100.0;
                (xv, sigmoid(beta[0] + beta[1] * xv))
            })
            .collect();
        (
            Some(curve),
            Some(x.iter().copied().zip(y.iter().copied()).collect()),
        )
    } else {
        (None, None)
    };

    Ok(LogisticResult {
        n,
        events,
        confidence,
        coefficients,
        log_likelihood: ll,
        null_log_likelihood: ll0,
        deviance: -2.0 * ll,
        g,
        g_df,
        g_p_value,
        mcfadden_r2: 1.0 - ll / ll0,
        aic: -2.0 * ll + 2.0 * p as f64,
        iterations,
        classification,
        curve,
        points,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) {
        assert!(((a - b) / b).abs() < rel, "{a} != {b}");
    }

    const X1: [f64; 40] = [
        204.6, 184.4, 211.3, 214.1, 170.7, 180.5, 201.9, 195.3, 199.7, 187.2, 213.2, 211.7, 201.0,
        216.9, 207.0, 187.1, 205.5, 185.6, 213.2, 199.3, 197.2, 189.8, 218.3, 197.7, 193.6, 194.7,
        208.0, 205.5, 206.2, 206.5, 232.1, 193.9, 192.3, 187.8, 209.2, 216.9, 198.3, 187.4, 187.6,
        209.8,
    ];
    const X2: [f64; 40] = [
        5.74, 5.54, 4.33, 5.23, 5.12, 5.22, 5.87, 5.22, 5.68, 5.07, 5.29, 5.63, 3.54, 4.68, 4.53,
        4.36, 4.72, 6.49, 4.13, 5.97, 3.32, 4.67, 5.16, 5.59, 5.71, 5.79, 4.65, 4.54, 5.86, 4.81,
        3.72, 3.87, 4.08, 5.5, 5.14, 5.69, 4.57, 5.16, 5.63, 4.69,
    ];
    const Y: [f64; 40] = [
        0., 1., 1., 1., 1., 1., 1., 1., 1., 1., 0., 1., 0., 0., 0., 1., 1., 0., 0., 1., 1., 0., 0.,
        1., 1., 1., 1., 0., 1., 1., 0., 0., 1., 0., 0., 0., 1., 1., 1., 0.,
    ];

    /// Kendi örnek verimiz (NumPy tohum 42 ile üretildi). Referans:
    /// statsmodels 0.15 `Logit(...).fit(tol=1e-14)`: params, bse, pvalues,
    /// llf, llnull, llr, llr_pvalue, prsquared, aic, exp(conf_int()).
    #[test]
    fn logistic_matches_statsmodels() {
        let r = logistic_regression(&Y, &[X1.to_vec(), X2.to_vec()], 0.95).unwrap();
        let c = &r.coefficients;
        close(c[0].estimate, 13.78278669728211, 1e-8);
        close(c[1].estimate, -0.07650931495740257, 1e-8);
        close(c[2].estimate, 0.4105489869894003, 1e-8);
        close(c[0].se, 7.591405731825005, 1e-7);
        close(c[1].se, 0.03477212158881136, 1e-7);
        close(c[2].se, 0.49870773206068886, 1e-7);
        close(c[0].p_value, 0.06943518223458417, 1e-6);
        close(c[1].p_value, 0.027785177216249676, 1e-6);
        close(c[2].p_value, 0.4103796963505174, 1e-6);
        close(c[1].or_lower.unwrap(), 0.8653152211346161, 1e-7);
        close(c[1].or_upper.unwrap(), 0.9916776154145625, 1e-7);
        close(c[2].or_lower.unwrap(), 0.567281170484324, 1e-7);
        close(c[2].or_upper.unwrap(), 4.006821087381224, 1e-7);
        close(r.log_likelihood, -23.114970902506162, 1e-11);
        // statsmodels llnull boş modeli varsayılan toleransla yinelemeli
        // uydurur (göreli ~1e-10 hata); bizimki kapalı biçimdir:
        // ℓ₀ = n[ȳ ln ȳ + (1 − ȳ) ln(1 − ȳ)].
        let ybar: f64 = 24.0 / 40.0;
        close(
            r.null_log_likelihood,
            40.0 * (ybar * ybar.ln() + (1.0 - ybar) * (1.0 - ybar).ln()),
            1e-14,
        );
        close(r.null_log_likelihood, -26.92046668402886, 1e-9);
        close(r.g, 7.6109915630453955, 1e-8);
        close(r.g_p_value, 0.022248164202587902, 1e-7);
        close(r.mcfadden_r2, 0.14136069133528018, 1e-8);
        close(r.aic, 52.229941805012324, 1e-11);
        assert_eq!(r.events, 24);
        let correct = r.classification[0][0] + r.classification[1][1];
        assert_eq!(correct, 29);
        assert!(r.curve.is_none());
    }

    #[test]
    fn single_predictor_curve() {
        let r = logistic_regression(&Y, &[X1.to_vec()], 0.95).unwrap();
        close(r.coefficients[0].estimate, 16.375327097583337, 1e-8);
        close(r.coefficients[1].estimate, -0.07921352778679122, 1e-8);
        let curve = r.curve.unwrap();
        assert_eq!(curve.len(), 101);
        // statsmodels predict(x = 210)
        let b = &r.coefficients;
        close(
            sigmoid(b[0].estimate + b[1].estimate * 210.0),
            0.43548324600971255,
            1e-8,
        );
    }

    #[test]
    fn separation_is_reported() {
        let y = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let x = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        assert!(logistic_regression(&y, &[x], 0.95).is_err());
    }
}
