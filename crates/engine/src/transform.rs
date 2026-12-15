//! Veri dönüşümleri: Box-Cox.
//!
//! Tanımlar (`docs/SAYISAL-DOGRULAMA.md` "Tanımlar"):
//! - Dönüşüm `(y^λ − 1)/λ`, λ = 0 iken `ln y`. Bu biçim her λ için artandır;
//!   spesifikasyon sınırlarının sırası korunur. Yeterlilik indeksleri doğrusal
//!   dönüşümden etkilenmediği için `y^λ` ile aynı sonucu verir.
//! - λ, profil log-olabilirliği en büyükleyen değerdir (Box ve Cox, 1964):
//!   `ℓ(λ) = (λ − 1)·Σ ln y − n/2 · ln σ̂²(λ)`, σ̂² payda n ile.
//! - λ güven aralığı: `ℓ(λ) ≥ ℓ(λ̂) − χ²₁;₀.₉₅ / 2` olan değerler.
//! - Kullanılan λ (varsayılan): tahmin 0,5'in katına yuvarlanır; yuvarlanmış
//!   değer güven aralığındaysa o, değilse tahminin kendisi kullanılır.

use serde::{Deserialize, Serialize};

use crate::distributions::chi_squared;
use crate::error::{StatError, StatResult};
use crate::numeric::{NeumaierSum, sum};

/// λ arama aralığı.
const LAMBDA_RANGE: (f64, f64) = (-5.0, 5.0);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoxCoxEstimate {
    /// En çok olabilirlik tahmini.
    pub lambda_mle: f64,
    /// %95 güven aralığı (arama aralığının ucunda kesilmiş olabilir).
    pub ci_lower: f64,
    pub ci_upper: f64,
    /// 0,5'in katına yuvarlanmış λ.
    pub rounded: f64,
    pub log_likelihood: f64,
}

fn check_positive(y: &[f64]) -> StatResult<()> {
    if y.len() < 3 {
        return Err(StatError::NotEnoughData {
            needed: 3,
            got: y.len(),
        });
    }
    if y.iter().any(|v| !(v.is_finite() && *v > 0.0)) {
        return Err(StatError::InvalidArgument {
            name: "Box-Cox needs positive data".into(),
        });
    }
    Ok(())
}

/// Tek bir değerin Box-Cox dönüşümü.
pub fn box_cox_value(y: f64, lambda: f64) -> f64 {
    if lambda == 0.0 {
        y.ln()
    } else {
        // expm1: λ sıfıra yakınken (y^λ − 1) farkındaki basamak kaybını önler.
        (lambda * y.ln()).exp_m1() / lambda
    }
}

/// Profil log-olabilirliği (SciPy `boxcox_llf` ile aynı tanım).
pub fn log_likelihood(y: &[f64], lambda: f64) -> f64 {
    let n = y.len() as f64;
    let sum_log = sum(y.iter().map(|v| v.ln()));
    let t: Vec<f64> = y.iter().map(|&v| box_cox_value(v, lambda)).collect();
    let mean = sum(t.iter().copied()) / n;
    let mut ss = NeumaierSum::new();
    for v in &t {
        ss.add((v - mean) * (v - mean));
    }
    (lambda - 1.0) * sum_log - n / 2.0 * (ss.value() / n).ln()
}

/// Brent yöntemiyle `f`'nin [a, b] aralığındaki en büyüğü.
fn maximize(f: impl Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    const GOLDEN: f64 = 0.381_966_011_250_105_1;
    const TOL: f64 = 1e-12;
    let mut x = a + GOLDEN * (b - a);
    let (mut w, mut v) = (x, x);
    let mut fx = -f(x);
    let (mut fw, mut fv) = (fx, fx);
    let (mut d, mut e) = (0.0f64, 0.0f64);
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        let tol1 = TOL * x.abs() + 1e-14;
        let tol2 = 2.0 * tol1;
        if (x - m).abs() <= tol2 - 0.5 * (b - a) {
            break;
        }
        let mut golden = true;
        if e.abs() > tol1 {
            let r = (x - w) * (fx - fv);
            let mut q = (x - v) * (fx - fw);
            let mut p = (x - v) * q - (x - w) * r;
            q = 2.0 * (q - r);
            if q > 0.0 {
                p = -p;
            }
            q = q.abs();
            if p.abs() < (0.5 * q * e).abs() && p > q * (a - x) && p < q * (b - x) {
                e = d;
                d = p / q;
                let u = x + d;
                if u - a < tol2 || b - u < tol2 {
                    d = if x < m { tol1 } else { -tol1 };
                }
                golden = false;
            }
        }
        if golden {
            e = if x < m { b - x } else { a - x };
            d = GOLDEN * e;
        }
        let u = if d.abs() >= tol1 {
            x + d
        } else {
            x + tol1.copysign(d)
        };
        let fu = -f(u);
        if fu <= fx {
            if u < x {
                b = x;
            } else {
                a = x;
            }
            (v, fv) = (w, fw);
            (w, fw) = (x, fx);
            (x, fx) = (u, fu);
        } else {
            if u < x {
                a = u;
            } else {
                b = u;
            }
            if fu <= fw || w == x {
                (v, fv) = (w, fw);
                (w, fw) = (u, fu);
            } else if fu <= fv || v == x || v == w {
                (v, fv) = (u, fu);
            }
        }
    }
    x
}

