//! Değişken kontrol grafikleri: I-MR, Xbar-R, Xbar-S.
//!
//! Sınırlar 3σ'dır. σ (süreç içi standart sapma) seçilen yöntemle veriden
//! tahmin edilir ya da kullanıcı tarafından tarihsel değer olarak verilir.

use serde::{Deserialize, Serialize};

use super::constants::{c4, d2, d3};
use super::tests::{TestSettings, run_tests};
use crate::descriptive;
use crate::error::{StatError, StatResult};
use crate::numeric::sum;

/// Süreç içi σ tahmin yöntemi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SigmaMethod {
    /// Ortalama hareketli açıklık / d2(2). Bireysel değerler için.
    AverageMovingRange,
    /// Alt grup açıklıklarından: ortalama(Rᵢ / d2(nᵢ)).
    RBar,
    /// Alt grup standart sapmalarından: ortalama(sᵢ / c4(nᵢ)).
    SBar,
    /// Birleştirilmiş standart sapma / c4(Σ(nᵢ − 1) + 1).
    Pooled,
    /// Gruplar arası/içi: √(σ²_arası + σ²_iç), σ_iç birleştirilmiş
    /// standart sapmadan (bkz. [`between_within_sigma`]). Yalnızca
    /// yeterlilikte.
    BetweenWithin,
}

/// Grafikteki bir nokta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartPoint {
    /// Çizilen değer (bireysel değer, alt grup ortalaması, açıklık...).
    /// Hesaplanamayan noktalar (ör. ilk hareketli açıklık) `None`.
    pub value: Option<f64>,
    pub center: f64,
    /// Alt sınır; açıklık ve standart sapma grafiklerinde sıfırın altına
    /// düşerse `None` (sınır yok).
    pub lcl: Option<f64>,
    pub ucl: f64,
    /// Noktanın alt grup büyüklüğü.
    pub size: usize,
    /// Başarısız olan özel neden testleri (1-8).
    pub failed_tests: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeriesKind {
    Individuals,
    MovingRange,
    Mean,
    Range,
    StdDev,
    /// P grafiği: kusurlu oranı.
    Proportion,
    /// NP grafiği: kusurlu sayısı.
    Defectives,
    /// C grafiği: kusur sayısı.
    Defects,
    /// U grafiği: birim başına kusur.
    DefectsPerUnit,
}

/// Grafiğin bir serisi. Bellekte nokta listesidir; dosyada ve arayüze
/// giderken [`CompactSeries`] biçiminde sütunlar halinde yazılır.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(into = "CompactSeries", from = "CompactSeries")]
pub struct ChartSeries {
    pub kind: SeriesKind,
    pub points: Vec<ChartPoint>,
}

/// Bütün noktalarda aynıysa tek değer, değilse nokta başına liste.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Track<T> {
    Same(T),
    Each(Vec<T>),
}

impl<T: Clone + PartialEq> Track<T> {
    fn collect(items: impl Iterator<Item = T>, empty: T) -> Self {
        let all: Vec<T> = items.collect();
        match all.first() {
            None => Track::Same(empty),
            Some(first) if all.iter().all(|v| v == first) => Track::Same(first.clone()),
            Some(_) => Track::Each(all),
        }
    }

    fn get(&self, i: usize) -> Option<T> {
        match self {
            Track::Same(v) => Some(v.clone()),
            Track::Each(vs) => vs.get(i).cloned(),
        }
    }
}

/// Serinin dosya ve IPC biçimi (biçim sürümü 2). Sınırlar çoğu grafikte
/// sabit olduğundan nokta başına tekrar yazılmaz; 100 bin noktalı I-MR
/// çıktısı ~23 MB'tan ~2 MB'a iner. Başarısız testler yalnız olan noktalar
/// için `[sıra, [testler]]` olarak tutulur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompactSeries {
    pub kind: SeriesKind,
    pub values: Vec<Option<f64>>,
    pub center: Track<f64>,
    pub lcl: Track<Option<f64>>,
    pub ucl: Track<f64>,
    pub size: Track<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed: Vec<(usize, Vec<u8>)>,
}

