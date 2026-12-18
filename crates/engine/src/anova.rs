//! Varyans analizi: tek ve iki yönlü ANOVA, çaprazlı Gage R&R (ANOVA yöntemi).
//!
//! Kareler toplamları ortalamalardan sapmalarla (iki geçişli) hesaplanır;
//! `Σy² − n·ȳ²` biçimi kullanılmaz.

use serde::{Deserialize, Serialize};

use crate::descriptive;
use crate::distributions::{chi_squared, dunnett, fisher_f, studentized_range, students_t};
use crate::error::{StatError, StatResult};
use crate::numeric::{NeumaierSum, sum};
use crate::regression::{self, Diagnostics, LinearModel};

/// ANOVA tablosunun bir satırı. `f` ve `p_value` yalnız test edilen
/// kaynaklarda dolu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceRow {
    pub source: Source,
    pub df: f64,
    pub ss: f64,
    pub ms: Option<f64>,
    pub f: Option<f64>,
    pub p_value: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Factor,
    Part,
    Operator,
    PartOperator,
    /// İç içe Gage R&R'de operatör içinde parça.
    PartWithinOperator,
    /// İki yönlü ANOVA'da birinci faktör.
    FactorA,
    /// İki yönlü ANOVA'da ikinci faktör.
    FactorB,
    /// İki yönlü ANOVA'da A×B etkileşimi.
    Interaction,
    Error,
    Total,
}

fn row(source: Source, df: f64, ss: f64) -> SourceRow {
    SourceRow {
        source,
        df,
        ss,
        ms: if df > 0.0 { Some(ss / df) } else { None },
        f: None,
        p_value: None,
    }
}

/// `num` satırını `den` satırına karşı F testiyle doldurur.
fn f_test(num: &mut SourceRow, den_ms: f64, den_df: f64) -> StatResult<()> {
    if let Some(ms) = num.ms
        && den_ms > 0.0
        && den_df > 0.0
    {
        let f = ms / den_ms;
        num.f = Some(f);
        num.p_value = Some(fisher_f::sf(f, num.df, den_df)?);
    }
    Ok(())
}

// ---------------------------------------------------------------- tek yönlü

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupStats {
    pub level: String,
    pub n: usize,
    pub mean: f64,
    pub std_dev: Option<f64>,
    /// Birleştirilmiş std sapmayla ortalamanın güven aralığı.
    pub ci_lower: f64,
    pub ci_upper: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OneWayResult {
    pub n: usize,
    pub confidence: f64,
    pub table: Vec<SourceRow>,
    pub pooled_std_dev: f64,
    pub r_squared: f64,
    pub adj_r_squared: f64,
    pub groups: Vec<GroupStats>,
    /// Tukey (Tukey-Kramer) çoklu karşılaştırmaları; aile güven düzeyi `confidence`.
    #[serde(default)]
    pub tukey: Vec<PairComparison>,
    /// Fisher LSD: birleştirilmiş std sapmayla tek tek t aralıkları (bireysel
    /// güven düzeyi `confidence`). `q` alanı burada |t| = |fark| / SH'dir.
    #[serde(default)]
    pub fisher: Vec<PairComparison>,
    /// Games-Howell: varyanslar eşit varsayılmaz; Welch serbestlik dereceli
    /// studentized range. Bir grupta n < 2 ya da s = 0 ise boş.
    #[serde(default)]
    pub games_howell: Vec<PairComparison>,
    /// Dunnett: her grubun kontrol grubuyla karşılaştırılması (kontrol
    /// seçildiyse).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dunnett: Option<DunnettComparisons>,
}

/// Kontrolle karşılaştırmalar. `comparisons[i].a` işlem, `.b` kontrol;
/// `q` alanı |t| = |fark| / SH, p ve aralık iki yönlü Dunnett dağılımından.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DunnettComparisons {
    pub control: String,
    /// Aile güven düzeyindeki kritik değer |t|.
    pub critical: f64,
    pub comparisons: Vec<PairComparison>,
}

/// İki grubun ortalama farkı (`a − b`) ve Tukey düzeltmeli aralık / p değeri.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairComparison {
    pub a: String,
    pub b: String,
    pub difference: f64,
    pub ci_lower: f64,
    pub ci_upper: f64,
    /// Studentized range istatistiği |fark| / √(KO_hata/2 · (1/nₐ + 1/n_b)).
    pub q: f64,
    pub p_value: f64,
}

/// Tek yönlü ANOVA. `groups`: (düzey adı, gözlemler); düzeyler verilen
/// sırada raporlanır.
pub fn one_way(groups: &[(String, Vec<f64>)], confidence: f64) -> StatResult<OneWayResult> {
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(StatError::InvalidArgument {
            name: "confidence".into(),
        });
    }
    let groups: Vec<&(String, Vec<f64>)> = groups.iter().filter(|g| !g.1.is_empty()).collect();
    let k = groups.len();
    let n: usize = groups.iter().map(|g| g.1.len()).sum();
    if k < 2 {
        return Err(StatError::NotEnoughData { needed: 2, got: k });
    }
    if n <= k {
        return Err(StatError::NotEnoughData {
            needed: k + 1,
            got: n,
        });
    }
    let all: Vec<f64> = groups.iter().flat_map(|g| g.1.iter().copied()).collect();
    let grand = descriptive::mean(&all)?;
    let means: Vec<f64> = groups
        .iter()
        .map(|g| descriptive::mean(&g.1))
        .collect::<StatResult<_>>()?;
    let ss_between = sum(groups
        .iter()
        .zip(&means)
        .map(|(g, m)| g.1.len() as f64 * (m - grand) * (m - grand)));
    let mut sse = NeumaierSum::new();
    for (g, m) in groups.iter().zip(&means) {
        for v in &g.1 {
            sse.add((v - m) * (v - m));
        }
    }
    let ss_error = sse.value();
    let ss_total = sum(all.iter().map(|v| (v - grand) * (v - grand)));
    let df_b = (k - 1) as f64;
    let df_e = (n - k) as f64;
    let mut factor = row(Source::Factor, df_b, ss_between);
    let error = row(Source::Error, df_e, ss_error);
    let mse = ss_error / df_e;
    f_test(&mut factor, mse, df_e)?;
    let total = row(Source::Total, (n - 1) as f64, ss_total);
    let sp = mse.sqrt();
    let tq = students_t::quantile(1.0 - (1.0 - confidence) / 2.0, df_e)?;
    let stats = groups
        .iter()
        .zip(&means)
        .map(|(g, &m)| {
            let h = tq * sp / (g.1.len() as f64).sqrt();
            GroupStats {
                level: g.0.clone(),
                n: g.1.len(),
                mean: m,
                std_dev: descriptive::std_dev(&g.1).ok(),
                ci_lower: m - h,
                ci_upper: m + h,
            }
        })
        .collect();
    let kf = k as f64;
    let dist = studentized_range::StudentizedRange::new(kf, df_e)?;
    let q_crit = dist.quantile(confidence)?;
    let mut tukey = Vec::new();
    for i in 0..k {
        for j in i + 1..k {
            let (ni, nj) = (groups[i].1.len() as f64, groups[j].1.len() as f64);
            let se = (mse / 2.0 * (1.0 / ni + 1.0 / nj)).sqrt();
            let d = means[i] - means[j];
            let q = d.abs() / se;
            tukey.push(PairComparison {
                a: groups[i].0.clone(),
                b: groups[j].0.clone(),
                difference: d,
                ci_lower: d - q_crit * se,
                ci_upper: d + q_crit * se,
                q,
                p_value: dist.sf(q),
            });
        }
    }
    // Fisher LSD: SH = √(KO_hata (1/nᵢ + 1/nⱼ)), t(n − k).
    let mut fisher = Vec::new();
    for i in 0..k {
        for j in i + 1..k {
            let (ni, nj) = (groups[i].1.len() as f64, groups[j].1.len() as f64);
            let se = (mse * (1.0 / ni + 1.0 / nj)).sqrt();
            let d = means[i] - means[j];
            let t = d.abs() / se;
            fisher.push(PairComparison {
                a: groups[i].0.clone(),
                b: groups[j].0.clone(),
                difference: d,
                ci_lower: d - tq * se,
                ci_upper: d + tq * se,
                q: t,
                p_value: 2.0 * students_t::sf(t, df_e)?,
            });
        }
    }
    let games_howell = games_howell(&groups, &means, confidence)?;
    let r2 = if ss_total > 0.0 {
        ss_between / ss_total
    } else {
        0.0
    };
    Ok(OneWayResult {
        n,
        confidence,
        table: vec![factor, error, total],
        pooled_std_dev: sp,
        r_squared: r2,
        adj_r_squared: 1.0 - (1.0 - r2) * (n as f64 - 1.0) / df_e,
        groups: stats,
        tukey,
        fisher,
        games_howell,
        dunnett: None,
    })
}

