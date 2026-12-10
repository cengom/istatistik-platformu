//! Çalışma sayfası veri modeli.
//!
//! Veri sütun tabanlıdır: her sütunun tek bir türü vardır (sayı, metin, tarih).
//! Eksik değer `None` ile gösterilir; sayısal sütunda `NaN` hiçbir zaman
//! eksik değer anlamında kullanılmaz.
//!
//! Her sütun ve sayfa kalıcı bir kimlik (`ColumnId`, `WorksheetId`) taşır.
//! Analiz tanımları ve ileride DMAIC proje öğeleri (CTQ, X listesi, kontrol
//! planı) sütunlara ada göre değil bu kimliğe göre bağlanır; kullanıcı sütunu
//! yeniden adlandırsa da bağ kopmaz.

use serde::{Deserialize, Serialize};

use crate::error::{StatError, StatResult};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ColumnId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WorksheetId(pub String);

/// Sütun verisi. Tarihler, 1970-01-01'den bu yana gün sayısı olarak tutulur
/// (saat bileşeni gerektiğinde ayrı bir tür eklenecek).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "values", rename_all = "snake_case")]
pub enum ColumnData {
    Numeric(Vec<Option<f64>>),
    Text(Vec<Option<String>>),
    Date(Vec<Option<i32>>),
}

impl ColumnData {
    pub fn len(&self) -> usize {
        match self {
            ColumnData::Numeric(v) => v.len(),
            ColumnData::Text(v) => v.len(),
            ColumnData::Date(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            ColumnData::Numeric(_) => "numeric",
            ColumnData::Text(_) => "text",
            ColumnData::Date(_) => "date",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Column {
    pub id: ColumnId,
    pub name: String,
    /// Birim (ör. "mm"); raporlarda ve eksen etiketlerinde kullanılır.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Kullanıcının serbest açıklaması.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub data: ColumnData,
}

impl Column {
    pub fn numeric(
        id: impl Into<String>,
        name: impl Into<String>,
        values: Vec<Option<f64>>,
    ) -> Self {
        Self {
            id: ColumnId(id.into()),
            name: name.into(),
            unit: None,
            description: None,
            data: ColumnData::Numeric(values),
        }
    }

    pub fn text(
        id: impl Into<String>,
        name: impl Into<String>,
        values: Vec<Option<String>>,
    ) -> Self {
        Self {
            id: ColumnId(id.into()),
            name: name.into(),
            unit: None,
            description: None,
            data: ColumnData::Text(values),
        }
    }

    /// Sayısal sütunun ham değerleri (eksikler dahil).
    pub fn as_numeric(&self) -> StatResult<&[Option<f64>]> {
        match &self.data {
            ColumnData::Numeric(v) => Ok(v),
            _ => Err(StatError::WrongColumnType {
                id: self.id.0.clone(),
                expected: "numeric".into(),
            }),
        }
    }

    /// Sayısal sütunun eksik olmayan değerleri.
    pub fn numeric_values(&self) -> StatResult<Vec<f64>> {
        Ok(self.as_numeric()?.iter().flatten().copied().collect())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Worksheet {
    pub id: WorksheetId,
    pub name: String,
    pub columns: Vec<Column>,
}

impl Worksheet {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: WorksheetId(id.into()),
            name: name.into(),
            columns: Vec::new(),
        }
    }

    /// En uzun sütunun satır sayısı (sütunlar farklı uzunlukta olabilir).
    pub fn row_count(&self) -> usize {
        self.columns.iter().map(|c| c.data.len()).max().unwrap_or(0)
    }

    pub fn column(&self, id: &ColumnId) -> StatResult<&Column> {
        self.columns
            .iter()
            .find(|c| &c.id == id)
            .ok_or_else(|| StatError::ColumnNotFound { id: id.0.clone() })
    }

    pub fn column_mut(&mut self, id: &ColumnId) -> StatResult<&mut Column> {
        self.columns
            .iter_mut()
            .find(|c| &c.id == id)
            .ok_or_else(|| StatError::ColumnNotFound { id: id.0.clone() })
    }

    /// İki (veya daha çok) sayısal sütundan, hiçbirinde eksik olmayan satırları
    /// alır (listwise deletion). Regresyon ve korelasyon bunu kullanır.
    pub fn complete_rows(&self, ids: &[ColumnId]) -> StatResult<Vec<Vec<f64>>> {
        let cols: Vec<&[Option<f64>]> = ids
            .iter()
            .map(|id| self.column(id).and_then(|c| c.as_numeric()))
            .collect::<StatResult<_>>()?;
        let n = cols.iter().map(|c| c.len()).min().unwrap_or(0);
        let mut out: Vec<Vec<f64>> = vec![Vec::with_capacity(n); cols.len()];
        for row in 0..n {
            if cols.iter().all(|c| c[row].is_some()) {
                for (j, c) in cols.iter().enumerate() {
                    out[j].push(c[row].unwrap());
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_rows_drops_missing() {
        let mut ws = Worksheet::new("ws1", "Sayfa 1");
        ws.columns.push(Column::numeric(
            "c1",
            "X",
            vec![Some(1.0), None, Some(3.0), Some(4.0)],
        ));
        ws.columns.push(Column::numeric(
            "c2",
            "Y",
            vec![Some(2.0), Some(5.0), None, Some(8.0)],
        ));
        let rows = ws
            .complete_rows(&[ColumnId("c1".into()), ColumnId("c2".into())])
            .unwrap();
        assert_eq!(rows, vec![vec![1.0, 4.0], vec![2.0, 8.0]]);
    }

    #[test]
    fn serde_roundtrip() {
        let c = Column::numeric("c1", "Çap", vec![Some(1.5), None]);
        let json = serde_json::to_string(&c).unwrap();
        assert!(json.contains("\"type\":\"numeric\""));
        let back: Column = serde_json::from_str(&json).unwrap();
        assert_eq!(c, back);
    }
}
