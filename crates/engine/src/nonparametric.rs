//! Parametrik olmayan testler: Mann-Whitney (iki bağımsız örneklem),
//! Wilcoxon işaretli sıra (tek örneklem / eşleştirilmiş) ve Kruskal-Wallis
//! (k bağımsız örneklem).
//!
//! Yöntem seçimi:
//! - Mann-Whitney: eşit değer (bağ) yoksa ve örneklemlerden biri ≤ 8 ise kesin
//!   dağılım; değilse bağ düzeltmeli ve süreklilik düzeltmeli normal yaklaşım
//!   (SciPy `mannwhitneyu` varsayılanı ile aynı).
//! - Wilcoxon: sıfır farklar atılır (Wilcoxon yöntemi). n ≤ 50 ve |d|'de bağ
//!   yoksa kesin dağılım; değilse bağ düzeltmeli normal yaklaşım (süreklilik
//!   düzeltmesi yok).
//! - Kruskal-Wallis: bağ düzeltmeli H, ki-kare (k − 1) yaklaşımı.
//!
//! Konum tahmini Hodges-Lehmann: Mann-Whitney'de tüm xᵢ − yⱼ farklarının,
//! Wilcoxon'da Walsh ortalamalarının ((dᵢ + dⱼ)/2, i ≤ j) medyanı.

use serde::{Deserialize, Serialize};

use crate::distributions::{chi_squared, normal};
use crate::error::{StatError, StatResult};
use crate::hypothesis::Alternative;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NonparametricTest {
    MannWhitney,
    Wilcoxon,
    KruskalWallis,
    Sign,
    MoodMedian,
    Friedman,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PValueMethod {
    Exact,
    NormalApproximation,
    ChiSquareApproximation,
}

/// Bir grubun özeti.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RankGroup {
    pub label: String,
    pub n: usize,
    pub median: f64,
    /// Ortak sıralamadaki ortalama sıra (Wilcoxon'da `None`).
    pub mean_rank: Option<f64>,
    /// Kruskal-Wallis: (ortalama sıra − genel ortalama sıra) / SH.
    pub z: Option<f64>,
    /// İşaret ve Mood medyan testlerinde ölçüt değerin altında kalan
    /// (Mood'da altında ya da eşit) gözlem sayısı.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub below: Option<usize>,
    /// İşaret ve Mood medyan testlerinde ölçüt değerin üstündeki gözlem sayısı.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub above: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NonparametricResult {
    pub test: NonparametricTest,
    pub alternative: Alternative,
    /// Mann-Whitney: U₁ (birinci örneklem); Wilcoxon: W⁺; Kruskal-Wallis: H.
    pub statistic: f64,
    /// Normal yaklaşımda z.
    pub z: Option<f64>,
    pub df: Option<f64>,
    pub p_value: f64,
    pub method: PValueMethod,
    /// Hodges-Lehmann konum tahmini (Kruskal-Wallis'te `None`).
    pub estimate: Option<f64>,
    /// Wilcoxon'da sınanan medyan (fark); Mann-Whitney'de 0.
    pub hypothesized: f64,
    /// Wilcoxon'da atılan sıfır fark sayısı.
    pub zeros_dropped: usize,
    pub groups: Vec<RankGroup>,
    /// Mood medyan testinde tüm verinin medyanı; Friedman'da blok sayısı
    /// [`NonparametricResult::blocks`] ayrıca verilir.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grand_median: Option<f64>,
    /// Friedman testinde blok sayısı.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocks: Option<usize>,
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

/// Ortalama sıralar (bağlarda ortalama) ve bağ grubu büyüklükleri.
fn rank(values: &[f64]) -> (Vec<f64>, Vec<usize>) {
    let mut idx: Vec<usize> = (0..values.len()).collect();
    idx.sort_by(|&a, &b| values[a].total_cmp(&values[b]));
    let mut ranks = vec![0.0; values.len()];
    let mut ties = Vec::new();
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && values[idx[j + 1]] == values[idx[i]] {
            j += 1;
        }
        let r = (i + j) as f64 / 2.0 + 1.0;
        for &k in &idx[i..=j] {
            ranks[k] = r;
        }
        if j > i {
            ties.push(j - i + 1);
        }
        i = j + 1;
    }
    (ranks, ties)
}

