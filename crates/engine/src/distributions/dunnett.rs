//! Dunnett dağılımı: p işlem grubunun bir kontrol grubuyla karşılaştırıldığı
//! t istatistiklerinin en büyük mutlak değeri.
//!
//! Tᵢ = (ȳᵢ − ȳ₀) / (s √(1/nᵢ + 1/n₀)) istatistiklerinin korelasyonu
//! ρᵢⱼ = λᵢλⱼ, λᵢ = √(nᵢ / (nᵢ + n₀)) biçimindedir (tek etkenli yapı). Bu
//! yapıda Zᵢ = λᵢ Z + √(1 − λᵢ²) Eᵢ yazılarak çok boyutlu integral iki
//! boyuta iner:
//!
//! `P(max |Tᵢ| ≤ c) = ∫₀^∞ g(s; ν) ∫ φ(z) Πᵢ [Φ((cs − λᵢz)/rᵢ) − Φ((−cs − λᵢz)/rᵢ)] dz ds`,
//! rᵢ = √(1 − λᵢ²); `g`, studentized range ile aynı `s = S/σ` yoğunluğu.
//! Her iki integral parçalı Gauss-Legendre ile alınır (Dunnett 1955; Hsu
//! 1996, Multiple Comparisons, bölüm 3).

use super::normal;
use super::studentized_range::{gauss_legendre, nodes, scale_nodes};
use crate::error::{StatError, StatResult};

/// Belirli grup büyüklükleri ve hata serbestlik derecesi için iki yönlü
/// Dunnett dağılımı.
pub struct Dunnett {
    /// (λᵢ, rᵢ).
    coef: Vec<(f64, f64)>,
    /// İç integral: (z, ağırlık·φ(z)).
    inner: Vec<(f64, f64)>,
    outer: Vec<(f64, f64)>,
}

impl Dunnett {
    /// `control`: kontrol grubunun büyüklüğü; `treatments`: işlem gruplarının
    /// büyüklükleri; `df`: hata serbestlik derecesi.
    pub fn new(control: usize, treatments: &[usize], df: f64) -> StatResult<Self> {
        if control == 0 || treatments.is_empty() || treatments.contains(&0) {
            return Err(StatError::InvalidArgument {
                name: "group sizes".into(),
            });
        }
        if df.is_nan() || df < 1.0 {
            return Err(StatError::InvalidArgument {
                name: "degrees of freedom".into(),
            });
        }
        let n0 = control as f64;
        let coef = treatments
            .iter()
            .map(|&n| {
                let l2 = n as f64 / (n as f64 + n0);
                (l2.sqrt(), (1.0 - l2).sqrt())
            })
            .collect();
        let gl = gauss_legendre(16);
        let inner = nodes(-8.5, 8.5, 24, &gl)
            .into_iter()
            .map(|(z, w)| (z, w * normal::pdf(z)))
            .collect();
        Ok(Dunnett {
            coef,
            inner,
            outer: scale_nodes(df, &gl),
        })
    }

    /// Bilinen σ ile (sonsuz ν) `P(max |Zᵢ| ≤ x)`.
    fn normal_cdf(&self, x: f64) -> f64 {
        let mut sum = 0.0;
        for &(z, wphi) in &self.inner {
            let mut prod = 1.0;
            for &(l, r) in &self.coef {
                prod *= normal::cdf((x - l * z) / r) - normal::cdf((-x - l * z) / r);
                if prod <= 0.0 {
                    break;
                }
            }
            sum += wphi * prod.max(0.0);
        }
        sum
    }

    /// `P(max |Tᵢ| ≤ c)`.
    pub fn cdf(&self, c: f64) -> f64 {
        if c <= 0.0 {
            return 0.0;
        }
        self.outer
            .iter()
            .map(|&(s, wg)| wg * self.normal_cdf(c * s))
            .sum::<f64>()
            .clamp(0.0, 1.0)
    }

    /// `P(max |Tᵢ| > c)`: |t| = c gözlenen karşılaştırmanın düzeltilmiş p değeri.
    pub fn sf(&self, c: f64) -> f64 {
        (1.0 - self.cdf(c)).max(0.0)
    }

    /// `P(max |Tᵢ| ≤ c) = p` olan `c` (Illinois yöntemiyle).
    pub fn quantile(&self, p: f64) -> StatResult<f64> {
        if !(p > 0.0 && p < 1.0) {
            return Err(StatError::InvalidArgument { name: "p".into() });
        }
        let (mut a, mut b) = (0.0, 3.0);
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
            if fc.abs() < 1e-13 || (b - a).abs() < 1e-11 * c.abs() {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Kontrol n₀ = 6, işlemler 5, 4, 5; ν = 16. Referans: formüldeki iki
    /// katlı integralin SciPy 1.18 `integrate.quad` ile bağımsız hesabı
    /// (epsabs 1e-13). SciPy `dunnett` sözde-rastgele QMC kullandığı için
    /// yalnız kaba karşılaştırma (p ≈ 0,00834 / 0,57383) olarak kontrol edildi.
    #[test]
    fn dunnett_matches_direct_integration() {
        let d = Dunnett::new(6, &[5, 4, 5], 16.0).unwrap();
        for (c, p) in [
            (1.0, 0.3521035638076909),
            (2.0, 0.8452908492900345),
            (2.5, 0.9384490138020416),
            (3.0, 0.9771771554039551),
        ] {
            assert!((d.cdf(c) - p).abs() < 1e-9, "{c}: {} vs {p}", d.cdf(c));
        }
        assert!((d.sf(3.486466851451559) - 0.008394872772307327).abs() < 1e-9);
        assert!((d.sf(1.1127021866335032) - 0.5738580371027522).abs() < 1e-9);
        assert!((d.quantile(0.95).unwrap() - 2.607069291163757).abs() < 1e-8);
    }

    /// Tek işlem grubunda Dunnett, iki yönlü t testine indirgenir.
    #[test]
    fn single_comparison_is_t() {
        let d = Dunnett::new(5, &[7], 10.0).unwrap();
        let t = crate::distributions::students_t::quantile(0.975, 10.0).unwrap();
        assert!((d.quantile(0.95).unwrap() - t).abs() < 1e-8);
    }
}
