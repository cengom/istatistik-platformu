//! Tip 1 ölçüm cihazı çalışması: tek bir referans parçanın aynı koşullarda
//! tekrar tekrar ölçülmesiyle tekrarlanabilirlik ve sapmanın toleransa göre
//! değerlendirilmesi.
//!
//! Tanımlar (K: toleransın yüzdesi, varsayılan %20; L: yayılım çarpanı,
//! varsayılan 6):
//! - Cg  = (K/100 · T) / (L · s)
//! - Cgk = (K/200 · T − |x̄ − xₘ|) / (L/2 · s)
//! - Sapma = x̄ − xₘ; H₀: sapma = 0 için tek örneklem t testi (sd n − 1).
//! - % çözünürlük = 100 · çözünürlük / T (verilirse).
//!
//! Yaygın kabul ölçütü Cg ≥ 1,33 ve Cgk ≥ 1,33'tür; ölçüt kullanıcıya
//! bırakılır, sonuç yalnızca bu eşikle karşılaştırılarak yorumlanır.

use serde::{Deserialize, Serialize};

use crate::distributions::students_t;
use crate::error::{StatError, StatResult};

fn default_k() -> f64 {
    20.0
}

fn default_l() -> f64 {
    6.0
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Type1Options {
    /// Referans (ayar) değeri xₘ.
    pub reference: f64,
    /// Tolerans aralığı T (ÜŞS − AŞS).
    pub tolerance: f64,
    /// Toleransın yüzdesi K.
    #[serde(default = "default_k")]
    pub k_percent: f64,
    /// Yayılım çarpanı L (6 ya da 4).
    #[serde(default = "default_l")]
    pub spread: f64,
    /// Cihazın çözünürlüğü (okunabilen en küçük adım).
    #[serde(default)]
    pub resolution: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Type1Result {
    pub n: usize,
    pub mean: f64,
    pub std_dev: f64,
    pub options: Type1Options,
    pub bias: f64,
    pub t: f64,
    pub p_value: f64,
    pub cg: f64,
    pub cgk: f64,
    pub percent_resolution: Option<f64>,
    /// Ölçümler (sırasıyla).
    pub values: Vec<f64>,
}

pub fn gage_type1(values: &[f64], options: Type1Options) -> StatResult<Type1Result> {
    let n = values.len();
    if n < 2 {
        return Err(StatError::NotEnoughData { needed: 2, got: n });
    }
    let positive = |v: f64| v.is_finite() && v > 0.0;
    if !positive(options.tolerance)
        || !positive(options.k_percent)
        || !positive(options.spread)
        || !options.reference.is_finite()
        || options.resolution.is_some_and(|r| !positive(r))
    {
        return Err(StatError::InvalidArgument {
            name: "type 1 options".into(),
        });
    }
    let nf = n as f64;
    let mean = values.iter().sum::<f64>() / nf;
    let ss: f64 = values.iter().map(|v| (v - mean).powi(2)).sum();
    let s = (ss / (nf - 1.0)).sqrt();
    if s <= 0.0 {
        return Err(StatError::InvalidArgument {
            name: "no variation in measurements".into(),
        });
    }
    let bias = mean - options.reference;
    let t = bias / (s / nf.sqrt());
    let p_value = (2.0 * students_t::sf(t.abs(), nf - 1.0)?).min(1.0);
    let (k, l, tol) = (options.k_percent, options.spread, options.tolerance);
    Ok(Type1Result {
        n,
        mean,
        std_dev: s,
        options,
        bias,
        t,
        p_value,
        cg: (k / 100.0 * tol) / (l * s),
        cgk: (k / 200.0 * tol - bias.abs()) / (l / 2.0 * s),
        percent_resolution: options.resolution.map(|r| 100.0 * r / tol),
        values: values.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) {
        assert!(((a - b) / b).abs() < rel, "{a} != {b}");
    }

    /// Kendi örnek verimiz (25 ölçüm, xₘ = 10, T = 0,05). Referans: NumPy
    /// ile formüllerin doğrudan hesabı ve SciPy 1.18 `ttest_1samp`.
    #[test]
    fn type1_matches_reference() {
        let y = [
            10.002, 10.004, 9.999, 10.001, 10.003, 10.000, 10.002, 10.005, 10.001, 9.998, 10.003,
            10.002, 10.000, 10.004, 10.001, 10.003, 9.999, 10.002, 10.001, 10.004, 10.000, 10.002,
            10.003, 10.001, 10.002,
        ];
        let opts = Type1Options {
            reference: 10.0,
            tolerance: 0.05,
            k_percent: 20.0,
            spread: 6.0,
            resolution: Some(0.001),
        };
        let r = gage_type1(&y, opts).unwrap();
        close(r.mean, 10.00168, 1e-14);
        close(r.std_dev, 0.0017492855684536565, 1e-9);
        close(r.bias, 0.0016800000000003479, 1e-9);
        close(r.cg, 0.9527699174583465, 1e-9);
        close(r.cgk, 0.6326392251922758, 1e-8);
        close(r.t, 4.80196038399106, 1e-8);
        close(r.p_value, 6.871344780016064e-05, 1e-6);
        close(r.percent_resolution.unwrap(), 2.0, 1e-12);

        let r4 = gage_type1(
            &y,
            Type1Options {
                spread: 4.0,
                ..opts
            },
        )
        .unwrap();
        close(r4.cg, 1.4291548761875197, 1e-9);
        close(r4.cgk, 0.9489588377884137, 1e-8);
    }

    #[test]
    fn type1_rejects_bad_input() {
        let opts = Type1Options {
            reference: 1.0,
            tolerance: 0.0,
            k_percent: 20.0,
            spread: 6.0,
            resolution: None,
        };
        assert!(gage_type1(&[1.0, 1.1], opts).is_err());
        let opts = Type1Options {
            tolerance: 1.0,
            ..opts
        };
        assert!(gage_type1(&[1.0, 1.0, 1.0], opts).is_err());
    }
}
