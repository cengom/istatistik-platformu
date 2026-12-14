//! Kontrol grafiği sabitleri.
//!
//! - `d2(n)`: n gözlemli standart normal örneklemde açıklığın beklenen değeri.
//! - `d3(n)`: aynı açıklığın standart sapması.
//! - `c4(n)`: örneklem standart sapmasının yansızlık katsayısı, E[s] = c4·σ.
//!
//! `c4` kapalı formülle hesaplanır. `d2` ve `d3` için kapalı formül yoktur;
//! değerler, açıklık dağılımının integralleri (Tippett, 1925) çift duyarlıklı
//! sayısal integrasyonla (Simpson, adım 5e-4) hesaplanıp aşağıya yazıldı.
//! Hesap betiği: `docs/scripts/d2_d3.py`. n = 2 ve 3 için kesin değerlerle
//! (2/√π, 3/√π, √(2 − 4/π)) en az 9 basamak uyuşur; testlere bakın.

use crate::error::{StatError, StatResult};

/// Tablodaki en büyük alt grup büyüklüğü.
pub const MAX_RANGE_SUBGROUP: usize = 50;

// (d2, d3), indis n - 2
#[rustfmt::skip]
#[allow(clippy::excessive_precision)]
const D2_D3: [(f64, f64); 49] = include!("d2_d3_table.in");

/// Açıklığın beklenen değeri d2(n), 2 ≤ n ≤ 50.
pub fn d2(n: usize) -> StatResult<f64> {
    table(n).map(|t| t.0)
}

/// Açıklığın standart sapması d3(n), 2 ≤ n ≤ 50.
pub fn d3(n: usize) -> StatResult<f64> {
    table(n).map(|t| t.1)
}

fn table(n: usize) -> StatResult<(f64, f64)> {
    if !(2..=MAX_RANGE_SUBGROUP).contains(&n) {
        return Err(StatError::InvalidArgument {
            name: format!("subgroup size {n} for range"),
        });
    }
    Ok(D2_D3[n - 2])
}

/// c4(n) = √(2/(n−1)) · Γ(n/2) / Γ((n−1)/2), n ≥ 2.
pub fn c4(n: usize) -> StatResult<f64> {
    if n < 2 {
        return Err(StatError::InvalidArgument {
            name: format!("subgroup size {n} for c4"),
        });
    }
    let nf = n as f64;
    let lg = libm::lgamma(nf / 2.0) - libm::lgamma((nf - 1.0) / 2.0);
    Ok((2.0 / (nf - 1.0)).sqrt() * lg.exp())
}

#[cfg(test)]
mod unit_tests {
    use super::*;
    use crate::numeric::lre;

    const SQRT_PI: f64 = 1.772_453_850_905_516;

    #[test]
    fn exact_small_n() {
        // Kesin değerler: d2(2) = 2/√π, d2(3) = 3/√π, d3(2) = √(2 − 4/π).
        assert!(lre(d2(2).unwrap(), 2.0 / SQRT_PI) >= 11.0);
        assert!(lre(d2(3).unwrap(), 3.0 / SQRT_PI) >= 11.0);
        let d3_2 = (2.0 - 4.0 / std::f64::consts::PI).sqrt();
        assert!(lre(d3(2).unwrap(), d3_2) >= 9.0);
    }

    #[test]
    fn matches_published_tables() {
        // Yaygın yayımlanmış SPC tablolarındaki 3-4 basamaklı değerler
        // (ör. ASTM E2587 ve AIAG SPC el kitabı ekleri).
        let pub_d2 = [
            (2, 1.128),
            (3, 1.693),
            (4, 2.059),
            (5, 2.326),
            (6, 2.534),
            (7, 2.704),
            (8, 2.847),
            (9, 2.970),
            (10, 3.078),
            (15, 3.472),
            (20, 3.735),
            (25, 3.931),
        ];
        for (n, v) in pub_d2 {
            assert!((d2(n).unwrap() - v).abs() < 6e-4, "d2({n})");
        }
        let pub_d3 = [
            (2, 0.853),
            (3, 0.888),
            (4, 0.880),
            (5, 0.864),
            (6, 0.848),
            (7, 0.833),
            (8, 0.820),
            (9, 0.808),
            (10, 0.797),
            (15, 0.756),
            (20, 0.729),
            (25, 0.708),
        ];
        for (n, v) in pub_d3 {
            assert!((d3(n).unwrap() - v).abs() < 6e-4, "d3({n})");
        }
        let pub_c4 = [
            (2, 0.7979),
            (3, 0.8862),
            (4, 0.9213),
            (5, 0.9400),
            (6, 0.9515),
            (10, 0.9727),
            (25, 0.9896),
        ];
        for (n, v) in pub_c4 {
            assert!((c4(n).unwrap() - v).abs() < 6e-5, "c4({n})");
        }
    }

    #[test]
    fn c4_exact() {
        // c4(2) = √(2/π)
        assert!(lre(c4(2).unwrap(), (2.0 / std::f64::consts::PI).sqrt()) >= 14.0);
    }

    #[test]
    fn out_of_range() {
        assert!(d2(1).is_err());
        assert!(d2(51).is_err());
        assert!(c4(1).is_err());
    }
}