fn tie_sum(ties: &[usize]) -> f64 {
    ties.iter().map(|&t| (t as f64).powi(3) - t as f64).sum()
}

fn check_finite(x: &[f64]) -> StatResult<()> {
    if x.iter().any(|v| !v.is_finite()) {
        return Err(StatError::InvalidArgument {
            name: "non-finite value".into(),
        });
    }
    Ok(())
}

/// Kesin dağılımdan p: `lower` = P(S ≤ s), `upper` = P(S ≥ s).
fn exact_p(lower: f64, upper: f64, alt: Alternative) -> f64 {
    match alt {
        Alternative::TwoSided => (2.0 * lower.min(upper)).min(1.0),
        Alternative::Less => lower,
        Alternative::Greater => upper,
    }
}

/// Mann-Whitney U'nun kesin dağılımı: frekanslar f[u], u = 0..=m·n
/// (f(m, n; u) = f(m − 1, n; u − n) + f(m, n − 1; u)).
fn mann_whitney_counts(m: usize, n: usize) -> Vec<f64> {
    // dp[j][u]: ilk i değer için (i, j) tablosu; i boyunca ilerletilir
    let max_u = m * n;
    let mut dp: Vec<Vec<f64>> = (0..=n)
        .map(|_| {
            let mut v = vec![0.0; max_u + 1];
            v[0] = 1.0;
            v
        })
        .collect();
    for i in 1..=m {
        let mut next: Vec<Vec<f64>> = vec![vec![0.0; max_u + 1]; n + 1];
        next[0][0] = 1.0;
        for j in 1..=n {
            for u in 0..=i * j {
                let a = if u >= j { dp[j][u - j] } else { 0.0 };
                let b = next[j - 1][u];
                next[j][u] = a + b;
            }
        }
        dp = next;
    }
    dp[n].clone()
}

