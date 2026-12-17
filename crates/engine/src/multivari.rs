//! Çok değişkenli (multi-vari) grafik verisi: yanıtın 1–3 faktörün iç içe
//! düzeylerine göre ortalamaları. Değişkenliğin hangi kaynaktan (parça içi,
//! parçalar arası, zaman) geldiğini görsel olarak ayırmak için kullanılır.
//! Kaynak: Seder, L. A. (1950), "Diagnosis with Diagrams", *Industrial
//! Quality Control* 6(4).

use serde::{Deserialize, Serialize};

use crate::error::{StatError, StatResult};
use crate::glm::{GlmFactor, sorted_levels};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupMean {
    /// Faktör düzey sıraları (ilk `depth` faktör için).
    pub key: Vec<usize>,
    pub n: usize,
    pub mean: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultiVariResult {
    pub n: usize,
    pub factors: Vec<GlmFactor>,
    /// `means[d]`: ilk d + 1 faktörün dolu düzey kombinasyonlarının ortalamaları,
    /// anahtar sırasıyla.
    pub means: Vec<Vec<GroupMean>>,
    pub grand_mean: f64,
    /// Gözlemler: (tüm faktörlerin düzey sıraları, değer).
    pub points: Vec<(Vec<usize>, f64)>,
}

/// `factors`: dıştan içe (ad, düzey etiketleri).
pub fn multi_vari(y: &[f64], factors: &[(String, Vec<String>)]) -> StatResult<MultiVariResult> {
    let n = y.len();
    if factors.is_empty() || factors.len() > 3 {
        return Err(StatError::InvalidArgument {
            name: "factor count (1..=3)".into(),
        });
    }
    if n == 0 {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    for (_, v) in factors {
        if v.len() != n {
            return Err(StatError::LengthMismatch {
                expected: n,
                got: v.len(),
            });
        }
    }
    let infos: Vec<GlmFactor> = factors
        .iter()
        .map(|(name, v)| GlmFactor {
            name: name.clone(),
            levels: sorted_levels(v),
        })
        .collect();
    let keys: Vec<Vec<usize>> = (0..n)
        .map(|i| {
            factors
                .iter()
                .zip(&infos)
                .map(|((_, v), info)| info.levels.iter().position(|l| *l == v[i]).unwrap_or(0))
                .collect()
        })
        .collect();
    let means = (1..=factors.len())
        .map(|depth| {
            let mut groups: Vec<(Vec<usize>, usize, f64)> = Vec::new();
            for (k, &v) in keys.iter().zip(y) {
                let key = k[..depth].to_vec();
                match groups.iter_mut().find(|g| g.0 == key) {
                    Some(g) => {
                        g.1 += 1;
                        g.2 += v;
                    }
                    None => groups.push((key, 1, v)),
                }
            }
            groups.sort_by(|a, b| a.0.cmp(&b.0));
            groups
                .into_iter()
                .map(|(key, cnt, total)| GroupMean {
                    key,
                    n: cnt,
                    mean: total / cnt as f64,
                })
                .collect()
        })
        .collect();
    Ok(MultiVariResult {
        n,
        factors: infos,
        means,
        grand_mean: y.iter().sum::<f64>() / n as f64,
        points: keys.into_iter().zip(y.iter().copied()).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beklenen ortalamalar elle hesaplandı (ör. L1: (2+3+4+5)/4 = 3,5).
    #[test]
    fn nested_means() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let lot = s(&["L2", "L1", "L1", "L2", "L1", "L2", "L1", "L2"]);
        let part = s(&["P1", "P1", "P2", "P2", "P1", "P1", "P2", "P2"]);
        let y = [5.0, 2.0, 3.0, 7.0, 4.0, 6.0, 5.0, 9.0];
        let r = multi_vari(&y, &[("Lot".into(), lot), ("Parça".into(), part)]).unwrap();
        assert_eq!(r.factors[0].levels, vec!["L1", "L2"]);
        let m1: Vec<f64> = r.means[0].iter().map(|g| g.mean).collect();
        assert_eq!(m1, vec![3.5, 6.75]);
        let m2: Vec<(Vec<usize>, f64)> =
            r.means[1].iter().map(|g| (g.key.clone(), g.mean)).collect();
        assert_eq!(
            m2,
            vec![
                (vec![0, 0], 3.0),
                (vec![0, 1], 4.0),
                (vec![1, 0], 5.5),
                (vec![1, 1], 8.0)
            ]
        );
        assert_eq!(r.grand_mean, 5.125);
        assert_eq!(r.points.len(), 8);
    }

    #[test]
    fn rejects_too_many_factors() {
        let f = ("A".to_string(), vec!["a".to_string()]);
        assert!(multi_vari(&[1.0], &[f.clone(), f.clone(), f.clone(), f]).is_err());
    }
}
