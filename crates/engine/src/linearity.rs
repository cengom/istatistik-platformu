//! Ölçüm sistemi doğrusallık ve sapma (bias) çalışması.
//!
//! Referans değeri bilinen parçalar tekrar tekrar ölçülür; her ölçümün
//! sapması = ölçüm − referans. Tanımlar:
//! - Doğrusallık: sapmanın referansa en küçük kareler doğrusu
//!   (sapma = b + a·referans). Eğim ve sabit için t testleri (sd N − 2),
//!   doğrunun %95 güven bandı ortalama yanıt aralığıdır.
//! - Doğrusallık = |a|·süreç varyasyonu, %doğrusallık = 100·|a|.
//! - Her referans için sapma: ortalama sapma, o referansın tekrarlarının
//!   standart sapmasıyla tek örneklem t testi (sd n − 1).
//! - Genel sapma: tüm sapmaların ortalaması, referans içi birleştirilmiş
//!   standart sapmayla t testi (sd Σ(nᵢ − 1)).
//! - %sapma = 100·|sapma| / süreç varyasyonu (verilirse).

use serde::{Deserialize, Serialize};

use crate::distributions::students_t;
use crate::error::{StatError, StatResult};

/// Doğrusallık çalışmasının seçenekleri.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct LinearityOptions {
    /// Süreç varyasyonu (ör. 6σ ya da tolerans); verilirse doğrusallık ve
    /// %sapma hesaplanır.
    #[serde(default)]
    pub process_variation: Option<f64>,
}

/// Regresyon katsayısı ve testi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Coefficient {
    pub estimate: f64,
    pub se: f64,
    pub t: f64,
    pub p_value: f64,
}

/// Bir referans değerindeki (ya da genel) sapma.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BiasRow {
    /// Referans değeri; genel satırda `None`.
    pub reference: Option<f64>,
    pub n: usize,
    pub bias: f64,
    /// Sapmanın standart sapması (genel satırda birleştirilmiş).
    pub sd: Option<f64>,
    pub t: Option<f64>,
    pub p_value: Option<f64>,
    pub percent_bias: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearityResult {
    pub n: usize,
    pub intercept: Coefficient,
    pub slope: Coefficient,
    /// Artıkların standart sapması.
    pub s: f64,
    pub r_squared: f64,
    pub process_variation: Option<f64>,
    /// |eğim|·süreç varyasyonu.
    pub linearity: Option<f64>,
    /// 100·|eğim|.
    pub percent_linearity: f64,
    /// Genel satır en başta, sonra referanslar artan sırada.
    pub bias: Vec<BiasRow>,
    /// Grafik: (referans, sapma) noktaları.
    pub points: Vec<(f64, f64)>,
    /// Grafik: (referans, doğru, alt, üst) %95 güven bandı.
    pub band: Vec<(f64, f64, f64, f64)>,
}

fn two_sided_p(t: f64, df: f64) -> StatResult<f64> {
    Ok((2.0 * students_t::sf(t.abs(), df)?).min(1.0))
}

