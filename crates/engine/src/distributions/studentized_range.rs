//! Studentized range (Tukey q) dağılımı.
//!
//! Tanımdan doğrudan sayısal integral:
//!
//! - Sonsuz serbestlik derecesinde aralık dağılımı
//!   `W(w; k) = k ∫ φ(z) [Φ(z) − Φ(z − w)]^(k−1) dz`.
//! - `ν` serbestlik derecesinde `P(q; k, ν) = ∫₀^∞ W(q·s; k) g(s; ν) ds`;
//!   `g`, `s = S/σ` yoğunluğu: `g(s) ∝ s^(ν−1) exp(−ν s²/2)`.
//!
//! Her iki integral de parçalı Gauss-Legendre (16 nokta) ile alınır. Dış
//! integralin aralığı `g`'nin tepe değerinin e⁻⁴⁰ katına düştüğü yerlerle
//! sınırlanır. Doğruluk SciPy `studentized_range` ile test edilir.

use super::normal;
use super::special::ln_gamma;
use crate::error::{StatError, StatResult};

/// [-1, 1] üzerinde n noktalı Gauss-Legendre düğüm ve ağırlıkları.
pub(crate) fn gauss_legendre(n: usize) -> Vec<(f64, f64)> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        // Chebyshev başlangıcı ve Newton ile Legendre kökü.
        let mut x = (std::f64::consts::PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
        let mut dp = 0.0;
        for _ in 0..100 {
            let (mut p0, mut p1) = (1.0, x);
            for j in 2..=n {
                let p2 = ((2 * j - 1) as f64 * x * p1 - (j - 1) as f64 * p0) / j as f64;
                p0 = p1;
                p1 = p2;
            }
            dp = n as f64 * (x * p1 - p0) / (x * x - 1.0);
            let dx = p1 / dp;
            x -= dx;
            if dx.abs() < 1e-15 {
                break;
            }
        }
        out.push((x, 2.0 / ((1.0 - x * x) * dp * dp)));
    }
    out
}

#[cfg(test)]
/// `f`'nin [a, b] üzerindeki integrali, `panels` eşit parçada Gauss-Legendre.
fn integrate(f: impl Fn(f64) -> f64, a: f64, b: f64, panels: usize, gl: &[(f64, f64)]) -> f64 {
    let h = (b - a) / panels as f64;
    let mut total = 0.0;
    for p in 0..panels {
        let (lo, hi) = (a + p as f64 * h, a + (p + 1) as f64 * h);
        let (c, r) = ((lo + hi) / 2.0, (hi - lo) / 2.0);
        let mut s = 0.0;
        for &(x, w) in gl {
            s += w * f(c + r * x);
        }
        total += s * r;
    }
    total
}

fn check(k: f64, df: f64) -> StatResult<()> {
    if !(k >= 2.0 && k.is_finite()) {
        return Err(StatError::InvalidArgument {
            name: "number of groups".into(),
        });
    }
    if df.is_nan() || df < 1.0 {
        return Err(StatError::InvalidArgument {
            name: "degrees of freedom".into(),
        });
    }
    Ok(())
}

/// Belirli `k` ve `ν` için integral düğümlerini bir kez hazırlar; aynı
/// dağılımdan çok sayıda değer (ör. Tukey'de tüm çiftler) hızlı hesaplanır.
pub struct StudentizedRange {
    k: f64,
    /// İç integral: (z, ağırlık·φ(z), Φ(z)).
    inner: Vec<(f64, f64, f64)>,
    /// Dış integral: (s, ağırlık·g(s)); sonsuz ν için tek düğüm (1, 1).
    outer: Vec<(f64, f64)>,
}

impl StudentizedRange {
    pub fn new(k: f64, df: f64) -> StatResult<Self> {
        check(k, df)?;
        let gl = gauss_legendre(16);
        let inner = nodes(-8.5, 8.5, 24, &gl)
            .into_iter()
            .map(|(z, w)| (z, w * normal::pdf(z), normal::cdf(z)))
            .collect();
        let outer = scale_nodes(df, &gl);
        Ok(StudentizedRange { k, inner, outer })
    }

    /// Sonsuz serbestlik derecesinde aralık cdf'i W(w; k).
    fn range_cdf(&self, w: f64) -> f64 {
        if w <= 0.0 {
            return 0.0;
        }
        let mut sum = 0.0;
        for &(z, wphi, cz) in &self.inner {
            let d = cz - normal::cdf(z - w);
            if d > 0.0 {
                sum += wphi * d.powf(self.k - 1.0);
            }
        }
        (self.k * sum).min(1.0)
    }

    /// `P(Q ≤ q)`.
    pub fn cdf(&self, q: f64) -> f64 {
        if q <= 0.0 {
            return 0.0;
        }
        self.outer
            .iter()
            .map(|&(s, wg)| wg * self.range_cdf(q * s))
            .sum::<f64>()
            .clamp(0.0, 1.0)
    }

    /// `P(Q > q)`.
    pub fn sf(&self, q: f64) -> f64 {
        (1.0 - self.cdf(q)).max(0.0)
    }

    /// `P(Q ≤ q) = p` olan `q` (Illinois yöntemiyle).
    pub fn quantile(&self, p: f64) -> StatResult<f64> {
        if !(p > 0.0 && p < 1.0) {
            return Err(StatError::InvalidArgument { name: "p".into() });
        }
        let (mut a, mut b) = (0.0, 4.0);
        let mut fb = self.cdf(b) - p;
        while fb < 0.0 {
            a = b;
            b *= 2.0;
            if b > 1e4 {
                return Err(StatError::InvalidArgument { name: "p".into() });
            }
            fb = self.cdf(b) - p;
        }
        let mut fa = self.cdf(a) - p;
        let mut side = 0i8;
        for _ in 0..100 {
            let c = (a * fb - b * fa) / (fb - fa);
            let fc = self.cdf(c) - p;
            if fc.abs() < 1e-14 || (b - a).abs() < 1e-12 * c.abs() {
                return Ok(c);
            }
            if fc * fb > 0.0 {
                b = c;
                fb = fc;
                if side == -1 {
                    fa /= 2.0;
                }
                side = -1;
            } else {
                a = c;
                fa = fc;
                if side == 1 {
                    fb /= 2.0;
                }
                side = 1;
            }
        }
        Ok((a + b) / 2.0)
    }
}

