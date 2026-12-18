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

// ------------------------------------------------- bireysel değer ve aralık

/// Bireysel değer grafiğinde bir grup: tüm değerler ve ortalama.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValueGroup {
    pub label: String,
    pub n: usize,
    pub mean: f64,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IndividualValuePlot {
    pub groups: Vec<ValueGroup>,
}

/// Gruplar boş olmamalı; değerler sonlu olmalı.
pub fn individual_value(groups: &[(String, Vec<f64>)]) -> StatResult<IndividualValuePlot> {
    let groups = groups
        .iter()
        .map(|(label, v)| {
            Ok(ValueGroup {
                label: label.clone(),
                n: v.len(),
                mean: crate::descriptive::mean(v)?,
                values: v.clone(),
            })
        })
        .collect::<StatResult<Vec<_>>>()?;
    Ok(IndividualValuePlot { groups })
}

/// Aralık grafiğinde bir grup: ortalama ve grubun kendi std sapmasıyla
/// t güven aralığı x̄ ± t(1 − α/2; n − 1)·s/√n (n < 2 ise aralık yok).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntervalGroup {
    pub label: String,
    pub n: usize,
    pub mean: f64,
    pub std_dev: Option<f64>,
    pub lower: Option<f64>,
    pub upper: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntervalPlot {
    pub confidence: f64,
    pub groups: Vec<IntervalGroup>,
}

pub fn interval_plot(groups: &[(String, Vec<f64>)], confidence: f64) -> StatResult<IntervalPlot> {
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(StatError::InvalidArgument {
            name: "confidence".into(),
        });
    }
    let groups = groups
        .iter()
        .map(|(label, v)| {
            let mean = crate::descriptive::mean(v)?;
            let (std_dev, lower, upper) = if v.len() >= 2 {
                let s = crate::descriptive::std_dev(v)?;
                let df = (v.len() - 1) as f64;
                let h =
                    crate::distributions::students_t::quantile(1.0 - (1.0 - confidence) / 2.0, df)?
                        * s
                        / (v.len() as f64).sqrt();
                (Some(s), Some(mean - h), Some(mean + h))
            } else {
                (None, None, None)
            };
            Ok(IntervalGroup {
                label: label.clone(),
                n: v.len(),
                mean,
                std_dev,
                lower,
                upper,
            })
        })
        .collect::<StatResult<Vec<_>>>()?;
    Ok(IntervalPlot { confidence, groups })
}

// ------------------------------------------------------------- serpme

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScatterPlot {
    pub x_name: String,
    pub y_name: String,
    /// İki değeri de dolu satırlar.
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// Grup sütunu verildiyse her noktanın düzeyi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groups: Option<Vec<String>>,
    /// En küçük kareler doğrusu ŷ = a + b·x (en az iki farklı x varsa).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<[f64; 2]>,
}

