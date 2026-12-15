//! Nitelik verisi için süreç yeterliliği.
//!
//! - Binom (kusurlu birim): p̄ = Σd/Σn, kesin (Clopper-Pearson) güven
//!   aralığı toplamlar üzerinden; ppm = 10⁶·p̄; süreç Z = Φ⁻¹(1 − p̄), aralığı
//!   p aralığının uçlarından.
//! - Poisson (kusur): ū = Σc/Σn (birim başına kusur), kesin aralık
//!   χ²_{α/2}(2C)/(2N) – χ²_{1−α/2}(2C + 2)/(2N).
//!
//! Kararlılık P (binom) ya da U (Poisson) grafiğiyle izlenir; birikimli oran
//! grafiği tahminin oturup oturmadığını gösterir.

use serde::{Deserialize, Serialize};

use super::attributes::{AttributeChart, AttributeChartResult, attribute_chart};
use super::tests::TestSettings;
use crate::categorical::clopper_pearson;
use crate::distributions::{chi_squared, normal};
use crate::error::{StatError, StatResult};
use crate::hypothesis::{Alternative, ConfidenceInterval};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttributeDistribution {
    /// Kusurlu birim sayısı / incelenen birim.
    Binomial,
    /// Kusur sayısı / birim.
    Poisson,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributeCapabilityResult {
    pub distribution: AttributeDistribution,
    pub total_count: f64,
    pub total_size: f64,
    /// p̄ ya da ū.
    pub mean: f64,
    pub ci: ConfidenceInterval,
    /// Binom: milyonda kusurlu.
    pub ppm: Option<f64>,
    /// Binom: süreç Z = Φ⁻¹(1 − p̄) ve aralığı (alt, üst).
    pub process_z: Option<f64>,
    pub z_lower: Option<f64>,
    pub z_upper: Option<f64>,
    /// Hedef (binomda oran, Poisson'da DPU).
    pub target: Option<f64>,
    pub min_rate: f64,
    pub max_rate: f64,
    /// Her örneklemden sonra birikimli oran.
    pub cumulative: Vec<f64>,
    /// (örneklem büyüklüğü, oran) noktaları.
    pub rates: Vec<(f64, f64)>,
    pub chart: AttributeChartResult,
}

/// `counts`: kusurlu (binom) ya da kusur (Poisson) sayıları; `sizes`:
/// örneklem büyüklükleri (birim sayısı).
pub fn attribute_capability(
    distribution: AttributeDistribution,
    counts: &[f64],
    sizes: &[f64],
    confidence: f64,
    target: Option<f64>,
    settings: &TestSettings,
) -> StatResult<AttributeCapabilityResult> {
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(StatError::InvalidArgument {
            name: "confidence".into(),
        });
    }
    let chart_kind = match distribution {
        AttributeDistribution::Binomial => AttributeChart::P,
        AttributeDistribution::Poisson => AttributeChart::U,
    };
    // Grafik sayıları, büyüklükleri ve sıfır değişkenliği doğrular.
    let chart = attribute_chart(chart_kind, counts, Some(sizes), settings)?;
    let total_count = chart.total_count;
    let total_size = chart.total_size;
    let mean = chart.center;
    if target.is_some_and(|t| t.is_nan() || t < 0.0) {
        return Err(StatError::InvalidArgument {
            name: "target".into(),
        });
    }

    let (ci, ppm, process_z, z_lower, z_upper) = match distribution {
        AttributeDistribution::Binomial => {
            let integer = |v: f64| (v - v.round()).abs() < 1e-9;
            if !counts.iter().chain(sizes).all(|&v| integer(v)) {
                return Err(StatError::InvalidArgument {
                    name: "binomial counts and sizes must be integers".into(),
                });
            }
            let ci = clopper_pearson(
                total_count.round() as u64,
                total_size.round() as u64,
                confidence,
                Alternative::TwoSided,
            )?;
            let z = |p: f64| -> StatResult<Option<f64>> {
                Ok(if p > 0.0 && p < 1.0 {
                    Some(normal::quantile(1.0 - p)?)
                } else {
                    None
                })
            };
            // Z azalan bir fonksiyon: alt Z üst p'den
            let zl = z(ci.upper.unwrap_or(1.0))?;
            let zu = z(ci.lower.unwrap_or(0.0))?;
            (ci, Some(1e6 * mean), z(mean)?, zl, zu)
        }
        AttributeDistribution::Poisson => {
            let alpha = 1.0 - confidence;
            let c = total_count;
            let lower = if c == 0.0 {
                0.0
            } else {
                chi_squared::quantile(alpha / 2.0, 2.0 * c)? / (2.0 * total_size)
            };
            let upper =
                chi_squared::quantile(1.0 - alpha / 2.0, 2.0 * c + 2.0)? / (2.0 * total_size);
            (
                ConfidenceInterval {
                    level: confidence,
                    lower: Some(lower),
                    upper: Some(upper),
                },
                None,
                None,
                None,
                None,
            )
        }
    };

    let rates: Vec<(f64, f64)> = counts.iter().zip(sizes).map(|(c, n)| (*n, c / n)).collect();
    let (mut cc, mut cn) = (0.0, 0.0);
    let cumulative = counts
        .iter()
        .zip(sizes)
        .map(|(c, n)| {
            cc += c;
            cn += n;
            cc / cn
        })
        .collect();
    let min_rate = rates.iter().map(|r| r.1).fold(f64::INFINITY, f64::min);
    let max_rate = rates.iter().map(|r| r.1).fold(f64::NEG_INFINITY, f64::max);

    Ok(AttributeCapabilityResult {
        distribution,
        total_count,
        total_size,
        mean,
        ci,
        ppm,
        process_z,
        z_lower,
        z_upper,
        target,
        min_rate,
        max_rate,
        cumulative,
        rates,
        chart,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spc::attributes::attribute_test_defaults;

    fn close(a: f64, b: f64, rel: f64) {
        assert!(((a - b) / b).abs() < rel, "{a} != {b}");
    }

    /// Referans: SciPy 1.18 `binomtest(35, 2050).proportion_ci(method="exact")`,
    /// `norm.isf`; birikimli oran NumPy `cumsum` ile.
    #[test]
    fn binomial_matches_scipy() {
        let d = [3.0, 5.0, 2.0, 4.0, 6.0, 1.0, 3.0, 4.0, 2.0, 5.0];
        let n = [
            200.0, 220.0, 180.0, 200.0, 250.0, 190.0, 210.0, 200.0, 205.0, 195.0,
        ];
        let r = attribute_capability(
            AttributeDistribution::Binomial,
            &d,
            &n,
            0.95,
            Some(0.01),
            &attribute_test_defaults(),
        )
        .unwrap();
        assert_eq!((r.total_count, r.total_size), (35.0, 2050.0));
        close(r.mean, 0.01707317073170732, 1e-14);
        close(r.ci.lower.unwrap(), 0.011920164287552526, 1e-9);
        close(r.ci.upper.unwrap(), 0.023665294447330947, 1e-9);
        close(r.ppm.unwrap(), 17073.17073170732, 1e-12);
        close(r.process_z.unwrap(), 2.1183393130136667, 1e-10);
        close(r.z_lower.unwrap(), 1.9833299247768879, 1e-9);
        close(r.z_upper.unwrap(), 2.2596927178977113, 1e-9);
        close(r.cumulative[0], 0.015, 1e-14);
        close(r.cumulative[1], 0.01904761904761905, 1e-14);
        close(r.cumulative[2], 0.016666666666666666, 1e-14);
        assert_eq!(r.chart.chart, AttributeChart::P);
        close(r.min_rate, 1.0 / 190.0, 1e-14);
        close(r.max_rate, 5.0 / 195.0, 1e-14);
    }

    /// Referans: SciPy 1.18 `chi2.ppf(0.025, 80)/168`, `chi2.ppf(0.975, 82)/168`.
    #[test]
    fn poisson_matches_scipy() {
        let c = [4.0, 7.0, 3.0, 5.0, 8.0, 2.0, 6.0, 5.0];
        let u = [10.0, 12.0, 8.0, 10.0, 14.0, 9.0, 11.0, 10.0];
        let r = attribute_capability(
            AttributeDistribution::Poisson,
            &c,
            &u,
            0.95,
            None,
            &attribute_test_defaults(),
        )
        .unwrap();
        close(r.mean, 0.47619047619047616, 1e-14);
        close(r.ci.lower.unwrap(), 0.3401974576403448, 1e-9);
        close(r.ci.upper.unwrap(), 0.6484362733807627, 1e-9);
        assert!(r.ppm.is_none() && r.process_z.is_none());
        assert_eq!(r.chart.chart, AttributeChart::U);
    }

    #[test]
    fn binomial_rejects_fractional_counts() {
        let r = attribute_capability(
            AttributeDistribution::Binomial,
            &[1.5, 2.0],
            &[10.0, 10.0],
            0.95,
            None,
            &attribute_test_defaults(),
        );
        assert!(r.is_err());
    }
}