/// `g` artan ya da azalan; `g(lo)` ve `g(hi)` farklı işaretli. İkiye bölme.
fn bisect(g: impl Fn(f64) -> f64, mut lo: f64, mut hi: f64) -> f64 {
    let glo = g(lo);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if (g(mid) > 0.0) == (glo > 0.0) {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo < 1e-12 {
            break;
        }
    }
    0.5 * (lo + hi)
}

/// λ'nın en çok olabilirlik tahmini ve %95 güven aralığı.
pub fn estimate_lambda(y: &[f64]) -> StatResult<BoxCoxEstimate> {
    check_positive(y)?;
    let first = y[0];
    if y.iter().all(|&v| v == first) {
        return Err(StatError::InvalidArgument {
            name: "constant data".into(),
        });
    }
    let llf = |l: f64| log_likelihood(y, l);
    let (lo, hi) = LAMBDA_RANGE;
    let lambda = maximize(llf, lo, hi);
    let best = llf(lambda);
    let cut = best - chi_squared::quantile(0.95, 1.0)? / 2.0;
    let g = |l: f64| llf(l) - cut;
    let ci_lower = if g(lo) >= 0.0 {
        lo
    } else {
        bisect(g, lo, lambda)
    };
    let ci_upper = if g(hi) >= 0.0 {
        hi
    } else {
        bisect(g, lambda, hi)
    };
    Ok(BoxCoxEstimate {
        lambda_mle: lambda,
        ci_lower,
        ci_upper,
        rounded: (lambda * 2.0).round() / 2.0,
        log_likelihood: best,
    })
}

/// Varsayılan kural: yuvarlanmış λ güven aralığındaysa o, değilse tahmin.
pub fn chosen_lambda(e: &BoxCoxEstimate) -> f64 {
    if e.rounded >= e.ci_lower && e.rounded <= e.ci_upper {
        e.rounded
    } else {
        e.lambda_mle
    }
}

/// Bir değeri dönüştürür; dönüşüm tanımsızsa (y ≤ 0) hata.
pub fn box_cox_checked(y: f64, lambda: f64, what: &str) -> StatResult<f64> {
    if !(y.is_finite() && y > 0.0) {
        return Err(StatError::InvalidArgument {
            name: format!("Box-Cox needs positive {what}"),
        });
    }
    Ok(box_cox_value(y, lambda))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::numeric::lre;

    const LOGNORMAL: [f64; 40] = [
        2.751, 4.375, 4.173, 2.274, 2.449, 2.26, 3.318, 2.665, 3.53, 1.424, 4.703, 2.628, 3.449,
        2.591, 2.381, 3.197, 3.628, 2.532, 2.577, 3.456, 2.004, 1.6, 3.121, 2.15, 1.388, 2.044,
        2.308, 1.79, 1.612, 2.753, 3.721, 2.505, 2.095, 3.11, 3.494, 2.447, 3.289, 3.916, 2.528,
        2.045,
    ];

    // Referans: SciPy 1.18 `stats.boxcox(x, alpha=0.05)` ve `boxcox_llf`.
    // SciPy'nin iyileştiricisi ~1e-8 duyarlıkta durduğu için λ en az 7
    // basamak, log-olabilirlik 12 basamak beklenir.
    #[test]
    fn scipy_reference() {
        let e = estimate_lambda(&LOGNORMAL).unwrap();
        assert!(
            lre(e.lambda_mle, 0.3025489099410158) >= 7.0,
            "{}",
            e.lambda_mle
        );
        assert!(
            lre(e.ci_lower, -0.6504844851489237) >= 7.0,
            "{}",
            e.ci_lower
        );
        assert!(lre(e.ci_upper, 1.281555081494628) >= 7.0, "{}", e.ci_upper);
        assert!(lre(e.log_likelihood, 9.999213903918964) >= 11.0);
        assert!(
            lre(
                log_likelihood(&LOGNORMAL, 0.3025489099410158),
                9.999213903918964
            ) >= 12.0
        );
        assert_eq!(e.rounded, 0.5);
        assert_eq!(chosen_lambda(&e), 0.5);
    }

    #[test]
    fn transform_values() {
        assert_eq!(box_cox_value(std::f64::consts::E, 0.0), 1.0);
        assert!((box_cox_value(4.0, 0.5) - 2.0).abs() < 1e-15);
        assert!((box_cox_value(2.0, -1.0) - 0.5).abs() < 1e-15);
        // λ → 0 sürekliliği
        assert!((box_cox_value(3.0, 1e-12) - 3.0f64.ln()).abs() < 1e-11);
        assert!(estimate_lambda(&[1.0, -2.0, 3.0]).is_err());
        assert!(estimate_lambda(&[2.0, 2.0, 2.0]).is_err());
    }
}
