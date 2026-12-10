//! Proje dosyası modeli.
//!
//! Bir proje; çalışma sayfalarını, yapılan analizlerin **tanımlarını** ve
//! sonuçlarını tek dosyada tutar. Analiz tanımı saklandığı için her sonuç
//! aynı veriyle yeniden üretilebilir (denetimde "bu Cpk nasıl hesaplandı?"
//! sorusunun cevabı dosyanın içindedir).
//!
//! `improvement` alanı, F2'de gelecek süreç iyileştirme (DMAIC, 8D, DMADV...)
//! katmanı için şimdiden ayrılmıştır. F1'de boş kalır; ama veri modeli baştan
//! buna göre kurulduğu için sonradan dosya biçimini kırmadan eklenir.

use serde::{Deserialize, Serialize};

use crate::data::{ColumnId, Worksheet, WorksheetId};
use crate::descriptive::{self, Summary};
use crate::error::{StatError, StatResult};
use crate::regression::{self, LinearModel, RegressionResult};

/// Dosya biçimi sürümü. Biçim değiştiğinde artırılır ve okuma tarafında
/// eski sürümden yeniye dönüştürme yazılır.
pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AnalysisId(pub String);

/// Belirli bir sayfadaki belirli bir sütuna kalıcı başvuru.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ColumnRef {
    pub worksheet: WorksheetId,
    pub column: ColumnId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub format_version: u32,
    pub title: String,
    /// ISO 8601 zaman damgaları. Motor saate erişmez; değerleri arayüz verir.
    pub created_at: String,
    pub modified_at: String,
    pub worksheets: Vec<Worksheet>,
    pub analyses: Vec<AnalysisRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub improvement: Option<ImprovementProject>,
}

impl Project {
    pub fn new(title: impl Into<String>, now: impl Into<String>) -> Self {
        let now = now.into();
        Self {
            format_version: FORMAT_VERSION,
            title: title.into(),
            created_at: now.clone(),
            modified_at: now,
            worksheets: Vec::new(),
            analyses: Vec::new(),
            improvement: None,
        }
    }

    pub fn worksheet(&self, id: &WorksheetId) -> StatResult<&Worksheet> {
        self.worksheets
            .iter()
            .find(|w| &w.id == id)
            .ok_or_else(|| StatError::InvalidArgument {
                name: format!("worksheet {}", id.0),
            })
    }
}

