//! Veri işlemleri: çalışma sayfasını sıralama, süzme, yığma, yeniden
//! kodlama, desenli veri üretme gibi dönüşümler.
//!
//! Her işlem saf bir fonksiyondur: girdi sayfasını değiştirmez, yeni bir sayfa
//! döndürür. Böylece arayüz geri al/yinele için eski sayfayı saklayabilir.
//!
//! Sayıların metne çevrilmesi ve metnin sayıya çevrilmesi kullanıcının
//! ondalık ayırıcısına göre yapılır ([`Decimal`]); motor yerel ayardan
//! habersizdir, ayırıcıyı arayüz bildirir.
//!
//! Yeni sütunların kimliği arayüzün verdiği `id_seed` ile üretilir
//! (`{seed}_1`, `{seed}_2`, ...); sayfada zaten olan kimlikler atlanır.

use std::cmp::Ordering;
use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::data::{Column, ColumnData, ColumnId, Worksheet};
use crate::descriptive::{mean, percentile_sorted, std_dev};
use crate::error::{StatError, StatResult};
use crate::numeric::sum;

/// Desenli veride üretilebilecek en çok satır (yanlış girişte arayüz donmasın).
pub const MAX_ROWS: usize = 1_000_000;

/// Ondalık ayırıcı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decimal {
    #[default]
    Dot,
    Comma,
}

/// Sıralama anahtarı.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SortKey {
    pub column: ColumnId,
    #[serde(default)]
    pub descending: bool,
}

/// Alt küme koşulundaki karşılaştırma.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    /// Metin, verilen parçayı içeriyor (büyük/küçük harf duyarsız).
    Contains,
    Missing,
    NotMissing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    pub column: ColumnId,
    pub comparison: Comparison,
    /// Karşılaştırılan değer (eksik/eksik değil için kullanılmaz).
    #[serde(default)]
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Combine {
    /// Tüm koşullar sağlanmalı (VE).
    #[default]
    All,
    /// En az bir koşul sağlanmalı (VEYA).
    Any,
}

/// Yeniden kodlamada eşleşme: tek değer ya da sayısal aralık (iki uç dahil).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RecodeFrom {
    Value { value: String },
    Range { low: f64, high: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecodeRule {
    pub from: RecodeFrom,
    pub to: String,
}

/// Hiçbir kurala uymayan değerlere ne olacağı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unmatched {
    #[default]
    Keep,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowStatistic {
    Sum,
    Mean,
    StdDev,
    Min,
    Max,
    Median,
    Range,
    Count,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standardization {
    /// (x − x̄) / s
    ZScore,
    /// x − x̄
    Center,
    /// x / s
    Scale,
    /// (x − min) / (max − min) → [0, 1]
    Range01,
}

/// Bir veri işlemi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum DataOp {
    /// Satırları anahtarlara göre sıralar (kararlı; eksikler her zaman sonda).
    Sort { keys: Vec<SortKey> },
    /// Sıra numaraları (eşitlerde ortalama sıra) yeni sütuna yazılır.
    Rank { column: ColumnId, name: String },
    /// Verilen satırları (0 tabanlı) siler.
    DeleteRows { rows: Vec<usize> },
    /// Sütunları siler.
    DeleteColumns { columns: Vec<ColumnId> },
    /// Koşula uyan satırları tutar (`keep = true`) ya da siler.
    Subset {
        conditions: Vec<Condition>,
        #[serde(default)]
        combine: Combine,
        keep: bool,
    },
    /// Sütunları alt alta tek sütunda toplar; istenirse kaynak sütun adı da
    /// ayrı bir sütuna yazılır.
    Stack {
        columns: Vec<ColumnId>,
        name: String,
        #[serde(default)]
        subscripts: Option<String>,
    },
    /// Veri sütununu grup sütununun düzeylerine göre ayrı sütunlara böler.
    Unstack { data: ColumnId, by: ColumnId },
    /// Değerleri kurallara göre yeni sütunda değiştirir.
    Recode {
        column: ColumnId,
        rules: Vec<RecodeRule>,
        #[serde(default)]
        unmatched: Unmatched,
        name: String,
    },
    /// Metin sütununu sayıya çevirir (yerinde); sayı olmayanlar eksik olur.
    ToNumeric { column: ColumnId },
    /// Sayı sütununu metne çevirir (yerinde).
    ToText { column: ColumnId },
    /// Sütunları satır satır metin olarak birleştirir.
    Concatenate {
        columns: Vec<ColumnId>,
        #[serde(default)]
        separator: String,
        name: String,
    },
    /// Sayı dizisi: `from`'dan `to`'ya `step` adımla; her değer `each` kez,
    /// tüm liste `times` kez tekrarlanır.
    Sequence {
        name: String,
        from: f64,
        to: f64,
        step: f64,
        each: usize,
        times: usize,
    },
    /// Ölçüm sistemi çalışma sayfası (Gage R&R ya da öznitelik uyuşma):
    /// her tekrar, her operatör için tüm parçalar. `randomize` ise her
    /// (tekrar, operatör) bloğunda parça sırası karıştırılır; `seed` aynıysa
    /// sıra aynıdır. Dört yeni sütun: çalışma sırası, parça, operatör ve boş
    /// ölçüm sütunu (`text_response` ise metin).
    GageWorksheet {
        parts: usize,
        operators: Vec<String>,
        replicates: usize,
        #[serde(default)]
        randomize: bool,
        #[serde(default)]
        seed: u64,
        names: GageColumnNames,
        #[serde(default)]
        text_response: bool,
    },
    /// Metin listesi deseni; her değer `each` kez, liste `times` kez.
    TextPattern {
        name: String,
        values: Vec<String>,
        each: usize,
        times: usize,
    },
    /// Seçilen sütunlardan satır bazında istatistik (eksikler atlanır).
    RowStatistic {
        columns: Vec<ColumnId>,
        statistic: RowStatistic,
        name: String,
    },
    /// Sütunu standartlaştırır (yeni sütun).
    Standardize {
        column: ColumnId,
        method: Standardization,
        name: String,
    },
    /// Her düzey için 0/1 gösterge sütunu.
    Indicators { column: ColumnId },
    /// Formülle yeni sütun (bkz. [`crate::formula`]).
    Formula { expression: String, name: String },
}

/// Arayüzden gelen istek.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub op: DataOp,
    /// Yeni sütun kimliklerinin öneki.
    pub id_seed: String,
    #[serde(default)]
    pub decimal: Decimal,
}