impl From<ChartSeries> for CompactSeries {
    fn from(s: ChartSeries) -> Self {
        let p = &s.points;
        CompactSeries {
            values: p.iter().map(|q| q.value).collect(),
            center: Track::collect(p.iter().map(|q| q.center), 0.0),
            lcl: Track::collect(p.iter().map(|q| q.lcl), None),
            ucl: Track::collect(p.iter().map(|q| q.ucl), 0.0),
            size: Track::collect(p.iter().map(|q| q.size), 0),
            failed: p
                .iter()
                .enumerate()
                .filter(|(_, q)| !q.failed_tests.is_empty())
                .map(|(i, q)| (i, q.failed_tests.clone()))
                .collect(),
            kind: s.kind,
        }
    }
}

impl From<CompactSeries> for ChartSeries {
    fn from(c: CompactSeries) -> Self {
        let mut points: Vec<ChartPoint> = c
            .values
            .iter()
            .enumerate()
            .map(|(i, &value)| ChartPoint {
                value,
                center: c.center.get(i).unwrap_or(f64::NAN),
                lcl: c.lcl.get(i).flatten(),
                ucl: c.ucl.get(i).unwrap_or(f64::NAN),
                size: c.size.get(i).unwrap_or(0),
                failed_tests: Vec::new(),
            })
            .collect();
        for (i, tests) in c.failed {
            if let Some(p) = points.get_mut(i) {
                p.failed_tests = tests;
            }
        }
        ChartSeries {
            kind: c.kind,
            points,
        }
    }
}

/// Biçim 1'deki seri (`{kind, points: [...]}`); yalnız eski dosyaları
/// dönüştürmek için okunur.
#[derive(Debug, Deserialize)]
pub struct LegacySeries {
    pub kind: SeriesKind,
    pub points: Vec<ChartPoint>,
}

impl From<LegacySeries> for ChartSeries {
    fn from(l: LegacySeries) -> Self {
        ChartSeries {
            kind: l.kind,
            points: l.points,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlChartResult {
    /// Konum grafiğinin merkez çizgisi (genel ortalama ya da tarihsel değer).
    pub mean: f64,
    /// Kullanılan süreç içi σ.
    pub sigma: f64,
    pub sigma_method: SigmaMethod,
    /// Tarihsel (kullanıcının verdiği) parametreler kullanıldı mı?
    pub mean_given: bool,
    pub sigma_given: bool,
    /// Konum grafiği (I ya da Xbar).
    pub location: ChartSeries,
    /// Dağılım grafiği (MR, R ya da S).
    pub dispersion: ChartSeries,
}

/// Kullanıcının verdiği tarihsel parametreler.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct KnownParameters {
    pub mean: Option<f64>,
    pub sigma: Option<f64>,
}

fn check_known(k: &KnownParameters) -> StatResult<()> {
    if let Some(s) = k.sigma
        && !(s > 0.0 && s.is_finite())
    {
        return Err(StatError::InvalidArgument {
            name: "sigma".into(),
        });
    }
    if let Some(m) = k.mean
        && !m.is_finite()
    {
        return Err(StatError::InvalidArgument {
            name: "mean".into(),
        });
    }
    Ok(())
}

/// Standartlaştırılmış değerleri hesaplayıp testleri uygular.
fn apply_tests(points: &mut [ChartPoint], settings: &TestSettings) {
    let z: Vec<Option<f64>> = points
        .iter()
        .map(|p| {
            let s = (p.ucl - p.center) / 3.0;
            p.value.map(|v| (v - p.center) / s).filter(|_| s > 0.0)
        })
        .collect();
    for (p, t) in points.iter_mut().zip(run_tests(&z, settings)) {
        p.failed_tests = t;
    }
}

/// Bireysel değerler ve hareketli açıklık (I-MR) grafiği.
///
/// Hareketli açıklık uzunluğu 2'dir: MRᵢ = |xᵢ − xᵢ₋₁|. σ = MR̄ / d2(2).
pub fn individuals_moving_range(
    x: &[f64],
    known: KnownParameters,
    tests: &TestSettings,
) -> StatResult<ControlChartResult> {
    check_known(&known)?;
    if x.len() < 2 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: x.len(),
        });
    }
    let mr: Vec<f64> = x.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    let mr_bar = sum(mr.iter().copied()) / mr.len() as f64;
    let d2_2 = d2(2)?;
    let d3_2 = d3(2)?;

    let mean = match known.mean {
        Some(m) => m,
        None => descriptive::mean(x)?,
    };
    let sigma = known.sigma.unwrap_or(mr_bar / d2_2);
    if sigma == 0.0 {
        return Err(StatError::InvalidArgument {
            name: "zero variation".into(),
        });
    }

    let mut location: Vec<ChartPoint> = x
        .iter()
        .map(|&v| ChartPoint {
            value: Some(v),
            center: mean,
            lcl: Some(mean - 3.0 * sigma),
            ucl: mean + 3.0 * sigma,
            size: 1,
            failed_tests: vec![],
        })
        .collect();
    apply_tests(&mut location, tests);

    let mr_center = d2_2 * sigma;
    let mr_lcl = (d2_2 - 3.0 * d3_2) * sigma;
    let mut dispersion: Vec<ChartPoint> = std::iter::once(None)
        .chain(mr.iter().copied().map(Some))
        .map(|v| ChartPoint {
            value: v,
            center: mr_center,
            lcl: (mr_lcl > 0.0).then_some(mr_lcl),
            ucl: (d2_2 + 3.0 * d3_2) * sigma,
            size: 2,
            failed_tests: vec![],
        })
        .collect();
    apply_tests(&mut dispersion, &TestSettings::only_test1());

    Ok(ControlChartResult {
        mean,
        sigma,
        sigma_method: SigmaMethod::AverageMovingRange,
        mean_given: known.mean.is_some(),
        sigma_given: known.sigma.is_some(),
        location: ChartSeries {
            kind: SeriesKind::Individuals,
            points: location,
        },
        dispersion: ChartSeries {
            kind: SeriesKind::MovingRange,
            points: dispersion,
        },
    })
}

