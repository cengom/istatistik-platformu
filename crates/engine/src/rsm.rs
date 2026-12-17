//! Yanıt yüzeyi yöntemi (RSM): merkez bileşik ve Box-Behnken tasarımları,
//! tam ikinci derece modelin analizi, durağan nokta ve kontur ızgaraları.
//!
//! Tanımlar (`docs/SAYISAL-DOGRULAMA.md` "Tanımlar"):
//! - Kodlama: faktörün beş farklı düzeyi varsa (merkez bileşik tasarım)
//!   ikinci ve dördüncü düzey −1/+1 kabul edilir (küp noktaları); aksi hâlde
//!   en küçük ve en büyük değer −1/+1'dir. t ve F testleri kodlamadan
//!   bağımsızdır; yalnızca kodlu katsayıların ölçeği değişir.
//! - Model: sabit, doğrusal, kare ve iki faktörlü etkileşim terimleri,
//!   Householder QR ile en küçük kareler.
//! - ANOVA grup kareler toplamları düzeltilmiş (tür III): grubun modelden
//!   çıkarılmasıyla artan hata kareler toplamı.
//! - Uyum eksikliği: aynı faktör ayarlarındaki tekrarlardan saf hata.
//! - Tahmin R² = 1 − PRESS / SST; PRESS = Σ (eᵢ / (1 − hᵢᵢ))².
//! - Durağan nokta x_s = −½ B⁻¹ b (kodlu); türü B'nin özdeğerlerinin
//!   işaretlerinden (hepsi negatif: en büyük, hepsi pozitif: en küçük,
//!   karışık: eyer).

use serde::{Deserialize, Serialize};

use crate::distributions::{fisher_f, students_t};
use crate::doe::{DesignTable, FactorDefinition, SplitMix64};
use crate::error::{StatError, StatResult};
use crate::numeric::sum;
use crate::regression::Qr;

pub const MIN_FACTORS: usize = 2;
pub const MAX_FACTORS: usize = 5;

fn invalid(name: &str) -> StatError {
    StatError::InvalidArgument { name: name.into() }
}

