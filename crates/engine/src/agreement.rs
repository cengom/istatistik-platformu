//! Öznitelik uyuşma analizi: değerlendiricilerin (muayenecilerin) aynı
//! parçaya verdikleri kategorik kararların kendi içinde, birbirleriyle ve
//! bilinen doğru değerle (standart) uyuşması.
//!
//! Her değerlendirme için iki ölçü verilir:
//! - Uyuşan parça oranı ve Clopper-Pearson kesin güven aralığı.
//! - Fleiss kappa'sı (Fleiss 1971), standart hatası sıfır hipotezi altında
//!   (Fleiss, Nee ve Landis 1979), z ve tek yönlü p değeri (H₁: κ > 0).

use serde::{Deserialize, Serialize};

use crate::categorical::clopper_pearson;
use crate::distributions::normal;
use crate::error::{StatError, StatResult};
use crate::hypothesis::Alternative;

/// Bir kappa değeri ve sıfır hipotezi (κ = 0) testi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KappaValue {
    /// Kategoriye özel kappa için kategori adı; genel kappa için `None`.
    pub category: Option<String>,
    pub kappa: f64,
    pub std_error: f64,
    pub z: f64,
    /// Tek yönlü p değeri, H₁: κ > 0.
    pub p_value: f64,
}

/// Fleiss kappa'sı: genel değer ve kategori başına değerler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FleissKappa {
    pub overall: KappaValue,
    /// Hiç kullanılmamış ya da her yerde kullanılmış kategoriler atlanır.
    pub categories: Vec<KappaValue>,
}

/// Fleiss kappa'sı. `counts[i][j]`: i. birime j. kategoriyi veren
/// değerlendirme sayısı. Her birimde toplam aynı (m ≥ 2) olmalıdır.
/// Tüm değerlendirmeler tek kategorideyse kappa tanımsızdır (`None`).
pub fn fleiss_kappa(counts: &[Vec<u64>], categories: &[String]) -> StatResult<Option<FleissKappa>> {
    let n_units = counts.len();
    if n_units == 0 {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    let m = counts[0].iter().sum::<u64>();
    if m < 2
        || counts
            .iter()
            .any(|row| row.iter().sum::<u64>() != m || row.len() != categories.len())
    {
        return Err(StatError::InvalidArgument {
            name: "counts: unequal ratings per unit".into(),
        });
    }
    let (nf, mf) = (n_units as f64, m as f64);
    let k = categories.len();
    let p: Vec<f64> = (0..k)
        .map(|j| counts.iter().map(|r| r[j] as f64).sum::<f64>() / (nf * mf))
        .collect();
    let pq: Vec<f64> = p.iter().map(|p| p * (1.0 - p)).collect();
    let sum_pq: f64 = pq.iter().sum();
    if sum_pq <= 0.0 {
        return Ok(None);
    }
    // Birim başına uyuşmazlık: Σⱼ xᵢⱼ(m − xᵢⱼ)
    let disagreement = |j: usize| -> f64 {
        counts
            .iter()
            .map(|r| {
                let x = r[j] as f64;
                x * (mf - x)
            })
            .sum()
    };
    let total_dis: f64 = (0..k).map(disagreement).sum();
    let denom = nf * mf * (mf - 1.0);
    let kappa = 1.0 - total_dis / (denom * sum_pq);
    let skew: f64 = p.iter().zip(&pq).map(|(p, pq)| pq * ((1.0 - p) - p)).sum();
    let se = ((2.0 / denom) * (sum_pq * sum_pq - skew) / (sum_pq * sum_pq)).sqrt();
    let test = |category: Option<String>, kappa: f64, se: f64| {
        let z = kappa / se;
        KappaValue {
            category,
            kappa,
            std_error: se,
            z,
            p_value: normal::sf(z),
        }
    };
    let se_cat = (2.0 / denom).sqrt();
    let cats = (0..k)
        .filter(|&j| pq[j] > 0.0)
        .map(|j| {
            test(
                Some(categories[j].clone()),
                1.0 - disagreement(j) / (denom * pq[j]),
                se_cat,
            )
        })
        .collect();
    Ok(Some(FleissKappa {
        overall: test(None, kappa, se),
        categories: cats,
    }))
}

/// Uyuşan birim sayısı ve oranı.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchSummary {
    pub inspected: usize,
    pub matched: usize,
    pub percent: f64,
    pub ci_lower: f64,
    pub ci_upper: f64,
}