/// Tek yönlü ANOVA sonucuna `control` düzeyine karşı Dunnett
/// karşılaştırmalarını ekler (birleştirilmiş KO_hata, sd n − k).
pub fn add_dunnett(
    r: &mut OneWayResult,
    groups: &[(String, Vec<f64>)],
    control: &str,
) -> StatResult<()> {
    let groups: Vec<&(String, Vec<f64>)> = groups.iter().filter(|g| !g.1.is_empty()).collect();
    let c =
        groups
            .iter()
            .position(|g| g.0 == control)
            .ok_or_else(|| StatError::InvalidArgument {
                name: "control level".into(),
            })?;
    let df = r.table[1].df;
    let mse = r.table[1].ss / df;
    let n0 = groups[c].1.len();
    let m0 = descriptive::mean(&groups[c].1)?;
    let others: Vec<&&(String, Vec<f64>)> = groups
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != c)
        .map(|(_, g)| g)
        .collect();
    let sizes: Vec<usize> = others.iter().map(|g| g.1.len()).collect();
    let dist = dunnett::Dunnett::new(n0, &sizes, df)?;
    let critical = dist.quantile(r.confidence)?;
    let mut comparisons = Vec::with_capacity(others.len());
    for g in others {
        let ni = g.1.len() as f64;
        let se = (mse * (1.0 / ni + 1.0 / n0 as f64)).sqrt();
        let d = descriptive::mean(&g.1)? - m0;
        let t = d.abs() / se;
        comparisons.push(PairComparison {
            a: g.0.clone(),
            b: control.to_string(),
            difference: d,
            ci_lower: d - critical * se,
            ci_upper: d + critical * se,
            q: t,
            p_value: dist.sf(t),
        });
    }
    r.dunnett = Some(DunnettComparisons {
        control: control.to_string(),
        critical,
        comparisons,
    });
    Ok(())
}

