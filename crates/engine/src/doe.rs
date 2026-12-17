//! Deney tasarımı (DOE): iki düzeyli tam faktöriyel tasarım oluşturma ve
//! analizi.
//!
//! Tanımlar (`docs/SAYISAL-DOGRULAMA.md` "Tanımlar"):
//! - Kodlama: her faktörün düşük düzeyi −1, yüksek düzeyi +1; sayısal
//!   faktörlerde orta değer 0 (merkez nokta).
//! - Etki = 2 × kodlu katsayı. Katsayılar dik (ortogonal) tasarımda
//!   `Σxy / Σx²` ile, en küçük kareler çözümüyle aynıdır.
//! - Merkez noktası varsa modelde eğrilik terimi (merkez nokta göstergesi)
//!   bulunur; sabit terim faktöriyel noktaların ortalamasıdır.
//! - Hata serbestlik derecesi yoksa (tekrarsız, tam model) etkilerin
//!   anlamlılığı Lenth (1989) yöntemiyle: s₀ = 1,5·medyan|c|,
//!   PSE = 1,5·medyan{|c| : |c| < 2,5·s₀}, ME = t₀.₉₇₅;m/3 · PSE.

use serde::{Deserialize, Serialize};

use crate::distributions::{fisher_f, normal, students_t};
use crate::error::{StatError, StatResult};
use crate::numeric::{NeumaierSum, sum};

/// Tasarımda en çok faktör sayısı (2⁷ = 128 köşe noktası).
pub const MAX_FACTORS: usize = 7;

const FACTOR_LETTERS: [char; MAX_FACTORS] = ['A', 'B', 'C', 'D', 'E', 'F', 'G'];

// ------------------------------------------------------------ tasarım

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FactorDefinition {
    pub name: String,
    pub low: f64,
    pub high: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FactorialDesignSpec {
    pub factors: Vec<FactorDefinition>,
    /// Köşe noktalarının kaç kez tekrarlanacağı (en az 1).
    #[serde(default = "one")]
    pub replicates: usize,
    /// Kesir derecesi p: 2^(k−p) çalışma. 0 = tam faktöriyel.
    #[serde(default)]
    pub fraction: usize,
    /// Toplam merkez noktası sayısı.
    #[serde(default)]
    pub center_points: usize,
    /// Çalışma sırası rastgele mi; `seed` aynıysa sıra aynıdır.
    #[serde(default = "yes")]
    pub randomize: bool,
    #[serde(default)]
    pub seed: u64,
}

fn one() -> usize {
    1
}

fn yes() -> bool {
    true
}

/// Oluşturulan tasarım, çalışma sırasına göre dizilmiş satırlarla.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesignTable {
    pub factor_names: Vec<String>,
    pub std_order: Vec<usize>,
    pub run_order: Vec<usize>,
    /// 1 köşe noktası, 0 merkez noktası.
    pub point_type: Vec<u8>,
    /// `values[j][i]`: j faktörünün i çalışmasındaki (kodsuz) değeri.
    pub values: Vec<Vec<f64>>,
    /// Kesirli tasarımda üreteçler (ör. "D = ABC").
    #[serde(default)]
    pub generators: Vec<String>,
    /// Tanım bağıntısındaki sözcükler (ör. ["ABCD"]); tam faktöriyelde boş.
    #[serde(default)]
    pub defining_relation: Vec<String>,
    /// Çözünürlük (en kısa tanım sözcüğünün uzunluğu); tam faktöriyelde yok.
    #[serde(default)]
    pub resolution: Option<usize>,
}

/// Standart kesirli faktöriyel üreteçleri (NIST/SEMATECH e-Handbook,
/// 5.3.3.4.7). `(k, p)` için her eklenen faktörün temel faktörlerden
/// hangilerinin çarpımı olduğu (bit maskesi, bit 0 = A).
fn generators(k: usize, p: usize) -> Option<&'static [u32]> {
    const A: u32 = 1;
    const B: u32 = 2;
    const C: u32 = 4;
    const D: u32 = 8;
    const E: u32 = 16;
    const F: u32 = 32;
    Some(match (k, p) {
        (3, 1) => &[A | B],
        (4, 1) => &[A | B | C],
        (5, 1) => &[A | B | C | D],
        (5, 2) => &[A | B, A | C],
        (6, 1) => &[A | B | C | D | E],
        (6, 2) => &[A | B | C, B | C | D],
        (6, 3) => &[A | B, A | C, B | C],
        (7, 1) => &[A | B | C | D | E | F],
        (7, 2) => &[A | B | C | D, A | B | D | E],
        (7, 3) => &[A | B | C, B | C | D, A | C | D],
        (7, 4) => &[A | B, A | C, B | C, A | B | C],
        _ => return None,
    })
}

fn word(mask: u32) -> String {
    (0..MAX_FACTORS)
        .filter(|j| mask >> j & 1 == 1)
        .map(|j| FACTOR_LETTERS[j])
        .collect()
}

/// Bir faktör sayısı için kullanılabilir kesir dereceleri (0 = tam).
pub fn available_fractions(k: usize) -> Vec<usize> {
    (0..k)
        .filter(|&p| p == 0 || generators(k, p).is_some())
        .collect()
}

/// SplitMix64: küçük, belirlenimci sözde rastgele üreteç (yalnız çalışma
/// sırasını karıştırmak için).
pub(crate) struct SplitMix64(pub(crate) u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// [0, n) aralığında tam sayı (Lemire'in çarpma yöntemi, ihmal edilebilir sapma).
    pub(crate) fn below(&mut self, n: usize) -> usize {
        ((self.next() as u128 * n as u128) >> 64) as usize
    }
}

