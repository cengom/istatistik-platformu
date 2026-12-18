//! Nitelik (sayma) verisi için kontrol grafikleri: P, NP, C, U.
//!
//! Sınırlar her noktanın örneklem büyüklüğüne göre hesaplanır (değişken
//! örneklem büyüklüğünde basamaklı sınırlar):
//! - P:  p̄ ± 3·√(p̄(1 − p̄)/nᵢ), p̄ = Σd/Σn; üst sınır 1'i aşamaz.
//! - NP: nᵢp̄ ± 3·√(nᵢp̄(1 − p̄)).
//! - C:  c̄ ± 3·√c̄ (her nokta bir denetim birimi).
//! - U:  ū ± 3·√(ū/nᵢ), ū = Σc/Σn.
//!
//! - Laney P′ ve U′: büyük örneklemlerde aşırı (ya da eksik) yayılımı
//!   düzeltir. Önce zᵢ = (değerᵢ − merkez)/σᵢ (P ya da U'nun σᵢ'si),
//!   sonra σ_z = MR̄(z)/d₂ (d₂ = 1,128, ardışık iki z farkı) hesaplanır ve
//!   sınırlar merkez ± 3·σᵢ·σ_z olur (Laney 2002, Quality Engineering
//!   14(4), 531–537). σ_z ≈ 1 ise P/U ile aynıdır.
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
    /// Laney P′.
    LaneyP,
    /// Laney U′.
    LaneyU,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributeChartResult {
    pub chart: AttributeChart,
    /// p̄, c̄ ya da ū (NP'de p̄).
    pub center: f64,
    pub total_count: f64,
    pub total_size: f64,
    /// Laney grafiklerinde σ_z (gözlenen yayılımın binom/Poisson yayılımına
    /// oranı).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sigma_z: Option<f64>,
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
    let binomial = matches!(
        chart,
        AttributeChart::P | AttributeChart::Np | AttributeChart::LaneyP
    );
    if binomial && counts.iter().zip(n).any(|(c, s)| c > s) {
        return Err(StatError::InvalidArgument {
            name: "defectives exceed sample size".into(),
        });
    }
    let total_count = sum(counts.iter().copied());
    let total_size = sum(n.iter().copied());
    let center = total_count / total_size;
    if center <= 0.0 || (binomial && center >= 1.0) {
        return Err(StatError::InvalidArgument {
            name: "no variation (all zero or all defective)".into(),
        });
    }

    let base = |c: f64, ni: f64| match chart {
        AttributeChart::P | AttributeChart::LaneyP => {
            (c / ni, center, (center * (1.0 - center) / ni).sqrt())
        }
        AttributeChart::Np => (c, ni * center, (ni * center * (1.0 - center)).sqrt()),
        AttributeChart::C => (c, center, center.sqrt()),
        AttributeChart::U | AttributeChart::LaneyU => (c / ni, center, (center / ni).sqrt()),
    };
    let sigma_z = if matches!(chart, AttributeChart::LaneyP | AttributeChart::LaneyU) {
        let z: Vec<f64> = counts
            .iter()
            .zip(n)
            .map(|(&c, &ni)| {
                let (v, m, s) = base(c, ni);
                (v - m) / s
            })
            .collect();
        let mr_bar = sum(z.windows(2).map(|w| (w[1] - w[0]).abs())) / (k - 1) as f64;
        let sz = mr_bar / super::constants::d2(2)?;
        if sz.is_nan() || sz <= 0.0 {
            return Err(StatError::InvalidArgument {
                name: "no variation (all zero or all defective)".into(),
            });
        }
        Some(sz)
    } else {
        None
    };

    let mut points = Vec::with_capacity(k);
    let mut z = Vec::with_capacity(k);
    for (&c, &ni) in counts.iter().zip(n) {
        let (value, mid, sigma) = base(c, ni);
        let sigma = sigma * sigma_z.unwrap_or(1.0);
        let mut ucl = mid + 3.0 * sigma;
        if matches!(chart, AttributeChart::P | AttributeChart::LaneyP) {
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
        AttributeChart::P | AttributeChart::LaneyP => SeriesKind::Proportion,
        AttributeChart::Np => SeriesKind::Defectives,
        AttributeChart::C => SeriesKind::Defects,
        AttributeChart::U | AttributeChart::LaneyU => SeriesKind::DefectsPerUnit,
    };
    Ok(AttributeChartResult {
        chart,
        center,
        total_count,
        total_size,
        sigma_z,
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

    // Laney P′ ve U′: referanslar NumPy ile bağımsız hesaplandı
    // (z = (p − p̄)/σ, σ_z = ortalama|Δz|/(2/√π), sınırlar p̄ ± 3σσ_z).
    // Aşırı yayılımlı büyük örneklemler: P grafiği 7 noktayı dışarıda
    // gösterir, P′ hiçbirini.
    const LANEY_D: [f64; 20] = [
        180., 231., 155., 402., 210., 265., 190., 320., 148., 275., 233., 301., 170., 255., 209.,
        288., 195., 342., 160., 240.,
    ];
    const LANEY_N: [f64; 20] = [
        2500., 2700., 2400., 3100., 2600., 2900., 2550., 3000., 2350., 2800., 2750., 2950., 2450.,
        2850., 2650., 3050., 2500., 3200., 2400., 2700.,
    ];

    fn out_points(r: &AttributeChartResult) -> Vec<usize> {
        r.series
            .points
            .iter()
            .enumerate()
            .filter(|(_, p)| p.failed_tests.contains(&1))
            .map(|(i, _)| i + 1)
            .collect()
    }

    #[test]
    fn laney_p_prime() {
        let t = attribute_test_defaults();
        let p = attribute_chart(AttributeChart::P, &LANEY_D, Some(&LANEY_N), &t).unwrap();
        assert_eq!(out_points(&p), vec![3, 4, 8, 9, 13, 18, 19]);
        assert_eq!(p.sigma_z, None);
        let r = attribute_chart(AttributeChart::LaneyP, &LANEY_D, Some(&LANEY_N), &t).unwrap();
        assert!((r.center - 0.08766544117647058).abs() < 1e-15);
        assert!((r.sigma_z.unwrap() - 4.339630524001917).abs() < 1e-9);
        let p0 = &r.series.points[0];
        assert!((p0.ucl - 0.16130230437612764).abs() < 1e-9);
        assert!((p0.lcl.unwrap() - 0.01402857797681352).abs() < 1e-9);
        assert!(out_points(&r).is_empty());
    }

    #[test]
    fn laney_u_prime() {
        let c = [45., 52., 38., 61., 49., 55., 42., 70., 40., 58.];
        let n = [110., 120., 95., 130., 115., 125., 100., 140., 105., 128.];
        let r = attribute_chart(
            AttributeChart::LaneyU,
            &c,
            Some(&n),
            &attribute_test_defaults(),
        )
        .unwrap();
        assert!((r.center - 0.4366438356164384).abs() < 1e-15);
        // σ_z < 1: Poisson'dan az yayılım, sınırlar U'dan dar.
        assert!((r.sigma_z.unwrap() - 0.7652500750960904).abs() < 1e-9);
        let p3 = &r.series.points[3];
        assert!((p3.ucl - 0.569694370896291).abs() < 1e-9);
        assert!((p3.lcl.unwrap() - 0.3035933003365857).abs() < 1e-9);
    }
}
