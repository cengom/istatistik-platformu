//! Varyans analizi: tek yönlü ANOVA ve çaprazlı Gage R&R (ANOVA yöntemi).
//!
//! Kareler toplamları ortalamalardan sapmalarla (iki geçişli) hesaplanır;
//! `Σy² − n·ȳ²` biçimi kullanılmaz.

use serde::{Deserialize, Serialize};

use crate::descriptive;
use crate::distributions::{fisher_f, studentized_range, students_t};
use crate::error::{StatError, StatResult};
use crate::numeric::{NeumaierSum, sum};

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
}

impl Default for GageOptions {
    fn default() -> Self {
        GageOptions {
            interaction_alpha: 0.05,
            study_multiplier: 6.0,
            tolerance: None,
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
    let var_repro = var_op + var_int;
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
        comp(Component::Operator, var_op),
    ];
    if !interaction_removed {
        components.push(comp(Component::PartOperator, var_int));
    }
    components.push(comp(Component::PartToPart, var_part));
    components.push(comp(Component::TotalVariation, var_total));
    let distinct_categories = if var_grr > 0.0 {
        (1.41 * (var_part / var_grr).sqrt()).floor().max(1.0) as u32
    } else {
        u32::MAX
    };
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

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) {
        assert!(((a - b) / b).abs() < rel, "{a} != {b}");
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
}
