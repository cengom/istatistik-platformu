//! Adımsal, ileri ve geri tahminci seçimi (p değeri ölçütüyle).
//!
//! Her adımda aday tahmincinin modeldeki t testi p değeri kullanılır; bu,
//! kısmi F testiyle aynıdır (F = t²). Adımsal yöntemde her eklemeden sonra
//! modeldeki en büyük p değerli tahminci çıkarma eşiğiyle denetlenir.
//! Kaynak: Draper, N. R. ve Smith, H. (1998), *Applied Regression Analysis*,
//! 3. baskı, Bölüm 15.

use serde::{Deserialize, Serialize};

use crate::error::{StatError, StatResult};
use crate::regression::{self, LinearModel, RegressionResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectionMethod {
    Stepwise,
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepAction {
    Enter,
    Remove,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SelectionStep {
    pub action: StepAction,
    /// Eklenen ya da çıkarılan tahmincinin sırası (0 tabanlı).
    pub predictor: usize,
    /// Kararı veren p değeri (eklemede yeni modelde, çıkarmada eski modelde).
    pub p_value: f64,
    /// Adımdan sonraki model (artan sırayla tahminci sıraları).
    pub model: Vec<usize>,
    pub s: f64,
    pub r_squared: f64,
    pub adj_r_squared: f64,
    /// Mallows Cp; tam modelin hata serbestlik derecesi yoksa `None`.
    pub mallows_cp: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SelectionResult {
    pub method: SelectionMethod,
    pub alpha_enter: f64,
    pub alpha_remove: f64,
    pub steps: Vec<SelectionStep>,
    /// Son modeldeki tahminciler.
    pub selected: Vec<usize>,
    /// Son modelin tam regresyon çıktısı.
    pub fit: RegressionResult,
}

/// Seçilen tahmincilerle sabitli model.
fn fit_subset(y: &[f64], xs: &[Vec<f64>], cols: &[usize]) -> StatResult<RegressionResult> {
    regression::fit(&LinearModel {
        y,
        predictors: cols.iter().map(|&c| xs[c].as_slice()).collect(),
        intercept: true,
    })
}

/// `cols` içindeki `c` tahmincisinin p değeri.
fn p_of(r: &RegressionResult, cols: &[usize], c: usize) -> f64 {
    let pos = cols.iter().position(|&x| x == c).unwrap_or(0);
    r.coefficients
        .iter()
        .find(|k| k.predictor == Some(pos))
        .and_then(|k| k.p_value)
        .unwrap_or(1.0)
}

pub fn select(
    y: &[f64],
    xs: &[Vec<f64>],
    method: SelectionMethod,
    alpha_enter: f64,
    alpha_remove: f64,
) -> StatResult<SelectionResult> {
    let k = xs.len();
    if k == 0 {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    let alpha_ok = |a: f64| a > 0.0 && a < 1.0;
    if !(alpha_ok(alpha_enter) && alpha_ok(alpha_remove)) {
        return Err(StatError::InvalidArgument {
            name: "alpha".into(),
        });
    }
    // Döngüyü önlemek için çıkarma eşiği ekleme eşiğinden küçük olamaz.
    if method == SelectionMethod::Stepwise && alpha_remove < alpha_enter {
        return Err(StatError::InvalidArgument {
            name: "alpha_remove < alpha_enter".into(),
        });
    }
    let n = y.len();
    // Mallows Cp için tam modelin MSE'si (hesaplanabiliyorsa).
    let all: Vec<usize> = (0..k).collect();
    let full_mse = fit_subset(y, xs, &all)
        .ok()
        .filter(|r| r.residual.df > 0.0)
        .map(|r| r.residual.ms);
    let record = |action, predictor, p_value, model: &[usize]| -> StatResult<SelectionStep> {
        let r = fit_subset(y, xs, model)?;
        let p = (model.len() + 1) as f64;
        Ok(SelectionStep {
            action,
            predictor,
            p_value,
            model: model.to_vec(),
            s: r.residual_std_dev,
            r_squared: r.r_squared,
            adj_r_squared: r.adj_r_squared,
            mallows_cp: full_mse.map(|m| r.residual.ss / m - n as f64 + 2.0 * p),
        })
    };

    let mut model: Vec<usize> = if method == SelectionMethod::Backward {
        all.clone()
    } else {
        Vec::new()
    };
    let mut steps = Vec::new();
    for _ in 0..(4 * k + 10) {
        let mut changed = false;
        if method != SelectionMethod::Backward {
            let mut best: Option<(usize, f64)> = None;
            for c in (0..k).filter(|c| !model.contains(c)) {
                let mut m = model.clone();
                m.push(c);
                m.sort_unstable();
                // Tekil (doğrusal bağımlı) aday atlanır.
                let Ok(r) = fit_subset(y, xs, &m) else {
                    continue;
                };
                let p = p_of(&r, &m, c);
                if best.is_none_or(|(_, bp)| p < bp) {
                    best = Some((c, p));
                }
            }
            if let Some((c, p)) = best.filter(|&(_, p)| p < alpha_enter) {
                model.push(c);
                model.sort_unstable();
                steps.push(record(StepAction::Enter, c, p, &model)?);
                changed = true;
            }
        }
        if method != SelectionMethod::Forward && !model.is_empty() {
            let r = fit_subset(y, xs, &model)?;
            let worst = model
                .iter()
                .map(|&c| (c, p_of(&r, &model, c)))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((c, p)) = worst.filter(|&(_, p)| p > alpha_remove) {
                model.retain(|&m| m != c);
                steps.push(record(StepAction::Remove, c, p, &model)?);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    Ok(SelectionResult {
        method,
        alpha_enter,
        alpha_remove,
        steps,
        fit: fit_subset(y, xs, &model)?,
        selected: model,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hald çimento verisi (Draper ve Smith 1998, Tablo B; Montgomery,
    /// Peck ve Vining, *Introduction to Linear Regression Analysis*, Örnek
    /// 10.1). Beklenen değerler statsmodels 0.15 `OLS` p değerleri, `mse_resid`,
    /// `rsquared`, `rsquared_adj` ve tam model MSE'siyle Cp; α = 0,15.
    fn hald() -> (Vec<f64>, Vec<Vec<f64>>) {
        let x = [
            [7., 26., 6., 60.],
            [1., 29., 15., 52.],
            [11., 56., 8., 20.],
            [11., 31., 8., 47.],
            [7., 52., 6., 33.],
            [11., 55., 9., 22.],
            [3., 71., 17., 6.],
            [1., 31., 22., 44.],
            [2., 54., 18., 22.],
            [21., 47., 4., 26.],
            [1., 40., 23., 34.],
            [11., 66., 9., 12.],
            [10., 68., 8., 12.],
        ];
        let y = vec![
            78.5, 74.3, 104.3, 87.6, 95.9, 109.2, 102.7, 72.5, 93.1, 115.9, 83.8, 113.3, 109.4,
        ];
        let xs = (0..4).map(|j| x.iter().map(|r| r[j]).collect()).collect();
        (y, xs)
    }

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs(), "{a} != {b}");
    }

    #[test]
    fn stepwise_matches_reference() {
        let (y, xs) = hald();
        let r = select(&y, &xs, SelectionMethod::Stepwise, 0.15, 0.15).unwrap();
        let actions: Vec<(StepAction, usize)> =
            r.steps.iter().map(|s| (s.action, s.predictor)).collect();
        assert_eq!(
            actions,
            vec![
                (StepAction::Enter, 3),
                (StepAction::Enter, 0),
                (StepAction::Enter, 1),
                (StepAction::Remove, 3)
            ]
        );
        let p = [
            0.0005762318164885018,
            1.1052814195373063e-06,
            0.05168734897742325,
            0.20539543810168479,
        ];
        for (s, e) in r.steps.iter().zip(p) {
            close(s.p_value, e, 1e-8);
        }
        let last = &r.steps[3];
        close(last.s, 2.4063350385204836, 1e-10);
        close(last.r_squared, 0.9786783745356319, 1e-12);
        close(last.adj_r_squared, 0.9744140494427582, 1e-12);
        close(last.mallows_cp.unwrap(), 2.678241598318408, 1e-9);
        close(r.steps[0].mallows_cp.unwrap(), 138.7308334916769, 1e-9);
        assert_eq!(r.selected, vec![0, 1]);
        assert_eq!(r.fit.coefficients.len(), 3);
    }

    #[test]
    fn forward_and_backward() {
        let (y, xs) = hald();
        let f = select(&y, &xs, SelectionMethod::Forward, 0.15, 0.15).unwrap();
        assert_eq!(f.selected, vec![0, 1, 3]);
        close(f.steps[2].mallows_cp.unwrap(), 3.018233473487326, 1e-9);
        let b = select(&y, &xs, SelectionMethod::Backward, 0.15, 0.15).unwrap();
        let removed: Vec<usize> = b.steps.iter().map(|s| s.predictor).collect();
        assert_eq!(removed, vec![2, 3]);
        close(b.steps[0].p_value, 0.8959226905101327, 1e-8);
        assert_eq!(b.selected, vec![0, 1]);
    }

    #[test]
    fn rejects_cycling_thresholds() {
        let (y, xs) = hald();
        assert!(select(&y, &xs, SelectionMethod::Stepwise, 0.15, 0.10).is_err());
    }
}