/// Alt gruplardan süreç içi σ tahmini. Tek gözlemli alt gruplar tahmine
/// katkı vermez.
pub fn within_sigma(subgroups: &[Vec<f64>], method: SigmaMethod) -> StatResult<f64> {
    let multi: Vec<&Vec<f64>> = subgroups.iter().filter(|g| g.len() >= 2).collect();
    if multi.is_empty() {
        return Err(StatError::NotEnoughData { needed: 2, got: 1 });
    }
    match method {
        SigmaMethod::RBar => {
            let est = multi
                .iter()
                .map(|g| Ok(range(g) / d2(g.len())?))
                .collect::<StatResult<Vec<f64>>>()?;
            Ok(sum(est.iter().copied()) / est.len() as f64)
        }
        SigmaMethod::SBar => {
            let est = multi
                .iter()
                .map(|g| Ok(descriptive::std_dev(g)? / c4(g.len())?))
                .collect::<StatResult<Vec<f64>>>()?;
            Ok(sum(est.iter().copied()) / est.len() as f64)
        }
        SigmaMethod::Pooled => {
            let mut ss = Vec::with_capacity(multi.len());
            let mut df = 0usize;
            for g in &multi {
                ss.push(descriptive::variance(g)? * (g.len() as f64 - 1.0));
                df += g.len() - 1;
            }
            let sp = (sum(ss) / df as f64).sqrt();
            Ok(sp / c4(df + 1)?)
        }
        SigmaMethod::AverageMovingRange => Err(StatError::InvalidArgument {
            name: "moving range for subgroups".into(),
        }),
        SigmaMethod::BetweenWithin => {
            Ok(between_within_sigma(subgroups, SigmaMethod::Pooled)?.total)
        }
    }
}

fn range(g: &[f64]) -> f64 {
    let (lo, hi) = g
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &v| {
            (l.min(v), h.max(v))
        });
    hi - lo
}