/// Bir değerlendirme: uyuşma oranı ve kappa (tanımsızsa `None`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assessment {
    pub matches: MatchSummary,
    pub kappa: Option<FleissKappa>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppraiserAssessment {
    pub appraiser: String,
    /// Kendi içinde (denemeler arası); en az iki deneme gerekir.
    pub within: Option<Assessment>,
    /// Standarda karşı; standart verilmişse.
    pub vs_standard: Option<Assessment>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributeAgreementResult {
    pub confidence: f64,
    pub parts: usize,
    pub trials: usize,
    pub categories: Vec<String>,
    pub appraisers: Vec<AppraiserAssessment>,
    /// Değerlendiriciler arası (tüm denemeler).
    pub between: Assessment,
    /// Tüm değerlendiriciler standarda karşı.
    pub all_vs_standard: Option<Assessment>,
}

fn first_seen(values: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for v in values {
        if !out.contains(v) {
            out.push(v.clone());
        }
    }
    out
}

/// Kategorileri sıralar: hepsi sayıysa sayısal, değilse metin sırasıyla.
fn sort_categories(mut c: Vec<String>) -> Vec<String> {
    let nums: Option<Vec<f64>> = c
        .iter()
        .map(|s| s.trim().replace(',', ".").parse().ok())
        .collect();
    match nums {
        Some(_) => c.sort_by(|a, b| {
            let x: f64 = a.trim().replace(',', ".").parse().unwrap_or(0.0);
            let y: f64 = b.trim().replace(',', ".").parse().unwrap_or(0.0);
            x.total_cmp(&y)
        }),
        None => c.sort(),
    }
    c
}

fn summary(matched: usize, inspected: usize, confidence: f64) -> StatResult<MatchSummary> {
    let ci = clopper_pearson(
        matched as u64,
        inspected as u64,
        confidence,
        Alternative::TwoSided,
    )?;
    Ok(MatchSummary {
        inspected,
        matched,
        percent: 100.0 * matched as f64 / inspected as f64,
        ci_lower: 100.0 * ci.lower.unwrap_or(0.0),
        ci_upper: 100.0 * ci.upper.unwrap_or(1.0),
    })
}

/// Birimlerin derecelendirmelerinden (her birimde aynı sayıda) sayım tablosu.
fn count_table(units: &[Vec<&str>], categories: &[String]) -> Vec<Vec<u64>> {
    units
        .iter()
        .map(|u| {
            categories
                .iter()
                .map(|c| u.iter().filter(|r| **r == c.as_str()).count() as u64)
                .collect()
        })
        .collect()
}

/// Öznitelik uyuşma analizi (uzun biçim: her satır bir değerlendirme).
///
/// Her değerlendirici her parçayı aynı sayıda (deneme) değerlendirmelidir.
/// `standard` verilirse her parçanın tüm satırlarında aynı olmalıdır.
pub fn attribute_agreement(
    parts: &[String],
    appraisers: &[String],
    ratings: &[String],
    standard: Option<&[String]>,
    confidence: f64,
) -> StatResult<AttributeAgreementResult> {
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(StatError::InvalidArgument {
            name: "confidence".into(),
        });
    }
    let n = ratings.len();
    for len in [parts.len(), appraisers.len()]
        .into_iter()
        .chain(standard.map(|s| s.len()))
    {
        if len != n {
            return Err(StatError::LengthMismatch {
                expected: n,
                got: len,
            });
        }
    }
    let part_levels = first_seen(parts);
    let appraiser_levels = first_seen(appraisers);
    if part_levels.len() < 2 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: part_levels.len(),
        });
    }
    let pi = |p: &String| part_levels.iter().position(|x| x == p).unwrap_or(0);
    let ai = |a: &String| appraiser_levels.iter().position(|x| x == a).unwrap_or(0);

    // grid[a][p]: o değerlendiricinin o parçaya verdiği kararlar (satır sırasıyla)
    let mut grid: Vec<Vec<Vec<&str>>> =
        vec![vec![Vec::new(); part_levels.len()]; appraiser_levels.len()];
    for i in 0..n {
        grid[ai(&appraisers[i])][pi(&parts[i])].push(ratings[i].as_str());
    }
    let trials = grid[0][0].len();
    if trials == 0 || grid.iter().flatten().any(|c| c.len() != trials) {
        return Err(StatError::InvalidArgument {
            name: "unbalanced: every appraiser must rate every part the same number of times"
                .into(),
        });
    }
    let std_of: Option<Vec<&str>> = match standard {
        None => None,
        Some(s) => {
            let mut v: Vec<Option<&str>> = vec![None; part_levels.len()];
            for i in 0..n {
                let slot = &mut v[pi(&parts[i])];
                match slot {
                    None => *slot = Some(s[i].as_str()),
                    Some(x) if *x != s[i] => {
                        return Err(StatError::InvalidArgument {
                            name: "standard: differs within a part".into(),
                        });
                    }
                    _ => {}
                }
            }
            Some(v.into_iter().map(|x| x.unwrap_or("")).collect())
        }
    };
    let mut all_cats: Vec<String> = ratings.to_vec();
    if let Some(s) = standard {
        all_cats.extend_from_slice(s);
    }
    let categories = sort_categories(first_seen(&all_cats));
    let n_parts = part_levels.len();
    let all_same = |u: &[&str]| u.iter().all(|r| *r == u[0]);

    let mut appraiser_out = Vec::new();
    for (a, name) in appraiser_levels.iter().enumerate() {
        let within = if trials >= 2 {
            let units: Vec<Vec<&str>> = grid[a].clone();
            let matched = units.iter().filter(|u| all_same(u)).count();
            Some(Assessment {
                matches: summary(matched, n_parts, confidence)?,
                kappa: fleiss_kappa(&count_table(&units, &categories), &categories)?,
            })
        } else {
            None
        };
        let vs_standard = match &std_of {
            None => None,
            Some(st) => {
                let matched = (0..n_parts)
                    .filter(|&p| grid[a][p].iter().all(|r| *r == st[p]))
                    .count();
                // Birim: (parça, deneme); iki "değerlendirici": karar ve standart.
                let units: Vec<Vec<&str>> = (0..trials)
                    .flat_map(|t| (0..n_parts).map(move |p| (t, p)))
                    .map(|(t, p)| vec![grid[a][p][t], st[p]])
                    .collect();
                Some(Assessment {
                    matches: summary(matched, n_parts, confidence)?,
                    kappa: fleiss_kappa(&count_table(&units, &categories), &categories)?,
                })
            }
        };
        appraiser_out.push(AppraiserAssessment {
            appraiser: name.clone(),
            within,
            vs_standard,
        });
    }

    // Değerlendiriciler arası: birim = parça, tüm değerlendirici × deneme kararları.
    let units: Vec<Vec<&str>> = (0..n_parts)
        .map(|p| grid.iter().flat_map(|g| g[p].iter().copied()).collect())
        .collect();
    let matched = units.iter().filter(|u| all_same(u)).count();
    let between = Assessment {
        matches: summary(matched, n_parts, confidence)?,
        kappa: if units[0].len() >= 2 {
            fleiss_kappa(&count_table(&units, &categories), &categories)?
        } else {
            None
        },
    };
    let all_vs_standard = match &std_of {
        None => None,
        Some(st) => {
            let matched = (0..n_parts)
                .filter(|&p| units[p].iter().all(|r| *r == st[p]))
                .count();
            let pairs: Vec<Vec<&str>> = grid
                .iter()
                .flat_map(|g| {
                    (0..trials).flat_map(move |t| (0..n_parts).map(move |p| vec![g[p][t], st[p]]))
                })
                .collect();
            Some(Assessment {
                matches: summary(matched, n_parts, confidence)?,
                kappa: fleiss_kappa(&count_table(&pairs, &categories), &categories)?,
            })
        }
    };
    Ok(AttributeAgreementResult {
        confidence,
        parts: n_parts,
        trials,
        categories,
        appraisers: appraiser_out,
        between,
        all_vs_standard,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) {
        assert!(((a - b) / b).abs() < rel, "{a} != {b}");
    }

    fn strings(s: &str) -> Vec<String> {
        s.chars().map(|c| c.to_string()).collect()
    }

    /// Wikipedia "Fleiss' kappa" çözümlü örneği: 10 birim, 14 değerlendirici,
    /// 5 kategori, κ = 0,210. κ statsmodels `fleiss_kappa` ile; standart hata,
    /// z ve kategori kappaları Fleiss, Nee ve Landis (1979) formülleriyle
    /// NumPy/SciPy'de hesaplandı.
    #[test]
    fn fleiss_wikipedia_example() {
        let t: Vec<Vec<u64>> = vec![
            vec![0, 0, 0, 0, 14],
            vec![0, 2, 6, 4, 2],
            vec![0, 0, 3, 5, 6],
            vec![0, 3, 9, 2, 0],
            vec![2, 2, 8, 1, 1],
            vec![7, 7, 0, 0, 0],
            vec![3, 2, 6, 3, 0],
            vec![2, 5, 3, 2, 2],
            vec![6, 5, 2, 1, 0],
            vec![0, 2, 2, 3, 7],
        ];
        let cats = strings("12345");
        let k = fleiss_kappa(&t, &cats).unwrap().unwrap();
        close(k.overall.kappa, 0.20993070442195522, 1e-13);
        close(k.overall.std_error, 0.016965069224393132, 1e-13);
        close(k.overall.z, 12.374291059190464, 1e-12);
        close(k.overall.p_value, 1.8002971617333313e-35, 1e-9);
        let expected = [
            0.20128205128205134,
            0.07967032967032961,
            0.17159763313609477,
            0.030381383322559685,
            0.5076566951566952,
        ];
        for (c, e) in k.categories.iter().zip(expected) {
            close(c.kappa, e, 1e-12);
            close(c.std_error, 0.033149677206589796, 1e-13);
        }
    }

    #[test]
    fn kappa_undefined_when_single_category() {
        let t = vec![vec![2, 0], vec![2, 0]];
        assert!(fleiss_kappa(&t, &strings("GK")).unwrap().is_none());
    }

    /// 10 parça, 3 değerlendirici, 2 deneme, standart verili. Uyuşma sayıları
    /// elle; kappalar statsmodels `fleiss_kappa` + `aggregate_raters`, güven
    /// aralıkları statsmodels `proportion_confint(method="beta")` ile.
    #[test]
    fn attribute_agreement_reference() {
        let standard = "GGKGKKGGKG";
        let data = [
            ("Ali", ["GGKGKKGGKG", "GGKGKKGKKG"]),
            ("Ayşe", ["GGKGKGGGKG", "GGKGKKGGKG"]),
            ("Can", ["GKKGKKGGGG", "GKKGKGGGKG"]),
        ];
        let (mut parts, mut appr, mut ratings, mut std) = (vec![], vec![], vec![], vec![]);
        for (name, trials) in data {
            for t in trials {
                for (p, (r, s)) in t.chars().zip(standard.chars()).enumerate() {
                    parts.push(format!("P{}", p + 1));
                    appr.push(name.to_string());
                    ratings.push(r.to_string());
                    std.push(s.to_string());
                }
            }
        }
        let r = attribute_agreement(&parts, &appr, &ratings, Some(&std), 0.95).unwrap();
        assert_eq!((r.parts, r.trials), (10, 2));
        assert_eq!(r.categories, strings("GK"));

        let check =
            |a: &Assessment, matched: usize, lo: f64, hi: f64, kappa: f64, z: f64, p: f64| {
                assert_eq!(a.matches.matched, matched);
                close(a.matches.ci_lower, 100.0 * lo, 1e-9);
                close(a.matches.ci_upper, 100.0 * hi, 1e-9);
                let k = &a.kappa.as_ref().unwrap().overall;
                close(k.kappa, kappa, 1e-12);
                close(k.z, z, 1e-12);
                close(k.p_value, p, 1e-9);
            };
        let ali = &r.appraisers[0];
        check(
            ali.within.as_ref().unwrap(),
            9,
            0.5549838829718047,
            0.9974714214555382,
            0.797979797979798,
            2.5234336884171915,
            0.005810748827739556,
        );
        check(
            ali.vs_standard.as_ref().unwrap(),
            9,
            0.5549838829718047,
            0.9974714214555382,
            0.89769820971867,
            4.014628440421617,
            2.9769757164371507e-05,
        );
        let can = &r.appraisers[2];
        check(
            can.vs_standard.as_ref().unwrap(),
            7,
            0.3475471499400027,
            0.9332604888222655,
            0.5833333333333334,
            2.608745973749755,
            0.004543733726219599,
        );
        check(
            &r.between,
            6,
            0.26237807660694507,
            0.8784477418801728,
            0.6388888888888886,
            7.824758900557371,
            2.543153742544869e-15,
        );
        check(
            r.all_vs_standard.as_ref().unwrap(),
            6,
            0.26237807660694507,
            0.8784477418801728,
            0.7916666666666667,
            6.132223631495078,
            4.3329584238441183e-10,
        );
    }

    #[test]
    fn rejects_unbalanced_and_inconsistent_standard() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let parts = s(&["1", "2", "1", "2", "1"]);
        let appr = s(&["a", "a", "a", "a", "a"]);
        let rat = s(&["G", "K", "G", "K", "G"]);
        assert!(attribute_agreement(&parts, &appr, &rat, None, 0.95).is_err());
        let parts = s(&["1", "2", "1", "2"]);
        let appr = s(&["a", "a", "a", "a"]);
        let rat = s(&["G", "K", "G", "K"]);
        let bad_std = s(&["G", "K", "K", "K"]);
        assert!(attribute_agreement(&parts, &appr, &rat, Some(&bad_std), 0.95).is_err());
        // Tek deneme: kendi içinde değerlendirme yok.
        let parts = s(&["1", "2", "1", "2"]);
        let appr = s(&["a", "a", "b", "b"]);
        let r = attribute_agreement(&parts, &appr, &rat, None, 0.95).unwrap();
        assert!(r.appraisers[0].within.is_none());
        assert_eq!(r.between.matches.matched, 2);
    }
}