/// Mann-Whitney U testi. Konum tahmini: x − y medyan farkı (Hodges-Lehmann).
pub fn mann_whitney(
    x: &[f64],
    y: &[f64],
    labels: [&str; 2],
    alternative: Alternative,
) -> StatResult<NonparametricResult> {
    check_finite(x)?;
    check_finite(y)?;
    let (n1, n2) = (x.len(), y.len());
    if n1 == 0 || n2 == 0 {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    let all: Vec<f64> = x.iter().chain(y).copied().collect();
    let (ranks, ties) = rank(&all);
    let r1: f64 = ranks[..n1].iter().sum();
    let (f1, f2) = (n1 as f64, n2 as f64);
    let u1 = r1 - f1 * (f1 + 1.0) / 2.0;
    let u2 = f1 * f2 - u1;
    let (p, z, method) = if (n1 <= 8 || n2 <= 8) && ties.is_empty() {
        let counts = mann_whitney_counts(n1, n2);
        let total: f64 = counts.iter().sum();
        let k = u1.round() as usize;
        let lower: f64 = counts[..=k].iter().sum::<f64>() / total;
        let upper: f64 = counts[k..].iter().sum::<f64>() / total;
        (
            exact_p(lower, upper, alternative),
            None,
            PValueMethod::Exact,
        )
    } else {
        let nf = f1 + f2;
        let mu = f1 * f2 / 2.0;
        let sigma = (f1 * f2 / 12.0 * ((nf + 1.0) - tie_sum(&ties) / (nf * (nf - 1.0)))).sqrt();
        if sigma <= 0.0 {
            return Err(StatError::InvalidArgument {
                name: "all values equal".into(),
            });
        }
        // SciPy ile aynı: iki yönlüde büyük U, tek yönlüde ilgili U; 0,5 süreklilik düzeltmesi.
        let u = match alternative {
            Alternative::TwoSided => u1.max(u2),
            Alternative::Greater => u1,
            Alternative::Less => u2,
        };
        let z = (u - mu - 0.5) / sigma;
        let p = match alternative {
            Alternative::TwoSided => (2.0 * normal::sf(z)).min(1.0),
            _ => normal::sf(z),
        };
        // Bildirilen z birinci örneklemin yönünde
        let z1 = (u1 - mu) / sigma;
        (p, Some(z1), PValueMethod::NormalApproximation)
    };
    let diffs: Vec<f64> = x
        .iter()
        .flat_map(|a| y.iter().map(move |b| a - b))
        .collect();
    let hl = median(&diffs);
    let mean_rank = |r: &[f64]| r.iter().sum::<f64>() / r.len() as f64;
    Ok(NonparametricResult {
        test: NonparametricTest::MannWhitney,
        alternative,
        statistic: u1,
        z,
        df: None,
        p_value: p,
        method,
        estimate: Some(hl),
        hypothesized: 0.0,
        zeros_dropped: 0,
        grand_median: None,
        blocks: None,
        groups: vec![
            RankGroup {
                label: labels[0].to_string(),
                n: n1,
                median: median(x),
                mean_rank: Some(mean_rank(&ranks[..n1])),
                z: None,
                ..Default::default()
            },
            RankGroup {
                label: labels[1].to_string(),
                n: n2,
                median: median(y),
                mean_rank: Some(mean_rank(&ranks[n1..])),
                z: None,
                ..Default::default()
            },
        ],
    })
}

/// Wilcoxon işaretli sıra testi: `d` farklar (ya da gözlemler), H₀: medyan = `m0`.
pub fn wilcoxon(
    d: &[f64],
    m0: f64,
    label: &str,
    alternative: Alternative,
) -> StatResult<NonparametricResult> {
    check_finite(d)?;
    if d.is_empty() {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    let shifted: Vec<f64> = d.iter().map(|v| v - m0).collect();
    let nz: Vec<f64> = shifted.iter().copied().filter(|v| *v != 0.0).collect();
    let zeros = shifted.len() - nz.len();
    let n = nz.len();
    if n == 0 {
        return Err(StatError::InvalidArgument {
            name: "all differences are zero".into(),
        });
    }
    let abs: Vec<f64> = nz.iter().map(|v| v.abs()).collect();
    let (ranks, ties) = rank(&abs);
    let w_plus: f64 = nz
        .iter()
        .zip(&ranks)
        .filter(|(v, _)| **v > 0.0)
        .map(|(_, r)| r)
        .sum();
    let nf = n as f64;
    let (p, z, method) = if n <= 50 && ties.is_empty() {
        // W⁺'nın kesin dağılımı: 1..n alt kümelerinin toplamları
        let max = n * (n + 1) / 2;
        let mut c = vec![0.0f64; max + 1];
        c[0] = 1.0;
        for k in 1..=n {
            for s in (k..=max).rev() {
                c[s] += c[s - k];
            }
        }
        let total: f64 = c.iter().sum();
        let w = w_plus.round() as usize;
        let lower = c[..=w].iter().sum::<f64>() / total;
        let upper = c[w..].iter().sum::<f64>() / total;
        (
            exact_p(lower, upper, alternative),
            None,
            PValueMethod::Exact,
        )
    } else {
        let mu = nf * (nf + 1.0) / 4.0;
        let var = nf * (nf + 1.0) * (2.0 * nf + 1.0) / 24.0 - tie_sum(&ties) / 48.0;
        let z = (w_plus - mu) / var.sqrt();
        let p = match alternative {
            Alternative::TwoSided => (2.0 * normal::sf(z.abs())).min(1.0),
            Alternative::Greater => normal::sf(z),
            Alternative::Less => normal::cdf(z),
        };
        (p, Some(z), PValueMethod::NormalApproximation)
    };
    let mut walsh = Vec::with_capacity(d.len() * (d.len() + 1) / 2);
    for i in 0..d.len() {
        for j in i..d.len() {
            walsh.push((d[i] + d[j]) / 2.0);
        }
    }
    Ok(NonparametricResult {
        test: NonparametricTest::Wilcoxon,
        alternative,
        statistic: w_plus,
        z,
        df: None,
        p_value: p,
        method,
        estimate: Some(median(&walsh)),
        hypothesized: m0,
        zeros_dropped: zeros,
        grand_median: None,
        blocks: None,
        groups: vec![RankGroup {
            label: label.to_string(),
            n: d.len(),
            median: median(d),
            mean_rank: None,
            z: None,
            ..Default::default()
        }],
    })
}

/// Kruskal-Wallis testi (bağ düzeltmeli H, ki-kare yaklaşımı).
pub fn kruskal_wallis(groups: &[(String, Vec<f64>)]) -> StatResult<NonparametricResult> {
    let groups: Vec<&(String, Vec<f64>)> = groups.iter().filter(|g| !g.1.is_empty()).collect();
    let k = groups.len();
    if k < 2 {
        return Err(StatError::NotEnoughData { needed: 2, got: k });
    }
    for g in &groups {
        check_finite(&g.1)?;
    }
    let all: Vec<f64> = groups.iter().flat_map(|g| g.1.iter().copied()).collect();
    let nf = all.len() as f64;
    let (ranks, ties) = rank(&all);
    let correction = 1.0 - tie_sum(&ties) / (nf.powi(3) - nf);
    if correction <= 0.0 {
        return Err(StatError::InvalidArgument {
            name: "all values equal".into(),
        });
    }
    let mut start = 0;
    let mut h = 0.0;
    let mut out = Vec::new();
    let grand = (nf + 1.0) / 2.0;
    for g in &groups {
        let m = g.1.len();
        let r = &ranks[start..start + m];
        start += m;
        let sum_r: f64 = r.iter().sum();
        h += sum_r * sum_r / m as f64;
        let mean_r = sum_r / m as f64;
        // z: ortalama sıranın beklenene göre standartlaştırılmışı
        let se = ((nf + 1.0) * (nf / m as f64 - 1.0) / 12.0).sqrt();
        out.push(RankGroup {
            label: g.0.clone(),
            n: m,
            median: median(&g.1),
            mean_rank: Some(mean_r),
            z: if se > 0.0 {
                Some((mean_r - grand) / se)
            } else {
                None
            },
            ..Default::default()
        });
    }
    let h = (12.0 / (nf * (nf + 1.0)) * h - 3.0 * (nf + 1.0)) / correction;
    let df = k as f64 - 1.0;
    Ok(NonparametricResult {
        test: NonparametricTest::KruskalWallis,
        alternative: Alternative::TwoSided,
        statistic: h,
        z: None,
        df: Some(df),
        p_value: chi_squared::sf(h, df)?,
        method: PValueMethod::ChiSquareApproximation,
        estimate: None,
        hypothesized: 0.0,
        zeros_dropped: 0,
        grand_median: None,
        blocks: None,
        groups: out,
    })
}

/// İşaret testi: medyan = m0. m0'a eşit değerler atılır; p değeri
/// Binom(n, 1/2) dağılımından kesin olarak (iki yönlü: olasılığı gözlenenden
/// büyük olmayan sonuçların toplamı; p = 1/2'de simetri nedeniyle iki katı
/// küçük kuyruk). İstatistik: m0'ın üstündeki gözlem sayısı.
pub fn sign_test(
    x: &[f64],
    m0: f64,
    label: &str,
    alternative: Alternative,
) -> StatResult<NonparametricResult> {
    check_finite(x)?;
    if x.is_empty() {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    let above = x.iter().filter(|v| **v > m0).count();
    let below = x.iter().filter(|v| **v < m0).count();
    let n = above + below;
    if n == 0 {
        return Err(StatError::InvalidArgument {
            name: "all values equal the hypothesized median".into(),
        });
    }
    let p = crate::categorical::exact_binomial_p(above as u64, n as u64, 0.5, alternative);
    Ok(NonparametricResult {
        test: NonparametricTest::Sign,
        alternative,
        statistic: above as f64,
        z: None,
        df: None,
        p_value: p,
        method: PValueMethod::Exact,
        estimate: Some(median(x)),
        hypothesized: m0,
        zeros_dropped: x.len() - n,
        grand_median: None,
        blocks: None,
        groups: vec![RankGroup {
            label: label.to_string(),
            n: x.len(),
            median: median(x),
            below: Some(below),
            above: Some(above),
            ..Default::default()
        }],
    })
}

/// Mood medyan testi: her grupta ortak medyanın üstündeki ve altında ya da
/// ona eşit gözlemler sayılır; 2 × k tablosunda Pearson ki-kare (süreklilik
/// düzeltmesi yok), serbestlik derecesi k − 1.
pub fn mood_median(groups: &[(String, Vec<f64>)]) -> StatResult<NonparametricResult> {
    let groups: Vec<&(String, Vec<f64>)> = groups.iter().filter(|g| !g.1.is_empty()).collect();
    let k = groups.len();
    if k < 2 {
        return Err(StatError::NotEnoughData { needed: 2, got: k });
    }
    for g in &groups {
        check_finite(&g.1)?;
    }
    let all: Vec<f64> = groups.iter().flat_map(|g| g.1.iter().copied()).collect();
    let grand = median(&all);
    let counts: Vec<(usize, usize)> = groups
        .iter()
        .map(|g| {
            let above = g.1.iter().filter(|v| **v > grand).count();
            (g.1.len() - above, above)
        })
        .collect();
    let total_above: usize = counts.iter().map(|c| c.1).sum();
    let nf = all.len() as f64;
    let total_below = all.len() - total_above;
    if total_above == 0 || total_below == 0 {
        return Err(StatError::InvalidArgument {
            name: "no observations above the grand median".into(),
        });
    }
    let mut chi = 0.0;
    for (g, (lo, hi)) in groups.iter().zip(&counts) {
        let m = g.1.len() as f64;
        for (obs, tot) in [(*lo, total_below), (*hi, total_above)] {
            let e = m * tot as f64 / nf;
            chi += (obs as f64 - e).powi(2) / e;
        }
    }
    let df = k as f64 - 1.0;
    Ok(NonparametricResult {
        test: NonparametricTest::MoodMedian,
        alternative: Alternative::TwoSided,
        statistic: chi,
        z: None,
        df: Some(df),
        p_value: chi_squared::sf(chi, df)?,
        method: PValueMethod::ChiSquareApproximation,
        estimate: None,
        hypothesized: 0.0,
        zeros_dropped: 0,
        grand_median: Some(grand),
        blocks: None,
        groups: groups
            .iter()
            .zip(&counts)
            .map(|(g, (lo, hi))| RankGroup {
                label: g.0.clone(),
                n: g.1.len(),
                median: median(&g.1),
                below: Some(*lo),
                above: Some(*hi),
                ..Default::default()
            })
            .collect(),
    })
}

/// Friedman testi: `table[b][j]`, b. bloktaki j. işlemin yanıtı (her
/// hücrede bir gözlem). Değerler blok içinde sıralanır (bağlarda ortalama
/// sıra); S = 12/(b k (k+1)) ΣRⱼ² − 3b(k+1), bağ düzeltmesiyle
/// S / (1 − Σ(t³ − t) / (b k (k² − 1))); ki-kare (k − 1) yaklaşımı.
pub fn friedman(labels: &[String], table: &[Vec<f64>]) -> StatResult<NonparametricResult> {
    let k = labels.len();
    let b = table.len();
    if k < 2 {
        return Err(StatError::NotEnoughData { needed: 2, got: k });
    }
    if b < 2 {
        return Err(StatError::NotEnoughData { needed: 2, got: b });
    }
    let mut sums = vec![0.0; k];
    let mut ties = 0.0;
    for row in table {
        if row.len() != k {
            return Err(StatError::InvalidArgument {
                name: "each block needs one value per treatment".into(),
            });
        }
        check_finite(row)?;
        let (r, t) = rank(row);
        for (s, v) in sums.iter_mut().zip(&r) {
            *s += v;
        }
        ties += tie_sum(&t);
    }
    let (bf, kf) = (b as f64, k as f64);
    let s = 12.0 / (bf * kf * (kf + 1.0)) * sums.iter().map(|r| r * r).sum::<f64>()
        - 3.0 * bf * (kf + 1.0);
    let c = 1.0 - ties / (bf * kf * (kf * kf - 1.0));
    if c <= 0.0 {
        return Err(StatError::InvalidArgument {
            name: "all values equal within every block".into(),
        });
    }
    let stat = s / c;
    let df = kf - 1.0;
    Ok(NonparametricResult {
        test: NonparametricTest::Friedman,
        alternative: Alternative::TwoSided,
        statistic: stat,
        z: None,
        df: Some(df),
        p_value: chi_squared::sf(stat, df)?,
        method: PValueMethod::ChiSquareApproximation,
        estimate: None,
        hypothesized: 0.0,
        zeros_dropped: 0,
        grand_median: None,
        blocks: Some(b),
        groups: labels
            .iter()
            .enumerate()
            .map(|(j, l)| {
                let col: Vec<f64> = table.iter().map(|r| r[j]).collect();
                RankGroup {
                    label: l.clone(),
                    n: b,
                    median: median(&col),
                    mean_rank: Some(sums[j] / bf),
                    ..Default::default()
                }
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) {
        assert!(((a - b) / b).abs() < rel, "{a} != {b}");
    }

    const X: [f64; 7] = [12.1, 14.3, 11.8, 15.2, 13.9, 12.7, 16.1];
    const Y: [f64; 6] = [10.2, 11.9, 12.4, 10.8, 11.1, 13.0];

    /// Referans: SciPy 1.18 `mannwhitneyu` (varsayılan yöntem seçimi);
    /// Hodges-Lehmann NumPy `median(subtract.outer(x, y))`.
    #[test]
    fn mann_whitney_exact_and_asymptotic() {
        let r = mann_whitney(&X, &Y, ["x", "y"], Alternative::TwoSided).unwrap();
        assert_eq!(r.method, PValueMethod::Exact);
        assert_eq!(r.statistic, 36.0);
        close(r.p_value, 0.03496503496503496, 1e-12);
        close(r.estimate.unwrap(), 1.9500000000000002, 1e-12);
        let r = mann_whitney(&X, &Y, ["x", "y"], Alternative::Less).unwrap();
        close(r.p_value, 0.9889277389277389, 1e-12);
        let r = mann_whitney(&X, &Y, ["x", "y"], Alternative::Greater).unwrap();
        close(r.p_value, 0.01748251748251748, 1e-12);

        let xa = [
            3.0, 5.0, 5.0, 7.0, 8.0, 8.0, 8.0, 9.0, 10.0, 12.0, 13.0, 14.0,
        ];
        let ya = [
            2.0, 3.0, 4.0, 4.0, 5.0, 6.0, 7.0, 7.0, 8.0, 9.0, 9.0, 11.0, 11.0,
        ];
        let r = mann_whitney(&xa, &ya, ["x", "y"], Alternative::TwoSided).unwrap();
        assert_eq!(r.method, PValueMethod::NormalApproximation);
        assert_eq!(r.statistic, 103.0);
        close(r.p_value, 0.18054536541919364, 1e-10);
        let r = mann_whitney(&xa, &ya, ["x", "y"], Alternative::Greater).unwrap();
        close(r.p_value, 0.09027268270959682, 1e-10);
    }

    /// Referans: SciPy 1.18 `wilcoxon` (kesin: n ≤ 50, bağ yok; bağlı veride
    /// `method="asymptotic"`). SciPy iki yönlüde min(W⁺, W⁻) bildirir; biz W⁺.
    #[test]
    fn wilcoxon_exact_and_asymptotic() {
        let d = [1.8, -0.4, 2.5, 0.9, 3.1, -1.2, 1.4, 2.2, 0.6, 1.1];
        let r = wilcoxon(&d, 0.0, "d", Alternative::TwoSided).unwrap();
        assert_eq!(r.method, PValueMethod::Exact);
        assert_eq!(r.statistic, 49.0);
        close(r.p_value, 0.02734375, 1e-12);
        close(r.estimate.unwrap(), 1.25, 1e-12);
        let r = wilcoxon(&d, 0.0, "d", Alternative::Greater).unwrap();
        close(r.p_value, 0.013671875, 1e-12);

        let dt = [1.0, 2.0, 2.0, 3.0, -1.0, 4.0, 4.0, -2.0, 5.0, 0.0, 3.0, 6.0];
        let r = wilcoxon(&dt, 0.0, "d", Alternative::TwoSided).unwrap();
        assert_eq!(r.method, PValueMethod::NormalApproximation);
        assert_eq!((r.statistic, r.zeros_dropped), (60.5, 1));
        close(r.p_value, 0.014145444224306167, 1e-10);
        let r = wilcoxon(&dt, 0.0, "d", Alternative::Greater).unwrap();
        close(r.p_value, 0.007072722112153084, 1e-10);
        // Medyan kaydırma: d − 1 ile aynı test
        let a = wilcoxon(&d, 1.0, "d", Alternative::TwoSided).unwrap();
        let shifted: Vec<f64> = d.iter().map(|v| v - 1.0).collect();
        let b = wilcoxon(&shifted, 0.0, "d", Alternative::TwoSided).unwrap();
        assert_eq!(a.p_value, b.p_value);
    }

    /// Referans: SciPy 1.18 `kruskal`.
    #[test]
    fn kruskal_wallis_matches_scipy() {
        let g = vec![
            ("A".to_string(), vec![6.1, 5.8, 7.2, 6.6, 5.9]),
            ("B".to_string(), vec![7.9, 8.1, 7.2, 8.8, 7.5, 8.0]),
            ("C".to_string(), vec![6.5, 6.9, 7.2, 6.1, 7.0]),
        ];
        let r = kruskal_wallis(&g).unwrap();
        close(r.statistic, 10.505185185185194, 1e-12);
        close(r.p_value, 0.005233931342312136, 1e-10);
        assert_eq!(r.df, Some(2.0));
        let total: f64 = r
            .groups
            .iter()
            .map(|g| g.mean_rank.unwrap() * g.n as f64)
            .sum();
        assert_eq!(total, 16.0 * 17.0 / 2.0);
    }

    /// Referans: SciPy 1.18 `binomtest(9, 10, 0.5)`; 12,0'a eşit gözlem atılır.
    #[test]
    fn sign_test_matches_binomial() {
        let x = [
            12.1, 14.3, 11.8, 15.2, 13.9, 12.7, 16.1, 13.0, 12.9, 14.8, 12.0,
        ];
        let r = sign_test(&x, 12.0, "x", Alternative::TwoSided).unwrap();
        assert_eq!(r.statistic, 9.0);
        assert_eq!(r.zeros_dropped, 1);
        assert_eq!(r.groups[0].below, Some(1));
        close(r.p_value, 0.021484375, 1e-12);
        close(r.estimate.unwrap(), 13.0, 1e-12);
        let r = sign_test(&x, 12.0, "x", Alternative::Less).unwrap();
        close(r.p_value, 0.9990234375, 1e-12);
        let r = sign_test(&x, 12.0, "x", Alternative::Greater).unwrap();
        close(r.p_value, 0.0107421875, 1e-12);
    }

    /// Referans: SciPy 1.18 `median_test(g1, g2, g3, ties="below",
    /// correction=False)`: ortak medyan 12,25, tablo [[2,5,2],[4,2,3]].
    #[test]
    fn mood_median_matches_scipy() {
        let g = vec![
            ("a".to_string(), vec![10.2, 11.9, 12.4, 10.8, 11.1, 13.0]),
            (
                "b".to_string(),
                vec![12.1, 14.3, 11.8, 15.2, 13.9, 12.7, 16.1],
            ),
            ("c".to_string(), vec![11.5, 12.0, 13.3, 12.4, 11.0]),
        ];
        let r = mood_median(&g).unwrap();
        assert_eq!(r.grand_median, Some(12.25));
        let above: Vec<usize> = r.groups.iter().map(|g| g.above.unwrap()).collect();
        let below: Vec<usize> = r.groups.iter().map(|g| g.below.unwrap()).collect();
        assert_eq!(above, vec![2, 5, 2]);
        assert_eq!(below, vec![4, 2, 3]);
        close(r.statistic, 2.1523809523809527, 1e-12);
        close(r.p_value, 0.34089169020281773, 1e-10);
        assert_eq!(r.df, Some(2.0));
    }

    /// Referans: SciPy 1.18 `friedmanchisquare` (bağ düzeltmeli), 7 blok ×
    /// 3 işlem; ortalama sıralar `rankdata` ile.
    #[test]
    fn friedman_matches_scipy() {
        let t = vec![
            vec![7.0, 9.0, 8.0],
            vec![6.0, 5.0, 7.0],
            vec![9.0, 7.0, 6.0],
            vec![8.0, 5.0, 6.0],
            vec![7.0, 7.0, 9.0],
            vec![6.0, 8.0, 8.0],
            vec![5.0, 6.0, 9.0],
        ];
        let labels = vec!["A".to_string(), "B".to_string(), "C".to_string()];
        let r = friedman(&labels, &t).unwrap();
        close(r.statistic, 1.4615384615384506, 1e-12);
        close(r.p_value, 0.48153843340713176, 1e-10);
        assert_eq!(r.blocks, Some(7));
        close(r.groups[0].mean_rank.unwrap(), 12.5 / 7.0, 1e-12);
        close(r.groups[2].mean_rank.unwrap(), 16.5 / 7.0, 1e-12);
    }
}