/// Games-Howell çoklu karşılaştırmaları: vᵢ = sᵢ²/nᵢ, SH = √((vᵢ + vⱼ)/2),
/// q = |fark| / SH, Welch serbestlik derecesi (vᵢ + vⱼ)² / (vᵢ²/(nᵢ − 1) +
/// vⱼ²/(nⱼ − 1)); p ve aralık k gruplu studentized range dağılımından.
fn games_howell(
    groups: &[&(String, Vec<f64>)],
    means: &[f64],
    confidence: f64,
) -> StatResult<Vec<PairComparison>> {
    let k = groups.len();
    let mut v = Vec::with_capacity(k);
    for g in groups {
        let n = g.1.len();
        if n < 2 {
            return Ok(Vec::new());
        }
        let var = descriptive::variance(&g.1)?;
        if var <= 0.0 {
            return Ok(Vec::new());
        }
        v.push((var / n as f64, n as f64));
    }
    let mut out = Vec::new();
    for i in 0..k {
        for j in i + 1..k {
            let ((vi, ni), (vj, nj)) = (v[i], v[j]);
            let se = ((vi + vj) / 2.0).sqrt();
            let df = (vi + vj).powi(2) / (vi * vi / (ni - 1.0) + vj * vj / (nj - 1.0));
            let dist = studentized_range::StudentizedRange::new(k as f64, df)?;
            let q_crit = dist.quantile(confidence)?;
            let d = means[i] - means[j];
            let q = d.abs() / se;
            out.push(PairComparison {
                a: groups[i].0.clone(),
                b: groups[j].0.clone(),
                difference: d,
                ci_lower: d - q_crit * se,
                ci_upper: d + q_crit * se,
                q,
                p_value: dist.sf(q),
            });
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- iki yönlü

/// İki yönlü ANOVA'da bir hücrenin (A düzeyi × B düzeyi) özeti.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CellStats {
    pub a: String,
    pub b: String,
    pub n: usize,
    /// Hücre boşsa `None`.
    pub mean: Option<f64>,
}

/// Bir faktör düzeyinin ham (veri) ortalaması ve modelden uydurulan ortalaması.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LevelMean {
    pub level: String,
    pub n: usize,
    pub mean: f64,
    /// Uydurulan (en küçük kareler) ortalama: diğer faktörün düzeyleri eşit
    /// ağırlıklı. Dengeli veride ham ortalamaya eşittir.
    pub fitted_mean: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TwoWayResult {
    pub n: usize,
    pub confidence: f64,
    pub interaction: bool,
    /// Her hücrede aynı sayıda gözlem var mı? Değilse KT'ler düzeltilmiş (tip III).
    pub balanced: bool,
    /// Kaynaklar: A, B, (A×B), Hata, Toplam. KT'ler düzeltilmiş KT'dir.
    pub table: Vec<SourceRow>,
    pub std_dev: f64,
    pub r_squared: f64,
    pub adj_r_squared: f64,
    pub levels_a: Vec<LevelMean>,
    pub levels_b: Vec<LevelMean>,
    /// A düzeyi dış, B düzeyi iç döngü olacak biçimde tüm hücreler.
    pub cells: Vec<CellStats>,
    /// A düzeylerinin uydurulan ortalamaları için Tukey karşılaştırmaları.
    pub tukey_a: Vec<PairComparison>,
    /// B düzeylerinin uydurulan ortalamaları için Tukey karşılaştırmaları.
    pub tukey_b: Vec<PairComparison>,
    pub fitted: Vec<f64>,
    pub residuals: Vec<f64>,
    /// Artık tanıları (VIF bu modelde anlamsız olduğu için boş bırakılır).
    pub diagnostics: Option<Diagnostics>,
}

/// Düzeyleri ilk görülme sırasıyla döndürür, her gözlemin düzey indeksiyle.
fn level_index(labels: &[String]) -> (Vec<String>, Vec<usize>) {
    let mut levels: Vec<String> = Vec::new();
    let idx = labels
        .iter()
        .map(|l| match levels.iter().position(|x| x == l) {
            Some(i) => i,
            None => {
                levels.push(l.clone());
                levels.len() - 1
            }
        })
        .collect();
    (levels, idx)
}

/// Etki (toplamı sıfır) kodlaması: k düzey için k − 1 sütun; son düzey −1.
fn effect_columns(idx: &[usize], k: usize) -> Vec<Vec<f64>> {
    (0..k - 1)
        .map(|j| {
            idx.iter()
                .map(|&i| {
                    if i == j {
                        1.0
                    } else if i == k - 1 {
                        -1.0
                    } else {
                        0.0
                    }
                })
                .collect()
        })
        .collect()
}

fn residual_ss(y: &[f64], cols: &[&Vec<f64>]) -> StatResult<regression::RegressionResult> {
    regression::fit(&LinearModel {
        y,
        predictors: cols.iter().map(|c| c.as_slice()).collect(),
        intercept: true,
    })
}

/// İki yönlü (çaprazlı, sabit etkili) ANOVA.
///
/// Model etki kodlamasıyla regresyon olarak kurulur; her terimin KT'si, o
/// terim çıkarıldığında artan hata KT'sidir (düzeltilmiş, tip III KT). Dengeli
/// veride bu sıralı KT ile aynıdır. Etkileşimli modelde her hücrede en az bir
/// gözlem gerekir.
pub fn two_way(
    y: &[f64],
    a: &[String],
    b: &[String],
    interaction: bool,
    confidence: f64,
) -> StatResult<TwoWayResult> {
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(StatError::InvalidArgument {
            name: "confidence".into(),
        });
    }
    let n = y.len();
    if a.len() != n {
        return Err(StatError::LengthMismatch {
            expected: n,
            got: a.len(),
        });
    }
    if b.len() != n {
        return Err(StatError::LengthMismatch {
            expected: n,
            got: b.len(),
        });
    }
    let (la, ia) = level_index(a);
    let (lb, ib) = level_index(b);
    let (ka, kb) = (la.len(), lb.len());
    if ka < 2 || kb < 2 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: ka.min(kb),
        });
    }
    // Hücre sayıları ve ortalamaları
    let mut counts = vec![0usize; ka * kb];
    let mut sums = vec![NeumaierSum::default(); ka * kb];
    for i in 0..n {
        counts[ia[i] * kb + ib[i]] += 1;
        sums[ia[i] * kb + ib[i]].add(y[i]);
    }
    if interaction && counts.contains(&0) {
        return Err(StatError::InvalidArgument {
            name: "interaction: empty cell".into(),
        });
    }
    let p = 1 + (ka - 1) + (kb - 1) + if interaction { (ka - 1) * (kb - 1) } else { 0 };
    if n <= p {
        return Err(StatError::NotEnoughData {
            needed: p + 1,
            got: n,
        });
    }

    let ca = effect_columns(&ia, ka);
    let cb = effect_columns(&ib, kb);
    let cab: Vec<Vec<f64>> = if interaction {
        ca.iter()
            .flat_map(|x| {
                cb.iter()
                    .map(move |z| x.iter().zip(z).map(|(u, v)| u * v).collect())
            })
            .collect()
    } else {
        Vec::new()
    };
    let all: Vec<&Vec<f64>> = ca.iter().chain(&cb).chain(&cab).collect();
    let full = residual_ss(y, &all)?;
    let sse = full.residual.ss;
    let df_err = full.residual.df;
    let without = |skip: &[Vec<f64>]| -> StatResult<f64> {
        let cols: Vec<&Vec<f64>> = all
            .iter()
            .copied()
            .filter(|c| !skip.iter().any(|s| std::ptr::eq(s, *c)))
            .collect();
        Ok((residual_ss(y, &cols)?.residual.ss - sse).max(0.0))
    };
    let mse = sse / df_err;
    let mut table = Vec::new();
    let mut push = |source: Source, df: usize, ss: f64| -> StatResult<()> {
        let mut r = row(source, df as f64, ss);
        f_test(&mut r, mse, df_err)?;
        table.push(r);
        Ok(())
    };
    push(Source::FactorA, ka - 1, without(&ca)?)?;
    push(Source::FactorB, kb - 1, without(&cb)?)?;
    if interaction {
        push(Source::Interaction, (ka - 1) * (kb - 1), without(&cab)?)?;
    }
    table.push(row(Source::Error, df_err, sse));
    let mean = sum(y.iter().copied()) / n as f64;
    let sst = sum(y.iter().map(|v| (v - mean).powi(2)));
    table.push(row(Source::Total, (n - 1) as f64, sst));

    // Uydurulan düzey ortalamaları: b₀ + αᵢ; etki kodlamasında son düzey −Σα.
    let coef: Vec<f64> = full.coefficients.iter().map(|c| c.estimate).collect();
    let n_slopes = all.len();
    // `offset`: faktörün ilk sütununun eğimler içindeki yeri; `k`: düzey sayısı.
    let effect_vector = |offset: usize, k: usize, level: usize| -> Vec<f64> {
        let mut c = vec![0.0; n_slopes];
        for j in 0..k - 1 {
            c[offset + j] = if level == k - 1 {
                -1.0
            } else if level == j {
                1.0
            } else {
                0.0
            };
        }
        c
    };
    let fitted_mean = |offset: usize, k: usize, level: usize| -> f64 {
        coef[0]
            + effect_vector(offset, k, level)
                .iter()
                .zip(&coef[1..])
                .map(|(c, b)| c * b)
                .sum::<f64>()
    };
    let cols: Vec<&[f64]> = all.iter().map(|c| c.as_slice()).collect();
    let tukey = |offset: usize, levels: &[String]| -> StatResult<Vec<PairComparison>> {
        let k = levels.len();
        let mut pairs = Vec::new();
        let mut contrasts = Vec::new();
        for i in 0..k {
            for j in i + 1..k {
                let (ci, cj) = (effect_vector(offset, k, i), effect_vector(offset, k, j));
                contrasts.push(ci.iter().zip(&cj).map(|(x, z)| x - z).collect::<Vec<f64>>());
                pairs.push((i, j));
            }
        }
        let var = regression::slope_contrast_variances(&cols, &contrasts)?;
        let dist = studentized_range::StudentizedRange::new(k as f64, df_err)?;
        let q_crit = dist.quantile(confidence)?;
        Ok(pairs
            .into_iter()
            .zip(var)
            .map(|((i, j), v)| {
                let d = fitted_mean(offset, k, i) - fitted_mean(offset, k, j);
                // Studentized range ölçeği: SH(d)/√2
                let se = (mse * v / 2.0).sqrt();
                let q = d.abs() / se;
                PairComparison {
                    a: levels[i].clone(),
                    b: levels[j].clone(),
                    difference: d,
                    ci_lower: d - q_crit * se,
                    ci_upper: d + q_crit * se,
                    q,
                    p_value: dist.sf(q),
                }
            })
            .collect())
    };
    let tukey_a = tukey(0, &la)?;
    let tukey_b = tukey(ka - 1, &lb)?;

    let level_means = |levels: &[String], idx: &[usize], offset: usize| -> Vec<LevelMean> {
        levels
            .iter()
            .enumerate()
            .map(|(j, l)| {
                let v: Vec<f64> = idx
                    .iter()
                    .zip(y)
                    .filter(|(i, _)| **i == j)
                    .map(|(_, v)| *v)
                    .collect();
                LevelMean {
                    level: l.clone(),
                    n: v.len(),
                    mean: sum(v.iter().copied()) / v.len() as f64,
                    fitted_mean: fitted_mean(offset, levels.len(), j),
                }
            })
            .collect()
    };
    let cells = (0..ka)
        .flat_map(|i| (0..kb).map(move |j| (i, j)))
        .map(|(i, j)| {
            let c = counts[i * kb + j];
            CellStats {
                a: la[i].clone(),
                b: lb[j].clone(),
                n: c,
                mean: (c > 0).then(|| sums[i * kb + j].value() / c as f64),
            }
        })
        .collect();
    let balanced = counts.iter().all(|&c| c == counts[0]);
    let diagnostics = full.diagnostics.map(|mut d| {
        d.vif.clear();
        d
    });
    Ok(TwoWayResult {
        n,
        confidence,
        interaction,
        balanced,
        table,
        std_dev: mse.sqrt(),
        r_squared: full.r_squared,
        adj_r_squared: full.adj_r_squared,
        levels_a: level_means(&la, &ia, 0),
        levels_b: level_means(&lb, &ib, ka - 1),
        cells,
        tukey_a,
        tukey_b,
        fitted: full.fitted,
        residuals: full.residuals,
        diagnostics,
    })
}

// ------------------------------------------------------- eşit varyans testi

/// Bir grubun standart sapması ve Bonferroni düzeltmeli güven aralığı.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SigmaInterval {
    pub level: String,
    pub n: usize,
    pub std_dev: f64,
    pub ci_lower: f64,
    pub ci_upper: f64,
}

