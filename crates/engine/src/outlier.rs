//! Aykırı değer testi: Grubbs (tek aykırı değer, normal dağılım varsayımı).
//!
//! G = max |xᵢ − x̄| / s (iki yönlü), (x̄ − x_min)/s ya da (x_max − x̄)/s
//! (tek yönlü). G, t = √(n(n − 2)G² / ((n − 1)² − nG²)) ile t(n − 2)
//! dağılımına bağlanır; p = min(1, n·P(T > t)) (tek yönlü), iki yönlüde
//! 2n·P(T > t). Kritik değer
//! G_k = (n − 1)/√n · √(t²/(n − 2 + t²)), t = t(1 − α/(2n); n − 2) iki
//! yönlüde, t(1 − α/n; n − 2) tek yönlüde (NIST/SEMATECH e-Handbook 1.3.5.17).

use serde::{Deserialize, Serialize};

use crate::descriptive;
use crate::distributions::students_t;
use crate::error::{StatError, StatResult};

/// Hangi uç sınanıyor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutlierSide {
    /// En küçük ya da en büyük değer (|x − x̄| büyük olan).
    #[default]
    Either,
    Smallest,
    Largest,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrubbsResult {
    pub n: usize,
    pub mean: f64,
    pub std_dev: f64,
    pub min: f64,
    pub max: f64,
    pub side: OutlierSide,
    /// G istatistiği.
    pub statistic: f64,
    pub p_value: f64,
    pub alpha: f64,
    /// α düzeyindeki kritik G.
    pub critical: f64,
    /// Sınanan uç değer ve verideki sırası (0'dan, eksikler sayılmadan
    /// verilen dilimde).
    pub value: f64,
    pub index: usize,
    /// Sınanan değer en küçük mü (değilse en büyük).
    pub is_smallest: bool,
}

/// Grubbs testi. `x` en az 3 sonlu değer içermeli ve sabit olmamalı.
pub fn grubbs(x: &[f64], side: OutlierSide, alpha: f64) -> StatResult<GrubbsResult> {
    if !(alpha > 0.0 && alpha < 1.0) {
        return Err(StatError::InvalidArgument {
            name: "alpha".into(),
        });
    }
    let n = x.len();
    if n < 3 {
        return Err(StatError::NotEnoughData { needed: 3, got: n });
    }
    if x.iter().any(|v| !v.is_finite()) {
        return Err(StatError::InvalidArgument {
            name: "non-finite value".into(),
        });
    }
    let mean = descriptive::mean(x)?;
    let s = descriptive::std_dev(x)?;
    if s <= 0.0 {
        return Err(StatError::InvalidArgument {
            name: "constant data".into(),
        });
    }
    let (mut imin, mut imax) = (0, 0);
    for (i, v) in x.iter().enumerate() {
        if *v < x[imin] {
            imin = i;
        }
        if *v > x[imax] {
            imax = i;
        }
    }
    let (gmin, gmax) = ((mean - x[imin]) / s, (x[imax] - mean) / s);
    let smallest = match side {
        OutlierSide::Smallest => true,
        OutlierSide::Largest => false,
        OutlierSide::Either => gmin > gmax,
    };
    let (g, index) = if smallest { (gmin, imin) } else { (gmax, imax) };
    let nf = n as f64;
    let df = nf - 2.0;
    let tails = if side == OutlierSide::Either {
        2.0
    } else {
        1.0
    };
    let denom = (nf - 1.0).powi(2) - nf * g * g;
    let p = if g <= 0.0 {
        1.0
    } else if denom <= 0.0 {
        // G üst sınırına ((n − 1)/√n) ulaştı: t sonsuz.
        0.0
    } else {
        let t = (nf * df * g * g / denom).sqrt();
        (tails * nf * students_t::sf(t, df)?).min(1.0)
    };
    let tc = students_t::quantile(1.0 - alpha / (tails * nf), df)?;
    let critical = (nf - 1.0) / nf.sqrt() * (tc * tc / (df + tc * tc)).sqrt();
    Ok(GrubbsResult {
        n,
        mean,
        std_dev: s,
        min: x[imin],
        max: x[imax],
        side,
        statistic: g,
        p_value: p,
        alpha,
        critical,
        value: x[index],
        index,
        is_smallest: smallest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// NIST/SEMATECH e-Handbook 1.3.5.17: Tietjen-Moore uranyum verisi,
    /// en büyük değer için G = 2,4687, tek yönlü %5 kritik değer 2,032.
    /// p değeri: t = √(n(n−2)G²/((n−1)² − nG²)), p = n·P(T₆ > t), SciPy
    /// 1.18 `t.sf` ile.
    #[test]
    fn grubbs_matches_nist_example() {
        let x = [
            199.31, 199.53, 200.19, 200.82, 201.92, 201.95, 202.18, 245.57,
        ];
        let r = grubbs(&x, OutlierSide::Largest, 0.05).unwrap();
        assert!((r.statistic - 2.4687).abs() < 1e-4);
        assert!((r.critical - 2.032).abs() < 5e-4);
        assert_eq!(r.index, 7);
        assert!(!r.is_smallest);
        assert!((r.statistic - 2.46876461121245).abs() < 1e-12);
        assert!((r.critical - 2.031652001549949).abs() < 1e-9);
        assert!((r.p_value - P_LARGEST).abs() < 1e-9 * P_LARGEST);
        // İki yönlüde aynı uç seçilir, p iki katına çıkar.
        let r2 = grubbs(&x, OutlierSide::Either, 0.05).unwrap();
        assert_eq!(r2.index, 7);
        assert!((r2.p_value - 2.0 * P_LARGEST).abs() < 1e-9 * P_LARGEST);
        assert!(r2.critical > r.critical);
        // En küçük değer aykırı değil.
        let r3 = grubbs(&x, OutlierSide::Smallest, 0.05).unwrap();
        assert!(r3.is_smallest);
        assert_eq!(r3.p_value, 1.0);
    }

    const P_LARGEST: f64 = 1.501319341035681e-07;
}
