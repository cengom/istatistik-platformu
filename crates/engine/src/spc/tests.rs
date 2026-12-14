//! Özel neden testleri (Western Electric ve Nelson kuralları).
//!
//! Her test, standartlaştırılmış noktalar `z = (değer − merkez) / σ_nokta`
//! üzerinde çalışır; σ_nokta, noktanın kendi 1σ genişliğidir (alt grup
//! büyüklüğü değişen grafiklerde noktadan noktaya değişir). Bir pencere testi
//! sağladığında pencerenin **son** noktası işaretlenir.

use serde::{Deserialize, Serialize};

/// Test numaraları 1-8 ve varsayılan parametreleri (Nelson, 1984).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestSettings {
    /// Etkin testler (1-8).
    pub enabled: Vec<u8>,
    /// Test 1: merkezden K sigmadan uzak 1 nokta.
    pub t1_sigma: f64,
    /// Test 2: merkezin aynı tarafında art arda K nokta.
    pub t2_run: usize,
    /// Test 3: art arda K nokta sürekli artan ya da azalan.
    pub t3_trend: usize,
    /// Test 4: art arda K nokta bir aşağı bir yukarı.
    pub t4_alternating: usize,
    /// Test 7: art arda K nokta 1σ içinde (her iki tarafta).
    pub t7_stratification: usize,
    /// Test 8: art arda K nokta 1σ dışında (her iki tarafta).
    pub t8_mixture: usize,
}

impl Default for TestSettings {
    fn default() -> Self {
        Self {
            enabled: vec![1, 2, 3, 4, 5, 6, 7, 8],
            t1_sigma: 3.0,
            t2_run: 9,
            t3_trend: 6,
            t4_alternating: 14,
            t7_stratification: 15,
            t8_mixture: 8,
        }
    }
}

impl TestSettings {
    /// Yalnızca test 1 (dağılım grafiklerinde kullanılır).
    pub fn only_test1() -> Self {
        Self {
            enabled: vec![1],
            ..Self::default()
        }
    }

    fn on(&self, t: u8) -> bool {
        self.enabled.contains(&t)
    }
}

/// `z[i]` için başarısız olan testlerin listesi. `None` noktalar (eksik ya
/// da hesap dışı) testlere girmez ve pencereleri böler.
pub fn run_tests(z: &[Option<f64>], s: &TestSettings) -> Vec<Vec<u8>> {
    let mut out = vec![Vec::new(); z.len()];
    for i in 0..z.len() {
        let Some(zi) = z[i] else { continue };
        let window = |k: usize| -> Option<Vec<f64>> {
            if k == 0 || i + 1 < k {
                return None;
            }
            z[i + 1 - k..=i].iter().copied().collect()
        };

        if s.on(1) && zi.abs() > s.t1_sigma {
            out[i].push(1);
        }
        if s.on(2)
            && let Some(w) = window(s.t2_run)
            && (w.iter().all(|v| *v > 0.0) || w.iter().all(|v| *v < 0.0))
        {
            out[i].push(2);
        }
        if s.on(3)
            && let Some(w) = window(s.t3_trend)
        {
            let inc = w.windows(2).all(|p| p[1] > p[0]);
            let dec = w.windows(2).all(|p| p[1] < p[0]);
            if inc || dec {
                out[i].push(3);
            }
        }
        if s.on(4)
            && let Some(w) = window(s.t4_alternating)
        {
            let d: Vec<f64> = w.windows(2).map(|p| p[1] - p[0]).collect();
            if d.iter().all(|v| *v != 0.0) && d.windows(2).all(|p| p[0].signum() != p[1].signum()) {
                out[i].push(4);
            }
        }
        // Test 5: 3 noktanın 2'si aynı tarafta 2σ'dan uzak; son nokta bunlardan biri.
        if s.on(5)
            && zi.abs() > 2.0
            && let Some(w) = window(3)
        {
            let side = zi.signum();
            if w.iter()
                .filter(|v| v.signum() == side && v.abs() > 2.0)
                .count()
                >= 2
            {
                out[i].push(5);
            }
        }
        // Test 6: 5 noktanın 4'ü aynı tarafta 1σ'dan uzak; son nokta bunlardan biri.
        if s.on(6)
            && zi.abs() > 1.0
            && let Some(w) = window(5)
        {
            let side = zi.signum();
            if w.iter()
                .filter(|v| v.signum() == side && v.abs() > 1.0)
                .count()
                >= 4
            {
                out[i].push(6);
            }
        }
        if s.on(7)
            && let Some(w) = window(s.t7_stratification)
            && w.iter().all(|v| v.abs() < 1.0)
        {
            out[i].push(7);
        }
        if s.on(8)
            && let Some(w) = window(s.t8_mixture)
            && w.iter().all(|v| v.abs() > 1.0)
        {
            out[i].push(8);
        }
    }
    out
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    fn z(v: &[f64]) -> Vec<Option<f64>> {
        v.iter().copied().map(Some).collect()
    }

    fn flagged(v: &[f64], test: u8) -> Vec<usize> {
        run_tests(&z(v), &TestSettings::default())
            .iter()
            .enumerate()
            .filter(|(_, t)| t.contains(&test))
            .map(|(i, _)| i)
            .collect()
    }

    #[test]
    fn test1_beyond_3_sigma() {
        assert_eq!(flagged(&[0.0, 3.1, -3.5, 2.9], 1), vec![1, 2]);
    }

    #[test]
    fn test2_nine_same_side() {
        let mut v = vec![0.5; 9];
        v.insert(0, -0.5);
        assert_eq!(flagged(&v, 2), vec![9]);
        // 8 nokta yetmez
        assert!(flagged(&[0.5; 8], 2).is_empty());
    }

    #[test]
    fn test3_six_increasing() {
        assert_eq!(
            flagged(&[0.0, -1.0, -0.5, 0.0, 0.2, 0.4, 0.6, 0.5], 3),
            vec![6]
        );
    }

    #[test]
    fn test4_fourteen_alternating() {
        let v: Vec<f64> = (0..14)
            .map(|i| if i % 2 == 0 { 0.5 } else { -0.5 })
            .collect();
        assert_eq!(flagged(&v, 4), vec![13]);
    }

    #[test]
    fn test5_two_of_three_beyond_2_sigma() {
        assert_eq!(flagged(&[2.5, 0.0, 2.1], 5), vec![2]);
        // Farklı taraflar sayılmaz
        assert!(flagged(&[2.5, 0.0, -2.1], 5).is_empty());
    }

    #[test]
    fn test6_four_of_five_beyond_1_sigma() {
        assert_eq!(flagged(&[1.5, 1.2, 0.0, 1.1, 1.3], 6), vec![4]);
    }

    #[test]
    fn test7_fifteen_within_1_sigma() {
        let v: Vec<f64> = (0..15)
            .map(|i| if i % 3 == 0 { 0.5 } else { -0.4 })
            .collect();
        assert_eq!(flagged(&v, 7), vec![14]);
    }

    #[test]
    fn test8_eight_beyond_1_sigma_either_side() {
        let v = [1.5, -1.5, 1.2, -1.2, 1.1, -2.0, 1.3, -1.4];
        assert_eq!(flagged(&v, 8), vec![7]);
    }

    #[test]
    fn missing_point_breaks_windows() {
        let mut v = z(&[0.5; 9]);
        v[4] = None;
        assert!(
            run_tests(&v, &TestSettings::default())
                .iter()
                .all(|t| !t.contains(&2))
        );
    }
}