/// Bir test istatistiği ve p değeri.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VarianceTest {
    pub statistic: f64,
    pub df1: f64,
    /// Ki-kare testlerinde `None`.
    pub df2: Option<f64>,
    pub p_value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqualVariancesResult {
    pub n: usize,
    /// Aralıkların aile güven düzeyi (her aralık 1 − α/k ile).
    pub confidence: f64,
    pub groups: Vec<SigmaInterval>,
    /// Bartlett testi: normallik varsayar.
    pub bartlett: VarianceTest,
    /// Levene testi, medyandan sapmalarla (Brown-Forsythe): normallik varsaymaz.
    pub levene: VarianceTest,
}

/// k grubun varyanslarının eşitliği: Bartlett ve Levene (medyan merkezli)
/// testleri; her grubun σ'sı için Bonferroni güven aralığı. Her grupta en az
/// iki gözlem gerekir.
pub fn equal_variances(
    groups: &[(String, Vec<f64>)],
    confidence: f64,
) -> StatResult<EqualVariancesResult> {
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(StatError::InvalidArgument {
            name: "confidence".into(),
        });
    }
    let groups: Vec<&(String, Vec<f64>)> = groups.iter().filter(|g| !g.1.is_empty()).collect();
    let k = groups.len();
    if k < 2 {
        return Err(StatError::NotEnoughData { needed: 2, got: k });
    }
    if let Some(g) = groups.iter().find(|g| g.1.len() < 2) {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: g.1.len(),
        });
    }
    let n: usize = groups.iter().map(|g| g.1.len()).sum();
    let (nf, kf) = (n as f64, k as f64);
    let vars: Vec<f64> = groups
        .iter()
        .map(|g| descriptive::variance(&g.1))
        .collect::<StatResult<_>>()?;
    if vars.iter().any(|v| *v <= 0.0) {
        return Err(StatError::InvalidArgument {
            name: "zero variance in a group".into(),
        });
    }

    // Bartlett
    let dfs: Vec<f64> = groups.iter().map(|g| g.1.len() as f64 - 1.0).collect();
    let sp2 = sum(dfs.iter().zip(&vars).map(|(d, v)| d * v)) / (nf - kf);
    let num = (nf - kf) * sp2.ln() - sum(dfs.iter().zip(&vars).map(|(d, v)| d * v.ln()));
    let c = 1.0 + (sum(dfs.iter().map(|d| 1.0 / d)) - 1.0 / (nf - kf)) / (3.0 * (kf - 1.0));
    let b = num / c;
    let bartlett = VarianceTest {
        statistic: b,
        df1: kf - 1.0,
        df2: None,
        p_value: chi_squared::sf(b, kf - 1.0)?,
    };

    // Levene (Brown-Forsythe): zᵢⱼ = |xᵢⱼ − medyanᵢ|, z'ler üzerinde tek yönlü ANOVA F'si
    let z: Vec<Vec<f64>> = groups
        .iter()
        .map(|g| {
            let mut s = g.1.clone();
            s.sort_by(f64::total_cmp);
            let m = s.len();
            let med = if m % 2 == 1 {
                s[m / 2]
            } else {
                0.5 * (s[m / 2 - 1] + s[m / 2])
            };
            g.1.iter().map(|v| (v - med).abs()).collect()
        })
        .collect();
    let zbar_i: Vec<f64> = z
        .iter()
        .map(|zi| sum(zi.iter().copied()) / zi.len() as f64)
        .collect();
    let zbar = sum(z.iter().flatten().copied()) / nf;
    let between = sum(z
        .iter()
        .zip(&zbar_i)
        .map(|(zi, m)| zi.len() as f64 * (m - zbar) * (m - zbar)));
    let within = sum(z
        .iter()
        .zip(&zbar_i)
        .flat_map(|(zi, m)| zi.iter().map(move |v| (v - m) * (v - m))));
    let w = (nf - kf) / (kf - 1.0) * between / within;
    let levene = VarianceTest {
        statistic: w,
        df1: kf - 1.0,
        df2: Some(nf - kf),
        p_value: fisher_f::sf(w, kf - 1.0, nf - kf)?,
    };

    // Bonferroni σ aralıkları
    let alpha = (1.0 - confidence) / kf;
    let intervals = groups
        .iter()
        .zip(&vars)
        .map(|(g, v)| {
            let d = g.1.len() as f64 - 1.0;
            Ok(SigmaInterval {
                level: g.0.clone(),
                n: g.1.len(),
                std_dev: v.sqrt(),
                ci_lower: (d * v / chi_squared::quantile(1.0 - alpha / 2.0, d)?).sqrt(),
                ci_upper: (d * v / chi_squared::quantile(alpha / 2.0, d)?).sqrt(),
            })
        })
        .collect::<StatResult<Vec<_>>>()?;
    Ok(EqualVariancesResult {
        n,
        confidence,
        groups: intervals,
        bartlett,
        levene,
    })
}

// ---------------------------------------------------------------- Gage R&R

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GageOptions {
    /// Etkileşim terimi bu p değerinden büyükse modelden çıkarılır.
    pub interaction_alpha: f64,
    /// Çalışma varyasyonu çarpanı (6 ya da eski el kitaplarındaki 5,15).
    pub study_multiplier: f64,
    /// Tolerans (ÜŞS − AŞS); verilirse % tolerans hesaplanır.
    pub tolerance: Option<f64>,
    /// İç içe tasarım: her operatör kendi parçalarını ölçer (tahribatlı test).
    pub nested: bool,
}

