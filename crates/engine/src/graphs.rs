//! Grafiklerin arkasındaki hesaplar: Pareto ve normal olasılık grafiği.
//! Arayüz yalnızca bu sonuçları çizer.

use serde::{Deserialize, Serialize};

use crate::distributions::normal;
use crate::error::{StatError, StatResult};
use crate::hypothesis::{self, TestResult};
use crate::numeric::sum;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParetoBar {
    pub label: String,
    pub count: f64,
    pub percent: f64,
    pub cumulative_percent: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParetoResult {
    pub total: f64,
    pub bars: Vec<ParetoBar>,
    /// "Diğer" çubuğunda birleştirilen kategori sayısı (0: birleştirme yok).
    pub other_categories: usize,
}

/// Pareto analizi. `counts` verilmezse her etiket bir kez sayılır (ham kusur
/// listesi). Kategoriler büyükten küçüğe sıralanır; eşitlikte ilk görülen önce.
/// `combine_after` verilirse birikimli yüzde bu değere ulaştıktan sonraki
/// kategoriler "Diğer" çubuğunda (`other_label`) birleştirilir ve en sona konur.
pub fn pareto(
    labels: &[String],
    counts: Option<&[f64]>,
    combine_after: Option<f64>,
    other_label: &str,
) -> StatResult<ParetoResult> {
    if let Some(c) = counts {
        if c.len() != labels.len() {
            return Err(StatError::LengthMismatch {
                expected: labels.len(),
                got: c.len(),
            });
        }
        if c.iter().any(|v| v.is_nan() || *v < 0.0) {
            return Err(StatError::InvalidArgument {
                name: "counts must be non-negative".into(),
            });
        }
    }
    let mut cats: Vec<(String, f64)> = Vec::new();
    for (i, l) in labels.iter().enumerate() {
        let w = counts.map_or(1.0, |c| c[i]);
        match cats.iter_mut().find(|c| &c.0 == l) {
            Some(c) => c.1 += w,
            None => cats.push((l.clone(), w)),
        }
    }
    let total = sum(cats.iter().map(|c| c.1));
    if cats.is_empty() || total <= 0.0 {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    // Kararlı sıralama: eşit sayılarda ilk görülen önde kalır.
    cats.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut kept: Vec<(String, f64)> = Vec::new();
    let mut other = 0.0;
    let mut other_n = 0usize;
    let mut running = 0.0;
    for (l, c) in cats {
        let reached = combine_after.is_some_and(|lim| 100.0 * running / total >= lim);
        if reached {
            other += c;
            other_n += 1;
        } else {
            running += c;
            kept.push((l, c));
        }
    }
    // Tek bir kategoriyi "Diğer" diye adlandırmanın anlamı yok: birleştirmesiz hesapla.
    if other_n == 1 {
        return pareto(labels, counts, None, other_label);
    }
    if other_n > 0 {
        kept.push((other_label.to_string(), other));
    }
    let mut cum = 0.0;
    let bars = kept
        .into_iter()
        .map(|(label, count)| {
            cum += count;
            ParetoBar {
                label,
                count,
                percent: 100.0 * count / total,
                cumulative_percent: 100.0 * cum / total,
            }
        })
        .collect();
    Ok(ParetoResult {
        total,
        bars,
        other_categories: if other_n > 1 { other_n } else { 0 },
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProbabilityPlot {
    /// Sıralı veri.
    pub x: Vec<f64>,
    /// Çizim konumu (Blom: (i − 3/8)/(n + 1/4)).
    pub p: Vec<f64>,
    /// Standart normal yüzdelik Φ⁻¹(p).
    pub z: Vec<f64>,
    pub mean: f64,
    pub std_dev: f64,
    /// Olasılık ekseni işaretleri: (yüzde, Φ⁻¹(yüzde/100)).
    pub ticks: Vec<(f64, f64)>,
    /// Anderson-Darling normallik testi.
    pub test: TestResult,
}

/// Normal olasılık grafiği. Doğru `x = ortalama + std_sapma · z` ile çizilir.
pub fn normal_probability_plot(x: &[f64]) -> StatResult<ProbabilityPlot> {
    let test = hypothesis::anderson_darling(x)?;
    let mut sorted = x.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len() as f64;
    let p: Vec<f64> = (1..=sorted.len())
        .map(|i| (i as f64 - 0.375) / (n + 0.25))
        .collect();
    let z = p
        .iter()
        .map(|&q| normal::quantile(q))
        .collect::<StatResult<_>>()?;
    let s = &test.samples[0];
    let ticks = [1.0, 5.0, 10.0, 25.0, 50.0, 75.0, 90.0, 95.0, 99.0]
        .iter()
        .map(|&pc| Ok((pc, normal::quantile(pc / 100.0)?)))
        .collect::<StatResult<_>>()?;
    Ok(ProbabilityPlot {
        ticks,
        mean: s.mean,
        std_dev: s.std_dev,
        x: sorted,
        p,
        z,
        test,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn pareto_from_raw_labels() {
        let r = pareto(
            &s(&["çizik", "çapak", "çizik", "ölçü", "çizik", "çapak"]),
            None,
            None,
            "Diğer",
        )
        .unwrap();
        assert_eq!(r.total, 6.0);
        let labels: Vec<&str> = r.bars.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, vec!["çizik", "çapak", "ölçü"]);
        assert!((r.bars[0].percent - 50.0).abs() < 1e-12);
        assert!((r.bars[1].cumulative_percent - 500.0 / 6.0).abs() < 1e-12);
        assert!((r.bars[2].cumulative_percent - 100.0).abs() < 1e-12);
    }

    #[test]
    fn pareto_with_counts_and_other() {
        let l = s(&["A", "B", "C", "D", "E"]);
        let c = [50.0, 30.0, 10.0, 6.0, 4.0];
        let r = pareto(&l, Some(&c), Some(80.0), "Diğer").unwrap();
        // A (50) + B (30) = %80'e ulaşınca kalan C, D, E birleşir.
        let labels: Vec<&str> = r.bars.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, vec!["A", "B", "Diğer"]);
        assert_eq!(r.bars[2].count, 20.0);
        assert_eq!(r.other_categories, 3);
        // Tek kategori kalacaksa birleştirme yapılmaz.
        let r = pareto(&l[..3], Some(&c[..3]), Some(85.0), "Diğer").unwrap();
        assert_eq!(r.bars.len(), 3);
        assert_eq!(r.other_categories, 0);
    }

    #[test]
    fn probability_plot_positions() {
        // Referans: SciPy 1.18 norm.ppf((i − 0,375)/(n + 0,25)).
        let x = [
            24.98, 25.02, 25.01, 24.97, 25.03, 25.00, 24.99, 25.04, 25.01, 24.96, 25.02, 25.00,
        ];
        let r = normal_probability_plot(&x).unwrap();
        assert_eq!(r.x[0], 24.96);
        let want = [
            -1.6350392668017106,
            -1.1139372153566884,
            -0.7916386077433746,
        ];
        for (a, b) in r.z.iter().zip(want) {
            assert!((a - b).abs() < 1e-12, "{a} != {b}");
        }
        // Simetri: z_i = −z_{n+1−i}
        assert!((r.z[0] + r.z[11]).abs() < 1e-12);
        assert!((r.test.p_value - 0.9075659714261349).abs() < 1e-9);
    }
}