/// `s = S/σ` (ν serbestlik dereceli) üzerinden integral düğümleri:
/// (s, ağırlık·g(s)); sonsuz ν için tek düğüm (1, 1). Studentized range ve
/// Dunnett dağılımları paylaşır.
pub(crate) fn scale_nodes(df: f64, gl: &[(f64, f64)]) -> Vec<(f64, f64)> {
    if df > 25_000.0 {
        vec![(1.0, 1.0)]
    } else {
        // ln g(s) = c + (ν−1) ln s − ν s²/2
        let h = df / 2.0;
        let c = h * df.ln() - ln_gamma(h) - (h - 1.0) * std::f64::consts::LN_2;
        let ln_g = |s: f64| c + (df - 1.0) * s.ln() - df * s * s / 2.0;
        let mode = ((df - 1.0) / df).sqrt();
        let peak = if mode > 0.0 { ln_g(mode) } else { c };
        let cut = peak - 40.0;
        // `inside_low`: aralığın alt ucunda mı arıyoruz.
        let bisect = |mut lo: f64, mut hi: f64, inside_low: bool| {
            for _ in 0..80 {
                let mid = (lo + hi) / 2.0;
                if (ln_g(mid) >= cut) == inside_low {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            (lo + hi) / 2.0
        };
        let lower = if mode > 0.0 && ln_g(mode * 1e-12) < cut {
            bisect(mode * 1e-12, mode, false)
        } else {
            0.0
        };
        let mut far = mode.max(1.0) * 2.0;
        while ln_g(far) >= cut {
            far *= 2.0;
        }
        let upper = bisect(mode.max(1e-12), far, true);
        nodes(lower, upper, 40, gl)
            .into_iter()
            .filter(|(s, _)| *s > 0.0)
            .map(|(s, w)| (s, w * ln_g(s).exp()))
            .collect()
    }
}

/// [a, b] üzerinde `panels` parçalı Gauss-Legendre düğümleri ve ağırlıkları.
pub(crate) fn nodes(a: f64, b: f64, panels: usize, gl: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let h = (b - a) / panels as f64;
    let mut out = Vec::with_capacity(panels * gl.len());
    for p in 0..panels {
        let c = a + (p as f64 + 0.5) * h;
        for &(x, w) in gl {
            out.push((c + h / 2.0 * x, w * h / 2.0));
        }
    }
    out
}

/// `P(Q ≤ q)`; `k` grup sayısı, `df` hata serbestlik derecesi.
pub fn cdf(q: f64, k: f64, df: f64) -> StatResult<f64> {
    Ok(StudentizedRange::new(k, df)?.cdf(q))
}

/// `P(Q > q)`.
pub fn sf(q: f64, k: f64, df: f64) -> StatResult<f64> {
    Ok(StudentizedRange::new(k, df)?.sf(q))
}

/// `P(Q ≤ q) = p` olan `q`.
pub fn quantile(p: f64, k: f64, df: f64) -> StatResult<f64> {
    StudentizedRange::new(k, df)?.quantile(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gauss_legendre_integrates_polynomials() {
        let gl = gauss_legendre(16);
        let v = integrate(|x| x.powi(30), -1.0, 1.0, 1, &gl);
        assert!((v - 2.0 / 31.0).abs() < 1e-14);
    }

    #[test]
    fn cdf_matches_scipy() {
        // Referans: SciPy 1.18 scipy.stats.studentized_range.cdf / sf.
        let cases = [
            (3.5, 3.0, 10.0, 0.9228966891615896, 0.07710331083841038),
            (2.0, 4.0, 20.0, 0.4945596545878861, 0.5054403454121139),
            (5.0, 5.0, 5.0, 0.921074516170005, 0.07892548382999498),
            (4.2, 3.0, 57.0, 0.9880636019182365, 0.0119363980817635),
            (1.0, 2.0, 3.0, 0.4695222290670432, 0.5304777709329568),
            (6.0, 10.0, 30.0, 0.9935927204778023, 0.006407279522197662),
            (3.0, 3.0, 1000.0, 0.9139458084788669, 0.08605419152113314),
        ];
        for (q, k, df, c, s) in cases {
            let got = cdf(q, k, df).unwrap();
            assert!((got - c).abs() < 1e-9, "cdf({q},{k},{df}) = {got} != {c}");
            let gs = sf(q, k, df).unwrap();
            assert!(
                ((gs - s) / s).abs() < 1e-7,
                "sf({q},{k},{df}) = {gs} != {s}"
            );
        }
    }

    #[test]
    fn quantile_matches_scipy() {
        let cases = [
            (0.95, 3.0, 10.0, 3.876776750013158),
            (0.95, 4.0, 20.0, 3.9582935609453846),
            (0.99, 5.0, 5.0, 8.421490577747642),
            (0.95, 3.0, 12.0, 3.772928965726967),
            (0.95, 8.0, 40.0, 4.520535465051223),
        ];
        for (p, k, df, q) in cases {
            let got = quantile(p, k, df).unwrap();
            assert!(
                ((got - q) / q).abs() < 1e-8,
                "q({p},{k},{df}) = {got} != {q}"
            );
        }
    }
}