/// İki düzeyli tam ya da kesirli faktöriyel tasarım. Standart (Yates) sırada
/// A en hızlı değişir; kesirli tasarımda son p faktör üreteçlerden gelir.
/// Merkez noktaları köşe noktalarından sonra gelir.
pub fn full_factorial(spec: &FactorialDesignSpec) -> StatResult<DesignTable> {
    let k = spec.factors.len();
    if !(2..=MAX_FACTORS).contains(&k) {
        return Err(StatError::InvalidArgument {
            name: format!("factor count {k} (2..={MAX_FACTORS})"),
        });
    }
    if spec.replicates == 0 || spec.replicates > 20 || spec.center_points > 100 {
        return Err(StatError::InvalidArgument {
            name: "replicates or center points".into(),
        });
    }
    for f in &spec.factors {
        if !(f.low.is_finite() && f.high.is_finite() && f.low < f.high) {
            return Err(StatError::InvalidArgument {
                name: format!("levels of {}", f.name),
            });
        }
    }
    let p = spec.fraction;
    let gens: &[u32] = if p == 0 {
        &[]
    } else {
        generators(k, p).ok_or_else(|| StatError::InvalidArgument {
            name: format!("no standard 2^({k}-{p}) design"),
        })?
    };
    let base = k - p;
    let corners = 1usize << base;
    // Temel faktörler Yates sırasında; eklenenler üreteçlerin çarpımı.
    let level = |i: usize, mask: u32| -> bool {
        // true = yüksek düzey (+1): −1'lerin sayısı çiftse çarpım +1.
        (0..base)
            .filter(|j| mask >> j & 1 == 1)
            .filter(|j| (i >> j) & 1 == 0)
            .count()
            % 2
            == 0
    };
    let mut rows: Vec<(u8, Vec<f64>)> = Vec::new();
    for _ in 0..spec.replicates {
        for i in 0..corners {
            let v = spec
                .factors
                .iter()
                .enumerate()
                .map(|(j, f)| {
                    let high = if j < base {
                        (i >> j) & 1 == 1
                    } else {
                        level(i, gens[j - base])
                    };
                    if high { f.high } else { f.low }
                })
                .collect();
            rows.push((1, v));
        }
    }
    let center: Vec<f64> = spec
        .factors
        .iter()
        .map(|f| (f.low + f.high) / 2.0)
        .collect();
    for _ in 0..spec.center_points {
        rows.push((0, center.clone()));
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
        for (j, v) in rows[i].1.iter().enumerate() {
            values[j].push(*v);
        }
    }
    // Tanım bağıntısı: her üreteç sözcüğü (üreteç × eklenen faktör) ve
    // bunların tüm çarpımları (simetrik fark).
    let words: Vec<u32> = gens
        .iter()
        .enumerate()
        .map(|(g, m)| m | 1 << (base + g))
        .collect();
    let mut relation: Vec<u32> = (1u32..1 << words.len())
        .map(|subset| {
            words
                .iter()
                .enumerate()
                .filter(|(g, _)| subset >> g & 1 == 1)
                .fold(0, |acc, (_, w)| acc ^ w)
        })
        .collect();
    relation.sort_by_key(|w| (w.count_ones(), *w));
    Ok(DesignTable {
        factor_names: spec.factors.iter().map(|f| f.name.clone()).collect(),
        std_order: order.iter().map(|i| i + 1).collect(),
        run_order: (1..=n).collect(),
        point_type,
        values,
        generators: gens
            .iter()
            .enumerate()
            .map(|(g, m)| format!("{} = {}", FACTOR_LETTERS[base + g], word(*m)))
            .collect(),
        resolution: relation.first().map(|w| w.count_ones() as usize),
        defining_relation: relation.into_iter().map(word).collect(),
    })
}

// ------------------------------------------------------------ analiz