/// İşlemin sonucu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransformResult {
    pub worksheet: Worksheet,
    /// Dolu olduğu halde dönüştürülemeyip eksik kalan hücre sayısı
    /// (ör. sayıya çevirmede "abc").
    pub lost: usize,
    /// Etkilenen satır sayısı (silme, alt küme), yoksa 0.
    pub rows_affected: usize,
    /// Formülde tanımsız çıkıp eksik bırakılan sonuç sayısı (sıfıra bölme
    /// gibi).
    #[serde(default)]
    pub undefined: usize,
}

/// Tek hücre değeri (işlemlerin ortak dili).
#[derive(Debug, Clone, PartialEq)]
enum Cell {
    Num(f64),
    Text(String),
    Missing,
}

fn cells(col: &Column, rows: usize) -> Vec<Cell> {
    let mut out: Vec<Cell> = match &col.data {
        ColumnData::Numeric(v) => v
            .iter()
            .map(|x| x.map_or(Cell::Missing, Cell::Num))
            .collect(),
        ColumnData::Text(v) => v
            .iter()
            .map(|x| x.clone().map_or(Cell::Missing, Cell::Text))
            .collect(),
        // Tarihler gün sayısı olarak sayıdır.
        ColumnData::Date(v) => v
            .iter()
            .map(|x| x.map_or(Cell::Missing, |d| Cell::Num(d as f64)))
            .collect(),
    };
    out.resize(rows, Cell::Missing);
    out
}

/// Hücrelerden sütun verisi: tüm dolu hücreler sayıysa sayısal, değilse metin.
fn to_data(values: Vec<Cell>, decimal: Decimal) -> ColumnData {
    if values.iter().all(|c| !matches!(c, Cell::Text(_))) {
        ColumnData::Numeric(
            values
                .into_iter()
                .map(|c| match c {
                    Cell::Num(x) => Some(x),
                    _ => None,
                })
                .collect(),
        )
    } else {
        ColumnData::Text(
            values
                .into_iter()
                .map(|c| match c {
                    Cell::Num(x) => Some(format_number(x, decimal)),
                    Cell::Text(s) => Some(s),
                    Cell::Missing => None,
                })
                .collect(),
        )
    }
}

/// Sondaki eksikleri atar (sütunlar farklı uzunlukta olabilir).
fn trim(mut v: Vec<Cell>) -> Vec<Cell> {
    while matches!(v.last(), Some(Cell::Missing)) {
        v.pop();
    }
    v
}

/// Sayıyı en kısa tam gösterimle metne çevirir.
pub fn format_number(x: f64, decimal: Decimal) -> String {
    let s = format!("{x}");
    match decimal {
        Decimal::Dot => s,
        Decimal::Comma => s.replace('.', ","),
    }
}

/// Metni sayıya çevirir. Her iki ayırıcı kabul edilir; binlik ayırıcı yoktur.
/// `decimal = Comma` iken "1.5" de 1,5 okunur (Excel'den gelen veri için).
pub fn parse_number(s: &str, _decimal: Decimal) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if t.contains(',') && t.contains('.') {
        return None; // binlik ayırıcı belirsiz; dönüştürmüyoruz
    }
    let t = t.replace(',', ".").replace('−', "-");
    match t.parse::<f64>() {
        Ok(x) if x.is_finite() => Some(x),
        _ => None,
    }
}

/// Türkçe alfabe sırasını gözeten karşılaştırma anahtarı (büyük/küçük harf
/// duyarsız; eşitlikte özgün metin belirleyicidir).
fn collation_key(s: &str) -> Vec<u32> {
    const ORDER: &str = "abcçdefgğhıijklmnoöprsştuüvwxyz";
    s.chars()
        .map(|c| {
            let lower = match c {
                'I' => 'ı',
                'İ' => 'i',
                _ => c.to_lowercase().next().unwrap_or(c),
            };
            match ORDER.chars().position(|o| o == lower) {
                // Harfler rakamlardan ve noktalama işaretlerinden sonra gelir.
                Some(p) => 0x1_0000 + p as u32,
                None if lower.is_alphabetic() => 0x2_0000 + lower as u32,
                None => lower as u32,
            }
        })
        .collect()
}

/// Türk alfabesine göre metin karşılaştırması (bkz. `collation_key`).
pub fn compare_text(a: &str, b: &str) -> Ordering {
    collation_key(a)
        .cmp(&collation_key(b))
        .then_with(|| a.cmp(b))
}

/// Dolu iki hücreyi karşılaştırır: sayılar sayılardan önce gelir.
fn compare_cells(a: &Cell, b: &Cell) -> Ordering {
    match (a, b) {
        (Cell::Num(x), Cell::Num(y)) => x.total_cmp(y),
        (Cell::Text(x), Cell::Text(y)) => compare_text(x, y),
        (Cell::Num(_), Cell::Text(_)) => Ordering::Less,
        (Cell::Text(_), Cell::Num(_)) => Ordering::Greater,
        (Cell::Missing, Cell::Missing) => Ordering::Equal,
        (Cell::Missing, _) => Ordering::Greater,
        (_, Cell::Missing) => Ordering::Less,
    }
}

/// Bir hücrenin grup etiketi (düzey adları ve sütun adları için).
fn label(c: &Cell, decimal: Decimal) -> Option<String> {
    match c {
        Cell::Num(x) => Some(format_number(*x, decimal)),
        Cell::Text(s) => Some(s.clone()),
        Cell::Missing => None,
    }
}

/// Sıralı, tekrarsız düzeyler.
fn levels(values: &[Cell]) -> Vec<Cell> {
    let mut out: Vec<Cell> = values
        .iter()
        .filter(|c| !matches!(c, Cell::Missing))
        .cloned()
        .collect();
    out.sort_by(compare_cells);
    out.dedup();
    out
}

/// Ortalama sıra (eşitlere sıralarının ortalaması); eksikler `None`.
pub fn average_ranks(values: &[Option<f64>]) -> Vec<Option<f64>> {
    let mut idx: Vec<usize> = (0..values.len()).filter(|&i| values[i].is_some()).collect();
    idx.sort_by(|&a, &b| values[a].unwrap().total_cmp(&values[b].unwrap()));
    let mut out = vec![None; values.len()];
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && values[idx[j + 1]] == values[idx[i]] {
            j += 1;
        }
        // 1 tabanlı i+1 ... j+1 sıralarının ortalaması.
        let r = (i + j) as f64 / 2.0 + 1.0;
        for &k in &idx[i..=j] {
            out[k] = Some(r);
        }
        i = j + 1;
    }
    out
}

