//! Grafiklerin arkasındaki hesaplar: Pareto, normal olasılık ve kutu grafiği.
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

/// Bir kutunun özeti. Çeyreklikler tanımlayıcı istatistiklerle aynı tanımı
/// (Hyndman-Fan tür 6) kullanır. Bıyıklar [Q1 − 1,5·IQR, Q3 + 1,5·IQR]
/// aralığındaki en uç gözlemlere uzanır; dışındakiler aykırı değerdir.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoxStats {
    pub label: String,
    pub n: usize,
    pub mean: f64,
    pub min: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub max: f64,
    pub lower_whisker: f64,
    pub upper_whisker: f64,
    /// Artan sırada.
    pub outliers: Vec<f64>,
}

pub fn box_stats(label: &str, values: &[f64]) -> StatResult<BoxStats> {
    if values.is_empty() {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    let mut x = values.to_vec();
    x.sort_by(f64::total_cmp);
    let q1 = crate::descriptive::percentile_sorted(&x, 0.25)?;
    let median = crate::descriptive::percentile_sorted(&x, 0.5)?;
    let q3 = crate::descriptive::percentile_sorted(&x, 0.75)?;
    let iqr = q3 - q1;
    let (lo, hi) = (q1 - 1.5 * iqr, q3 + 1.5 * iqr);
    let inside: Vec<f64> = x.iter().copied().filter(|v| *v >= lo && *v <= hi).collect();
    Ok(BoxStats {
        label: label.to_string(),
        n: x.len(),
        mean: sum(x.iter().copied()) / x.len() as f64,
        min: x[0],
        q1,
        median,
        q3,
        max: x[x.len() - 1],
        // Kutunun kendisi her zaman içeride; boş kalamaz.
        lower_whisker: inside.first().copied().unwrap_or(q1),
        upper_whisker: inside.last().copied().unwrap_or(q3),
        outliers: x.iter().copied().filter(|v| *v < lo || *v > hi).collect(),
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoxPlot {
    pub boxes: Vec<BoxStats>,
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

    /// Referans: NumPy `percentile(x, [25, 50, 75], method="weibull")`
    /// (Hyndman-Fan tür 6); bıyık ve aykırılar 1,5·IQR kuralıyla elle.
    #[test]
    fn box_stats_matches_numpy_type6() {
        let x = [
            12.1, 14.3, 13.8, 15.2, 13.1, 12.9, 14.0, 13.5, 22.4, 13.3, 14.8, 6.2, 13.9, 14.1,
        ];
        let b = box_stats("A", &x).unwrap();
        assert!((b.q1 - 13.05).abs() < 1e-12);
        assert!((b.median - 13.85).abs() < 1e-12);
        assert!((b.q3 - 14.425).abs() < 1e-12);
        assert_eq!((b.lower_whisker, b.upper_whisker), (12.1, 15.2));
        assert_eq!(b.outliers, vec![6.2, 22.4]);
        assert!((b.mean - 13.828571428571431).abs() < 1e-12);
        assert_eq!((b.min, b.max, b.n), (6.2, 22.4, 14));
    }
}

/// Balık kılçığı diyagramının bir ana dalı.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CauseBranch {
    pub column: crate::data::ColumnId,
    pub name: String,
    pub causes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CauseEffect {
    pub effect: String,
    pub branches: Vec<CauseBranch>,
}

/// Neden-sonuç diyagramının yapısı: her sütun bir dal (adı sütun adı), dolu
/// hücreler sırasıyla nedenler; tekrarlar bir kez yazılır. Hesap yoktur;
/// çizim arayüzdedir.
pub fn cause_effect(effect: &str, columns: &[&crate::data::Column]) -> StatResult<CauseEffect> {
    use crate::data::ColumnData;
    if columns.is_empty() {
        return Err(StatError::InvalidArgument {
            name: "branches".into(),
        });
    }
    let branches = columns
        .iter()
        .map(|c| {
            let mut causes: Vec<String> = Vec::new();
            let mut add = |s: String| {
                let s = s.trim().to_string();
                if !s.is_empty() && !causes.contains(&s) {
                    causes.push(s);
                }
            };
            match &c.data {
                ColumnData::Text(v) => v.iter().flatten().for_each(|s| add(s.clone())),
                ColumnData::Numeric(v) => v.iter().flatten().for_each(|x| add(x.to_string())),
                ColumnData::Date(v) => v.iter().flatten().for_each(|x| add(x.to_string())),
            }
            CauseBranch {
                column: c.id.clone(),
                name: c.name.clone(),
                causes,
            }
        })
        .collect();
    Ok(CauseEffect {
        effect: effect.trim().to_string(),
        branches,
    })
}

#[cfg(test)]
mod cause_effect_tests {
    use super::*;
    use crate::data::Column;

    #[test]
    fn branches_from_columns() {
        let a = Column::text(
            "a",
            "Makine",
            vec![
                Some("Aşınmış kalıp".into()),
                None,
                Some(" Titreşim ".into()),
                Some("Aşınmış kalıp".into()),
            ],
        );
        let b = Column::text("b", "İnsan", vec![]);
        let r = cause_effect(" Çapak ", &[&a, &b]).unwrap();
        assert_eq!(r.effect, "Çapak");
        assert_eq!(r.branches[0].causes, ["Aşınmış kalıp", "Titreşim"]);
        assert!(r.branches[1].causes.is_empty());
        assert!(cause_effect("x", &[]).is_err());
    }
}