/// Alt grup ortalaması grafiği ile açıklık (Xbar-R) ya da standart sapma
/// (Xbar-S) grafiği. Alt grup büyüklükleri farklı olabilir; sınırlar her alt
/// grubun kendi büyüklüğüne göre hesaplanır.
pub fn xbar_chart(
    subgroups: &[Vec<f64>],
    dispersion: SeriesKind,
    method: SigmaMethod,
    known: KnownParameters,
    tests: &TestSettings,
) -> StatResult<ControlChartResult> {
    check_known(&known)?;
    if !matches!(dispersion, SeriesKind::Range | SeriesKind::StdDev) {
        return Err(StatError::InvalidArgument {
            name: "dispersion chart".into(),
        });
    }
    if subgroups.iter().any(|g| g.is_empty()) {
        return Err(StatError::InvalidArgument {
            name: "empty subgroup".into(),
        });
    }
    if subgroups.len() < 2 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: subgroups.len(),
        });
    }

    let all: Vec<f64> = subgroups.iter().flatten().copied().collect();
    let mean = match known.mean {
        Some(m) => m,
        None => descriptive::mean(&all)?,
    };
    let sigma = match known.sigma {
        Some(s) => s,
        None => within_sigma(subgroups, method)?,
    };
    if sigma == 0.0 {
        return Err(StatError::InvalidArgument {
            name: "zero variation".into(),
        });
    }

    let mut location: Vec<ChartPoint> = subgroups
        .iter()
        .map(|g| {
            let n = g.len();
            let half = 3.0 * sigma / (n as f64).sqrt();
            Ok(ChartPoint {
                value: Some(descriptive::mean(g)?),
                center: mean,
                lcl: Some(mean - half),
                ucl: mean + half,
                size: n,
                failed_tests: vec![],
            })
        })
        .collect::<StatResult<_>>()?;
    apply_tests(&mut location, tests);

    let mut disp: Vec<ChartPoint> = subgroups
        .iter()
        .map(|g| {
            let n = g.len();
            if n < 2 {
                // Tek gözlemli alt grubun açıklığı/std sapması yoktur.
                return Ok(ChartPoint {
                    value: None,
                    center: 0.0,
                    lcl: None,
                    ucl: 0.0,
                    size: n,
                    failed_tests: vec![],
                });
            }
            let (value, center, lo, hi) = match dispersion {
                SeriesKind::Range => {
                    let (d2n, d3n) = (d2(n)?, d3(n)?);
                    (
                        range(g),
                        d2n * sigma,
                        (d2n - 3.0 * d3n) * sigma,
                        (d2n + 3.0 * d3n) * sigma,
                    )
                }
                _ => {
                    let c = c4(n)?;
                    let w = 3.0 * sigma * (1.0 - c * c).sqrt();
                    (
                        descriptive::std_dev(g)?,
                        c * sigma,
                        c * sigma - w,
                        c * sigma + w,
                    )
                }
            };
            Ok(ChartPoint {
                value: Some(value),
                center,
                lcl: (lo > 0.0).then_some(lo),
                ucl: hi,
                size: n,
                failed_tests: vec![],
            })
        })
        .collect::<StatResult<_>>()?;
    apply_tests(&mut disp, &TestSettings::only_test1());

    Ok(ControlChartResult {
        mean,
        sigma,
        sigma_method: method,
        mean_given: known.mean.is_some(),
        sigma_given: known.sigma.is_some(),
        location: ChartSeries {
            kind: SeriesKind::Mean,
            points: location,
        },
        dispersion: ChartSeries {
            kind: dispersion,
            points: disp,
        },
    })
}

/// Gruplar arası/içi σ bileşenleri.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BetweenWithinSigma {
    /// Ortalamaların hareketli açıklığından: MR̄ / d2(2).
    pub means: f64,
    pub within: f64,
    pub between: f64,
    pub total: f64,
}

/// σ_iç `within_method` ile; σ²_arası = max(0, σ²_ortalamalar −
/// σ²_iç·ort(1/nᵢ)); σ_toplam = √(σ²_arası + σ²_iç).
pub fn between_within_sigma(
    subgroups: &[Vec<f64>],
    within_method: SigmaMethod,
) -> StatResult<BetweenWithinSigma> {
    if matches!(
        within_method,
        SigmaMethod::AverageMovingRange | SigmaMethod::BetweenWithin
    ) {
        return Err(StatError::InvalidArgument {
            name: "within method".into(),
        });
    }
    if subgroups.len() < 2 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: subgroups.len(),
        });
    }
    if subgroups.iter().any(|g| g.is_empty()) {
        return Err(StatError::InvalidArgument {
            name: "empty subgroup".into(),
        });
    }
    let within = within_sigma(subgroups, within_method)?;
    let means: Vec<f64> = subgroups
        .iter()
        .map(|g| descriptive::mean(g))
        .collect::<StatResult<_>>()?;
    let mr = sum(means.windows(2).map(|w| (w[1] - w[0]).abs())) / (means.len() - 1) as f64;
    let sigma_means = mr / d2(2)?;
    let inv_n = sum(subgroups.iter().map(|g| 1.0 / g.len() as f64)) / subgroups.len() as f64;
    let between = (sigma_means * sigma_means - within * within * inv_n)
        .max(0.0)
        .sqrt();
    Ok(BetweenWithinSigma {
        means: sigma_means,
        within,
        between,
        total: (between * between + within * within).sqrt(),
    })
}

