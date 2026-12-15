//! Nitelik (sayma) verisi için kontrol grafikleri: P, NP, C, U.
//!
//! Sınırlar her noktanın örneklem büyüklüğüne göre hesaplanır (değişken
//! örneklem büyüklüğünde basamaklı sınırlar):
//! - P:  p̄ ± 3·√(p̄(1 − p̄)/nᵢ), p̄ = Σd/Σn; üst sınır 1'i aşamaz.
//! - NP: nᵢp̄ ± 3·√(nᵢp̄(1 − p̄)).
//! - C:  c̄ ± 3·√c̄ (her nokta bir denetim birimi).
//! - U:  ū ± 3·√(ū/nᵢ), ū = Σc/Σn.
//!
//! Alt sınır sıfırın altına düşerse sınır yoktur (`None`). Özel neden
//! testleri her noktanın kendi σ'sıyla standartlaştırılmış değere uygulanır;
//! varsayılan olarak testler 1–4 açıktır.

use serde::{Deserialize, Serialize};

use super::charts::{ChartPoint, ChartSeries, SeriesKind};
use super::tests::{TestSettings, run_tests};
use crate::error::{StatError, StatResult};
use crate::numeric::sum;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttributeChart {
    P,
    Np,
    C,
    U,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributeChartResult {
    pub chart: AttributeChart,
    /// p̄, c̄ ya da ū (NP'de p̄).
    pub center: f64,
    pub total_count: f64,
    pub total_size: f64,
    pub series: ChartSeries,
}

/// Nitelik grafikleri için varsayılan testler (1–4).
pub fn attribute_test_defaults() -> TestSettings {
    TestSettings {
        enabled: vec![1, 2, 3, 4],
        ..TestSettings::default()
    }
}

/// `counts`: kusurlu sayısı (P, NP) ya da kusur sayısı (C, U).
/// `sizes`: örneklem büyüklüğü (C'de yok sayılır, `None` verilebilir).
pub fn attribute_chart(
    chart: AttributeChart,
    counts: &[f64],
    sizes: Option<&[f64]>,
    settings: &TestSettings,
) -> StatResult<AttributeChartResult> {
    let k = counts.len();
    if k < 2 {
        return Err(StatError::NotEnoughData { needed: 2, got: k });
    }
    if counts
        .iter()
        .any(|c| c.is_nan() || *c < 0.0 || !c.is_finite())
    {
        return Err(StatError::InvalidArgument {
            name: "counts must be non-negative".into(),
        });
    }
    let ones = vec![1.0; k];
    let n: &[f64] = match (chart, sizes) {
        (AttributeChart::C, _) => &ones,
        (_, Some(s)) => {
            if s.len() != k {
                return Err(StatError::LengthMismatch {
                    expected: k,
                    got: s.len(),
                });
            }
            if s.iter().any(|v| v.is_nan() || *v <= 0.0) {
                return Err(StatError::InvalidArgument {
                    name: "sample sizes must be positive".into(),
                });
            }
            s
        }
        (_, None) => {
            return Err(StatError::InvalidArgument {
                name: "sample sizes required".into(),
            });
        }
    };
    if matches!(chart, AttributeChart::P | AttributeChart::Np)
        && counts.iter().zip(n).any(|(c, s)| c > s)
    {
        return Err(StatError::InvalidArgument {
            name: "defectives exceed sample size".into(),
        });
    }
    let total_count = sum(counts.iter().copied());
    let total_size = sum(n.iter().copied());
    let center = total_count / total_size;
    if center <= 0.0 || (matches!(chart, AttributeChart::P | AttributeChart::Np) && center >= 1.0) {
        return Err(StatError::InvalidArgument {
            name: "no variation (all zero or all defective)".into(),
        });
    }

    let mut points = Vec::with_capacity(k);
    let mut z = Vec::with_capacity(k);
    for (&c, &ni) in counts.iter().zip(n) {
        let (value, mid, sigma) = match chart {
            AttributeChart::P => (c / ni, center, (center * (1.0 - center) / ni).sqrt()),
            AttributeChart::Np => (c, ni * center, (ni * center * (1.0 - center)).sqrt()),
            AttributeChart::C => (c, center, center.sqrt()),
            AttributeChart::U => (c / ni, center, (center / ni).sqrt()),
        };
        let mut ucl = mid + 3.0 * sigma;
        if chart == AttributeChart::P {
            ucl = ucl.min(1.0);
        }
        let lcl = mid - 3.0 * sigma;
        z.push(Some((value - mid) / sigma));
        points.push(ChartPoint {
            value: Some(value),
            center: mid,
            lcl: if lcl > 0.0 { Some(lcl) } else { None },
            ucl,
            size: ni.round() as usize,
            failed_tests: vec![],
        });
    }
    for (p, t) in points.iter_mut().zip(run_tests(&z, settings)) {
        p.failed_tests = t;
    }
    let kind = match chart {
        AttributeChart::P => SeriesKind::Proportion,
        AttributeChart::Np => SeriesKind::Defectives,
        AttributeChart::C => SeriesKind::Defects,
        AttributeChart::U => SeriesKind::DefectsPerUnit,
    };
    Ok(AttributeChartResult {
        chart,
        center,
        total_count,
        total_size,
        series: ChartSeries { kind, points },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Montgomery, Introduction to Statistical Quality Control, Örnek 7.1
    // (portakal suyu kutuları, 30 örneklem × 50): p̄ = 0,2313, ÜKS = 0,4102,
    // AKS = 0,0524; 15. ve 23. örneklemler sınır dışında.
    const CANS: [f64; 30] = [
        12., 15., 8., 10., 4., 7., 16., 9., 14., 10., 5., 6., 17., 12., 22., 8., 10., 5., 13., 11.,
        20., 18., 24., 15., 9., 12., 7., 13., 9., 6.,
    ];

    #[test]
    fn p_chart_textbook() {
        let n = [50.0; 30];
        let r = attribute_chart(
            AttributeChart::P,
            &CANS,
            Some(&n),
            &attribute_test_defaults(),
        )
        .unwrap();
        assert!((r.center - 347.0 / 1500.0).abs() < 1e-15);
        let p0 = &r.series.points[0];
        assert!((p0.ucl - 0.4102).abs() < 5e-5);
        assert!((p0.lcl.unwrap() - 0.0524).abs() < 5e-5);
        let out: Vec<usize> = r
            .series
            .points
            .iter()
            .enumerate()
            .filter(|(_, p)| p.failed_tests.contains(&1))
            .map(|(i, _)| i + 1)
            .collect();
        assert_eq!(out, vec![15, 23]);
    }

    #[test]
    fn np_chart_matches_p_chart_scaled() {
        let n = [50.0; 30];
        let p = attribute_chart(
            AttributeChart::P,
            &CANS,
            Some(&n),
            &attribute_test_defaults(),
        )
        .unwrap();
        let np = attribute_chart(
            AttributeChart::Np,
            &CANS,
            Some(&n),
            &attribute_test_defaults(),
        )
        .unwrap();
        for (a, b) in p.series.points.iter().zip(&np.series.points) {
            assert!((a.ucl * 50.0 - b.ucl).abs() < 1e-12);
            assert_eq!(a.failed_tests, b.failed_tests);
        }
    }

    // Montgomery, Örnek 7.3 (baskılı devre kartı uygunsuzlukları, 26 örneklem):
    // c̄ = 19,85, ÜKS = 33,22, AKS = 6,48; 6. ve 20. örneklemler sınır dışında.
    #[test]
    fn c_chart_textbook() {
        let c = [
            21., 24., 16., 12., 15., 5., 28., 20., 31., 25., 20., 24., 16., 19., 10., 17., 13.,
            22., 18., 39., 30., 24., 16., 19., 17., 15.,
        ];
        let r = attribute_chart(AttributeChart::C, &c, None, &attribute_test_defaults()).unwrap();
        assert!((r.center - 516.0 / 26.0).abs() < 1e-14);
        let p0 = &r.series.points[0];
        // Kitap c̄'yi 19,85'e yuvarlayıp sınırları ondan hesaplar; tam
        // değerler 33,211 ve 6,481.
        assert!((p0.ucl - 33.22).abs() < 1e-2);
        assert!((p0.lcl.unwrap() - 6.48).abs() < 1e-2);
        let s = (516.0f64 / 26.0).sqrt();
        assert!((p0.ucl - (516.0 / 26.0 + 3.0 * s)).abs() < 1e-13);
        let out: Vec<usize> = r
            .series
            .points
            .iter()
            .enumerate()
            .filter(|(_, p)| p.failed_tests.contains(&1))
            .map(|(i, _)| i + 1)
            .collect();
        assert_eq!(out, vec![6, 20]);
    }

    #[test]
    fn u_chart_variable_sizes() {
        // Elle: ū = 12/8 = 1,5; n = 2 için σ = √(1,5/2).
        let c = [3.0, 4.0, 5.0];
        let n = [2.0, 2.0, 4.0];
        let r =
            attribute_chart(AttributeChart::U, &c, Some(&n), &attribute_test_defaults()).unwrap();
        assert!((r.center - 1.5).abs() < 1e-15);
        let s = (1.5f64 / 2.0).sqrt();
        assert!((r.series.points[0].ucl - (1.5 + 3.0 * s)).abs() < 1e-14);
        assert!(r.series.points[0].lcl.is_none());
        assert!((r.series.points[2].value.unwrap() - 1.25).abs() < 1e-15);
    }

    #[test]
    fn rejects_bad_input() {
        let t = attribute_test_defaults();
        assert!(attribute_chart(AttributeChart::P, &[1.0, 2.0], None, &t).is_err());
        assert!(attribute_chart(AttributeChart::P, &[6.0, 2.0], Some(&[5.0, 5.0]), &t).is_err());
        assert!(attribute_chart(AttributeChart::C, &[0.0, 0.0], None, &t).is_err());
        assert!(attribute_chart(AttributeChart::C, &[-1.0, 2.0], None, &t).is_err());
    }
}