/// Serpme grafiği verisi; isteğe bağlı en küçük kareler doğrusu.
pub fn scatter(
    names: [&str; 2],
    x: Vec<f64>,
    y: Vec<f64>,
    groups: Option<Vec<String>>,
    with_fit: bool,
) -> StatResult<ScatterPlot> {
    if x.len() != y.len() {
        return Err(StatError::InvalidArgument {
            name: "x and y lengths differ".into(),
        });
    }
    if x.is_empty() {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    let fit = if with_fit && x.len() >= 2 {
        let mx = crate::descriptive::mean(&x)?;
        let my = crate::descriptive::mean(&y)?;
        let sxx: f64 = x.iter().map(|v| (v - mx) * (v - mx)).sum();
        let sxy: f64 = x.iter().zip(&y).map(|(a, b)| (a - mx) * (b - my)).sum();
        (sxx > 0.0).then(|| {
            let b = sxy / sxx;
            [my - b * mx, b]
        })
    } else {
        None
    };
    Ok(ScatterPlot {
        x_name: names[0].to_string(),
        y_name: names[1].to_string(),
        x,
        y,
        groups,
        fit,
    })
}

// ------------------------------------------------------- çubuk ve pasta

/// Kategori başına gösterilen değer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CategoryStatistic {
    /// Gözlem sayısı.
    #[default]
    Count,
    /// Değer sütununun toplamı.
    Sum,
    /// Değer sütununun ortalaması.
    Mean,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CategoryBar {
    pub label: String,
    /// Kategorideki gözlem sayısı (değer sütunu verildiyse değeri dolu olanlar).
    pub n: usize,
    pub value: f64,
    /// Değerin tüm kategorilerin toplamına oranı, % (ortalamada `None`).
    pub percent: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CategoryChart {
    pub statistic: CategoryStatistic,
    pub categories: Vec<CategoryBar>,
}

/// Kategoriler ilk görülme sırasıyla. `values` verildiyse etiketle aynı
/// uzunlukta olmalı; eksik değerli satırlar atlanır. Toplam/ortalama için
/// değer sütunu gerekir.
pub fn category_chart(
    labels: &[Option<String>],
    values: Option<&[Option<f64>]>,
    statistic: CategoryStatistic,
) -> StatResult<CategoryChart> {
    if statistic != CategoryStatistic::Count && values.is_none() {
        return Err(StatError::InvalidArgument {
            name: "value column required".into(),
        });
    }
    let mut cats: Vec<(String, usize, f64)> = Vec::new();
    for (i, l) in labels.iter().enumerate() {
        let Some(l) = l else { continue };
        let v = match values {
            Some(vs) => match vs.get(i).copied().flatten() {
                Some(v) if v.is_finite() => v,
                _ => continue,
            },
            None => 0.0,
        };
        match cats.iter_mut().find(|c| &c.0 == l) {
            Some(c) => {
                c.1 += 1;
                c.2 += v;
            }
            None => cats.push((l.clone(), 1, v)),
        }
    }
    if cats.is_empty() {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    let value = |c: &(String, usize, f64)| match statistic {
        CategoryStatistic::Count => c.1 as f64,
        CategoryStatistic::Sum => c.2,
        CategoryStatistic::Mean => c.2 / c.1 as f64,
    };
    let total: f64 = cats.iter().map(value).sum();
    let percent_ok = statistic != CategoryStatistic::Mean && total != 0.0;
    Ok(CategoryChart {
        statistic,
        categories: cats
            .iter()
            .map(|c| CategoryBar {
                label: c.0.clone(),
                n: c.1,
                value: value(c),
                percent: percent_ok.then(|| 100.0 * value(c) / total),
            })
            .collect(),
    })
}

// ---------------------------------------------------------- grafiksel özet

/// Medyanın sıra istatistiği güven aralığı [x₍k₎, x₍n−k+1₎]; gerçekleşen
/// güven düzeyi istenen düzeyden düşük olmayan en dar aralık.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MedianInterval {
    pub lower: f64,
    pub upper: f64,
    /// 1 − 2·P(B ≤ k − 1), B ~ Binom(n, 1/2).
    pub achieved: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphicalSummary {
    pub confidence: f64,
    pub summary: crate::descriptive::Summary,
    pub histogram: crate::descriptive::Histogram,
    pub box_plot: BoxStats,
    /// Anderson-Darling normallik testi.
    pub normality: TestResult,
    /// x̄ ± t·s/√n.
    pub mean_interval: [f64; 2],
    /// √((n − 1)s²/χ²) aralığı.
    pub std_dev_interval: [f64; 2],
    /// Çok küçük örneklemde (n < 6, %95) yok.
    pub median_interval: Option<MedianInterval>,
}

/// Bir sütunun grafiksel özeti: tanımlayıcı istatistikler, histogram, kutu
/// grafiği, normallik testi ve ortalama, std sapma, medyan güven aralıkları.
pub fn graphical_summary(x: &[f64], confidence: f64) -> StatResult<GraphicalSummary> {
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(StatError::InvalidArgument {
            name: "confidence".into(),
        });
    }
    let n = x.len();
    if n < 3 {
        return Err(StatError::NotEnoughData { needed: 3, got: n });
    }
    let summary = crate::descriptive::summarize_complete(x)?;
    let s = summary
        .std_dev
        .ok_or(StatError::NotEnoughData { needed: 2, got: n })?;
    let alpha = 1.0 - confidence;
    let df = (n - 1) as f64;
    let h =
        crate::distributions::students_t::quantile(1.0 - alpha / 2.0, df)? * s / (n as f64).sqrt();
    let chi = crate::distributions::chi_squared::quantile;
    let ss = df * s * s;
    let std_dev_interval = [
        (ss / chi(1.0 - alpha / 2.0, df)?).sqrt(),
        (ss / chi(alpha / 2.0, df)?).sqrt(),
    ];
    let mut sorted = x.to_vec();
    sorted.sort_by(f64::total_cmp);
    // k: P(B ≤ k − 1) ≤ α/2 olan en büyük k (1'den).
    let mut cum = 0.0;
    let mut k = 0usize;
    let ln_half_n = -(n as f64) * std::f64::consts::LN_2;
    let ln_n1 = crate::distributions::special::ln_gamma(n as f64 + 1.0);
    for j in 0..n / 2 {
        let lp = ln_n1
            - crate::distributions::special::ln_gamma(j as f64 + 1.0)
            - crate::distributions::special::ln_gamma((n - j) as f64 + 1.0)
            + ln_half_n;
        if cum + lp.exp() > alpha / 2.0 {
            break;
        }
        cum += lp.exp();
        k = j + 1;
    }
    let median_interval = (k >= 1).then(|| MedianInterval {
        lower: sorted[k - 1],
        upper: sorted[n - k],
        achieved: 1.0 - 2.0 * cum,
    });
    Ok(GraphicalSummary {
        confidence,
        mean_interval: [summary.mean - h, summary.mean + h],
        std_dev_interval,
        median_interval,
        histogram: crate::descriptive::histogram(x, None)?,
        box_plot: box_stats("", x)?,
        normality: hypothesis::anderson_darling(x)?,
        summary,
    })
}

// ---------------------------------------------------------- zaman serisi

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeSeries {
    pub name: String,
    /// Satır sırasıyla; eksikler `None` (çizgi orada kesilir).
    pub values: Vec<Option<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeSeriesPlot {
    pub series: Vec<TimeSeries>,
    /// Zaman/etiket sütunu verildiyse satır etiketleri.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<String>>,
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

    /// Referans: SciPy 1.18 `t.ppf(0,975; n − 1)·s/√n` (grup std sapmasıyla)
    /// ve `linregress`.
    #[test]
    fn interval_individual_and_scatter() {
        let g = vec![
            ("A".to_string(), vec![18.2, 17.9, 18.5, 18.1, 18.4]),
            ("B".to_string(), vec![18.9, 19.2, 18.7, 19.0]),
            ("C".to_string(), vec![17.5]),
        ];
        let r = interval_plot(&g, 0.95).unwrap();
        assert!((r.groups[0].lower.unwrap() - 17.92355678349334).abs() < 1e-10);
        assert!((r.groups[0].upper.unwrap() - 18.51644321650666).abs() < 1e-10);
        assert!((r.groups[1].lower.unwrap() - 18.618760486558212).abs() < 1e-10);
        assert!(r.groups[2].lower.is_none());
        let iv = individual_value(&g).unwrap();
        assert!((iv.groups[1].mean - 18.95).abs() < 1e-12);
        assert_eq!(iv.groups[0].values.len(), 5);

        let x = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let y = vec![2.1, 3.9, 6.2, 7.8, 10.1, 12.2];
        let sc = scatter(["x", "y"], x, y, None, true).unwrap();
        let [a, b] = sc.fit.unwrap();
        assert!((a - -0.019999999999998685).abs() < 1e-12);
        assert!((b - 2.0199999999999996).abs() < 1e-12);
        let flat = scatter(["x", "y"], vec![1.0, 1.0], vec![2.0, 3.0], None, true).unwrap();
        assert!(flat.fit.is_none());
    }

    #[test]
    fn category_chart_counts_sums_means() {
        let l: Vec<Option<String>> = ["a", "b", "a", "c", "a", "b"]
            .iter()
            .map(|s| Some(s.to_string()))
            .chain([None])
            .collect();
        let r = category_chart(&l, None, CategoryStatistic::Count).unwrap();
        let counts: Vec<f64> = r.categories.iter().map(|c| c.value).collect();
        assert_eq!(counts, vec![3.0, 2.0, 1.0]);
        assert!((r.categories[0].percent.unwrap() - 50.0).abs() < 1e-12);
        let v = [
            Some(1.0),
            Some(2.0),
            Some(3.0),
            None,
            Some(5.0),
            Some(4.0),
            Some(9.0),
        ];
        let r = category_chart(&l, Some(&v), CategoryStatistic::Sum).unwrap();
        // c'nin tek değeri eksik: kategori düşer.
        assert_eq!(r.categories.len(), 2);
        assert_eq!(r.categories[0].value, 9.0);
        assert!((r.categories[1].percent.unwrap() - 40.0).abs() < 1e-12);
        let r = category_chart(&l, Some(&v), CategoryStatistic::Mean).unwrap();
        assert_eq!(r.categories[1].value, 3.0);
        assert!(r.categories[0].percent.is_none());
        assert!(category_chart(&l, None, CategoryStatistic::Mean).is_err());
    }

    /// Referans: SciPy 1.18 `t.ppf`, `chi2.ppf` ve medyan için
    /// `binom.cdf(k − 1; n; 0,5) ≤ α/2` koşuluyla sıra istatistikleri
    /// (Conover, Practical Nonparametric Statistics, 3.2).
    #[test]
    fn graphical_summary_intervals() {
        let x = [
            12.1, 14.3, 11.8, 15.2, 13.9, 12.7, 16.1, 13.0, 12.9, 14.8, 12.0, 13.6, 14.1, 12.4,
            15.5,
        ];
        let r = graphical_summary(&x, 0.95).unwrap();
        assert!((r.mean_interval[0] - 12.874470602673554).abs() < 1e-10);
        assert!((r.mean_interval[1] - 14.37886273065978).abs() < 1e-10);
        assert!((r.std_dev_interval[0] - 0.9944403957814882).abs() < 1e-9);
        assert!((r.std_dev_interval[1] - 2.1421581987911105).abs() < 1e-9);
        let m = r.median_interval.unwrap();
        assert_eq!((m.lower, m.upper), (12.4, 14.8));
        assert!((m.achieved - 0.96484375).abs() < 1e-12);
        assert!((r.normality.statistic - 0.25491142953125134).abs() < 1e-9);
        // n = 5'te %95 için sıra istatistiği aralığı kurulamaz.
        let small = graphical_summary(&[1.0, 2.0, 3.0, 4.0, 5.0], 0.95).unwrap();
        assert!(small.median_interval.is_none());
    }
}