/// Gruplar arası/içi (I-MR-R/S) grafiklerinin sonucu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BetweenWithinResult {
    /// Alt grup ortalamalarının ortalaması (I grafiğinin merkezi).
    pub mean: f64,
    /// Ortalamaların hareketli açıklığından σ: MR̄ / d2(2).
    pub sigma_means: f64,
    /// Alt grup içi σ (R̄, S̄ ya da birleştirilmiş).
    pub sigma_within: f64,
    /// Gruplar arası σ: √max(0, σ²_ortalamalar − σ²_iç · ort(1/nᵢ)).
    pub sigma_between: f64,
    /// Toplam σ: √(σ²_arası + σ²_iç).
    pub sigma_total: f64,
    pub sigma_method: SigmaMethod,
    /// Alt grup ortalamalarının I grafiği.
    pub means: ChartSeries,
    /// Ortalamaların hareketli açıklık grafiği.
    pub moving_range: ChartSeries,
    /// Alt grup içi açıklık ya da standart sapma grafiği.
    pub within: ChartSeries,
}

/// Gruplar arası/içi grafikler (I-MR-R/S): alt grup ortalamaları bireysel
/// değer gibi I-MR grafiğiyle, alt grup içi yayılım R ya da S grafiğiyle
/// izlenir. Alt gruplar arasında ek bir değişkenlik kaynağı olduğunda
/// (ör. parti, kalıp) X̄ grafiğinin aşırı dar sınırlarına karşı kullanılır.
pub fn between_within(
    subgroups: &[Vec<f64>],
    dispersion: SeriesKind,
    method: SigmaMethod,
    tests: &TestSettings,
) -> StatResult<BetweenWithinResult> {
    if subgroups.len() < 2 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: subgroups.len(),
        });
    }
    let within = xbar_chart(
        subgroups,
        dispersion,
        method,
        KnownParameters::default(),
        tests,
    )?;
    let means: Vec<f64> = subgroups
        .iter()
        .map(|g| descriptive::mean(g))
        .collect::<StatResult<_>>()?;
    let imr = individuals_moving_range(&means, KnownParameters::default(), tests)?;
    let inv_n = sum(subgroups.iter().map(|g| 1.0 / g.len() as f64)) / subgroups.len() as f64;
    let between_sq = imr.sigma * imr.sigma - within.sigma * within.sigma * inv_n;
    let sigma_between = between_sq.max(0.0).sqrt();
    let sigma_total = (sigma_between * sigma_between + within.sigma * within.sigma).sqrt();
    Ok(BetweenWithinResult {
        mean: imr.mean,
        sigma_means: imr.sigma,
        sigma_within: within.sigma,
        sigma_between,
        sigma_total,
        sigma_method: method,
        means: imr.location,
        moving_range: imr.dispersion,
        within: within.dispersion,
    })
}

/// Bir veri sütununu alt gruplara böler.
///
/// - `Size(k)`: art arda k gözlem bir alt grup; son grup eksik kalabilir.
/// - `Labels`: ardışık eşit etiketler bir alt grup oluşturur.
pub fn split_subgroups(x: &[f64], by: &Subgrouping<'_>) -> StatResult<Vec<Vec<f64>>> {
    match by {
        Subgrouping::Size(k) => {
            if *k == 0 {
                return Err(StatError::InvalidArgument {
                    name: "subgroup size".into(),
                });
            }
            Ok(x.chunks(*k).map(|c| c.to_vec()).collect())
        }
        Subgrouping::Labels(labels) => {
            if labels.len() != x.len() {
                return Err(StatError::LengthMismatch {
                    expected: x.len(),
                    got: labels.len(),
                });
            }
            let mut out: Vec<Vec<f64>> = Vec::new();
            let mut prev: Option<&str> = None;
            for (v, l) in x.iter().zip(labels.iter()) {
                if prev != Some(l.as_str()) {
                    out.push(Vec::new());
                    prev = Some(l.as_str());
                }
                out.last_mut().unwrap().push(*v);
            }
            Ok(out)
        }
    }
}

pub enum Subgrouping<'a> {
    Size(usize),
    Labels(&'a [String]),
}