/// Bir analizin tanımı: hangi sayfa, hangi sütunlar, hangi seçenekler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AnalysisSpec {
    Descriptive {
        worksheet: WorksheetId,
        columns: Vec<ColumnId>,
    },
    Regression {
        worksheet: WorksheetId,
        response: ColumnId,
        predictors: Vec<ColumnId>,
        intercept: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnSummary {
    pub column: ColumnId,
    pub name: String,
    pub summary: Summary,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AnalysisOutput {
    Descriptive { columns: Vec<ColumnSummary> },
    Regression { result: RegressionResult },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisRecord {
    pub id: AnalysisId,
    pub created_at: String,
    pub spec: AnalysisSpec,
    /// Hesaplanan sonuç. Veri değişirse `spec` yeniden çalıştırılarak
    /// güncellenir.
    pub output: AnalysisOutput,
}

impl AnalysisSpec {
    /// Tanımı projedeki güncel veri üzerinde çalıştırır.
    pub fn run(&self, project: &Project) -> StatResult<AnalysisOutput> {
        match self {
            AnalysisSpec::Descriptive { worksheet, columns } => {
                let ws = project.worksheet(worksheet)?;
                let columns = columns
                    .iter()
                    .map(|id| {
                        let col = ws.column(id)?;
                        Ok(ColumnSummary {
                            column: id.clone(),
                            name: col.name.clone(),
                            summary: descriptive::summarize(col.as_numeric()?)?,
                        })
                    })
                    .collect::<StatResult<_>>()?;
                Ok(AnalysisOutput::Descriptive { columns })
            }
            AnalysisSpec::Regression {
                worksheet,
                response,
                predictors,
                intercept,
            } => {
                let ws = project.worksheet(worksheet)?;
                let mut ids = vec![response.clone()];
                ids.extend(predictors.iter().cloned());
                let rows = ws.complete_rows(&ids)?;
                let model = LinearModel {
                    y: &rows[0],
                    predictors: rows[1..].iter().map(|c| c.as_slice()).collect(),
                    intercept: *intercept,
                };
                Ok(AnalysisOutput::Regression {
                    result: regression::fit(&model)?,
                })
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Süreç iyileştirme katmanı (F2). Taslak: alanlar F2 tasarımında netleşecek.
// ---------------------------------------------------------------------------

/// İyileştirme projesinin yol haritası.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "name", rename_all = "snake_case")]
pub enum Roadmap {
    Dmaic,
    Dmadv,
    EightD,
    Kaizen,
    A3,
    Pdca,
    Custom(String),
}

/// Kritik kalite özelliği (CTQ). Projenin Y değişkeni.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ctq {
    pub id: String,
    pub name: String,
    /// Bu CTQ'yu ölçen veri sütunu (Ölç fazında bağlanır).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<ColumnRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lsl: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usl: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

/// Bir fazın durumu ve kanıtları.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Phase {
    /// Yol haritasına göre faz anahtarı (ör. "define", "measure").
    pub key: String,
    /// Bu faza kanıt olarak bağlanan analizler.
    #[serde(default)]
    pub evidence: Vec<AnalysisId>,
    /// Faz kapısı onaylandı mı?
    #[serde(default)]
    pub gate_approved: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImprovementProject {
    pub roadmap: Roadmap,
    #[serde(default)]
    pub ctqs: Vec<Ctq>,
    /// Analiz fazında aday nedenler (X'ler).
    #[serde(default)]
    pub candidate_xs: Vec<ColumnRef>,
    #[serde(default)]
    pub phases: Vec<Phase>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Column;

    fn sample_project() -> Project {
        let mut p = Project::new("Deneme", "2026-12-10T20:00:00Z");
        let mut ws = Worksheet::new("ws1", "Sayfa 1");
        ws.columns.push(Column::numeric(
            "x",
            "Sıcaklık",
            vec![Some(1.0), Some(2.0), Some(3.0), Some(4.0), Some(5.0)],
        ));
        ws.columns.push(Column::numeric(
            "y",
            "Ağırlık",
            vec![Some(2.1), Some(3.9), Some(6.2), Some(7.8), None],
        ));
        p.worksheets.push(ws);
        p
    }

    #[test]
    fn run_descriptive_spec() {
        let p = sample_project();
        let spec = AnalysisSpec::Descriptive {
            worksheet: WorksheetId("ws1".into()),
            columns: vec![ColumnId("y".into())],
        };
        let AnalysisOutput::Descriptive { columns } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(columns[0].summary.n, 4);
        assert_eq!(columns[0].summary.n_missing, 1);
    }

    #[test]
    fn run_regression_spec_drops_missing_rows() {
        let p = sample_project();
        let spec = AnalysisSpec::Regression {
            worksheet: WorksheetId("ws1".into()),
            response: ColumnId("y".into()),
            predictors: vec![ColumnId("x".into())],
            intercept: true,
        };
        let AnalysisOutput::Regression { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.n, 4);
    }

    #[test]
    fn project_roundtrip_with_improvement_layer() {
        let mut p = sample_project();
        p.improvement = Some(ImprovementProject {
            roadmap: Roadmap::Dmaic,
            ctqs: vec![Ctq {
                id: "ctq1".into(),
                name: "Parça ağırlığı".into(),
                column: Some(ColumnRef {
                    worksheet: WorksheetId("ws1".into()),
                    column: ColumnId("y".into()),
                }),
                target: Some(5.0),
                lsl: Some(4.5),
                usl: Some(5.5),
                unit: Some("g".into()),
            }],
            candidate_xs: vec![],
            phases: vec![],
        });
        let json = serde_json::to_string_pretty(&p).unwrap();
        let back: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
    }

    #[test]
    fn older_file_without_improvement_loads() {
        let json = r#"{"format_version":1,"title":"x","created_at":"t","modified_at":"t","worksheets":[],"analyses":[]}"#;
        let p: Project = serde_json::from_str(json).unwrap();
        assert!(p.improvement.is_none());
    }
}