/// Kimlik üretici.
struct Ids<'a> {
    seed: &'a str,
    used: HashSet<String>,
    next: usize,
}

impl<'a> Ids<'a> {
    fn new(seed: &'a str, ws: &Worksheet) -> Self {
        Self {
            seed,
            used: ws.columns.iter().map(|c| c.id.0.clone()).collect(),
            next: 1,
        }
    }

    fn fresh(&mut self) -> ColumnId {
        loop {
            let id = format!("{}_{}", self.seed, self.next);
            self.next += 1;
            if self.used.insert(id.clone()) {
                return ColumnId(id);
            }
        }
    }
}

/// Ölçüm sistemi çalışma sayfasının sütun adları (arayüz dilinde).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GageColumnNames {
    pub run: String,
    pub part: String,
    pub operator: String,
    pub response: String,
}

fn new_column(id: ColumnId, name: &str, data: ColumnData) -> Column {
    Column {
        id,
        name: name.to_string(),
        unit: None,
        description: None,
        data,
    }
}

fn require_name(name: &str) -> StatResult<()> {
    if name.trim().is_empty() {
        return Err(StatError::InvalidArgument {
            name: "name".into(),
        });
    }
    Ok(())
}

fn numeric(ws: &Worksheet, id: &ColumnId) -> StatResult<Vec<Option<f64>>> {
    let mut v = ws.column(id)?.as_numeric()?.to_vec();
    v.resize(ws.row_count(), None);
    Ok(v)
}

/// Sayfadaki her sütunu satır izinine göre yeniden dizer.
fn reorder(ws: &Worksheet, rows: &[usize], decimal: Decimal) -> Worksheet {
    let n = ws.row_count();
    let mut out = ws.clone();
    for col in &mut out.columns {
        let c = cells(col, n);
        let v: Vec<Cell> = rows.iter().map(|&r| c[r].clone()).collect();
        col.data = retype(&col.data, trim(v), decimal);
    }
    out
}

/// Hücreleri sütunun özgün türünde geri yazar (sayısal sütun sayısal kalır).
fn retype(original: &ColumnData, values: Vec<Cell>, decimal: Decimal) -> ColumnData {
    match original {
        ColumnData::Date(_) => ColumnData::Date(
            values
                .into_iter()
                .map(|c| match c {
                    Cell::Num(x) => Some(x as i32),
                    _ => None,
                })
                .collect(),
        ),
        _ => to_data(values, decimal),
    }
}

fn matches(cell: &Cell, cond: &Condition, decimal: Decimal) -> StatResult<bool> {
    use Comparison::*;
    match cond.comparison {
        Missing => return Ok(matches!(cell, Cell::Missing)),
        NotMissing => return Ok(!matches!(cell, Cell::Missing)),
        _ => {}
    }
    let ord = match cell {
        Cell::Missing => return Ok(false),
        Cell::Num(x) => {
            if cond.comparison == Contains {
                let s = format_number(*x, decimal);
                return Ok(s.contains(cond.value.trim()));
            }
            let v =
                parse_number(&cond.value, decimal).ok_or_else(|| StatError::InvalidArgument {
                    name: "value".into(),
                })?;
            x.total_cmp(&v)
        }
        Cell::Text(s) => {
            let v = cond.value.trim();
            if cond.comparison == Contains {
                let low = |t: &str| collation_key(t);
                let hay = low(s);
                let needle = low(v);
                return Ok(needle.is_empty() || hay.windows(needle.len()).any(|w| w == needle));
            }
            let a = s.trim();
            // Eşitlikte büyük/küçük harf duyarlıdır; sıralamada Türkçe alfabe.
            match cond.comparison {
                Eq => return Ok(a == v),
                Ne => return Ok(a != v),
                _ => compare_text(a, v),
            }
        }
    };
    Ok(match cond.comparison {
        Eq => ord == Ordering::Equal,
        Ne => ord != Ordering::Equal,
        Lt => ord == Ordering::Less,
        Le => ord != Ordering::Greater,
        Gt => ord == Ordering::Greater,
        Ge => ord != Ordering::Less,
        Contains | Missing | NotMissing => unreachable!(),
    })
}

fn row_statistic(values: &[f64], missing: usize, stat: RowStatistic) -> Option<f64> {
    use RowStatistic::*;
    match stat {
        Count => return Some(values.len() as f64),
        Missing => return Some(missing as f64),
        _ => {}
    }
    if values.is_empty() {
        return None;
    }
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    match stat {
        Sum => Some(sum(values.iter().copied())),
        Mean => mean(values).ok(),
        StdDev => std_dev(values).ok(),
        Min => Some(min),
        Max => Some(max),
        Range => Some(max - min),
        Median => {
            let mut s = values.to_vec();
            s.sort_by(f64::total_cmp);
            percentile_sorted(&s, 0.5).ok()
        }
        Count | Missing => unreachable!(),
    }
}

/// Desen değerini, adımın ve başlangıcın ondalık basamağına yuvarlar; böylece
/// 0,1 adımla 0,30000000000000004 yerine 0,3 yazılır.
fn round_like(x: f64, digits: i32) -> f64 {
    if digits <= 0 {
        return x;
    }
    let p = 10f64.powi(digits);
    (x * p).round() / p
}

fn decimals_of(x: f64) -> i32 {
    let s = format!("{x}");
    s.split_once('.').map_or(0, |(_, f)| f.len() as i32).min(12)
}

fn repeat_pattern<T: Clone>(base: &[T], each: usize, times: usize) -> StatResult<Vec<T>> {
    if each == 0 || times == 0 {
        return Err(StatError::InvalidArgument {
            name: if each == 0 { "each" } else { "times" }.into(),
        });
    }
    let total = base
        .len()
        .checked_mul(each)
        .and_then(|n| n.checked_mul(times))
        .filter(|&n| n <= MAX_ROWS)
        .ok_or_else(|| StatError::InvalidArgument {
            name: "rows".into(),
        })?;
    let mut out = Vec::with_capacity(total);
    for _ in 0..times {
        for v in base {
            for _ in 0..each {
                out.push(v.clone());
            }
        }
    }
    Ok(out)
}