#[cfg(test)]
mod unit_tests {
    use super::*;
    use crate::numeric::lre;

    const D2_2: f64 = std::f64::consts::FRAC_2_SQRT_PI; // d2(2) = 2/√π

    // Gruplar arası/içi: referanslar NumPy ile bağımsız hesaplandı (d2, d3
    // tablodaki değerler). Alt gruplar arasında belirgin kayma var: X̄-R
    // grafiği çoğu noktayı dışarıda gösterir, I-MR-R hiçbirini.
    #[test]
    fn between_within_reference() {
        let g: Vec<Vec<f64>> = [
            [10.2, 10.4, 10.1, 10.3],
            [10.9, 11.0, 10.7, 10.8],
            [9.8, 9.9, 10.0, 9.7],
            [10.5, 10.6, 10.4, 10.7],
            [11.2, 11.0, 11.1, 11.3],
            [10.0, 10.2, 9.9, 10.1],
            [10.6, 10.4, 10.5, 10.7],
            [9.6, 9.8, 9.7, 9.5],
        ]
        .iter()
        .map(|r| r.to_vec())
        .collect();
        let t = TestSettings::default();
        let r = between_within(&g, SeriesKind::Range, SigmaMethod::RBar, &t).unwrap();
        assert!(lre(r.mean, 10.3625) > 14.0);
        assert!(lre(r.sigma_means, 0.6836607710627199) > 12.0);
        assert!(lre(r.sigma_within, 0.1457194371787628) > 12.0);
        assert!(lre(r.sigma_between, 0.6797672478850014) > 12.0);
        assert!(lre(r.sigma_total, 0.6952105189572756) > 12.0);
        assert!(lre(r.means.points[0].ucl, 12.41348231318816) > 12.0);
        assert!(lre(r.moving_range.points[1].ucl, 2.5198960516443) > 11.0);
        assert!(lre(r.within.points[0].ucl, 0.6846154683440648) > 11.0);
        assert!(r.means.points.iter().all(|p| !p.failed_tests.contains(&1)));
        let xbar = xbar_chart(
            &g,
            SeriesKind::Range,
            SigmaMethod::RBar,
            KnownParameters::default(),
            &t,
        )
        .unwrap();
        let out = xbar
            .location
            .points
            .iter()
            .filter(|p| p.failed_tests.contains(&1))
            .count();
        assert!(out >= 5, "{out}");
    }

    #[test]
    fn imr_hand_computed() {
        // x: 10, 12, 11, 13, 12 → MR: 2, 1, 2, 1 → MR̄ = 1.5
        // x̄ = 11.6, σ = 1.5 / d2(2)
        let x = [10.0, 12.0, 11.0, 13.0, 12.0];
        let r = individuals_moving_range(&x, KnownParameters::default(), &TestSettings::default())
            .unwrap();
        let sigma = 1.5 / D2_2;
        assert!(lre(r.sigma, sigma) >= 10.0);
        assert!(lre(r.mean, 11.6) >= 14.0);
        let p = &r.location.points[0];
        assert!(lre(p.ucl, 11.6 + 3.0 * sigma) >= 10.0);
        assert!(lre(p.lcl.unwrap(), 11.6 - 3.0 * sigma) >= 10.0);
        // MR grafiği: merkez MR̄, UCL = D4·MR̄ = 3.267·MR̄, LCL yok
        let m = &r.dispersion.points[1];
        assert!(lre(m.center, 1.5) >= 10.0);
        assert!((m.ucl / 1.5 - 3.267).abs() < 1e-3);
        assert_eq!(m.lcl, None);
        assert_eq!(r.dispersion.points[0].value, None);
    }

    #[test]
    fn imr_flags_outlier() {
        let mut x: Vec<f64> = (0..20)
            .map(|i| if i % 2 == 0 { 10.0 } else { 10.5 })
            .collect();
        x.push(20.0);
        let r = individuals_moving_range(&x, KnownParameters::default(), &TestSettings::default())
            .unwrap();
        assert!(r.location.points[20].failed_tests.contains(&1));
    }

    #[test]
    fn known_parameters_used() {
        let x = [1.0, 2.0, 3.0];
        let k = KnownParameters {
            mean: Some(0.0),
            sigma: Some(1.0),
        };
        let r = individuals_moving_range(&x, k, &TestSettings::default()).unwrap();
        assert_eq!(r.location.points[0].ucl, 3.0);
        assert!(r.mean_given && r.sigma_given);
    }