// ------------------------------------------------------------ tasarım

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CcdAlpha {
    /// α = F^(1/4), F küp noktası sayısı.
    Rotatable,
    /// α = 1: eksen noktaları küpün yüzlerinde (üç düzey).
    FaceCentered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RsmDesignType {
    CentralComposite { alpha: CcdAlpha },
    BoxBehnken,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RsmDesignSpec {
    /// `low`/`high` küp (−1/+1) düzeyleridir.
    pub factors: Vec<FactorDefinition>,
    pub design: RsmDesignType,
    /// Verilmezse faktör sayısına göre yaygın değer.
    #[serde(default)]
    pub center_points: Option<usize>,
    #[serde(default = "yes")]
    pub randomize: bool,
    #[serde(default)]
    pub seed: u64,
}

fn yes() -> bool {
    true
}

/// Varsayılan merkez noktası sayısı.
pub fn default_center_points(design: RsmDesignType, k: usize) -> usize {
    match design {
        RsmDesignType::CentralComposite { .. } => match k {
            2 => 5,
            3 => 6,
            4 => 7,
            _ => 10,
        },
        RsmDesignType::BoxBehnken => match k {
            3 | 4 => 3,
            _ => 6,
        },
    }
}

/// Merkez bileşik ya da Box-Behnken tasarımı. Nokta türü: 1 küp (ya da
/// Box-Behnken kenar ortası), 2 eksen, 0 merkez.
pub fn rsm_design(spec: &RsmDesignSpec) -> StatResult<DesignTable> {
    let k = spec.factors.len();
    let min_k = match spec.design {
        RsmDesignType::BoxBehnken => 3,
        _ => MIN_FACTORS,
    };
    if !(min_k..=MAX_FACTORS).contains(&k) {
        return Err(invalid(&format!(
            "factor count {k} ({min_k}..={MAX_FACTORS})"
        )));
    }
    for f in &spec.factors {
        if !(f.low.is_finite() && f.high.is_finite() && f.low < f.high) {
            return Err(invalid(&format!("levels of {}", f.name)));
        }
    }
    let centers = spec
        .center_points
        .unwrap_or_else(|| default_center_points(spec.design, k));
    if centers > 100 {
        return Err(invalid("center points"));
    }
    // Kodlu satırlar ve nokta türü.
    let mut rows: Vec<(u8, Vec<f64>)> = Vec::new();
    match spec.design {
        RsmDesignType::CentralComposite { alpha } => {
            let corners = 1usize << k;
            for i in 0..corners {
                rows.push((
                    1,
                    (0..k)
                        .map(|j| if (i >> j) & 1 == 1 { 1.0 } else { -1.0 })
                        .collect(),
                ));
            }
            let a = match alpha {
                CcdAlpha::Rotatable => (corners as f64).powf(0.25),
                CcdAlpha::FaceCentered => 1.0,
            };
            for j in 0..k {
                for s in [-a, a] {
                    let mut v = vec![0.0; k];
                    v[j] = s;
                    rows.push((2, v));
                }
            }
        }
        RsmDesignType::BoxBehnken => {
            for i in 0..k {
                for j in i + 1..k {
                    for (si, sj) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                        let mut v = vec![0.0; k];
                        v[i] = si;
                        v[j] = sj;
                        rows.push((1, v));
                    }
                }
            }
        }
    }
    for _ in 0..centers {
        rows.push((0, vec![0.0; k]));
    }
    let n = rows.len();
    let mut order: Vec<usize> = (0..n).collect();
    if spec.randomize {
        let mut rng = SplitMix64(spec.seed);
        for i in (1..n).rev() {
            let j = rng.below(i + 1);
            order.swap(i, j);
        }
    }
    let mut values = vec![Vec::with_capacity(n); k];
    let mut point_type = Vec::with_capacity(n);
    for &i in &order {
        point_type.push(rows[i].0);
        for (j, z) in rows[i].1.iter().enumerate() {
            let f = &spec.factors[j];
            let mid = (f.low + f.high) / 2.0;
            let half = (f.high - f.low) / 2.0;
            values[j].push(mid + z * half);
        }
    }
    Ok(DesignTable {
        factor_names: spec.factors.iter().map(|f| f.name.clone()).collect(),
        std_order: order.iter().map(|i| i + 1).collect(),
        run_order: (1..=n).collect(),
        point_type,
        values,
        generators: Vec::new(),
        defining_relation: Vec::new(),
        resolution: None,
    })
}

// ------------------------------------------------------------ analiz

/// Model terimi: `[]` sabit, `[i]` doğrusal, `[i, i]` kare, `[i, j]` etkileşim.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RsmCoefficient {
    pub term: Vec<usize>,
    pub coded: f64,
    pub se: f64,
    pub t: f64,
    pub p_value: f64,
    /// Kodsuz (gerçek birimlerde) katsayı.
    pub uncoded: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RsmSource {
    Model,
    Linear,
    Square,
    Interaction,
    Error,
    LackOfFit,
    PureError,
    Total,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RsmAnovaRow {
    pub source: RsmSource,
    pub df: usize,
    pub ss: f64,
    pub ms: f64,
    pub f: Option<f64>,
    pub p_value: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StationaryKind {
    Maximum,
    Minimum,
    Saddle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StationaryPoint {
    pub coded: Vec<f64>,
    pub uncoded: Vec<f64>,
    pub predicted: f64,
    pub eigenvalues: Vec<f64>,
    pub kind: StationaryKind,
    /// Nokta deney bölgesinin (kodlu veri aralığı) içinde mi.
    pub inside: bool,
}

/// İki faktörün ızgarası; diğer faktörler merkezde (kodlu 0).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContourGrid {
    pub i: usize,
    pub j: usize,
    /// Kodsuz eksen değerleri.
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// `z[r][c]`: y[r], x[c] noktasında tahmin.
    pub z: Vec<Vec<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RsmResult {
    pub n: usize,
    pub factor_names: Vec<String>,
    /// Kodlama: z = (x − orta) / yarı aralık.
    pub centers: Vec<f64>,
    pub half_ranges: Vec<f64>,
    pub coefficients: Vec<RsmCoefficient>,
    pub anova: Vec<RsmAnovaRow>,
    pub s: f64,
    pub r_squared: f64,
    pub adj_r_squared: f64,
    pub pred_r_squared: Option<f64>,
    pub stationary: Option<StationaryPoint>,
    pub contours: Vec<ContourGrid>,
}

fn terms(k: usize) -> Vec<Vec<usize>> {
    let mut t = vec![vec![]];
    t.extend((0..k).map(|i| vec![i]));
    t.extend((0..k).map(|i| vec![i, i]));
    for i in 0..k {
        for j in i + 1..k {
            t.push(vec![i, j]);
        }
    }
    t
}

fn term_value(term: &[usize], z: &[f64]) -> f64 {
    term.iter().map(|&i| z[i]).product()
}

fn group_of(term: &[usize]) -> Option<RsmSource> {
    match term {
        [] => None,
        [_] => Some(RsmSource::Linear),
        [a, b] if a == b => Some(RsmSource::Square),
        _ => Some(RsmSource::Interaction),
    }
}

fn sse_of(cols: &[Vec<f64>], y: &[f64]) -> StatResult<f64> {
    let qr = Qr::new(cols)?;
    let b = qr.solve(y);
    Ok(sum((0..y.len()).map(|r| {
        let fit = sum(cols.iter().zip(&b).map(|(c, bi)| c[r] * bi));
        (y[r] - fit) * (y[r] - fit)
    })))
}

/// Faktör düzeylerinden kodlama (orta, yarı aralık).
fn coding(x: &[f64]) -> StatResult<(f64, f64)> {
    let mut levels = x.to_vec();
    levels.sort_by(f64::total_cmp);
    levels.dedup();
    let (lo, hi) = if levels.len() == 5 {
        (levels[1], levels[3])
    } else {
        (levels[0], levels[levels.len() - 1])
    };
    if hi <= lo {
        return Err(invalid("factor has a single level"));
    }
    Ok(((lo + hi) / 2.0, (hi - lo) / 2.0))
}

/// Simetrik küçük matrisin özdeğerleri (Jacobi dönüşleri).
fn symmetric_eigenvalues(mut a: Vec<Vec<f64>>) -> Vec<f64> {
    let n = a.len();
    for _ in 0..100 {
        let off: f64 = (0..n)
            .flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j)))
            .map(|(i, j)| a[i][j] * a[i][j])
            .sum();
        if off < 1e-30 {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q].abs() < 1e-300 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for row in a.iter_mut() {
                    let (arp, arq) = (row[p], row[q]);
                    row[p] = c * arp - s * arq;
                    row[q] = s * arp + c * arq;
                }
                let (rp, rq) = (a[p].clone(), a[q].clone());
                for (col, (apr, aqr)) in rp.iter().zip(&rq).enumerate() {
                    a[p][col] = c * apr - s * aqr;
                    a[q][col] = s * apr + c * aqr;
                }
            }
        }
    }
    let mut ev: Vec<f64> = (0..n).map(|i| a[i][i]).collect();
    ev.sort_by(f64::total_cmp);
    ev
}