/// Analizde bir faktörün düzeyleri.
#[derive(Debug, Clone, PartialEq)]
pub enum FactorData {
    Numeric(Vec<f64>),
    Text(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FactorInfo {
    pub name: String,
    pub letter: String,
    pub low: String,
    pub high: String,
    /// Sayısal faktörde merkez değeri.
    pub center: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    /// Terimdeki faktörlerin sıra numaraları (0 = A).
    pub factors: Vec<usize>,
    /// Harflerle terim adı (ör. "AC").
    pub term: String,
    pub effect: f64,
    pub coefficient: f64,
    pub se_coefficient: Option<f64>,
    /// t değeri; hata SD'si yoksa Lenth t'si (etki / PSE).
    pub t_value: Option<f64>,
    pub p_value: Option<f64>,
    /// Bu etkiyle karışık (ayrı tahmin edilemeyen) terimler; "−" önekli
    /// olanlar ters işaretle karışıktır.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurvatureTerm {
    /// Merkez noktası ortalaması − köşe ortalaması.
    pub coefficient: f64,
    pub se_coefficient: Option<f64>,
    pub t_value: Option<f64>,
    pub p_value: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum DoeSource {
    Model,
    /// Belirli dereceden etkiler grubu (1 = ana etkiler).
    Order(usize),
    Term(String),
    Curvature,
    Error,
    LackOfFit,
    PureError,
    Total,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DoeAnovaRow {
    pub source: DoeSource,
    pub df: f64,
    pub ss: f64,
    pub ms: Option<f64>,
    pub f: Option<f64>,
    pub p_value: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LenthResult {
    pub pse: f64,
    /// Hata payı (margin of error), t₀.₉₇₅;m/3 · PSE.
    pub margin: f64,
    pub df: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FactorMeans {
    pub factor: usize,
    pub low_mean: f64,
    pub high_mean: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InteractionMeans {
    pub a: usize,
    pub b: usize,
    /// Köşe noktalarında ortalamalar: [a düşük·b düşük, a düşük·b yüksek,
    /// a yüksek·b düşük, a yüksek·b yüksek].
    pub means: [f64; 4],
}

/// Kodsuz (gerçek) birimlerdeki denklemin bir terimi; `factors` boşsa sabit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UncodedTerm {
    pub factors: Vec<usize>,
    pub coefficient: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FactorialResult {
    pub n: usize,
    pub corner_points: usize,
    pub center_points: usize,
    pub factors: Vec<FactorInfo>,
    pub constant: f64,
    pub se_constant: Option<f64>,
    pub effects: Vec<Effect>,
    pub curvature: Option<CurvatureTerm>,
    pub anova: Vec<DoeAnovaRow>,
    pub s: Option<f64>,
    pub r_squared: f64,
    pub adj_r_squared: Option<f64>,
    pub pred_r_squared: Option<f64>,
    pub lenth: Option<LenthResult>,
    /// Ana etkiler grafiği için faktör düzeylerindeki ortalamalar.
    pub main_effects: Vec<FactorMeans>,
    pub center_mean: Option<f64>,
    pub overall_mean: f64,
    /// Anlamlılık düzeyi (etkiler grafiğindeki sınır için).
    pub alpha: f64,
    /// Etkilerin normal olasılık grafiği: etki sırasıyla normal skorlar.
    pub normal_scores: Vec<f64>,
    /// Pareto grafiğindeki anlamlılık sınırı: hata SD'si varsa |t| ölçeğinde
    /// t₁₋α/₂;SD_hata, yoksa |etki| ölçeğinde Lenth hata payı.
    pub pareto_limit: Option<f64>,
    /// İki faktörlü etkileşim grafiği için ortalamalar (tüm faktör çiftleri).
    #[serde(default)]
    pub interactions: Vec<InteractionMeans>,
    /// Kodsuz birimlerde denklem (eğrilik terimi hariç). Metin faktörler
    /// −1/+1 kodlu kalır.
    #[serde(default)]
    pub uncoded: Vec<UncodedTerm>,
    /// Sabit terimle karışık terimler (tanım bağıntısının sözcükleri).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constant_aliases: Vec<String>,
}

fn invalid(name: &str) -> StatError {
    StatError::InvalidArgument { name: name.into() }
}

fn format_level(v: f64) -> String {
    let s = format!("{v}");
    if s == "-0" { "0".into() } else { s }
}

/// Faktörü −1/0/+1 olarak kodlar. Merkez (0) yalnız sayısal faktörde.
fn code_factor(name: &str, letter: char, data: &FactorData) -> StatResult<(FactorInfo, Vec<f64>)> {
    match data {
        FactorData::Numeric(v) => {
            let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            if lo >= hi || !lo.is_finite() || !hi.is_finite() {
                return Err(invalid(&format!("factor {name} needs two levels")));
            }
            let mid = (lo + hi) / 2.0;
            let half = (hi - lo) / 2.0;
            let tol = 1e-9 * half;
            let coded = v
                .iter()
                .map(|&x| {
                    if (x - lo).abs() <= tol {
                        Ok(-1.0)
                    } else if (x - hi).abs() <= tol {
                        Ok(1.0)
                    } else if (x - mid).abs() <= tol {
                        Ok(0.0)
                    } else {
                        Err(invalid(&format!("factor {name} has more than two levels")))
                    }
                })
                .collect::<StatResult<Vec<f64>>>()?;
            Ok((
                FactorInfo {
                    name: name.into(),
                    letter: letter.to_string(),
                    low: format_level(lo),
                    high: format_level(hi),
                    center: Some(mid),
                },
                coded,
            ))
        }
        FactorData::Text(v) => {
            let mut levels: Vec<&String> = v.iter().collect();
            levels.sort();
            levels.dedup();
            if levels.len() != 2 {
                return Err(invalid(&format!("factor {name} needs exactly two levels")));
            }
            let (lo, hi) = (levels[0].clone(), levels[1].clone());
            let coded = v
                .iter()
                .map(|x| if *x == lo { -1.0 } else { 1.0 })
                .collect();
            Ok((
                FactorInfo {
                    name: name.into(),
                    letter: letter.to_string(),
                    low: lo,
                    high: hi,
                    center: None,
                },
                coded,
            ))
        }
    }
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Lenth (1989) sözde standart hatası.
pub fn lenth_pse(effects: &[f64]) -> f64 {
    let mut abs: Vec<f64> = effects.iter().map(|e| e.abs()).collect();
    let s0 = 1.5 * median(&mut abs);
    let mut trimmed: Vec<f64> = abs.into_iter().filter(|&c| c < 2.5 * s0).collect();
    if trimmed.is_empty() {
        return s0;
    }
    1.5 * median(&mut trimmed)
}

/// İki düzeyli faktöriyel deneyi analiz eder. `max_order`: modeldeki en
/// yüksek etkileşim derecesi (1 = yalnız ana etkiler). Satırlar eksiksiz
/// olmalıdır (eksik yanıtlı satırlar çağıran tarafından atılır).
pub fn analyze_factorial(
    y: &[f64],
    factors: &[(String, FactorData)],
    max_order: usize,
    alpha: f64,
) -> StatResult<FactorialResult> {
    let k = factors.len();
    if !(1..=MAX_FACTORS).contains(&k) {
        return Err(invalid("factor count"));
    }
    if !(alpha > 0.0 && alpha < 1.0) {
        return Err(invalid("alpha"));
    }
    let n = y.len();
    for (name, f) in factors {
        let len = match f {
            FactorData::Numeric(v) => v.len(),
            FactorData::Text(v) => v.len(),
        };
        if len != n {
            return Err(StatError::LengthMismatch {
                expected: n,
                got: len,
            });
        }
        if name.is_empty() {
            return Err(invalid("factor name"));
        }
    }
    if y.iter().any(|v| !v.is_finite()) {
        return Err(invalid("non-finite response"));
    }
    let mut infos = Vec::with_capacity(k);
    let mut coded = Vec::with_capacity(k);
    for (j, (name, data)) in factors.iter().enumerate() {
        let (info, c) = code_factor(name, FACTOR_LETTERS[j], data)?;
        infos.push(info);
        coded.push(c);
    }
    // Merkez noktası: tüm faktörler 0. Kısmen 0 olan satır geçersiz.
    let mut is_center = vec![false; n];
    for i in 0..n {
        let zeros = coded.iter().filter(|c| c[i] == 0.0).count();
        if zeros == k {
            is_center[i] = true;
        } else if zeros > 0 {
            return Err(invalid("center value outside a center point"));
        }
    }
    let nc = is_center.iter().filter(|&&c| c).count();
    let nf = n - nc;
    if nf == 0 {
        return Err(StatError::NotEnoughData {
            needed: 1 << k,
            got: 0,
        });
    }

    // Terimler: derece sırasıyla, her derecede sözlük sırasıyla.
    let max_order = max_order.clamp(1, k);
    let mut terms: Vec<Vec<usize>> = Vec::new();
    for order in 1..=max_order {
        combinations(k, order, &mut terms);
    }
    let all_columns: Vec<Vec<f64>> = terms
        .iter()
        .map(|t| {
            (0..n)
                .map(|i| t.iter().map(|&j| coded[j][i]).product())
                .collect()
        })
        .collect();

    // Köşe noktalarında her terim sütunu sıfır toplamlı ve tutulan terimlere
    // dik olmalı (dengeli tasarım). Kesirli tasarımda bir sütun daha önceki
    // bir terimin ±1 katıysa o terimle karışıktır (alias): ayrıca tahmin
    // edilemez, önceki terimin alias listesine eklenir.
    let corner_idx: Vec<usize> = (0..n).filter(|&i| !is_center[i]).collect();
    let nf_f = nf as f64;
    let tol = 1e-9 * nf_f;
    let letters = |t: &[usize]| -> String { t.iter().map(|&j| FACTOR_LETTERS[j]).collect() };
    let mut kept: Vec<usize> = Vec::new();
    let mut aliases: Vec<Vec<String>> = Vec::new();
    let mut constant_aliases: Vec<String> = Vec::new();
    'terms: for (a, ca) in all_columns.iter().enumerate() {
        let total = sum(corner_idx.iter().map(|&i| ca[i]));
        if (total.abs() - nf_f).abs() <= tol {
            let sign = if total < 0.0 { "−" } else { "" };
            constant_aliases.push(format!("{sign}{}", letters(&terms[a])));
            continue;
        }
        if total.abs() > tol {
            return Err(invalid("unbalanced design"));
        }
        for (slot, &b) in kept.iter().enumerate() {
            let d = sum(corner_idx.iter().map(|&i| ca[i] * all_columns[b][i]));
            if (d.abs() - nf_f).abs() <= tol {
                let sign = if d < 0.0 { "−" } else { "" };
                aliases[slot].push(format!("{sign}{}", letters(&terms[a])));
                continue 'terms;
            }
            if d.abs() > tol {
                return Err(invalid("unbalanced design"));
            }
        }
        kept.push(a);
        aliases.push(Vec::new());
    }
    let terms: Vec<Vec<usize>> = kept.iter().map(|&a| terms[a].clone()).collect();
    let columns: Vec<Vec<f64>> = kept.iter().map(|&a| all_columns[a].clone()).collect();
    let p = terms.len();
    let has_curv = nc > 0;
    let df_model = (p + usize::from(has_curv)) as f64;
    let df_error = n as f64 - 1.0 - df_model;
    if df_error < 0.0 {
        return Err(StatError::NotEnoughData {
            needed: p + 1 + usize::from(has_curv),
            got: n,
        });
    }

    let mean_of = |idx: &mut dyn Iterator<Item = usize>| {
        let mut s = NeumaierSum::new();
        let mut c = 0usize;
        for i in idx {
            s.add(y[i]);
            c += 1;
        }
        s.value() / c as f64
    };
    let overall_mean = mean_of(&mut (0..n));
    let corner_mean = mean_of(&mut corner_idx.iter().copied());
    let center_mean = has_curv.then(|| mean_of(&mut (0..n).filter(|&i| is_center[i])));

    let coefs: Vec<f64> = columns
        .iter()
        .map(|c| sum(corner_idx.iter().map(|&i| c[i] * y[i])) / nf_f)
        .collect();
    let ss_terms: Vec<f64> = coefs.iter().map(|b| nf_f * b * b).collect();
    let sst = sum(y.iter().map(|v| (v - overall_mean).powi(2)));
    if sst <= 0.0 {
        return Err(invalid("constant response"));
    }
    let ss_curv = center_mean.map(|cm| nf_f * nc as f64 * (corner_mean - cm).powi(2) / n as f64);
    let ss_model = sum(ss_terms.iter().copied()) + ss_curv.unwrap_or(0.0);
    let constant = if has_curv { corner_mean } else { overall_mean };
    // Uydurulan değerler: köşede sabit + Σ bⱼxⱼ, merkezde merkez ortalaması
    // (eğrilik terimi varken). Hata KT'si artıklardan doğrudan toplanır;
    // KT_toplam − KT_model farkındaki basamak kaybı olmaz.
    let fitted: Vec<f64> = (0..n)
        .map(|i| match (is_center[i], center_mean) {
            (true, Some(cm)) => cm,
            _ => constant + sum(columns.iter().zip(&coefs).map(|(c, b)| c[i] * b)),
        })
        .collect();
    let sse = sum(y.iter().zip(&fitted).map(|(y, f)| (y - f).powi(2)));
    let mse = (df_error > 0.0).then(|| sse / df_error);

    let se_constant = mse.map(|m| (m / if has_curv { nf_f } else { n as f64 }).sqrt());
    let se_coef = mse.map(|m| (m / nf_f).sqrt());

    let raw_effects: Vec<f64> = coefs.iter().map(|b| 2.0 * b).collect();
    let lenth = if mse.is_none() && p >= 2 {
        let pse = lenth_pse(&raw_effects);
        let df = p as f64 / 3.0;
        Some(LenthResult {
            pse,
            margin: students_t::quantile(1.0 - alpha / 2.0, df)? * pse,
            df,
        })
    } else {
        None
    };

    let mut effects = Vec::with_capacity(p);
    for (t, (&b, &e)) in terms.iter().zip(coefs.iter().zip(&raw_effects)) {
        let (t_value, p_value) = match (se_coef, &lenth) {
            (Some(se), _) => {
                let tv = b / se;
                (
                    Some(tv),
                    Some((2.0 * students_t::sf(tv.abs(), df_error)?).min(1.0)),
                )
            }
            (None, Some(l)) if l.pse > 0.0 => {
                let tv = e / l.pse;
                (
                    Some(tv),
                    Some((2.0 * students_t::sf(tv.abs(), l.df)?).min(1.0)),
                )
            }
            _ => (None, None),
        };
        effects.push(Effect {
            factors: t.clone(),
            term: t.iter().map(|&j| FACTOR_LETTERS[j]).collect(),
            effect: e,
            coefficient: b,
            se_coefficient: se_coef,
            t_value,
            p_value,
            aliases: aliases[effects.len()].clone(),
        });
    }

    let curvature = center_mean.map(|cm| {
        let c = cm - corner_mean;
        let se = mse.map(|m| (m * (1.0 / nf_f + 1.0 / nc as f64)).sqrt());
        let t = se.map(|s| c / s);
        CurvatureTerm {
            coefficient: c,
            se_coefficient: se,
            t_value: t,
            p_value: t
                .map(|t| (2.0 * students_t::sf(t.abs(), df_error).unwrap_or(f64::NAN)).min(1.0)),
        }
    });

    // ANOVA tablosu.
    let row = |source: DoeSource, df: f64, ss: f64| -> StatResult<DoeAnovaRow> {
        let ms = (df > 0.0).then(|| ss / df);
        let f = match (ms, mse) {
            (Some(ms), Some(e)) if e > 0.0 => Some(ms / e),
            _ => None,
        };
        let p_value = match f {
            Some(f) => Some(fisher_f::sf(f, df, df_error)?),
            None => None,
        };
        Ok(DoeAnovaRow {
            source,
            df,
            ss,
            ms,
            f,
            p_value,
        })
    };
    let mut anova = vec![row(DoeSource::Model, df_model, ss_model)?];
    for order in 1..=max_order {
        let idx: Vec<usize> = (0..p).filter(|&a| terms[a].len() == order).collect();
        if idx.is_empty() {
            // Kesirli tasarımda bu derecenin tüm terimleri karışık olabilir.
            continue;
        }
        anova.push(row(
            DoeSource::Order(order),
            idx.len() as f64,
            sum(idx.iter().map(|&a| ss_terms[a])),
        )?);
        for a in idx {
            anova.push(row(
                DoeSource::Term(effects[a].term.clone()),
                1.0,
                ss_terms[a],
            )?);
        }
    }
    if let Some(sc) = ss_curv {
        anova.push(row(DoeSource::Curvature, 1.0, sc)?);
    }
    if df_error > 0.0 {
        anova.push(DoeAnovaRow {
            source: DoeSource::Error,
            df: df_error,
            ss: sse,
            ms: mse,
            f: None,
            p_value: None,
        });
        // Saf hata: aynı ayardaki tekrarlar.
        let mut groups: Vec<(Vec<i8>, Vec<f64>)> = Vec::new();
        for i in 0..n {
            let key: Vec<i8> = coded.iter().map(|c| c[i] as i8).collect();
            match groups.iter_mut().find(|g| g.0 == key) {
                Some(g) => g.1.push(y[i]),
                None => groups.push((key, vec![y[i]])),
            }
        }
        let df_pe: f64 = groups.iter().map(|g| (g.1.len() - 1) as f64).sum();
        let ss_pe = sum(groups.iter().map(|g| {
            let m = sum(g.1.iter().copied()) / g.1.len() as f64;
            sum(g.1.iter().map(|v| (v - m).powi(2)))
        }));
        let df_lof = df_error - df_pe;
        if df_pe > 0.0 && df_lof > 0.0 {
            let ss_lof = (sse - ss_pe).max(0.0);
            let ms_lof = ss_lof / df_lof;
            let ms_pe = ss_pe / df_pe;
            let f = (ms_pe > 0.0).then(|| ms_lof / ms_pe);
            anova.push(DoeAnovaRow {
                source: DoeSource::LackOfFit,
                df: df_lof,
                ss: ss_lof,
                ms: Some(ms_lof),
                f,
                p_value: match f {
                    Some(f) => Some(fisher_f::sf(f, df_lof, df_pe)?),
                    None => None,
                },
            });
        }
        if df_pe > 0.0 {
            anova.push(DoeAnovaRow {
                source: DoeSource::PureError,
                df: df_pe,
                ss: ss_pe,
                ms: Some(ss_pe / df_pe),
                f: None,
                p_value: None,
            });
        }
    }
    anova.push(DoeAnovaRow {
        source: DoeSource::Total,
        df: n as f64 - 1.0,
        ss: sst,
        ms: None,
        f: None,
        p_value: None,
    });

    let r_squared = ss_model / sst;
    let adj_r_squared = mse.map(|m| 1.0 - m / (sst / (n as f64 - 1.0)));
    // PRESS: dik tasarımda kaldıraç köşe noktalarında (1 + p)/nf, merkezde 1/nc
    // (merkez yoksa (1 + p)/n).
    let pred_r_squared = mse.and_then(|_| {
        let mut press = NeumaierSum::new();
        for i in 0..n {
            let h = if is_center[i] {
                1.0 / nc as f64
            } else {
                (1.0 + p as f64) / if has_curv { nf_f } else { n as f64 }
            };
            if h >= 1.0 - 1e-12 {
                return None;
            }
            press.add(((y[i] - fitted[i]) / (1.0 - h)).powi(2));
        }
        Some(1.0 - press.value() / sst)
    });

    let main_effects = (0..k)
        .map(|j| {
            let lo = mean_of(&mut corner_idx.iter().copied().filter(|&i| coded[j][i] < 0.0));
            let hi = mean_of(&mut corner_idx.iter().copied().filter(|&i| coded[j][i] > 0.0));
            FactorMeans {
                factor: j,
                low_mean: lo,
                high_mean: hi,
            }
        })
        .collect();

    // Normal skorlar: etkiler büyüklük sırasına göre Blom konumlarıyla.
    let mut order: Vec<usize> = (0..p).collect();
    order.sort_by(|&a, &b| raw_effects[a].total_cmp(&raw_effects[b]));
    let mut normal_scores = vec![0.0; p];
    for (rank, &a) in order.iter().enumerate() {
        normal_scores[a] = normal::quantile((rank as f64 + 1.0 - 0.375) / (p as f64 + 0.25))?;
    }

    let pareto_limit = match (&lenth, mse) {
        (Some(l), _) => Some(l.margin),
        (None, Some(_)) => Some(students_t::quantile(1.0 - alpha / 2.0, df_error)?),
        _ => None,
    };

    let mut interactions = Vec::new();
    for a in 0..k {
        for b in a + 1..k {
            let cell = |ha: bool, hb: bool| {
                mean_of(
                    &mut corner_idx
                        .iter()
                        .copied()
                        .filter(|&i| (coded[a][i] > 0.0) == ha && (coded[b][i] > 0.0) == hb),
                )
            };
            interactions.push(InteractionMeans {
                a,
                b,
                means: [
                    cell(false, false),
                    cell(false, true),
                    cell(true, false),
                    cell(true, true),
                ],
            });
        }
    }

    // Kodsuz denklem: ∏ⱼ (xⱼ − mⱼ)/hⱼ çarpımları açılarak tek terimlilerde
    // toplanır. Metin faktörde m = 0, h = 1 (kodlu kalır).
    let scale: Vec<(f64, f64)> = factors
        .iter()
        .map(|(_, d)| match d {
            FactorData::Numeric(v) => {
                let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
                let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                ((lo + hi) / 2.0, (hi - lo) / 2.0)
            }
            FactorData::Text(_) => (0.0, 1.0),
        })
        .collect();
    let mut poly: Vec<(u32, NeumaierSum)> = vec![(0, {
        let mut c = NeumaierSum::new();
        c.add(constant);
        c
    })];
    for (t, &b) in terms.iter().zip(&coefs) {
        let mask: u32 = t.iter().map(|&j| 1u32 << j).sum();
        // Alt küme S ⊆ T: ∏_{j∈S} xⱼ/hⱼ · ∏_{j∈T∖S} (−mⱼ/hⱼ)
        let mut sub = mask;
        loop {
            let mut c = b;
            for &j in t {
                let (m, h) = scale[j];
                c *= if sub >> j & 1 == 1 { 1.0 / h } else { -m / h };
            }
            match poly.iter_mut().find(|(m, _)| *m == sub) {
                Some((_, acc)) => acc.add(c),
                None => {
                    let mut acc = NeumaierSum::new();
                    acc.add(c);
                    poly.push((sub, acc));
                }
            }
            if sub == 0 {
                break;
            }
            sub = (sub - 1) & mask;
        }
    }
    let bits = |m: u32| -> Vec<usize> { (0..k).filter(|j| m >> j & 1 == 1).collect() };
    poly.sort_by_key(|(m, _)| (m.count_ones(), bits(*m)));
    let uncoded = poly
        .into_iter()
        .map(|(m, c)| UncodedTerm {
            factors: bits(m),
            coefficient: c.value(),
        })
        .collect();

    Ok(FactorialResult {
        interactions,
        uncoded,
        constant_aliases,
        pareto_limit,
        n,
        corner_points: nf,
        center_points: nc,
        factors: infos,
        constant,
        se_constant,
        effects,
        curvature,
        anova,
        s: mse.map(f64::sqrt),
        r_squared,
        adj_r_squared,
        pred_r_squared,
        lenth,
        main_effects,
        center_mean,
        overall_mean,
        alpha,
        normal_scores,
    })
}

/// 0..k içinden `r` elemanlı tüm kombinasyonlar, sözlük sırasıyla.
fn combinations(k: usize, r: usize, out: &mut Vec<Vec<usize>>) {
    fn rec(start: usize, k: usize, r: usize, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if cur.len() == r {
            out.push(cur.clone());
            return;
        }
        for j in start..k {
            cur.push(j);
            rec(j + 1, k, r, cur, out);
            cur.pop();
        }
    }
    rec(0, k, r, &mut Vec::new(), out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::numeric::lre;

    fn yates(k: usize, reps: usize) -> Vec<Vec<f64>> {
        let n = 1 << k;
        (0..k)
            .map(|j| {
                (0..reps)
                    .flat_map(|_| (0..n).map(move |i| if (i >> j) & 1 == 0 { -1.0 } else { 1.0 }))
                    .collect()
            })
            .collect()
    }

    fn named(cols: Vec<Vec<f64>>) -> Vec<(String, FactorData)> {
        cols.into_iter()
            .enumerate()
            .map(|(j, c)| (format!("X{j}"), FactorData::Numeric(c)))
            .collect()
    }

    // Referans: Montgomery, *Design and Analysis of Experiments*, Örnek 6.2
    // (filtrasyon hızı, tekrarsız 2⁴). Etkiler kitaptaki tablodan; Lenth
    // PSE ve hata payı Python/SciPy ile (`stats.t.ppf(0.975, 5)·PSE`).
    #[test]
    fn montgomery_filtration() {
        let y = [
            45.0, 71.0, 48.0, 65.0, 68.0, 60.0, 80.0, 65.0, 43.0, 100.0, 45.0, 104.0, 75.0, 86.0,
            70.0, 96.0,
        ];
        let r = analyze_factorial(&y, &named(yates(4, 1)), 4, 0.05).unwrap();
        let expected = [
            ("A", 21.625),
            ("B", 3.125),
            ("C", 9.875),
            ("D", 14.625),
            ("AB", 0.125),
            ("AC", -18.125),
            ("AD", 16.625),
            ("BC", 2.375),
            ("BD", -0.375),
            ("CD", -1.125),
            ("ABC", 1.875),
            ("ABD", 4.125),
            ("ACD", -1.625),
            ("BCD", -2.625),
            ("ABCD", 1.375),
        ];
        assert_eq!(r.effects.len(), 15);
        for (e, (term, v)) in r.effects.iter().zip(expected) {
            assert_eq!(e.term, term);
            assert!(lre(e.effect, v) >= 13.0, "{term}");
        }
        assert!(r.s.is_none());
        let l = r.lenth.as_ref().unwrap();
        assert!(lre(l.pse, 2.625) >= 13.0);
        assert!(lre(l.margin, 6.747777318545326) >= 10.0);
        assert_eq!(l.df, 5.0);
        assert_eq!(r.pareto_limit, Some(l.margin));
        // A, C, D, AC, AD anlamlı; diğerleri değil.
        let significant: Vec<&str> = r
            .effects
            .iter()
            .filter(|e| e.effect.abs() > l.margin)
            .map(|e| e.term.as_str())
            .collect();
        assert_eq!(significant, ["A", "C", "D", "AC", "AD"]);
        assert!(lre(r.constant, 70.0625) >= 13.0);
    }

    // Referans: statsmodels 0.15 OLS (y ~ tam 2³ model + merkez göstergesi),
    // 2 tekrar + 4 merkez noktası; saf hata ve PRESS Python ile.
    #[test]
    fn replicated_with_center_points() {
        let y = [
            50.0, 55.36, 44.67, 48.93, 46.45, 56.81, 42.07, 54.61, 49.41, 54.26, 45.59, 50.43,
            47.13, 56.88, 41.96, 53.83, 50.19, 51.25, 49.52, 50.25,
        ];
        let mut cols = yates(3, 2);
        for c in &mut cols {
            c.extend([0.0; 4]);
        }
        // Kodsuz değerlerle: A 100/200, B 1/3, C −5/5.
        let uncoded: Vec<Vec<f64>> = cols
            .iter()
            .zip([(150.0, 50.0), (2.0, 1.0), (0.0, 5.0)])
            .map(|(c, (m, h))| c.iter().map(|v| m + h * v).collect())
            .collect();
        let r = analyze_factorial(&y, &named(uncoded), 3, 0.05).unwrap();
        assert_eq!((r.corner_points, r.center_points), (16, 4));
        let coef = [
            3.9893750000000026,
            -2.138124999999997,
            0.06812500000000377,
            0.19937499999999098,
            1.575624999999996,
            0.28812499999999336,
            0.33812500000000506,
        ];
        let p = [
            4.3469297894493974e-11,
            3.363411997993489e-08,
            0.6747747344959344,
            0.2332441830037616,
            7.62626176426668e-07,
            0.09557628161487199,
            0.05567192002347366,
        ];
        for (e, (c, pv)) in r.effects.iter().zip(coef.iter().zip(p)) {
            assert!(lre(e.coefficient, *c) >= 11.0, "{}", e.term);
            assert!(lre(e.se_coefficient.unwrap(), 0.15805323110786557) >= 11.0);
            assert!(lre(e.p_value.unwrap(), pv) >= 8.0, "{} p", e.term);
        }
        assert!(lre(r.constant, 49.89937499999998) >= 12.0);
        let c = r.curvature.as_ref().unwrap();
        assert!(lre(c.coefficient, 0.40312500000000284) >= 11.0);
        assert!(lre(c.se_coefficient.unwrap(), 0.353417768820672) >= 11.0);
        assert!(lre(c.p_value.unwrap(), 0.2782427387320047) >= 8.0);
        assert!(lre(r.r_squared, 0.9883159532598268) >= 11.0);
        assert!(lre(r.adj_r_squared.unwrap(), 0.979818464721519) >= 11.0);
        assert!(lre(r.pred_r_squared.unwrap(), 0.9622726025848061) >= 10.0);
        let get = |s: DoeSource| r.anova.iter().find(|a| a.source == s).unwrap();
        assert!(lre(get(DoeSource::Error).ss, 4.396625000000001) >= 10.0);
        assert_eq!(get(DoeSource::Error).df, 11.0);
        assert!(lre(get(DoeSource::Curvature).ss, 0.5200312499999997) >= 10.0);
        assert!(lre(get(DoeSource::Term("AC".into())).ss, 39.721506250000004) >= 11.0);
        // Tam modelde tüm hata saf hatadır: uyum eksikliği satırı yok.
        assert!(r.anova.iter().all(|a| a.source != DoeSource::LackOfFit));
        assert_eq!(get(DoeSource::PureError).df, 11.0);
        assert_eq!(r.factors[0].low, "100");
        assert_eq!(r.factors[0].center, Some(150.0));
        // SciPy: stats.t.ppf(0.975, 11)
        assert!(lre(r.pareto_limit.unwrap(), 2.200985160091639) >= 10.0);
    }

    #[test]
    fn reduced_model_has_lack_of_fit() {
        let y = [
            50.0, 55.36, 44.67, 48.93, 46.45, 56.81, 42.07, 54.61, 49.41, 54.26, 45.59, 50.43,
            47.13, 56.88, 41.96, 53.83,
        ];
        let r = analyze_factorial(&y, &named(yates(3, 2)), 2, 0.05).unwrap();
        assert_eq!(r.effects.len(), 6);
        let lof = r
            .anova
            .iter()
            .find(|a| a.source == DoeSource::LackOfFit)
            .unwrap();
        assert_eq!(lof.df, 1.0);
        let err = r
            .anova
            .iter()
            .find(|a| a.source == DoeSource::Error)
            .unwrap();
        assert_eq!(err.df, 9.0);
    }

    #[test]
    fn text_factors_and_validation() {
        let y = [1.0, 2.0, 3.0, 5.0];
        let f = vec![
            (
                "Makine".to_string(),
                FactorData::Text(["M1", "M2", "M1", "M2"].map(String::from).to_vec()),
            ),
            (
                "Hız".to_string(),
                FactorData::Numeric(vec![10.0, 10.0, 20.0, 20.0]),
            ),
        ];
        let r = analyze_factorial(&y, &f, 1, 0.05).unwrap();
        assert_eq!(r.factors[0].low, "M1");
        assert!(lre(r.effects[0].effect, 1.5) >= 14.0);
        assert!(lre(r.effects[1].effect, 2.5) >= 14.0);
        // Dengesiz tasarım.
        let f = vec![
            ("A".to_string(), FactorData::Numeric(vec![-1.0, 1.0, -1.0])),
            ("B".to_string(), FactorData::Numeric(vec![-1.0, -1.0, 1.0])),
        ];
        assert!(analyze_factorial(&[1.0, 2.0, 3.0], &f, 1, 0.05).is_err());
        // Üç düzey.
        let f = vec![(
            "A".to_string(),
            FactorData::Numeric(vec![1.0, 2.0, 4.0, 1.0]),
        )];
        assert!(analyze_factorial(&y, &f, 1, 0.05).is_err());
    }

    fn spec(k: usize, p: usize) -> FactorialDesignSpec {
        FactorialDesignSpec {
            factors: (0..k)
                .map(|j| FactorDefinition {
                    name: format!("X{j}"),
                    low: -1.0,
                    high: 1.0,
                })
                .collect(),
            replicates: 1,
            fraction: p,
            center_points: 0,
            randomize: false,
            seed: 0,
        }
    }

    // Referans: NIST/SEMATECH e-Handbook 5.3.3.4.7 (üreteçler ve
    // çözünürlükler); tanım bağıntıları elle türetildi.
    #[test]
    fn fractional_designs() {
        let d = full_factorial(&spec(4, 1)).unwrap();
        assert_eq!(d.run_order.len(), 8);
        assert_eq!(d.generators, ["D = ABC"]);
        assert_eq!(d.defining_relation, ["ABCD"]);
        assert_eq!(d.resolution, Some(4));
        for i in 0..8 {
            let prod: f64 = (0..3).map(|j| d.values[j][i]).product();
            assert_eq!(d.values[3][i], prod);
        }
        let d = full_factorial(&spec(5, 2)).unwrap();
        assert_eq!(d.defining_relation, ["ABD", "ACE", "BCDE"]);
        assert_eq!(d.resolution, Some(3));
        let d = full_factorial(&spec(7, 4)).unwrap();
        assert_eq!(d.run_order.len(), 8);
        assert_eq!(d.defining_relation.len(), 15);
        assert_eq!(d.resolution, Some(3));
        let d = full_factorial(&spec(6, 2)).unwrap();
        assert_eq!(d.resolution, Some(4));
        assert_eq!(full_factorial(&spec(5, 1)).unwrap().resolution, Some(5));
        assert!(full_factorial(&spec(4, 2)).is_err());
        assert_eq!(available_fractions(5), [0, 1, 2]);
        assert_eq!(available_fractions(2), [0]);
    }

    // Referans: Montgomery, Örnek 8.1: Örnek 6.2'nin I = ABCD yarım kesri.
    // A = 19, B = 1,5, C = 14, D = 16,5, AB + CD = −1, AC + BD = −18,5,
    // AD + BC = 19.
    #[test]
    fn half_fraction_aliases() {
        let full = [
            45.0, 71.0, 48.0, 65.0, 68.0, 60.0, 80.0, 65.0, 43.0, 100.0, 45.0, 104.0, 75.0, 86.0,
            70.0, 96.0,
        ];
        let d = full_factorial(&spec(4, 1)).unwrap();
        let y: Vec<f64> = (0..8)
            .map(|i| {
                let idx: usize = (0..4).map(|j| usize::from(d.values[j][i] > 0.0) << j).sum();
                full[idx]
            })
            .collect();
        let f: Vec<(String, FactorData)> = d
            .values
            .iter()
            .enumerate()
            .map(|(j, v)| (format!("X{j}"), FactorData::Numeric(v.clone())))
            .collect();
        let r = analyze_factorial(&y, &f, 4, 0.05).unwrap();
        let got: Vec<(&str, f64, Vec<&str>)> = r
            .effects
            .iter()
            .map(|e| {
                (
                    e.term.as_str(),
                    e.effect,
                    e.aliases.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        let expected = [
            ("A", 19.0, vec!["BCD"]),
            ("B", 1.5, vec!["ACD"]),
            ("C", 14.0, vec!["ABD"]),
            ("D", 16.5, vec!["ABC"]),
            ("AB", -1.0, vec!["CD"]),
            ("AC", -18.5, vec!["BD"]),
            ("AD", 19.0, vec!["BC"]),
        ];
        assert_eq!(got.len(), expected.len());
        for (g, e) in got.iter().zip(&expected) {
            assert_eq!(g.0, e.0);
            assert!(lre(g.1, e.1) >= 13.0, "{}", e.0);
            assert_eq!(g.2, e.2);
        }
        assert_eq!(r.constant_aliases, ["ABCD"]);
        assert!(!r.anova.contains(&DoeAnovaRow {
            source: DoeSource::Order(3),
            df: 0.0,
            ss: 0.0,
            ms: None,
            f: None,
            p_value: None,
        }));
        assert!(r.anova.iter().all(|a| a.source != DoeSource::Order(3)));
        assert!(r.lenth.is_some());
    }

    #[test]
    fn uncoded_equation_reproduces_fit() {
        let y = [
            50.0, 55.36, 44.67, 48.93, 46.45, 56.81, 42.07, 54.61, 49.41, 54.26, 45.59, 50.43,
            47.13, 56.88, 41.96, 53.83,
        ];
        let coded = yates(3, 2);
        let uncoded: Vec<Vec<f64>> = coded
            .iter()
            .zip([(200.0, 20.0), (15.0, 5.0), (3.0, 1.0)])
            .map(|(c, (m, h))| c.iter().map(|v| m + h * v).collect())
            .collect();
        let r = analyze_factorial(&y, &named(uncoded.clone()), 3, 0.05).unwrap();
        assert_eq!(r.uncoded.len(), 8);
        assert!(r.uncoded[0].factors.is_empty());
        assert_eq!(r.uncoded[1].factors, [0]);
        assert_eq!(r.uncoded[7].factors, [0, 1, 2]);
        for i in 0..16 {
            let eq: f64 = r
                .uncoded
                .iter()
                .map(|t| t.coefficient * t.factors.iter().map(|&j| uncoded[j][i]).product::<f64>())
                .sum();
            let fit: f64 = r.constant
                + r.effects
                    .iter()
                    .map(|e| {
                        e.coefficient * e.factors.iter().map(|&j| coded[j][i]).product::<f64>()
                    })
                    .sum::<f64>();
            assert!(
                (eq - fit).abs() < 1e-9 * fit.abs(),
                "row {i}: {eq} vs {fit}"
            );
        }
        // Etkileşim ortalamaları: A düşük·B düşük hücresi.
        let ab = &r.interactions[0];
        assert_eq!((ab.a, ab.b), (0, 1));
        let cell: Vec<f64> = (0..16)
            .filter(|&i| coded[0][i] < 0.0 && coded[1][i] < 0.0)
            .map(|i| y[i])
            .collect();
        assert!(lre(ab.means[0], cell.iter().sum::<f64>() / cell.len() as f64) >= 13.0);
        assert_eq!(r.interactions.len(), 3);
    }

    #[test]
    fn design_creation() {
        let spec = FactorialDesignSpec {
            factors: vec![
                FactorDefinition {
                    name: "Sıcaklık".into(),
                    low: 180.0,
                    high: 220.0,
                },
                FactorDefinition {
                    name: "Süre".into(),
                    low: 10.0,
                    high: 20.0,
                },
                FactorDefinition {
                    name: "Basınç".into(),
                    low: 2.0,
                    high: 4.0,
                },
            ],
            replicates: 2,
            fraction: 0,
            center_points: 3,
            randomize: false,
            seed: 0,
        };
        let d = full_factorial(&spec).unwrap();
        assert_eq!(d.run_order.len(), 19);
        assert_eq!(&d.values[0][..4], &[180.0, 220.0, 180.0, 220.0]);
        assert_eq!(&d.values[1][..4], &[10.0, 10.0, 20.0, 20.0]);
        assert_eq!(d.values[2][7], 4.0);
        assert_eq!(d.point_type[18], 0);
        assert_eq!(d.values[0][18], 200.0);
        // Rastgele sıra: aynı tohum aynı sıra; std sırası bir permütasyon.
        let r1 = full_factorial(&FactorialDesignSpec {
            randomize: true,
            seed: 42,
            ..spec.clone()
        })
        .unwrap();
        let r2 = full_factorial(&FactorialDesignSpec {
            randomize: true,
            seed: 42,
            ..spec.clone()
        })
        .unwrap();
        assert_eq!(r1, r2);
        let mut s = r1.std_order.clone();
        s.sort();
        assert_eq!(s, (1..=19).collect::<Vec<_>>());
        assert_ne!(r1.std_order, d.std_order);
        // Oluşturulan tasarım analizden geçer.
        let y: Vec<f64> = (0..19).map(|i| i as f64).collect();
        let f: Vec<(String, FactorData)> = d
            .factor_names
            .iter()
            .zip(&d.values)
            .map(|(n, v)| (n.clone(), FactorData::Numeric(v.clone())))
            .collect();
        assert!(analyze_factorial(&y, &f, 3, 0.05).is_ok());
        assert!(
            full_factorial(&FactorialDesignSpec {
                factors: spec.factors[..1].to_vec(),
                ..spec
            })
            .is_err()
        );
    }
}
