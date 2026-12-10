//! Normal dağılım: yoğunluk, birikimli dağılım ve ters (quantile) fonksiyonu.

// Katsayılar ve referans değerler kaynaklarındaki tüm basamaklarıyla yazıldı.
#![allow(clippy::excessive_precision)]

use crate::error::{StatError, StatResult};

const SQRT_2: f64 = std::f64::consts::SQRT_2;
/// √(2π)
const SQRT_2PI: f64 = 2.506_628_274_631_000_7;

/// Standart normal yoğunluk φ(z).
pub fn pdf(z: f64) -> f64 {
    (-0.5 * z * z).exp() / SQRT_2PI
}

/// Standart normal birikimli dağılım Φ(z).
///
/// `erfc` ile hesaplanır; böylece sol kuyrukta (z → -∞) göreli doğruluk
/// korunur. 1 - Φ(z) için [`sf`] kullanılmalıdır.
pub fn cdf(z: f64) -> f64 {
    if z.is_nan() {
        return f64::NAN;
    }
    0.5 * libm::erfc(-z / SQRT_2)
}

/// Sağ kuyruk olasılığı 1 - Φ(z), sağ kuyrukta göreli doğrulukla.
pub fn sf(z: f64) -> f64 {
    cdf(-z)
}

/// Standart normal ters dağılım fonksiyonu Φ⁻¹(p).
///
/// Acklam'ın rasyonel yaklaşımıyla başlangıç değeri bulunur, ardından iki Halley
/// adımıyla çift duyarlıklı sayının sınırına kadar iyileştirilir.
pub fn quantile(p: f64) -> StatResult<f64> {
    if !(0.0..=1.0).contains(&p) || p.is_nan() {
        return Err(StatError::InvalidArgument { name: "p".into() });
    }
    if p == 0.0 {
        return Ok(f64::NEG_INFINITY);
    }
    if p == 1.0 {
        return Ok(f64::INFINITY);
    }
    if p == 0.5 {
        return Ok(0.0);
    }
    // Simetri: sağ yarıda hesaplayıp işaret çevirmek, p ≈ 1 civarındaki
    // 1 - p kaybını önlemez; bu yüzden sol kuyruğu doğrudan, sağ kuyruğu
    // q = 1 - p üzerinden hesaplarız.
    if p > 0.5 {
        return Ok(-lower_quantile(1.0 - p));
    }
    Ok(lower_quantile(p))
}

/// p ≤ 0.5 için Φ⁻¹(p).
fn lower_quantile(p: f64) -> f64 {
    let mut x = acklam(p);
    for _ in 0..2 {
        let e = cdf(x) - p;
        let u = e * SQRT_2PI * (0.5 * x * x).exp();
        x -= u / (1.0 + 0.5 * x * u);
    }
    x
}

/// Acklam (2003) rasyonel yaklaşımı; göreli hata ≈ 1.15e-9.
fn acklam(p: f64) -> f64 {
    const A: [f64; 6] = [
        -3.969_683_028_665_376e1,
        2.209_460_984_245_205e2,
        -2.759_285_104_469_687e2,
        1.383_577_518_672_690e2,
        -3.066_479_806_614_716e1,
        2.506_628_277_459_239,
    ];
    const B: [f64; 5] = [
        -5.447_609_879_822_406e1,
        1.615_858_368_580_409e2,
        -1.556_989_798_598_866e2,
        6.680_131_188_771_972e1,
        -1.328_068_155_288_572e1,
    ];
    const C: [f64; 6] = [
        -7.784_894_002_430_293e-3,
        -3.223_964_580_411_365e-1,
        -2.400_758_277_161_838,
        -2.549_732_539_343_734,
        4.374_664_141_464_968,
        2.938_163_982_698_783,
    ];
    const D: [f64; 4] = [
        7.784_695_709_041_462e-3,
        3.224_671_290_700_398e-1,
        2.445_134_137_142_996,
        3.754_408_661_907_416,
    ];
    const P_LOW: f64 = 0.02425;

    if p < P_LOW {
        let q = (-2.0 * p.ln()).sqrt();
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    } else {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
            / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::numeric::lre;

    // Referans değerler mpmath (50 basamak) ile hesaplandı.
    const CDF_REF: &[(f64, f64)] = &[
        (-37.0, 5.725_571_222_524_576_8e-300),
        (-20.0, 2.753_624_118_606_233_7e-89),
        (-10.0, 7.619_853_024_160_526e-24),
        (-5.0, 2.866_515_718_791_939e-7),
        (-1.96, 0.024_997_895_148_220_434),
        (-1.0, 0.158_655_253_931_457_05),
        (0.0, 0.5),
        (0.5, 0.691_462_461_274_013_1),
        (1.0, 0.841_344_746_068_542_9),
        (3.0, 0.998_650_101_968_369_9),
        (6.0, 0.999_999_999_013_412_4),
    ];

    const QUANTILE_REF: &[(f64, f64)] = &[
        (1e-300, -37.047_096_299_361_2),
        (1e-100, -21.273_453_560_965_324),
        (1e-20, -9.262_340_089_798_408),
        (1e-10, -6.361_340_902_404_056),
        (0.001, -3.090_232_306_167_813_5),
        (0.01, -2.326_347_874_040_841),
        (0.02425, -1.972_961_051_311_884_9),
        (0.025, -1.959_963_984_540_054_2),
        (0.3, -0.524_400_512_708_040_8),
        (0.8, 0.841_621_233_572_914_2),
        (0.975, 1.959_963_984_540_054_2),
        (0.999, 3.090_232_306_167_813_5),
        (0.9999999, 5.199_337_582_192_817),
    ];

    #[test]
    fn cdf_matches_reference() {
        for &(z, want) in CDF_REF {
            let got = cdf(z);
            // Sol kuyrukta erfc argümanındaki z/√2 yuvarlaması göreli hatayı
            // yaklaşık z²·ε kadar büyütür; z = -37'de bile 12 basamak kalır.
            let min_lre = if z < -5.0 { 12.0 } else { 14.0 };
            assert!(
                lre(got, want) >= min_lre,
                "z={z} got={got:e} want={want:e} lre={}",
                lre(got, want)
            );
        }
    }

    #[test]
    fn quantile_matches_reference() {
        for &(p, want) in QUANTILE_REF {
            let got = quantile(p).unwrap();
            // p > 0.5 için 1 - p hesabındaki yuvarlama, p ≈ 1 civarında kaçınılmaz.
            let min_lre = if p > 0.999 { 9.0 } else { 14.0 };
            assert!(
                lre(got, want) >= min_lre,
                "p={p} got={got} want={want} lre={}",
                lre(got, want)
            );
        }
    }

    #[test]
    fn quantile_edges() {
        assert_eq!(quantile(0.5).unwrap(), 0.0);
        assert_eq!(quantile(0.0).unwrap(), f64::NEG_INFINITY);
        assert_eq!(quantile(1.0).unwrap(), f64::INFINITY);
        assert!(quantile(1.5).is_err());
        assert!(quantile(f64::NAN).is_err());
    }

    #[test]
    fn roundtrip() {
        let mut p = 1e-15;
        while p < 0.5 {
            let x = quantile(p).unwrap();
            assert!(lre(cdf(x), p) >= 13.0, "p={p}");
            p *= 1.7;
        }
    }

    #[test]
    fn pdf_at_zero() {
        assert!(lre(pdf(0.0), 0.398_942_280_401_432_7) >= 15.0);
    }
}