/// Kısmi pivotlu Gauss eliminasyonu; tekil ise `None`.
fn solve_small(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    let scale = a
        .iter()
        .flatten()
        .fold(0.0_f64, |m, v| m.max(v.abs()))
        .max(1e-300);
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() <= 1e-12 * scale {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            let pivot = a[c].clone();
            for (x, pv) in a[r].iter_mut().zip(&pivot).skip(c) {
                *x -= f * pv;
            }
            b[r] -= f * b[c];
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let s: f64 = (r + 1..n).map(|k| a[r][k] * x[k]).sum();
        x[r] = (b[r] - s) / a[r][r];
    }
    Some(x)
}

/// Tam ikinci derece yanıt yüzeyi analizi. `factors`: (ad, değerler).
pub fn analyze_rsm(y: &[f64], factors: &[(String, Vec<f64>)]) -> StatResult<RsmResult> {
    let k = factors.len();
    if !(MIN_FACTORS..=MAX_FACTORS).contains(&k) {
        return Err(invalid("factor count"));
    }
    let n = y.len();
    for (_, x) in factors {
        if x.len() != n {
            return Err(StatError::LengthMismatch {
                expected: n,
                got: x.len(),
            });
        }
    }
    let terms = terms(k);
    let p = terms.len();
    if n <= p {
        return Err(StatError::NotEnoughData {
            needed: p + 1,
            got: n,
        });
    }
    let (centers, half_ranges): (Vec<f64>, Vec<f64>) = factors
        .iter()
        .map(|(_, x)| coding(x))
        .collect::<StatResult<Vec<_>>>()?
        .into_iter()
        .unzip();
    let z: Vec<Vec<f64>> = (0..n)
        .map(|r| {
            (0..k)
                .map(|j| (factors[j].1[r] - centers[j]) / half_ranges[j])
                .collect()
        })
        .collect();
    let cols: Vec<Vec<f64>> = terms
        .iter()
        .map(|t| z.iter().map(|zr| term_value(t, zr)).collect())
        .collect();
    let qr = Qr::new(&cols)?;
    let beta = qr.solve(y);
    let fitted: Vec<f64> = (0..n)
        .map(|r| sum(cols.iter().zip(&beta).map(|(c, b)| c[r] * b)))
        .collect();
    let resid: Vec<f64> = y.iter().zip(&fitted).map(|(a, b)| a - b).collect();
    let sse = sum(resid.iter().map(|e| e * e));
    let ym = sum(y.iter().copied()) / n as f64;
    let sst = sum(y.iter().map(|v| (v - ym) * (v - ym)));
    let df_e = n - p;
    let mse = sse / df_e as f64;
    let s = mse.sqrt();
    let diag = qr.xtx_inv_diag();
    let coefficients_coded: Vec<(f64, f64, f64, f64)> = beta
        .iter()
        .zip(&diag)
        .map(|(b, d)| -> StatResult<_> {
            let se = (mse * d).sqrt();
            let t = b / se;
            let pv = (2.0 * students_t::sf(t.abs(), df_e as f64)?).min(1.0);
            Ok((*b, se, t, pv))
        })
        .collect::<StatResult<_>>()?;

    // Kodsuz katsayılar: zⱼ = aⱼxⱼ + cⱼ açılımı.
    let a: Vec<f64> = half_ranges.iter().map(|h| 1.0 / h).collect();
    let c: Vec<f64> = centers
        .iter()
        .zip(&half_ranges)
        .map(|(m, h)| -m / h)
        .collect();
    let index = |t: &[usize]| {
        let mut key = t.to_vec();
        key.sort_unstable();
        terms.iter().position(|u| *u == key).expect("term")
    };
    let mut uncoded = vec![0.0; p];
    for (ti, t) in terms.iter().enumerate() {
        let b = beta[ti];
        match t.as_slice() {
            [] => uncoded[0] += b,
            [i] => {
                uncoded[index(&[*i])] += b * a[*i];
                uncoded[0] += b * c[*i];
            }
            [i, j] => {
                let (i, j) = (*i, *j);
                uncoded[index(&[i, j])] += b * a[i] * a[j];
                uncoded[index(&[i])] += b * a[i] * c[j];
                uncoded[index(&[j])] += b * c[i] * a[j];
                uncoded[0] += b * c[i] * c[j];
            }
            _ => unreachable!(),
        }
    }
    let coefficients = terms
        .iter()
        .zip(&coefficients_coded)
        .zip(&uncoded)
        .map(|((t, (b, se, tv, pv)), u)| RsmCoefficient {
            term: t.clone(),
            coded: *b,
            se: *se,
            t: *tv,
            p_value: *pv,
            uncoded: *u,
        })
        .collect();

    // ANOVA: grup başına düzeltilmiş kareler toplamı.
    let ftest =
        |ss: f64, df: usize, den: f64, den_df: usize| -> StatResult<(Option<f64>, Option<f64>)> {
            if df == 0 || den_df == 0 || den <= 0.0 {
                return Ok((None, None));
            }
            let f = (ss / df as f64) / den;
            Ok((Some(f), Some(fisher_f::sf(f, df as f64, den_df as f64)?)))
        };
    let mut anova = Vec::new();
    let ssr = sst - sse;
    let (f, pv) = ftest(ssr, p - 1, mse, df_e)?;
    anova.push(RsmAnovaRow {
        source: RsmSource::Model,
        df: p - 1,
        ss: ssr,
        ms: ssr / (p - 1) as f64,
        f,
        p_value: pv,
    });
    for g in [RsmSource::Linear, RsmSource::Square, RsmSource::Interaction] {
        let keep: Vec<Vec<f64>> = terms
            .iter()
            .zip(&cols)
            .filter(|(t, _)| group_of(t) != Some(g))
            .map(|(_, c)| c.clone())
            .collect();
        let df = p - keep.len();
        if df == 0 {
            continue;
        }
        let ss = (sse_of(&keep, y)? - sse).max(0.0);
        let (f, pv) = ftest(ss, df, mse, df_e)?;
        anova.push(RsmAnovaRow {
            source: g,
            df,
            ss,
            ms: ss / df as f64,
            f,
            p_value: pv,
        });
    }
    anova.push(RsmAnovaRow {
        source: RsmSource::Error,
        df: df_e,
        ss: sse,
        ms: mse,
        f: None,
        p_value: None,
    });
    // Saf hata: aynı ayarlardaki gözlemler.
    let mut groups: Vec<(Vec<f64>, Vec<f64>)> = Vec::new();
    for (r, yr) in y.iter().enumerate() {
        let key: Vec<f64> = factors.iter().map(|f| f.1[r]).collect();
        match groups.iter_mut().find(|g| g.0 == key) {
            Some(g) => g.1.push(*yr),
            None => groups.push((key, vec![*yr])),
        }
    }
    let df_pe: usize = groups.iter().map(|g| g.1.len() - 1).sum();
    let ss_pe = sum(groups.iter().map(|g| {
        let m = sum(g.1.iter().copied()) / g.1.len() as f64;
        sum(g.1.iter().map(|v| (v - m) * (v - m)))
    }));
    if df_pe > 0 && df_e > df_pe {
        let df_lof = df_e - df_pe;
        let ss_lof = (sse - ss_pe).max(0.0);
        let ms_pe = ss_pe / df_pe as f64;
        let (f, pv) = ftest(ss_lof, df_lof, ms_pe, df_pe)?;
        anova.push(RsmAnovaRow {
            source: RsmSource::LackOfFit,
            df: df_lof,
            ss: ss_lof,
            ms: ss_lof / df_lof as f64,
            f,
            p_value: pv,
        });
        anova.push(RsmAnovaRow {
            source: RsmSource::PureError,
            df: df_pe,
            ss: ss_pe,
            ms: ms_pe,
            f: None,
            p_value: None,
        });
    }
    anova.push(RsmAnovaRow {
        source: RsmSource::Total,
        df: n - 1,
        ss: sst,
        ms: sst / (n - 1) as f64,
        f: None,
        p_value: None,
    });

    // PRESS: kaldıraç hᵢᵢ = ‖R⁻ᵀ xᵢ‖².
    let mut press = 0.0;
    let mut press_ok = true;
    for (r, e) in resid.iter().enumerate() {
        let row: Vec<f64> = cols.iter().map(|c| c[r]).collect();
        let v = qr.forward_substitute_rt(&row);
        let h = sum(v.iter().map(|t| t * t));
        if h >= 1.0 - 1e-10 {
            press_ok = false;
            break;
        }
        press += (e / (1.0 - h)).powi(2);
    }

    // Durağan nokta (kodlu): b + 2Bx = 0.
    let lin: Vec<f64> = (0..k).map(|i| beta[index(&[i])]).collect();
    let bmat: Vec<Vec<f64>> = (0..k)
        .map(|i| {
            (0..k)
                .map(|j| {
                    if i == j {
                        beta[index(&[i, i])]
                    } else {
                        beta[index(&[i, j])] / 2.0
                    }
                })
                .collect()
        })
        .collect();
    let predict = |zr: &[f64]| sum(terms.iter().zip(&beta).map(|(t, b)| b * term_value(t, zr)));
    let zmin: Vec<f64> = (0..k)
        .map(|j| z.iter().map(|r| r[j]).fold(f64::INFINITY, f64::min))
        .collect();
    let zmax: Vec<f64> = (0..k)
        .map(|j| z.iter().map(|r| r[j]).fold(f64::NEG_INFINITY, f64::max))
        .collect();
    let stationary = solve_small(
        bmat.iter()
            .map(|r| r.iter().map(|v| 2.0 * v).collect())
            .collect(),
        lin.iter().map(|v| -v).collect(),
    )
    .map(|xs| {
        let eigenvalues = symmetric_eigenvalues(bmat.clone());
        let kind = if eigenvalues.iter().all(|e| *e < 0.0) {
            StationaryKind::Maximum
        } else if eigenvalues.iter().all(|e| *e > 0.0) {
            StationaryKind::Minimum
        } else {
            StationaryKind::Saddle
        };
        StationaryPoint {
            uncoded: (0..k)
                .map(|j| centers[j] + xs[j] * half_ranges[j])
                .collect(),
            predicted: predict(&xs),
            inside: (0..k).all(|j| xs[j] >= zmin[j] - 1e-9 && xs[j] <= zmax[j] + 1e-9),
            coded: xs,
            eigenvalues,
            kind,
        }
    });

    // Kontur ızgaraları: her faktör çifti, veri aralığında 31 × 31.
    const G: usize = 31;
    let mut contours = Vec::new();
    for i in 0..k {
        for j in i + 1..k {
            let axis = |f: usize| -> Vec<f64> {
                (0..G)
                    .map(|s| zmin[f] + (zmax[f] - zmin[f]) * s as f64 / (G - 1) as f64)
                    .collect()
            };
            let (zi, zj) = (axis(i), axis(j));
            let grid = zj
                .iter()
                .map(|vj| {
                    zi.iter()
                        .map(|vi| {
                            let mut pt = vec![0.0; k];
                            pt[i] = *vi;
                            pt[j] = *vj;
                            predict(&pt)
                        })
                        .collect()
                })
                .collect();
            contours.push(ContourGrid {
                i,
                j,
                x: zi.iter().map(|v| centers[i] + v * half_ranges[i]).collect(),
                y: zj.iter().map(|v| centers[j] + v * half_ranges[j]).collect(),
                z: grid,
            });
        }
    }

    Ok(RsmResult {
        n,
        factor_names: factors.iter().map(|f| f.0.clone()).collect(),
        centers,
        half_ranges,
        coefficients,
        anova,
        s,
        r_squared: 1.0 - sse / sst,
        adj_r_squared: 1.0 - mse / (sst / (n - 1) as f64),
        pred_r_squared: press_ok.then(|| 1.0 - press / sst),
        stationary,
        contours,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1e-300), "{a} != {b}");
    }

    /// Montgomery, *Design and Analysis of Experiments*, Örnek 11.2 (kimyasal
    /// süreç verimi, 2 faktörlü dönebilir merkez bileşik tasarım, 5 merkez
    /// noktası), kodlu birimler. Beklenen değerler statsmodels 0.15 `OLS`
    /// (params, bse, pvalues, rsquared, rsquared_adj, fvalue), hat matrisi
    /// ile PRESS, düşürülmüş modellerin `ssr` farkları ve NumPy
    /// `linalg.solve`/`eigvalsh` ile hesaplandı; katsayılar kitaptaki
    /// 79,94 + 0,995x₁ + 0,515x₂ − 1,376x₁² − 1,001x₂² + 0,250x₁x₂ ile aynı.
    fn montgomery() -> (Vec<f64>, Vec<(String, Vec<f64>)>) {
        let a = 2f64.sqrt();
        let x1 = vec![-1., 1., -1., 1., 0., 0., 0., 0., 0., a, -a, 0., 0.];
        let x2 = vec![-1., -1., 1., 1., 0., 0., 0., 0., 0., 0., 0., a, -a];
        let y = vec![
            76.5, 78.0, 77.0, 79.5, 79.9, 80.3, 80.0, 79.7, 79.8, 78.4, 75.6, 78.5, 77.0,
        ];
        (y, vec![("x1".into(), x1), ("x2".into(), x2)])
    }

    #[test]
    fn matches_statsmodels_ccd() {
        let (y, f) = montgomery();
        let r = analyze_rsm(&y, &f).unwrap();
        // Terim sırası: sabit, x1, x2, x1², x2², x1x2.
        let b = [
            79.94000000000005,
            0.994974746830567,
            0.5151650429449436,
            -1.3762499999999918,
            -1.0012499999999904,
            0.25000000000002526,
        ];
        let se = [
            0.11895879881893197,
            0.09404518799639318,
            0.09404518799639314,
            0.10085222849827605,
            0.10085222849827605,
            0.13299998034042665,
        ];
        let p = [
            4.267575780470867e-18,
            1.4737885631690366e-05,
            0.0009280913367830796,
            2.671871170312654e-06,
            2.2439182902972217e-05,
            0.10221099615267691,
        ];
        for (i, c) in r.coefficients.iter().enumerate() {
            close(c.coded, b[i], 1e-10);
            close(c.se, se[i], 1e-9);
            close(c.p_value, p[i], 1e-6);
        }
        // Veri zaten kodlu: kodsuz katsayılar aynı.
        close(r.coefficients[3].uncoded, b[3], 1e-10);
        close(r.s, 0.26599996068085335, 1e-10);
        close(r.r_squared, 0.9827683078293593, 1e-12);
        close(r.adj_r_squared, 0.9704599562789017, 1e-12);
        close(r.pred_r_squared.unwrap(), 0.91838835299624, 1e-9);
        let row = |s: RsmSource| r.anova.iter().find(|a| a.source == s).unwrap().clone();
        close(row(RsmSource::Model).f.unwrap(), 79.84564820077944, 1e-9);
        close(
            row(RsmSource::Model).p_value.unwrap(),
            5.1081091073481004e-06,
            1e-6,
        );
        close(row(RsmSource::Linear).ss, 10.042958146424532, 1e-10);
        close(row(RsmSource::Square).ss, 17.954826923076933, 1e-10);
        close(
            row(RsmSource::Square).p_value.unwrap(),
            3.1696920078234975e-06,
            1e-6,
        );
        close(
            row(RsmSource::Interaction).p_value.unwrap(),
            0.10221099615270536,
            1e-6,
        );
        close(row(RsmSource::PureError).ss, 0.2119999999999969, 1e-9);
        close(
            row(RsmSource::LackOfFit).f.unwrap(),
            1.7817097709151943,
            1e-8,
        );
        close(
            row(RsmSource::LackOfFit).p_value.unwrap(),
            0.2896954625781308,
            1e-6,
        );
        let st = r.stationary.unwrap();
        close(st.coded[0], 0.38926037543518877, 1e-10);
        close(st.coded[1], 0.30585774621910433, 1e-10);
        close(st.predicted, 80.21243573123296, 1e-12);
        close(st.eigenvalues[0], -1.414096954716498, 1e-10);
        close(st.eigenvalues[1], -0.9634030452834841, 1e-10);
        assert_eq!(st.kind, StationaryKind::Maximum);
        assert!(st.inside);
        assert_eq!(r.contours.len(), 1);
        assert_eq!(r.contours[0].z.len(), 31);
    }

    /// Gerçek birimlerde aynı veri: x₁ = 85 + 5z₁, x₂ = 175 + 5z₂. Testler
    /// kodlamadan bağımsız; kodsuz denklem kodlu denklemi gerçek birimde
    /// aynen vermeli.
    #[test]
    fn uncoded_equation_reproduces_predictions() {
        let (y, f) = montgomery();
        let nat: Vec<(String, Vec<f64>)> = vec![
            (
                "Süre".into(),
                f[0].1.iter().map(|z| 85.0 + 5.0 * z).collect(),
            ),
            (
                "Sıcaklık".into(),
                f[1].1.iter().map(|z| 175.0 + 5.0 * z).collect(),
            ),
        ];
        let coded = analyze_rsm(&y, &f).unwrap();
        let r = analyze_rsm(&y, &nat).unwrap();
        close(r.centers[0], 85.0, 1e-12);
        close(r.half_ranges[1], 5.0, 1e-12);
        for (a, b) in r.coefficients.iter().zip(&coded.coefficients) {
            close(a.coded, b.coded, 1e-9);
            close(a.p_value, b.p_value, 1e-7);
        }
        let (x1, x2) = (87.3, 171.9);
        let u: Vec<f64> = r.coefficients.iter().map(|c| c.uncoded).collect();
        let via_uncoded =
            u[0] + u[1] * x1 + u[2] * x2 + u[3] * x1 * x1 + u[4] * x2 * x2 + u[5] * x1 * x2;
        let (z1, z2) = ((x1 - 85.0) / 5.0, (x2 - 175.0) / 5.0);
        let b: Vec<f64> = r.coefficients.iter().map(|c| c.coded).collect();
        let via_coded =
            b[0] + b[1] * z1 + b[2] * z2 + b[3] * z1 * z1 + b[4] * z2 * z2 + b[5] * z1 * z2;
        close(via_uncoded, via_coded, 1e-9);
        close(
            r.stationary.unwrap().uncoded[0],
            85.0 + 5.0 * 0.38926037543518877,
            1e-10,
        );
    }

    #[test]
    fn designs_have_expected_runs() {
        let f = |n: &str| FactorDefinition {
            name: n.into(),
            low: 10.0,
            high: 20.0,
        };
        let ccd = rsm_design(&RsmDesignSpec {
            factors: vec![f("A"), f("B"), f("C")],
            design: RsmDesignType::CentralComposite {
                alpha: CcdAlpha::Rotatable,
            },
            center_points: None,
            randomize: false,
            seed: 0,
        })
        .unwrap();
        // 8 küp + 6 eksen + 6 merkez; α = 8^(1/4) = 1,68179.
        assert_eq!(ccd.run_order.len(), 20);
        let axial_max = ccd.values[0]
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        close(axial_max, 15.0 + 5.0 * 8f64.powf(0.25), 1e-12);
        assert_eq!(ccd.point_type.iter().filter(|t| **t == 2).count(), 6);
        let bb = rsm_design(&RsmDesignSpec {
            factors: vec![f("A"), f("B"), f("C"), f("D")],
            design: RsmDesignType::BoxBehnken,
            center_points: Some(3),
            randomize: true,
            seed: 7,
        })
        .unwrap();
        assert_eq!(bb.run_order.len(), 27);
        // Box-Behnken'de köşe yok: hiçbir satırda tüm faktörler uçta değil.
        assert!((0..27).all(|r| {
            let ends = bb.values.iter().filter(|v| v[r] != 15.0).count();
            ends == 2 || ends == 0
        }));
        assert!(
            rsm_design(&RsmDesignSpec {
                factors: vec![f("A"), f("B")],
                design: RsmDesignType::BoxBehnken,
                center_points: None,
                randomize: false,
                seed: 0,
            })
            .is_err()
        );
    }
}