impl Default for GageOptions {
    fn default() -> Self {
        GageOptions {
            interaction_alpha: 0.05,
            study_multiplier: 6.0,
            tolerance: None,
            nested: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Component {
    TotalGageRr,
    Repeatability,
    Reproducibility,
    Operator,
    PartOperator,
    PartToPart,
    TotalVariation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComponentRow {
    pub component: Component,
    pub variance: f64,
    pub contribution_percent: f64,
    pub std_dev: f64,
    pub study_var: f64,
    pub study_var_percent: f64,
    pub tolerance_percent: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GageResult {
    pub parts: usize,
    pub operators: usize,
    pub replicates: usize,
    pub options: GageOptions,
    /// Etkileşimli tam model tablosu.
    pub full_table: Vec<SourceRow>,
    /// Etkileşim çıkarıldıysa indirgenmiş tablo.
    pub reduced_table: Option<Vec<SourceRow>>,
    pub interaction_removed: bool,
    pub components: Vec<ComponentRow>,
    /// Ayırt edilebilir kategori sayısı ⌊1,41·σ_parça/σ_GRR⌋.
    pub distinct_categories: u32,
    pub part_labels: Vec<String>,
    pub operator_labels: Vec<String>,
}

/// Dengeli çaprazlı Gage R&R. `part` ve `operator` her ölçümün etiketleri.
pub fn gage_crossed(
    y: &[f64],
    part: &[String],
    operator: &[String],
    options: GageOptions,
) -> StatResult<GageResult> {
    if y.len() != part.len() || y.len() != operator.len() {
        return Err(StatError::LengthMismatch {
            expected: y.len(),
            got: part.len().min(operator.len()),
        });
    }
    let levels = |labels: &[String]| {
        let mut out: Vec<String> = Vec::new();
        for l in labels {
            if !out.contains(l) {
                out.push(l.clone());
            }
        }
        out
    };
    let parts = levels(part);
    let ops = levels(operator);
    let (p, o) = (parts.len(), ops.len());
    if p < 2 || o < 2 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: p.min(o),
        });
    }
    let mut cells: Vec<Vec<Vec<f64>>> = vec![vec![Vec::new(); o]; p];
    for ((v, pl), ol) in y.iter().zip(part).zip(operator) {
        let i = parts.iter().position(|x| x == pl).expect("level");
        let j = ops.iter().position(|x| x == ol).expect("level");
        cells[i][j].push(*v);
    }
    let r = cells[0][0].len();
    if r < 2 || cells.iter().flatten().any(|c| c.len() != r) {
        return Err(StatError::InvalidArgument {
            name: "unbalanced design: every part × operator cell needs the same number (≥ 2) of measurements".into(),
        });
    }
    let (pf, of, rf) = (p as f64, o as f64, r as f64);
    let grand = descriptive::mean(y)?;
    let cell_mean: Vec<Vec<f64>> = cells
        .iter()
        .map(|row| row.iter().map(|c| sum(c.iter().copied()) / rf).collect())
        .collect();
    let part_mean: Vec<f64> = cell_mean
        .iter()
        .map(|row| sum(row.iter().copied()) / of)
        .collect();
    let op_mean: Vec<f64> = (0..o)
        .map(|j| sum(cell_mean.iter().map(|row| row[j])) / pf)
        .collect();

    let ss_p = of * rf * sum(part_mean.iter().map(|m| (m - grand) * (m - grand)));
    let ss_o = pf * rf * sum(op_mean.iter().map(|m| (m - grand) * (m - grand)));
    let mut po = NeumaierSum::new();
    let mut e = NeumaierSum::new();
    for i in 0..p {
        for j in 0..o {
            let d = cell_mean[i][j] - part_mean[i] - op_mean[j] + grand;
            po.add(d * d);
            for v in &cells[i][j] {
                e.add((v - cell_mean[i][j]) * (v - cell_mean[i][j]));
            }
        }
    }
    let ss_po = rf * po.value();
    let ss_e = e.value();
    let ss_t = sum(y.iter().map(|v| (v - grand) * (v - grand)));
    let (df_p, df_o, df_po, df_e) = (
        pf - 1.0,
        of - 1.0,
        (pf - 1.0) * (of - 1.0),
        pf * of * (rf - 1.0),
    );
    let df_t = pf * of * rf - 1.0;

    let mut rp = row(Source::Part, df_p, ss_p);
    let mut ro = row(Source::Operator, df_o, ss_o);
    let mut rpo = row(Source::PartOperator, df_po, ss_po);
    let re = row(Source::Error, df_e, ss_e);
    let rt = row(Source::Total, df_t, ss_t);
    let (ms_p, ms_o, ms_po, ms_e) = (ss_p / df_p, ss_o / df_o, ss_po / df_po, ss_e / df_e);
    f_test(&mut rpo, ms_e, df_e)?;
    f_test(&mut rp, ms_po, df_po)?;
    f_test(&mut ro, ms_po, df_po)?;
    let full_table = vec![rp, ro, rpo.clone(), re, rt.clone()];

    let interaction_removed = rpo.p_value.is_some_and(|pv| pv > options.interaction_alpha);
    let (var_rep, var_int, var_op, var_part, reduced_table) = if interaction_removed {
        let df_pool = df_po + df_e;
        let ms_pool = (ss_po + ss_e) / df_pool;
        let mut rp = row(Source::Part, df_p, ss_p);
        let mut ro = row(Source::Operator, df_o, ss_o);
        f_test(&mut rp, ms_pool, df_pool)?;
        f_test(&mut ro, ms_pool, df_pool)?;
        let re = row(Source::Error, df_pool, ss_po + ss_e);
        (
            ms_pool,
            0.0,
            ((ms_o - ms_pool) / (pf * rf)).max(0.0),
            ((ms_p - ms_pool) / (of * rf)).max(0.0),
            Some(vec![rp, ro, re, rt]),
        )
    } else {
        (
            ms_e,
            ((ms_po - ms_e) / rf).max(0.0),
            ((ms_o - ms_po) / (pf * rf)).max(0.0),
            ((ms_p - ms_po) / (of * rf)).max(0.0),
            None,
        )
    };
    let components = gage_components(
        var_rep,
        var_op,
        (!interaction_removed).then_some(var_int),
        var_part,
        &options,
    )?;
    let distinct_categories = ndc(var_part, var_rep + var_op + var_int);
    Ok(GageResult {
        parts: p,
        operators: o,
        replicates: r,
        options,
        full_table,
        reduced_table,
        interaction_removed,
        components,
        distinct_categories,
        part_labels: parts,
        operator_labels: ops,
    })
}

/// Ayırt edilebilir kategori sayısı ⌊1,41·σ_parça/σ_GRR⌋ (en az 1).
fn ndc(var_part: f64, var_grr: f64) -> u32 {
    if var_grr > 0.0 {
        (1.41 * (var_part / var_grr).sqrt()).floor().max(1.0) as u32
    } else {
        u32::MAX
    }
}

/// Varyans bileşenleri tablosu. `var_int` yoksa (etkileşim çıkarıldı ya da
/// iç içe tasarım) parça × operatör satırı yazılmaz.
fn gage_components(
    var_rep: f64,
    var_op: f64,
    var_int: Option<f64>,
    var_part: f64,
    options: &GageOptions,
) -> StatResult<Vec<ComponentRow>> {
    let var_repro = var_op + var_int.unwrap_or(0.0);
    let var_grr = var_rep + var_repro;
    let var_total = var_grr + var_part;
    if var_total <= 0.0 {
        return Err(StatError::InvalidArgument {
            name: "zero variation".into(),
        });
    }
    let sd_total = var_total.sqrt();
    let k = options.study_multiplier;
    let comp = |component: Component, variance: f64| {
        let sd = variance.sqrt();
        ComponentRow {
            component,
            variance,
            contribution_percent: 100.0 * variance / var_total,
            std_dev: sd,
            study_var: k * sd,
            study_var_percent: 100.0 * sd / sd_total,
            tolerance_percent: options
                .tolerance
                .filter(|t| *t > 0.0)
                .map(|t| 100.0 * k * sd / t),
        }
    };
    let mut components = vec![
        comp(Component::TotalGageRr, var_grr),
        comp(Component::Repeatability, var_rep),
        comp(Component::Reproducibility, var_repro),
    ];
    if !options.nested {
        components.push(comp(Component::Operator, var_op));
    }
    if let Some(v) = var_int {
        components.push(comp(Component::PartOperator, v));
    }
    components.push(comp(Component::PartToPart, var_part));
    components.push(comp(Component::TotalVariation, var_total));
    Ok(components)
}

/// Dengeli iç içe Gage R&R: her operatör yalnız kendi parçalarını ölçer
/// (tahribatlı testler). Parça etiketleri operatörler arasında yinelenebilir;
/// parça kimliği (operatör, parça) çiftidir. Model: operatör, operatör
/// içinde parça, tekrarlanabilirlik. Kaynak: AIAG MSA el kitabı 4. baskı;
/// Montgomery, *Design and Analysis of Experiments*, Bölüm 14 (iç içe tasarım
/// beklenen kareler ortalaması).
pub fn gage_nested(
    y: &[f64],
    part: &[String],
    operator: &[String],
    options: GageOptions,
) -> StatResult<GageResult> {
    if y.len() != part.len() || y.len() != operator.len() {
        return Err(StatError::LengthMismatch {
            expected: y.len(),
            got: part.len().min(operator.len()),
        });
    }
    let mut ops: Vec<String> = Vec::new();
    // cells[j]: j operatörünün (parça etiketi, ölçümler) listesi.
    let mut cells: Vec<Vec<(String, Vec<f64>)>> = Vec::new();
    for ((v, pl), ol) in y.iter().zip(part).zip(operator) {
        let j = match ops.iter().position(|x| x == ol) {
            Some(j) => j,
            None => {
                ops.push(ol.clone());
                cells.push(Vec::new());
                ops.len() - 1
            }
        };
        match cells[j].iter_mut().find(|c| c.0 == *pl) {
            Some(c) => c.1.push(*v),
            None => cells[j].push((pl.clone(), vec![*v])),
        }
    }
    let o = ops.len();
    let p = cells.first().map_or(0, |c| c.len());
    let r = cells
        .first()
        .and_then(|c| c.first())
        .map_or(0, |c| c.1.len());
    if o < 2 || p < 2 {
        return Err(StatError::NotEnoughData {
            needed: 2,
            got: o.min(p),
        });
    }
    if r < 2
        || cells
            .iter()
            .any(|c| c.len() != p || c.iter().any(|x| x.1.len() != r))
    {
        return Err(StatError::InvalidArgument {
            name: "unbalanced design: every operator needs the same number of parts and every part the same number (≥ 2) of measurements".into(),
        });
    }
    let (pf, of, rf) = (p as f64, o as f64, r as f64);
    let grand = descriptive::mean(y)?;
    let mut ss_o = NeumaierSum::new();
    let mut ss_p = NeumaierSum::new();
    let mut ss_e = NeumaierSum::new();
    for op_cells in &cells {
        let op_mean = sum(op_cells.iter().flat_map(|c| c.1.iter().copied())) / (pf * rf);
        ss_o.add(pf * rf * (op_mean - grand) * (op_mean - grand));
        for (_, vals) in op_cells {
            let m = sum(vals.iter().copied()) / rf;
            ss_p.add(rf * (m - op_mean) * (m - op_mean));
            for v in vals {
                ss_e.add((v - m) * (v - m));
            }
        }
    }
    let (ss_o, ss_p, ss_e) = (ss_o.value(), ss_p.value(), ss_e.value());
    let ss_t = sum(y.iter().map(|v| (v - grand) * (v - grand)));
    let (df_o, df_p, df_e) = (of - 1.0, of * (pf - 1.0), of * pf * (rf - 1.0));
    let (ms_o, ms_p, ms_e) = (ss_o / df_o, ss_p / df_p, ss_e / df_e);
    let mut ro = row(Source::Operator, df_o, ss_o);
    let mut rp = row(Source::PartWithinOperator, df_p, ss_p);
    f_test(&mut ro, ms_p, df_p)?;
    f_test(&mut rp, ms_e, df_e)?;
    let full_table = vec![
        ro,
        rp,
        row(Source::Error, df_e, ss_e),
        row(Source::Total, of * pf * rf - 1.0, ss_t),
    ];
    let var_rep = ms_e;
    let var_part = ((ms_p - ms_e) / rf).max(0.0);
    let var_op = ((ms_o - ms_p) / (pf * rf)).max(0.0);
    let options = GageOptions {
        nested: true,
        ..options
    };
    let components = gage_components(var_rep, var_op, None, var_part, &options)?;
    Ok(GageResult {
        parts: p,
        operators: o,
        replicates: r,
        options,
        full_table,
        reduced_table: None,
        interaction_removed: false,
        components,
        distinct_categories: ndc(var_part, var_rep + var_op),
        part_labels: cells[0].iter().map(|c| c.0.clone()).collect(),
        operator_labels: ops,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) {
        assert!(((a - b) / b).abs() < rel, "{a} != {b}");
    }

    /// Montgomery, "Design and Analysis of Experiments", Örnek 5.1 (pil ömrü:
    /// malzeme × sıcaklık, 3 × 3, 4 tekrar). Tablo değerleri statsmodels
    /// 0.15 `anova_lm(ols("y ~ C(a, Sum) * C(b, Sum)"), typ=3)` ile.
    fn battery() -> (Vec<f64>, Vec<String>, Vec<String>) {
        let d = [
            [
                [130.0, 155.0, 74.0, 180.0],
                [34.0, 40.0, 80.0, 75.0],
                [20.0, 70.0, 82.0, 58.0],
            ],
            [
                [150.0, 188.0, 159.0, 126.0],
                [136.0, 122.0, 106.0, 115.0],
                [25.0, 70.0, 58.0, 45.0],
            ],
            [
                [138.0, 110.0, 168.0, 160.0],
                [174.0, 120.0, 150.0, 139.0],
                [96.0, 104.0, 82.0, 60.0],
            ],
        ];
        let (mut y, mut a, mut b) = (vec![], vec![], vec![]);
        for (m, temps) in d.iter().enumerate() {
            for (t, vals) in ["T15", "T70", "T125"].iter().zip(temps) {
                for v in vals {
                    y.push(*v);
                    a.push(format!("M{}", m + 1));
                    b.push(t.to_string());
                }
            }
        }
        (y, a, b)
    }

    fn check_rows(r: &TwoWayResult, expected: &[(f64, f64, f64, f64)]) {
        for (row, (df, ss, f, p)) in r.table.iter().zip(expected) {
            assert_eq!(row.df, *df);
            close(row.ss, *ss, 1e-10);
            close(row.f.unwrap(), *f, 1e-10);
            close(row.p_value.unwrap(), *p, 1e-8);
        }
    }

    #[test]
    fn two_way_balanced_montgomery() {
        let (y, a, b) = battery();
        let r = two_way(&y, &a, &b, true, 0.95).unwrap();
        assert!(r.balanced);
        check_rows(
            &r,
            &[
                (
                    2.0,
                    10683.722222222246,
                    7.911372269380049,
                    0.0019760825909075023,
                ),
                (
                    2.0,
                    39118.72222222222,
                    28.96769194904214,
                    1.9085958974331995e-07,
                ),
                (
                    4.0,
                    9613.777777777826,
                    3.559535400353816,
                    0.01861116818894112,
                ),
            ],
        );
        assert_eq!(r.table[3].source, Source::Error);
        close(r.table[3].ss, 18230.75, 1e-10);
        close(r.std_dev, 25.98486026444943, 1e-12);
        close(r.r_squared, 0.7652097760125869, 1e-12);
        close(r.adj_r_squared, 0.6956423022385385, 1e-12);
        // Hücre ortalaması (Montgomery Tablo 5.4): M1, 15 °F → 134,75
        assert_eq!(r.cells[0].mean, Some(134.75));
        assert_eq!(r.levels_a[0].n, 12);
    }

    /// Referans: SciPy 1.18 `bartlett`, `levene(center="median")`; σ aralıkları
    /// `chi2.ppf` ile Bonferroni (α/k) düzeltmeli.
    #[test]
    fn equal_variances_matches_scipy() {
        let g = vec![
            (
                "A".to_string(),
                vec![18.2, 18.5, 18.1, 18.4, 18.3, 18.6, 18.2],
            ),
            ("B".to_string(), vec![18.0, 18.9, 18.4, 17.8, 18.7, 18.3]),
            (
                "C".to_string(),
                vec![18.3, 18.4, 18.3, 18.5, 18.4, 18.2, 18.35, 18.45],
            ),
        ];
        let r = equal_variances(&g, 0.95).unwrap();
        close(r.bartlett.statistic, 11.34501186631242, 1e-12);
        close(r.bartlett.p_value, 0.0034392359729338426, 1e-10);
        close(r.levene.statistic, 5.615273775216114, 1e-12);
        close(r.levene.p_value, 0.01273268484424906, 1e-10);
        assert_eq!((r.levene.df1, r.levene.df2), (2.0, Some(18.0)));
        let expected = [
            (
                0.17994708216848757,
                0.10605885610919973,
                0.48826271137737903,
            ),
            (0.4135214625627059, 0.2346616376101325, 1.2918987537950786),
            (0.09543135154205253, 0.0579951996272982, 0.23372332594011344),
        ];
        for (gi, (s, lo, hi)) in r.groups.iter().zip(expected) {
            close(gi.std_dev, s, 1e-13);
            close(gi.ci_lower, lo, 1e-10);
            close(gi.ci_upper, hi, 1e-10);
        }
        let bad = vec![
            ("A".to_string(), vec![1.0, 2.0]),
            ("B".to_string(), vec![3.0]),
        ];
        assert!(equal_variances(&bad, 0.95).is_err());
    }

    /// Tukey karşılaştırmaları uydurulan (en küçük kareler) ortalamalar üzerinde.
    /// Referans: statsmodels 0.15 OLS (Sum kodlaması) `t_test` ile fark ve
    /// standart hatası; q ve p SciPy 1.18 `studentized_range` ile.
    #[test]
    fn two_way_tukey_on_fitted_means() {
        let check = |t: &PairComparison, d: f64, lo: f64, hi: f64, p: f64| {
            close(t.difference, d, 1e-11);
            close(t.ci_lower, lo, 1e-8);
            close(t.ci_upper, hi, 1e-8);
            close(t.p_value, p, 1e-5);
        };
        let (y, a, b) = battery();
        let r = two_way(&y, &a, &b, true, 0.95).unwrap();
        close(r.levels_a[0].fitted_mean, 83.1666666666666, 1e-12);
        check(
            &r.tukey_a[0],
            -25.166666666666792,
            -51.46901081408275,
            1.1356774807491625,
            0.06275713042086595,
        );
        check(
            &r.tukey_a[1],
            -41.91666666666671,
            -68.21901081408267,
            -15.614322519250752,
            0.001416166241718475,
        );
        check(
            &r.tukey_a[2],
            -16.749999999999915,
            -43.052344147415845,
            9.552344147416015,
            0.2717815202099544,
        );
        // B sırası veride görüldüğü gibi: T15, T70, T125
        check(
            &r.tukey_b[0],
            37.24999999999995,
            10.947655852583992,
            63.55234414741591,
            0.004378781648629704,
        );
        check(
            &r.tukey_b[1],
            80.66666666666663,
            54.36432251925068,
            106.96901081408258,
            1.0405127726098584e-07,
        );

        fn keep<T: Clone>(v: &[T]) -> Vec<T> {
            v.iter()
                .enumerate()
                .filter(|(i, _)| ![0, 5, 6, 30].contains(i))
                .map(|(_, x)| x.clone())
                .collect()
        }
        let (y, a, b) = (keep(&y), keep(&a), keep(&b));
        let r = two_way(&y, &a, &b, true, 0.95).unwrap();
        close(r.levels_a[0].fitted_mean, 82.77777777777779, 1e-12);
        close(r.levels_b[1].fitted_mean, 106.19444444444453, 1e-12);
        check(
            &r.tukey_a[0],
            -25.555555555555515,
            -56.59629473093496,
            5.485183619823932,
            0.12026429285281859,
        );
        check(
            &r.tukey_a[1],
            -41.833333333333314,
            -73.57170431514517,
            -10.094962351521463,
            0.00844096419667828,
        );
        check(
            &r.tukey_b[2],
            42.02777777777793,
            10.987038602398467,
            73.06851695315738,
            0.006830016271167416,
        );

        let r = two_way(&y, &a, &b, false, 0.95).unwrap();
        close(r.levels_a[0].fitted_mean, 88.3395833333332, 1e-12);
        check(
            &r.tukey_a[1],
            -34.89558823529478,
            -68.77997684458141,
            -1.0111996260081497,
            0.042587215768551734,
        );
        check(
            &r.tukey_b[0],
            33.29558823529375,
            -0.5888003739927683,
            67.17997684458027,
            0.05482769877086835,
        );
    }

    /// Dengesiz veri: Örnek 5.1'den 0, 5, 6 ve 30. gözlemler atıldı.
    /// Düzeltilmiş (tip III) KT, statsmodels `typ=3` ve Sum kodlamasıyla.
    #[test]
    fn two_way_unbalanced_type3() {
        let (y, a, b) = battery();
        fn keep<T: Clone>(v: &[T]) -> Vec<T> {
            v.iter()
                .enumerate()
                .filter(|(i, _)| ![0, 5, 6, 30].contains(i))
                .map(|(_, x)| x.clone())
                .collect()
        }
        let (y, a, b) = (keep(&y), keep(&a), keep(&b));
        let r = two_way(&y, &a, &b, true, 0.95).unwrap();
        assert!(!r.balanced);
        check_rows(
            &r,
            &[
                (
                    2.0,
                    8244.429277942618,
                    5.465762410673155,
                    0.011426975192438961,
                ),
                (
                    2.0,
                    37550.8573194857,
                    24.89487840892901,
                    1.76222771399402e-06,
                ),
                (
                    4.0,
                    7501.785049019569,
                    2.4867078939946494,
                    0.07169791189585681,
                ),
            ],
        );
        close(r.std_dev, 27.46249088843001, 1e-12);

        let r = two_way(&y, &a, &b, false, 0.95).unwrap();
        assert_eq!(r.table.len(), 4);
        check_rows(
            &r,
            &[
                (
                    2.0,
                    6003.406870172528,
                    3.261655128176134,
                    0.053855208812683374,
                ),
                (
                    2.0,
                    37371.073536839,
                    20.303730245652226,
                    4.154161774869849e-06,
                ),
            ],
        );
        close(r.table[2].ss, 24848.118382352943, 1e-10);
        close(r.adj_r_squared, 0.5930746357899841, 1e-12);
    }

    #[test]
    fn two_way_rejects_empty_cell_and_exact_fit() {
        let y = [1.0, 2.0, 3.0, 4.0, 5.0];
        let a: Vec<String> = ["x", "x", "y", "y", "y"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let b2: Vec<String> = ["p", "p", "p", "p", "q"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        // (x, q) hücresi boş
        assert!(two_way(&y, &a, &b2, true, 0.95).is_err());
        // Tekrarsız 2×2 etkileşimli: hata SD 0
        let y4 = [1.0, 2.0, 3.0, 5.0];
        let a4: Vec<String> = ["x", "x", "y", "y"].iter().map(|s| s.to_string()).collect();
        let b4: Vec<String> = ["p", "q", "p", "q"].iter().map(|s| s.to_string()).collect();
        assert!(two_way(&y4, &a4, &b4, true, 0.95).is_err());
        assert!(two_way(&y4, &a4, &b4, false, 0.95).is_ok());
    }

    #[test]
    fn one_way_matches_scipy() {
        // Referans: SciPy 1.18 f_oneway; aralık scipy.stats.t.ppf ile.
        let g = vec![
            ("A".to_string(), vec![18.2, 17.9, 18.5, 18.1, 18.4]),
            ("B".to_string(), vec![18.9, 19.2, 18.7, 19.0]),
            ("C".to_string(), vec![17.6, 17.8, 18.0, 17.5, 17.9, 17.7]),
        ];
        let r = one_way(&g, 0.95).unwrap();
        close(r.table[0].ss, 3.456333333333309, 1e-12);
        close(r.table[1].ss, 0.5329999999999995, 1e-12);
        close(r.table[0].f.unwrap(), 38.90806754221387, 1e-10);
        close(r.table[0].p_value.unwrap(), 5.688022417484605e-06, 1e-8);
        close(r.pooled_std_dev, 0.21075261959621433, 1e-12);
        close(r.groups[0].ci_lower, 18.01464376034952, 1e-12);
        close(r.groups[0].ci_upper, 18.425356239650476, 1e-12);
        // Tukey: SciPy 1.18 tukey_hsd (pvalue, confidence_interval(0.95)).
        let t = &r.tukey;
        assert_eq!((t[0].a.as_str(), t[0].b.as_str()), ("A", "B"));
        close(t[0].p_value, 0.0006374210808235414, 1e-6);
        close(t[1].p_value, 0.008141584018215853, 1e-6);
        close(t[2].p_value, 3.7986327294792233e-06, 1e-5);
        close(t[0].ci_lower, -1.107174974114254, 1e-8);
        close(t[0].ci_upper, -0.3528250258857469, 1e-8);
        close(t[1].ci_lower, 0.12953511389202083, 1e-7);
        close(t[2].ci_upper, 1.5629367880607532, 1e-8);
        // Fisher LSD: SciPy t.ppf(0,975; 12) ve 2·t.sf(|t|; 12).
        let f = &r.fisher;
        close(f[0].ci_lower, -1.038034359475719, 1e-10);
        close(f[0].ci_upper, -0.42196564052428187, 1e-10);
        close(f[1].p_value, 0.003132209206666568, 1e-9);
        close(f[2].p_value, 1.3644563183867095e-06, 1e-8);
        close(f[2].ci_lower, 0.9035937993950623, 1e-10);
        // Games-Howell: Welch sd ve SciPy studentized_range.sf / .ppf(0,95).
        let g = &r.games_howell;
        close(g[0].q, 6.923657377734538, 1e-12);
        close(g[0].p_value, 0.004513663910660326, 1e-6);
        close(g[1].p_value, 0.01911809441560708, 1e-6);
        close(g[2].p_value, 0.00020633428205873994, 1e-5);
        close(g[0].ci_lower, -1.1706404702797881, 1e-7);
        close(g[1].ci_upper, 0.8497606523741605, 1e-7);
        close(g[2].ci_lower, 0.80480411702698, 1e-7);
    }

    /// 5 parça × 3 operatör × 2 tekrar; referanslar statsmodels 0.15 anova_lm
    /// (tip 2) kareler toplamları ve SciPy F dağılımıyla hesaplandı. Varyans
    /// bileşenleri AIAG MSA (4. baskı) ANOVA yöntemi formülleriyle.
    fn gage_data() -> (Vec<f64>, Vec<String>, Vec<String>) {
        let meas = [
            [[2.48, 2.50], [2.52, 2.51], [2.47, 2.49]],
            [[2.61, 2.63], [2.66, 2.64], [2.60, 2.62]],
            [[2.35, 2.33], [2.38, 2.39], [2.34, 2.36]],
            [[2.70, 2.72], [2.74, 2.73], [2.69, 2.71]],
            [[2.55, 2.54], [2.59, 2.57], [2.53, 2.55]],
        ];
        let (mut y, mut p, mut o) = (vec![], vec![], vec![]);
        for (pi, part) in meas.iter().enumerate() {
            for (oi, op) in part.iter().enumerate() {
                for v in op {
                    y.push(*v);
                    p.push(format!("{}", pi + 1));
                    o.push(["A", "B", "C"][oi].to_string());
                }
            }
        }
        (y, p, o)
    }

    #[test]
    fn gage_full_model_matches_statsmodels() {
        let (y, p, o) = gage_data();
        let opts = GageOptions {
            interaction_alpha: 1.0, // etkileşim her durumda modelde kalsın
            study_multiplier: 6.0,
            tolerance: Some(0.5),
            nested: false,
        };
        let r = gage_crossed(&y, &p, &o, opts).unwrap();
        assert!(!r.interaction_removed);
        let t = &r.full_table;
        close(t[0].ss, 0.4373333333333312, 1e-10);
        close(t[1].ss, 0.008060000000000199, 1e-9);
        close(t[2].ss, 0.0004066666666665786, 1e-8);
        close(t[3].ss, 0.002400000000000008, 1e-10);
        close(t[0].f.unwrap(), 2150.819672131603, 1e-8);
        close(t[1].f.unwrap(), 79.2786885246093, 1e-8);
        close(t[2].p_value.unwrap(), 0.9468673242544949, 1e-8);
        close(t[1].p_value.unwrap(), 5.3223625698241e-06, 1e-7);
        let c = |k: Component| r.components.iter().find(|x| x.component == k).unwrap();
        close(
            c(Component::Repeatability).variance,
            0.00016000000000000053,
            1e-9,
        );
        assert_eq!(c(Component::PartOperator).variance, 0.0);
        close(
            c(Component::Operator).variance,
            0.00039791666666667776,
            1e-8,
        );
        close(
            c(Component::PartToPart).variance,
            0.018213749999999914,
            1e-10,
        );
        close(
            c(Component::TotalGageRr).contribution_percent,
            2.972121104501539,
            1e-8,
        );
        close(
            c(Component::TotalGageRr).study_var_percent,
            17.239840789582537,
            1e-8,
        );
        close(
            c(Component::TotalGageRr).study_var,
            0.1417215579931311,
            1e-8,
        );
        close(
            c(Component::TotalGageRr).tolerance_percent.unwrap(),
            28.34431159862622,
            1e-8,
        );
        assert_eq!(r.distinct_categories, 8);
    }

    #[test]
    fn gage_pools_insignificant_interaction() {
        let (y, p, o) = gage_data();
        let r = gage_crossed(&y, &p, &o, GageOptions::default()).unwrap();
        assert!(r.interaction_removed);
        let red = r.reduced_table.as_ref().unwrap();
        close(red[1].f.unwrap(), 33.024940617578956, 1e-8);
        close(red[1].p_value.unwrap(), 1.7341499649504984e-07, 1e-6);
        let c = |k: Component| r.components.iter().find(|x| x.component == k).unwrap();
        close(
            c(Component::Repeatability).variance,
            0.0001220289855072429,
            1e-9,
        );
        close(c(Component::Operator).variance, 0.0003907971014492856, 1e-8);
        close(
            c(Component::TotalGageRr).study_var_percent,
            16.55363984343721,
            1e-8,
        );
        assert!(
            r.components
                .iter()
                .all(|x| x.component != Component::PartOperator)
        );
    }

    #[test]
    fn gage_rejects_unbalanced() {
        let (mut y, mut p, mut o) = gage_data();
        y.pop();
        p.pop();
        o.pop();
        assert!(gage_crossed(&y, &p, &o, GageOptions::default()).is_err());
    }

    /// İç içe Gage R&R: 3 operatör × 4 parça (operatöre özgü) × 3 tekrar.
    /// KT'ler statsmodels 0.15 `anova_lm(ols("y ~ C(op)/C(part)"))` ile
    /// (df 2, 9, 24); operatör F'i MS_op/MS_parça(op), SciPy `f.sf`; varyans
    /// bileşenleri beklenen kareler ortalamasından.
    #[test]
    fn nested_gage_matches_reference() {
        let y = [
            10.12, 10.08, 10.15, 9.87, 9.91, 9.85, 10.31, 10.27, 10.35, 9.95, 10.01, 9.98, 10.6,
            10.65, 10.58, 10.2, 10.26, 10.23, 10.8, 10.76, 10.84, 10.45, 10.4, 10.49, 9.72, 9.77,
            9.74, 9.62, 9.58, 9.65, 9.92, 9.99, 9.95, 9.81, 9.85, 9.78,
        ];
        let mut op = Vec::new();
        let mut part = Vec::new();
        for o in ["A", "B", "C"] {
            for p in 1..=4 {
                for _ in 0..3 {
                    op.push(o.to_string());
                    // Parça etiketleri operatörler arasında yineleniyor.
                    part.push(p.to_string());
                }
            }
        }
        let r = gage_nested(&y, &part, &op, GageOptions::default()).unwrap();
        assert_eq!((r.operators, r.parts, r.replicates), (3, 4, 3));
        close(r.full_table[0].ss, 3.3378722222222215, 1e-10);
        close(r.full_table[1].ss, 1.0211583333333354, 1e-10);
        close(r.full_table[2].ss, 0.029666666666666563, 1e-9);
        close(r.full_table[0].f.unwrap(), 14.709202784419634, 1e-9);
        close(r.full_table[0].p_value.unwrap(), 0.00145768698553258, 1e-6);
        close(r.full_table[1].f.unwrap(), 91.789513108614, 1e-9);
        close(
            r.full_table[1].p_value.unwrap(),
            2.1772932454897224e-16,
            1e-4,
        );
        let var = |c: Component| {
            r.components
                .iter()
                .find(|x| x.component == c)
                .unwrap()
                .variance
        };
        close(var(Component::Repeatability), 0.0012361111111111069, 1e-9);
        close(var(Component::Reproducibility), 0.12962283950617293, 1e-9);
        close(var(Component::PartToPart), 0.037408641975308715, 1e-9);
        let grr = r
            .components
            .iter()
            .find(|x| x.component == Component::TotalGageRr)
            .unwrap();
        close(grr.study_var_percent, 88.1863719903769, 1e-10);
        assert!(
            r.components
                .iter()
                .all(|c| c.component != Component::Operator)
        );
        assert_eq!(r.distinct_categories, 1);
    }
}