    #[test]
    fn xbar_r_hand_computed() {
        // 3 alt grup, n = 4. Açıklıklar 3, 2, 4 → R̄ = 3, σ = 3 / d2(4).
        // A2 = 3 / (d2(4)·√4) = 0.729 (yayımlanmış tablo değeri).
        let g = vec![
            vec![5.0, 6.0, 8.0, 7.0],
            vec![6.0, 7.0, 8.0, 7.0],
            vec![4.0, 6.0, 8.0, 6.0],
        ];
        let r = xbar_chart(
            &g,
            SeriesKind::Range,
            SigmaMethod::RBar,
            KnownParameters::default(),
            &TestSettings::default(),
        )
        .unwrap();
        let sigma = 3.0 / d2(4).unwrap();
        assert!(lre(r.sigma, sigma) >= 14.0);
        let grand = (26.0 + 28.0 + 24.0) / 12.0;
        assert!(lre(r.mean, grand) >= 14.0);
        let p = &r.location.points[0];
        assert!(((p.ucl - grand) / 3.0 - 0.729).abs() < 1e-3);
        // R grafiği: D4 = 2.282, D3 = 0 (n = 4)
        let q = &r.dispersion.points[0];
        assert!(lre(q.center, 3.0) >= 14.0);
        assert!((q.ucl / 3.0 - 2.282).abs() < 1e-3);
        assert_eq!(q.lcl, None);
    }

    #[test]
    fn xbar_s_constants() {
        // n = 5: B4 = 2.089, B3 = 0, A3 = 1.427 (yayımlanmış tablo değerleri).
        let g = vec![
            vec![1.0, 2.0, 3.0, 4.0, 5.0],
            vec![2.0, 2.5, 3.0, 3.5, 4.0],
            vec![1.0, 3.0, 3.0, 3.0, 5.0],
        ];
        let r = xbar_chart(
            &g,
            SeriesKind::StdDev,
            SigmaMethod::SBar,
            KnownParameters::default(),
            &TestSettings::default(),
        )
        .unwrap();
        let s_bar = r.dispersion.points[0].center;
        assert!((r.dispersion.points[0].ucl / s_bar - 2.089).abs() < 1e-3);
        assert_eq!(r.dispersion.points[0].lcl, None);
        assert!(((r.location.points[0].ucl - r.mean) / s_bar - 1.427).abs() < 1e-3);
    }

    #[test]
    fn pooled_sigma() {
        // İki alt grup, varyanslar 1 ve 4, n = 3 → sp = √2.5, df = 4, σ = sp / c4(5)
        let g = vec![vec![1.0, 2.0, 3.0], vec![2.0, 4.0, 6.0]];
        let s = within_sigma(&g, SigmaMethod::Pooled).unwrap();
        assert!(lre(s, 2.5f64.sqrt() / c4(5).unwrap()) >= 14.0);
    }

    #[test]
    fn unequal_subgroups_have_own_limits() {
        let g = vec![vec![1.0, 2.0], vec![1.5, 2.5, 2.0, 1.0]];
        let r = xbar_chart(
            &g,
            SeriesKind::Range,
            SigmaMethod::RBar,
            KnownParameters::default(),
            &TestSettings::default(),
        )
        .unwrap();
        let w0 = r.location.points[0].ucl - r.mean;
        let w1 = r.location.points[1].ucl - r.mean;
        assert!(lre(w0 / w1, 2f64.sqrt()) >= 14.0);
    }

    #[test]
    fn split_by_size_and_labels() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(
            split_subgroups(&x, &Subgrouping::Size(2)).unwrap(),
            vec![vec![1.0, 2.0], vec![3.0, 4.0], vec![5.0]]
        );
        let l: Vec<String> = ["a", "a", "b", "b", "a"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            split_subgroups(&x, &Subgrouping::Labels(&l)).unwrap(),
            vec![vec![1.0, 2.0], vec![3.0, 4.0], vec![5.0]]
        );
    }

    #[test]
    fn constant_data_is_error() {
        let r = individuals_moving_range(
            &[1.0, 1.0, 1.0],
            KnownParameters::default(),
            &TestSettings::default(),
        );
        assert!(r.is_err());
    }
}