/// İşlemi uygular.
pub fn apply(ws: &Worksheet, t: &Transform) -> StatResult<TransformResult> {
    let decimal = t.decimal;
    let n = ws.row_count();
    let mut ids = Ids::new(&t.id_seed, ws);
    let mut out = ws.clone();
    let mut lost = 0;
    let mut rows_affected = 0;
    let mut undefined = 0;

    match &t.op {
        DataOp::Sort { keys } => {
            if keys.is_empty() {
                return Err(StatError::InvalidArgument {
                    name: "keys".into(),
                });
            }
            let key_cells: Vec<(Vec<Cell>, bool)> = keys
                .iter()
                .map(|k| Ok((cells(ws.column(&k.column)?, n), k.descending)))
                .collect::<StatResult<_>>()?;
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by(|&a, &b| {
                for (c, desc) in &key_cells {
                    let (x, y) = (&c[a], &c[b]);
                    let o = match (x, y) {
                        (Cell::Missing, Cell::Missing) => Ordering::Equal,
                        // Eksikler yönden bağımsız olarak sonda.
                        (Cell::Missing, _) => Ordering::Greater,
                        (_, Cell::Missing) => Ordering::Less,
                        _ if *desc => compare_cells(y, x),
                        _ => compare_cells(x, y),
                    };
                    if o != Ordering::Equal {
                        return o;
                    }
                }
                Ordering::Equal
            });
            out = reorder(ws, &order, decimal);
        }
        DataOp::Rank { column, name } => {
            require_name(name)?;
            let ranks = average_ranks(&numeric(ws, column)?);
            out.columns
                .push(new_column(ids.fresh(), name, ColumnData::Numeric(ranks)));
        }
        DataOp::DeleteRows { rows } => {
            let drop: HashSet<usize> = rows.iter().copied().filter(|&r| r < n).collect();
            rows_affected = drop.len();
            let keep: Vec<usize> = (0..n).filter(|r| !drop.contains(r)).collect();
            out = reorder(ws, &keep, decimal);
        }
        DataOp::DeleteColumns { columns } => {
            for id in columns {
                ws.column(id)?;
            }
            out.columns.retain(|c| !columns.contains(&c.id));
        }
        DataOp::Subset {
            conditions,
            combine,
            keep,
        } => {
            if conditions.is_empty() {
                return Err(StatError::InvalidArgument {
                    name: "conditions".into(),
                });
            }
            let cols: Vec<Vec<Cell>> = conditions
                .iter()
                .map(|c| Ok(cells(ws.column(&c.column)?, n)))
                .collect::<StatResult<_>>()?;
            let mut chosen = Vec::new();
            for r in 0..n {
                let mut hits = conditions
                    .iter()
                    .zip(&cols)
                    .map(|(cond, c)| matches(&c[r], cond, decimal));
                let hit = match combine {
                    Combine::All => hits.try_fold(true, |acc, h| h.map(|h| acc && h))?,
                    Combine::Any => hits.try_fold(false, |acc, h| h.map(|h| acc || h))?,
                };
                if hit == *keep {
                    chosen.push(r);
                }
            }
            rows_affected = n - chosen.len();
            out = reorder(ws, &chosen, decimal);
        }
        DataOp::Stack {
            columns,
            name,
            subscripts,
        } => {
            require_name(name)?;
            if columns.is_empty() {
                return Err(StatError::InvalidArgument {
                    name: "columns".into(),
                });
            }
            let mut values = Vec::new();
            let mut subs = Vec::new();
            for id in columns {
                let col = ws.column(id)?;
                let c = trim(cells(col, col.data.len()));
                subs.extend(std::iter::repeat_n(Cell::Text(col.name.clone()), c.len()));
                values.extend(c);
            }
            out.columns
                .push(new_column(ids.fresh(), name, to_data(values, decimal)));
            if let Some(s) = subscripts.as_deref().filter(|s| !s.trim().is_empty()) {
                out.columns
                    .push(new_column(ids.fresh(), s, to_data(subs, decimal)));
            }
        }
        DataOp::Unstack { data, by } => {
            let dcol = ws.column(data)?;
            let d = cells(dcol, n);
            let g = cells(ws.column(by)?, n);
            for level in levels(&g) {
                let v: Vec<Cell> = (0..n)
                    .filter(|&r| g[r] == level)
                    .map(|r| d[r].clone())
                    .collect();
                let lname = format!(
                    "{}_{}",
                    dcol.name,
                    label(&level, decimal).unwrap_or_default()
                );
                out.columns.push(new_column(
                    ids.fresh(),
                    &lname,
                    retype(&dcol.data, trim(v), decimal),
                ));
            }
        }
        DataOp::Recode {
            column,
            rules,
            unmatched,
            name,
        } => {
            require_name(name)?;
            let col = ws.column(column)?;
            let c = trim(cells(col, n));
            let mut v = Vec::with_capacity(c.len());
            for cell in &c {
                let rule = rules.iter().find(|r| match (&r.from, cell) {
                    (_, Cell::Missing) => false,
                    (RecodeFrom::Value { value }, Cell::Num(x)) => {
                        parse_number(value, decimal) == Some(*x)
                    }
                    (RecodeFrom::Value { value }, Cell::Text(s)) => s.trim() == value.trim(),
                    (RecodeFrom::Range { low, high }, Cell::Num(x)) => low <= x && x <= high,
                    (RecodeFrom::Range { .. }, Cell::Text(_)) => false,
                });
                v.push(match (rule, unmatched) {
                    (Some(r), _) if r.to.trim().is_empty() => Cell::Missing,
                    (Some(r), _) => match parse_number(&r.to, decimal) {
                        Some(x) => Cell::Num(x),
                        None => Cell::Text(r.to.trim().to_string()),
                    },
                    (None, Unmatched::Keep) => cell.clone(),
                    (None, Unmatched::Missing) => {
                        if !matches!(cell, Cell::Missing) {
                            lost += 1;
                        }
                        Cell::Missing
                    }
                });
            }
            out.columns
                .push(new_column(ids.fresh(), name, to_data(trim(v), decimal)));
        }
        DataOp::ToNumeric { column } => {
            let col = out.column_mut(column)?;
            if let ColumnData::Text(v) = &col.data {
                let mut nums = Vec::with_capacity(v.len());
                for s in v {
                    let x = s.as_deref().and_then(|s| parse_number(s, decimal));
                    if x.is_none() && s.as_deref().is_some_and(|s| !s.trim().is_empty()) {
                        lost += 1;
                    }
                    nums.push(x);
                }
                col.data = ColumnData::Numeric(nums);
            }
        }
        DataOp::ToText { column } => {
            let col = out.column_mut(column)?;
            if let ColumnData::Numeric(v) = &col.data {
                col.data = ColumnData::Text(
                    v.iter()
                        .map(|x| x.map(|x| format_number(x, decimal)))
                        .collect(),
                );
            }
        }
        DataOp::Concatenate {
            columns,
            separator,
            name,
        } => {
            require_name(name)?;
            if columns.is_empty() {
                return Err(StatError::InvalidArgument {
                    name: "columns".into(),
                });
            }
            let cols: Vec<Vec<Cell>> = columns
                .iter()
                .map(|id| Ok(cells(ws.column(id)?, n)))
                .collect::<StatResult<_>>()?;
            let v: Vec<Cell> = (0..n)
                .map(|r| {
                    let parts: Vec<String> =
                        cols.iter().filter_map(|c| label(&c[r], decimal)).collect();
                    if parts.is_empty() {
                        Cell::Missing
                    } else {
                        Cell::Text(parts.join(separator))
                    }
                })
                .collect();
            out.columns.push(new_column(
                ids.fresh(),
                name,
                ColumnData::Text(trim(v).into_iter().map(|c| label(&c, decimal)).collect()),
            ));
        }
        DataOp::Sequence {
            name,
            from,
            to,
            step,
            each,
            times,
        } => {
            require_name(name)?;
            if !(from.is_finite() && to.is_finite() && step.is_finite()) || *step == 0.0 {
                return Err(StatError::InvalidArgument {
                    name: "step".into(),
                });
            }
            let step = if to >= from { step.abs() } else { -step.abs() };
            let count = ((to - from) / step + 1e-9).floor();
            if count + 1.0 > MAX_ROWS as f64 {
                return Err(StatError::InvalidArgument {
                    name: "rows".into(),
                });
            }
            let digits = decimals_of(*from).max(decimals_of(step));
            let base: Vec<Option<f64>> = (0..=count as usize)
                .map(|i| Some(round_like(from + i as f64 * step, digits)))
                .collect();
            let v = repeat_pattern(&base, *each, *times)?;
            out.columns
                .push(new_column(ids.fresh(), name, ColumnData::Numeric(v)));
        }
        DataOp::GageWorksheet {
            parts,
            operators,
            replicates,
            randomize,
            seed,
            names,
            text_response,
        } => {
            for n in [&names.run, &names.part, &names.operator, &names.response] {
                require_name(n)?;
            }
            let ops: Vec<&str> = operators
                .iter()
                .map(|o| o.trim())
                .filter(|o| !o.is_empty())
                .collect();
            if *parts < 2 || ops.is_empty() || *replicates < 1 {
                return Err(StatError::InvalidArgument {
                    name: "gage design".into(),
                });
            }
            let total = parts
                .checked_mul(ops.len())
                .and_then(|v| v.checked_mul(*replicates))
                .filter(|v| *v <= MAX_ROWS)
                .ok_or(StatError::InvalidArgument {
                    name: "rows".into(),
                })?;
            let mut rng = crate::doe::SplitMix64(*seed);
            let mut part_col = Vec::with_capacity(total);
            let mut op_col = Vec::with_capacity(total);
            for _ in 0..*replicates {
                for op in &ops {
                    let mut order: Vec<usize> = (1..=*parts).collect();
                    if *randomize {
                        for i in (1..order.len()).rev() {
                            let j = rng.below(i + 1);
                            order.swap(i, j);
                        }
                    }
                    for p in order {
                        part_col.push(Some(p as f64));
                        op_col.push(Some(op.to_string()));
                    }
                }
            }
            let run: Vec<Option<f64>> = (1..=total).map(|i| Some(i as f64)).collect();
            out.columns.push(new_column(
                ids.fresh(),
                &names.run,
                ColumnData::Numeric(run),
            ));
            out.columns.push(new_column(
                ids.fresh(),
                &names.part,
                ColumnData::Numeric(part_col),
            ));
            out.columns.push(new_column(
                ids.fresh(),
                &names.operator,
                ColumnData::Text(op_col),
            ));
            let response = if *text_response {
                ColumnData::Text(vec![None; total])
            } else {
                ColumnData::Numeric(vec![None; total])
            };
            out.columns
                .push(new_column(ids.fresh(), &names.response, response));
        }
        DataOp::TextPattern {
            name,
            values,
            each,
            times,
        } => {
            require_name(name)?;
            let base: Vec<Cell> = values
                .iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(|s| match parse_number(s, decimal) {
                    Some(x) => Cell::Num(x),
                    None => Cell::Text(s.to_string()),
                })
                .collect();
            if base.is_empty() {
                return Err(StatError::InvalidArgument {
                    name: "values".into(),
                });
            }
            let v = repeat_pattern(&base, *each, *times)?;
            out.columns
                .push(new_column(ids.fresh(), name, to_data(v, decimal)));
        }
        DataOp::RowStatistic {
            columns,
            statistic,
            name,
        } => {
            require_name(name)?;
            if columns.is_empty() {
                return Err(StatError::InvalidArgument {
                    name: "columns".into(),
                });
            }
            let cols: Vec<Vec<Option<f64>>> = columns
                .iter()
                .map(|id| numeric(ws, id))
                .collect::<StatResult<_>>()?;
            let mut v = Vec::with_capacity(n);
            for r in 0..n {
                let present: Vec<f64> = cols.iter().filter_map(|c| c[r]).collect();
                let missing = cols.len() - present.len();
                v.push(row_statistic(&present, missing, *statistic));
            }
            while matches!(v.last(), Some(None)) {
                v.pop();
            }
            out.columns
                .push(new_column(ids.fresh(), name, ColumnData::Numeric(v)));
        }
        DataOp::Standardize {
            column,
            method,
            name,
        } => {
            require_name(name)?;
            let x = numeric(ws, column)?;
            let present: Vec<f64> = x.iter().flatten().copied().collect();
            let (center, scale) = match method {
                Standardization::ZScore => (mean(&present)?, std_dev(&present)?),
                Standardization::Center => (mean(&present)?, 1.0),
                Standardization::Scale => (0.0, std_dev(&present)?),
                Standardization::Range01 => {
                    let lo = present.iter().copied().fold(f64::INFINITY, f64::min);
                    let hi = present.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                    if present.is_empty() {
                        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
                    }
                    (lo, hi - lo)
                }
            };
            if scale == 0.0 {
                return Err(StatError::InvalidArgument {
                    name: "constant_column".into(),
                });
            }
            let mut v: Vec<Option<f64>> =
                x.iter().map(|v| v.map(|v| (v - center) / scale)).collect();
            while matches!(v.last(), Some(None)) {
                v.pop();
            }
            out.columns
                .push(new_column(ids.fresh(), name, ColumnData::Numeric(v)));
        }
        DataOp::Formula { expression, name } => {
            require_name(name)?;
            let (data, u) = crate::formula::evaluate(ws, expression, decimal)?;
            undefined = u;
            out.columns.push(new_column(ids.fresh(), name, data));
        }
        DataOp::Indicators { column } => {
            let col = ws.column(column)?;
            let c = trim(cells(col, n));
            for level in levels(&c) {
                let v: Vec<Option<f64>> = c
                    .iter()
                    .map(|x| match x {
                        Cell::Missing => None,
                        x => Some(if *x == level { 1.0 } else { 0.0 }),
                    })
                    .collect();
                let lname = format!(
                    "{}_{}",
                    col.name,
                    label(&level, decimal).unwrap_or_default()
                );
                out.columns
                    .push(new_column(ids.fresh(), &lname, ColumnData::Numeric(v)));
            }
        }
    }

    Ok(TransformResult {
        worksheet: out,
        lost,
        rows_affected,
        undefined,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet() -> Worksheet {
        let mut ws = Worksheet::new("ws1", "Sayfa 1");
        ws.columns.push(Column::numeric(
            "x",
            "Çap",
            vec![Some(10.0), Some(20.0), None, Some(10.0), Some(30.0)],
        ));
        ws.columns.push(Column::text(
            "g",
            "Vardiya",
            ["Gece", "çarşı", "Akşam", "Gece", "ılık"]
                .iter()
                .map(|s| Some(s.to_string()))
                .collect(),
        ));
        ws
    }

    fn run(ws: &Worksheet, op: DataOp) -> TransformResult {
        apply(
            ws,
            &Transform {
                op,
                id_seed: "n".into(),
                decimal: Decimal::Comma,
            },
        )
        .unwrap()
    }

    fn id(s: &str) -> ColumnId {
        ColumnId(s.into())
    }

    fn num(ws: &Worksheet, i: usize) -> Vec<Option<f64>> {
        ws.columns[i].as_numeric().unwrap().to_vec()
    }

    fn text(ws: &Worksheet, i: usize) -> Vec<Option<String>> {
        match &ws.columns[i].data {
            ColumnData::Text(v) => v.clone(),
            d => panic!("metin beklenirdi: {d:?}"),
        }
    }

    fn s(v: &[&str]) -> Vec<Option<String>> {
        v.iter().map(|x| Some(x.to_string())).collect()
    }

    #[test]
    fn average_ranks_match_scipy() {
        // Referans: scipy.stats.rankdata([10, 20, 10, 30, 20, 5], method="average")
        // → [2.5, 4.5, 2.5, 6.0, 4.5, 1.0]
        let x = [10.0, 20.0, 10.0, 30.0, 20.0, 5.0].map(Some);
        let r = average_ranks(&x);
        assert_eq!(r, [2.5, 4.5, 2.5, 6.0, 4.5, 1.0].map(Some).to_vec());
        // Eksik değer sıra almaz, diğerlerinin sırasını da etkilemez.
        assert_eq!(
            average_ranks(&[Some(3.0), None, Some(1.0)]),
            vec![Some(2.0), None, Some(1.0)]
        );
    }

    #[test]
    fn sort_is_stable_with_missing_last() {
        let ws = sheet();
        let r = run(
            &ws,
            DataOp::Sort {
                keys: vec![SortKey {
                    column: id("x"),
                    descending: true,
                }],
            },
        );
        assert_eq!(
            num(&r.worksheet, 0),
            vec![Some(30.0), Some(20.0), Some(10.0), Some(10.0)]
        );
        // Eşit 10'lar özgün sıralarını korur (1. ve 4. satır), eksik sonda.
        assert_eq!(
            text(&r.worksheet, 1),
            s(&["ılık", "çarşı", "Gece", "Gece", "Akşam"])
        );
    }

    #[test]
    fn sort_text_uses_turkish_alphabet() {
        // Türk alfabesi: a b c ç d e f g ğ h ı i j ... (ç c'den, ı i'den önce)
        let mut ws = Worksheet::new("ws1", "S");
        ws.columns.push(Column::text(
            "t",
            "Ad",
            s(&["İnce", "Irmak", "Çelik", "Cem", "zeki", "Ağaç", "ışık"]),
        ));
        let r = run(
            &ws,
            DataOp::Sort {
                keys: vec![SortKey {
                    column: id("t"),
                    descending: false,
                }],
            },
        );
        assert_eq!(
            text(&r.worksheet, 0),
            s(&["Ağaç", "Cem", "Çelik", "Irmak", "ışık", "İnce", "zeki"])
        );
    }

    #[test]
    fn subset_and_delete_rows() {
        let ws = sheet();
        let r = run(
            &ws,
            DataOp::Subset {
                conditions: vec![
                    Condition {
                        column: id("x"),
                        comparison: Comparison::Ge,
                        value: "15".into(),
                    },
                    Condition {
                        column: id("g"),
                        comparison: Comparison::Eq,
                        value: "Gece".into(),
                    },
                ],
                combine: Combine::Any,
                keep: true,
            },
        );
        assert_eq!(r.rows_affected, 1);
        assert_eq!(
            num(&r.worksheet, 0),
            vec![Some(10.0), Some(20.0), Some(10.0), Some(30.0)]
        );
        let d = run(
            &ws,
            DataOp::DeleteRows {
                rows: vec![0, 2, 99],
            },
        );
        assert_eq!(d.rows_affected, 2);
        assert_eq!(text(&d.worksheet, 1), s(&["çarşı", "Gece", "ılık"]));
        let m = run(
            &ws,
            DataOp::Subset {
                conditions: vec![Condition {
                    column: id("x"),
                    comparison: Comparison::Missing,
                    value: String::new(),
                }],
                combine: Combine::All,
                keep: false,
            },
        );
        assert_eq!(m.worksheet.row_count(), 4);
        let c = run(
            &ws,
            DataOp::Subset {
                conditions: vec![Condition {
                    column: id("g"),
                    comparison: Comparison::Contains,
                    value: "IL".into(),
                }],
                combine: Combine::All,
                keep: true,
            },
        );
        // "IL" Türkçe küçük harfle "ıl": yalnız "ılık" eşleşir.
        assert_eq!(text(&c.worksheet, 1), s(&["ılık"]));
    }

    #[test]
    fn stack_and_unstack_roundtrip() {
        let mut ws = Worksheet::new("ws1", "S");
        ws.columns
            .push(Column::numeric("a", "A", vec![Some(1.0), Some(2.0)]));
        ws.columns
            .push(Column::numeric("b", "B", vec![Some(3.0), None, Some(4.5)]));
        let r = run(
            &ws,
            DataOp::Stack {
                columns: vec![id("a"), id("b")],
                name: "Değer".into(),
                subscripts: Some("Kaynak".into()),
            },
        );
        let w = &r.worksheet;
        assert_eq!(
            num(w, 2),
            vec![Some(1.0), Some(2.0), Some(3.0), None, Some(4.5)]
        );
        assert_eq!(text(w, 3), s(&["A", "A", "B", "B", "B"]));
        assert_eq!(w.columns[2].id.0, "n_1");
        let u = run(
            w,
            DataOp::Unstack {
                data: id("n_1"),
                by: id("n_2"),
            },
        );
        let u = &u.worksheet;
        assert_eq!(u.columns[4].name, "Değer_A");
        assert_eq!(num(u, 4), vec![Some(1.0), Some(2.0)]);
        assert_eq!(num(u, 5), vec![Some(3.0), None, Some(4.5)]);
    }

    #[test]
    fn recode_values_and_ranges() {
        let ws = sheet();
        let r = run(
            &ws,
            DataOp::Recode {
                column: id("x"),
                rules: vec![
                    RecodeRule {
                        from: RecodeFrom::Range {
                            low: 0.0,
                            high: 15.0,
                        },
                        to: "Düşük".into(),
                    },
                    RecodeRule {
                        from: RecodeFrom::Value { value: "20".into() },
                        to: "Orta".into(),
                    },
                ],
                unmatched: Unmatched::Missing,
                name: "Sınıf".into(),
            },
        );
        assert_eq!(r.lost, 1); // 30 hiçbir kurala uymadı
        assert_eq!(
            text(&r.worksheet, 2),
            vec![
                Some("Düşük".into()),
                Some("Orta".into()),
                None,
                Some("Düşük".into())
            ]
        );
        let t = run(
            &ws,
            DataOp::Recode {
                column: id("g"),
                rules: vec![RecodeRule {
                    from: RecodeFrom::Value {
                        value: "Gece".into(),
                    },
                    to: "3".into(),
                }],
                unmatched: Unmatched::Missing,
                name: "Kod".into(),
            },
        );
        // Tüm çıktılar sayı olduğundan sütun sayısal.
        assert_eq!(num(&t.worksheet, 2), vec![Some(3.0), None, None, Some(3.0)]);
    }

    #[test]
    fn type_conversion_counts_lost_cells() {
        let mut ws = Worksheet::new("ws1", "S");
        ws.columns.push(Column::text(
            "t",
            "T",
            vec![
                Some("1,5".into()),
                Some("abc".into()),
                None,
                Some("2.25".into()),
            ],
        ));
        let r = run(&ws, DataOp::ToNumeric { column: id("t") });
        assert_eq!(r.lost, 1);
        assert_eq!(
            num(&r.worksheet, 0),
            vec![Some(1.5), None, None, Some(2.25)]
        );
        let back = run(&r.worksheet, DataOp::ToText { column: id("t") });
        assert_eq!(
            text(&back.worksheet, 0),
            vec![Some("1,5".into()), None, None, Some("2,25".into())]
        );
    }

    #[test]
    fn concatenate_skips_missing_parts() {
        let ws = sheet();
        let r = run(
            &ws,
            DataOp::Concatenate {
                columns: vec![id("g"), id("x")],
                separator: "-".into(),
                name: "Etiket".into(),
            },
        );
        assert_eq!(
            text(&r.worksheet, 2),
            s(&["Gece-10", "çarşı-20", "Akşam", "Gece-10", "ılık-30"])
        );
    }

    #[test]
    fn gage_worksheet() {
        let ws = Worksheet::new("ws1", "S");
        let op = |randomize: bool, seed: u64| DataOp::GageWorksheet {
            parts: 3,
            operators: vec!["A".into(), " B ".into(), "".into()],
            replicates: 2,
            randomize,
            seed,
            names: GageColumnNames {
                run: "Sıra".into(),
                part: "Parça".into(),
                operator: "Operatör".into(),
                response: "Ölçüm".into(),
            },
            text_response: false,
        };
        let r = run(&ws, op(false, 0));
        assert_eq!(r.worksheet.columns.len(), 4);
        assert_eq!(
            num(&r.worksheet, 0),
            (1..=12).map(|i| Some(i as f64)).collect::<Vec<_>>()
        );
        assert_eq!(
            num(&r.worksheet, 1),
            [1., 2., 3., 1., 2., 3., 1., 2., 3., 1., 2., 3.]
                .map(Some)
                .to_vec()
        );
        assert_eq!(
            text(&r.worksheet, 2),
            s(&["A", "A", "A", "B", "B", "B", "A", "A", "A", "B", "B", "B"])
        );
        assert_eq!(num(&r.worksheet, 3), vec![None; 12]);
        // Karıştırılmış: her (tekrar, operatör) bloğu 1..3'ün bir permütasyonu,
        // aynı tohum aynı sırayı verir.
        let a = run(&ws, op(true, 7));
        let b = run(&ws, op(true, 7));
        assert_eq!(num(&a.worksheet, 1), num(&b.worksheet, 1));
        for block in num(&a.worksheet, 1).chunks(3) {
            let mut v: Vec<f64> = block.iter().map(|x| x.unwrap()).collect();
            v.sort_by(f64::total_cmp);
            assert_eq!(v, [1., 2., 3.]);
        }
        let bad = apply(
            &ws,
            &Transform {
                op: DataOp::GageWorksheet {
                    parts: 1,
                    operators: vec!["A".into()],
                    replicates: 1,
                    randomize: false,
                    seed: 0,
                    names: GageColumnNames {
                        run: "a".into(),
                        part: "b".into(),
                        operator: "c".into(),
                        response: "d".into(),
                    },
                    text_response: true,
                },
                id_seed: "n".into(),
                decimal: Decimal::Comma,
            },
        );
        assert!(bad.is_err());
    }

    #[test]
    fn sequences_and_patterns() {
        let ws = Worksheet::new("ws1", "S");
        let r = run(
            &ws,
            DataOp::Sequence {
                name: "S".into(),
                from: 0.0,
                to: 0.3,
                step: 0.1,
                each: 2,
                times: 1,
            },
        );
        assert_eq!(
            num(&r.worksheet, 0),
            [0.0, 0.0, 0.1, 0.1, 0.2, 0.2, 0.3, 0.3].map(Some).to_vec()
        );
        let d = run(
            &ws,
            DataOp::Sequence {
                name: "S".into(),
                from: 3.0,
                to: 1.0,
                step: 1.0,
                each: 1,
                times: 2,
            },
        );
        assert_eq!(
            num(&d.worksheet, 0),
            [3.0, 2.0, 1.0, 3.0, 2.0, 1.0].map(Some).to_vec()
        );
        let t = run(
            &ws,
            DataOp::TextPattern {
                name: "Operatör".into(),
                values: vec!["Ali".into(), " Ayşe ".into(), "".into()],
                each: 1,
                times: 2,
            },
        );
        assert_eq!(text(&t.worksheet, 0), s(&["Ali", "Ayşe", "Ali", "Ayşe"]));
        let bad = apply(
            &ws,
            &Transform {
                op: DataOp::Sequence {
                    name: "S".into(),
                    from: 0.0,
                    to: 1e9,
                    step: 1.0,
                    each: 1,
                    times: 1,
                },
                id_seed: "n".into(),
                decimal: Decimal::Dot,
            },
        );
        assert!(bad.is_err());
    }

    #[test]
    fn row_statistics() {
        // Ders kitabı örneği: 2, 4, 4, 4, 5, 5, 7, 9 → ortalama 5,
        // örneklem std sapması √(32/7) = 2,138089935...
        let mut ws = Worksheet::new("ws1", "S");
        let vals = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        for (i, v) in vals.iter().enumerate() {
            ws.columns.push(Column::numeric(
                format!("c{i}"),
                format!("C{i}"),
                vec![Some(*v), None],
            ));
        }
        let cols: Vec<ColumnId> = (0..8).map(|i| id(&format!("c{i}"))).collect();
        let stat = |s: RowStatistic| {
            let r = run(
                &ws,
                DataOp::RowStatistic {
                    columns: cols.clone(),
                    statistic: s,
                    name: "R".into(),
                },
            );
            num(&r.worksheet, 8)
        };
        assert_eq!(stat(RowStatistic::Mean), vec![Some(5.0)]);
        let sd = stat(RowStatistic::StdDev)[0].unwrap();
        assert!((sd - (32.0f64 / 7.0).sqrt()).abs() < 1e-14);
        assert_eq!(stat(RowStatistic::Median), vec![Some(4.5)]);
        assert_eq!(stat(RowStatistic::Range), vec![Some(7.0)]);
        assert_eq!(stat(RowStatistic::Sum), vec![Some(40.0)]);
        // İkinci satırın tamamı eksik: sayım 0, eksik 8.
        assert_eq!(stat(RowStatistic::Count), vec![Some(8.0), Some(0.0)]);
        assert_eq!(stat(RowStatistic::Missing), vec![Some(0.0), Some(8.0)]);
    }

    #[test]
    fn standardize_matches_scipy_zscore() {
        // Referans: scipy.stats.zscore([2, 4, 4, 4, 5, 5, 7, 9], ddof=1)
        // → (x − 5) / 2.138089935299395
        let mut ws = Worksheet::new("ws1", "S");
        let x = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        ws.columns.push(Column::numeric(
            "x",
            "X",
            x.iter().map(|v| Some(*v)).collect(),
        ));
        let r = run(
            &ws,
            DataOp::Standardize {
                column: id("x"),
                method: Standardization::ZScore,
                name: "Z".into(),
            },
        );
        for (z, v) in num(&r.worksheet, 1).iter().zip(x) {
            assert!((z.unwrap() - (v - 5.0) / 2.138089935299395).abs() < 1e-14);
        }
        let r = run(
            &ws,
            DataOp::Standardize {
                column: id("x"),
                method: Standardization::Range01,
                name: "Z".into(),
            },
        );
        assert_eq!(num(&r.worksheet, 1)[0], Some(0.0));
        assert_eq!(num(&r.worksheet, 1)[7], Some(1.0));
    }

    #[test]
    fn indicators_and_rank_columns() {
        let ws = sheet();
        let r = run(&ws, DataOp::Indicators { column: id("g") });
        let w = &r.worksheet;
        // Düzeyler Türk alfabesiyle: Akşam, çarşı, Gece, ılık.
        let names: Vec<&str> = w.columns[2..].iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Vardiya_Akşam",
                "Vardiya_çarşı",
                "Vardiya_Gece",
                "Vardiya_ılık"
            ]
        );
        assert_eq!(num(w, 4), [1.0, 0.0, 0.0, 1.0, 0.0].map(Some).to_vec());
        let k = run(
            &ws,
            DataOp::Rank {
                column: id("x"),
                name: "Sıra".into(),
            },
        );
        assert_eq!(
            num(&k.worksheet, 2),
            vec![Some(1.5), Some(3.0), None, Some(1.5), Some(4.0)]
        );
    }

    #[test]
    fn delete_columns_and_errors() {
        let ws = sheet();
        let r = run(
            &ws,
            DataOp::DeleteColumns {
                columns: vec![id("x")],
            },
        );
        assert_eq!(r.worksheet.columns.len(), 1);
        let e = apply(
            &ws,
            &Transform {
                op: DataOp::Rank {
                    column: id("g"),
                    name: "R".into(),
                },
                id_seed: "n".into(),
                decimal: Decimal::Dot,
            },
        );
        assert!(matches!(e, Err(StatError::WrongColumnType { .. })));
    }

    #[test]
    fn serde_shape() {
        let t: Transform = serde_json::from_str(
            r#"{"op":{"op":"sort","keys":[{"column":"x","descending":true}]},"id_seed":"s","decimal":"comma"}"#,
        )
        .unwrap();
        assert_eq!(t.decimal, Decimal::Comma);
        assert!(matches!(t.op, DataOp::Sort { .. }));
    }
}