/// Doğrusallık ve sapma çalışması. `reference` ve `measurement` aynı
/// uzunlukta, eksiksiz değerlerdir.
pub fn gage_linearity(
    reference: &[f64],
    measurement: &[f64],
    options: LinearityOptions,
) -> StatResult<LinearityResult> {
    if reference.len() != measurement.len() {
        return Err(StatError::LengthMismatch {
            expected: reference.len(),
            got: measurement.len(),
        });
    }
    if options
        .process_variation
        .is_some_and(|pv| pv.is_nan() || pv <= 0.0)
    {
        return Err(StatError::InvalidArgument {
            name: "process_variation".into(),
        });
    }
    let n = reference.len();
    if n < 3 {
        return Err(StatError::NotEnoughData { needed: 3, got: n });
    }
    let bias: Vec<f64> = measurement
        .iter()
        .zip(reference)
        .map(|(y, r)| y - r)
        .collect();
    let nf = n as f64;

    // Basit doğrusal regresyon: sapma ~ referans
    let xbar = reference.iter().sum::<f64>() / nf;
    let ybar = bias.iter().sum::<f64>() / nf;
    let sxx: f64 = reference.iter().map(|x| (x - xbar).powi(2)).sum();
    if sxx <= 0.0 {
        return Err(StatError::InvalidArgument {
            name: "reference: at least two distinct values needed".into(),
        });
    }
    let sxy: f64 = reference
        .iter()
        .zip(&bias)
        .map(|(x, y)| (x - xbar) * (y - ybar))
        .sum();
    let syy: f64 = bias.iter().map(|y| (y - ybar).powi(2)).sum();
    let a = sxy / sxx;
    let b = ybar - a * xbar;
    let sse: f64 = reference
        .iter()
        .zip(&bias)
        .map(|(x, y)| (y - b - a * x).powi(2))
        .sum();
    let df = nf - 2.0;
    let s = (sse / df).sqrt();
    let r_squared = if syy > 0.0 { 1.0 - sse / syy } else { 0.0 };
    let coef = |estimate: f64, se: f64| -> StatResult<Coefficient> {
        let t = estimate / se;
        Ok(Coefficient {
            estimate,
            se,
            t,
            p_value: two_sided_p(t, df)?,
        })
    };
    let slope = coef(a, s / sxx.sqrt())?;
    let intercept = coef(b, s * (1.0 / nf + xbar * xbar / sxx).sqrt())?;

    let tcrit = students_t::quantile(0.975, df)?;
    let (xmin, xmax) = reference
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &x| {
            (lo.min(x), hi.max(x))
        });
    let band = (0..=50)
        .map(|i| {
            let x = xmin + (xmax - xmin) * i as f64 / 50.0;
            let fit = b + a * x;
            let half = tcrit * s * (1.0 / nf + (x - xbar).powi(2) / sxx).sqrt();
            (x, fit, fit - half, fit + half)
        })
        .collect();

    // Referanslara göre sapma
    let pv = options.process_variation;
    let percent = |v: f64| pv.map(|pv| 100.0 * v.abs() / pv);
    let mut refs: Vec<f64> = reference.to_vec();
    refs.sort_by(f64::total_cmp);
    refs.dedup();
    let mut rows = Vec::new();
    let (mut pooled_ss, mut pooled_df) = (0.0, 0usize);
    for &r in &refs {
        let g: Vec<f64> = reference
            .iter()
            .zip(&bias)
            .filter(|(x, _)| **x == r)
            .map(|(_, y)| *y)
            .collect();
        let k = g.len();
        let m = g.iter().sum::<f64>() / k as f64;
        let ss: f64 = g.iter().map(|y| (y - m).powi(2)).sum();
        pooled_ss += ss;
        pooled_df += k - 1;
        let sd = (k > 1).then(|| (ss / (k - 1) as f64).sqrt());
        let t = sd
            .filter(|sd| *sd > 0.0)
            .map(|sd| m / (sd / (k as f64).sqrt()));
        let p_value = match t {
            Some(t) => Some(two_sided_p(t, (k - 1) as f64)?),
            None => None,
        };
        rows.push(BiasRow {
            reference: Some(r),
            n: k,
            bias: m,
            sd,
            t,
            p_value,
            percent_bias: percent(m),
        });
    }
    let sd = (pooled_df > 0).then(|| (pooled_ss / pooled_df as f64).sqrt());
    let t = sd.filter(|sd| *sd > 0.0).map(|sd| ybar / (sd / nf.sqrt()));
    let p_value = match t {
        Some(t) => Some(two_sided_p(t, pooled_df as f64)?),
        None => None,
    };
    rows.insert(
        0,
        BiasRow {
            reference: None,
            n,
            bias: ybar,
            sd,
            t,
            p_value,
            percent_bias: percent(ybar),
        },
    );

    Ok(LinearityResult {
        n,
        intercept,
        slope,
        s,
        r_squared,
        process_variation: pv,
        linearity: pv.map(|pv| a.abs() * pv),
        percent_linearity: 100.0 * a.abs(),
        bias: rows,
        points: reference.iter().copied().zip(bias).collect(),
        band,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) {
        assert!(((a - b) / b).abs() < rel, "{a} != {b}");
    }

    /// Kendi örnek verimiz (5 referans × 6 tekrar). Referans: statsmodels
    /// 0.15 OLS (katsayılar, SH, p, s, R², `get_prediction` güven aralığı),
    /// SciPy 1.18 `ttest_1samp` (referans başına sapma), genel sapma
    /// birleştirilmiş SD ile SciPy `t.sf`.
    #[test]
    fn linearity_matches_statsmodels() {
        let reference: Vec<f64> = [2.0, 4.0, 6.0, 8.0, 10.0]
            .iter()
            .flat_map(|&r| std::iter::repeat_n(r, 6))
            .collect();
        let y = [
            2.62, 2.48, 2.55, 2.41, 2.70, 2.52, 4.21, 4.35, 4.08, 4.30, 4.18, 4.26, 6.05, 6.12,
            5.94, 6.20, 6.01, 6.09, 7.92, 7.85, 8.04, 7.80, 7.97, 7.88, 9.71, 9.83, 9.65, 9.90,
            9.76, 9.69,
        ];
        let r = gage_linearity(
            &reference,
            &y,
            LinearityOptions {
                process_variation: Some(2.0),
            },
        )
        .unwrap();
        close(r.intercept.estimate, 0.6723333333333333, 1e-12);
        close(r.slope.estimate, -0.09500000000000003, 1e-12);
        close(r.intercept.se, 0.042995731608008896, 1e-11);
        close(r.slope.se, 0.006481850424117708, 1e-11);
        close(r.intercept.p_value, 2.2959631755639083e-15, 1e-6);
        close(r.slope.p_value, 1.1635049781439259e-14, 1e-6);
        close(r.s, 0.10041639498086144, 1e-12);
        close(r.r_squared, 0.8846822536660944, 1e-12);
        close(r.percent_linearity, 9.500000000000003, 1e-12);
        close(r.linearity.unwrap(), 0.19000000000000006, 1e-12);
        // Bandın 26. noktası x = 6: statsmodels `get_prediction` %95 ortalama aralığı
        let (x, _, lo, hi) = r.band[25];
        assert!((x - 6.0).abs() < 1e-12);
        close(lo, 0.06477898071199018, 1e-10);
        close(hi, 0.13988768595467616, 1e-10);

        let expected = [
            (
                0.5466666666666667,
                13.038889608591353,
                4.7327510589772315e-05,
            ),
            (
                0.22999999999999984,
                5.899375524489639,
                0.0019910275319146363,
            ),
            (0.06833333333333336, 1.855602586391687, 0.12266210701646096),
            (-0.0900000000000003, -2.555828254111806, 0.05090401622033135),
            (
                -0.24333333333333318,
                -6.3586534301385695,
                0.001421575480759718,
            ),
        ];
        for (row, (bias, t, p)) in r.bias[1..].iter().zip(expected) {
            close(row.bias, bias, 1e-10);
            close(row.t.unwrap(), t, 1e-9);
            close(row.p_value.unwrap(), p, 1e-8);
        }
        let all = &r.bias[0];
        assert!(all.reference.is_none());
        close(all.bias, 0.10233333333333329, 1e-10);
        close(all.sd.unwrap(), 0.09384028985462477, 1e-12);
        close(all.t.unwrap(), 5.972943512663248, 1e-9);
        close(all.p_value.unwrap(), 3.088993365580635e-06, 1e-8);
        close(all.percent_bias.unwrap(), 5.116666666666665, 1e-10);
    }

    /// Süreç varyasyonu verilmezse yüzdeler boş; tek referans hatadır.
    #[test]
    fn optional_outputs_and_errors() {
        let reference = [2.0, 2.0, 4.0, 4.0, 6.0, 6.0];
        let y = [2.1, 2.3, 4.0, 4.2, 5.9, 6.0];
        let r = gage_linearity(&reference, &y, LinearityOptions::default()).unwrap();
        assert!(r.linearity.is_none() && r.bias[0].percent_bias.is_none());
        assert_eq!(r.band.len(), 51);
        let err = gage_linearity(
            &[1.0, 1.0, 1.0],
            &[1.0, 2.0, 3.0],
            LinearityOptions::default(),
        );
        assert!(err.is_err());
    }
}
