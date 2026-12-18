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

use crate::agreement;
use crate::anova::{self, GageOptions, GageResult, OneWayResult};
use crate::calculator;
use crate::categorical::{
    self, ContingencyResult, GoodnessOfFitResult, ProportionMethod, ProportionTestResult,
};
use crate::correlation::{self, CorrelationMethod, CorrelationResult};
use crate::data::{ColumnId, Worksheet, WorksheetId};
use crate::descriptive::Histogram;
use crate::descriptive::{self, Summary};
use crate::distfit;
use crate::doe::{self, FactorData, FactorialResult};
use crate::error::{StatError, StatResult};
use crate::fitted_line::{self, FittedLineResult};
use crate::gage_type1;
use crate::glm::{self, GlmResult};
use crate::graphs::{self, BoxPlot, ParetoResult, ProbabilityPlot};
use crate::hypothesis::{self, Alternative, TestResult};
use crate::linearity;
use crate::logistic;
use crate::multivari::{self, MultiVariResult};
use crate::nonparametric;
use crate::optimize::{self, OptimizerResult, ResponseGoal};
use crate::outlier;
use crate::power;
use crate::regression::{self, LinearModel, RegressionResult};
use crate::rsm::{self, RsmResult};
use crate::run_chart::{self, RunChartResult};
use crate::spc::attribute_capability;
use crate::spc::attributes::{self, AttributeChart, AttributeChartResult};
use crate::spc::capability::{
    self, CapabilityResult, CapabilityTransform, DistributionCapability, SpecLimits,
};
use crate::spc::charts::{self, KnownParameters, SeriesKind, Subgrouping};
use crate::spc::tests::TestSettings;
use crate::spc::time_weighted;
use crate::spc::{ControlChartResult, SigmaMethod};
use crate::stepwise::{self, SelectionMethod, SelectionResult};
use crate::tolerance::{self, ToleranceResult};

/// Dosya biçimi sürümü. Biçim değiştiğinde artırılır ve okuma tarafında
/// eski sürümden yeniye dönüştürme yazılır.
pub const FORMAT_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AnalysisId(pub String);

/// Eski biçimdeki dosyayı adım adım güncel biçime getirir. Biçim değiştiğinde
/// buraya `version → version + 1` dönüşümü eklenir.
fn migrate(value: serde_json::Value, version: u32) -> StatResult<serde_json::Value> {
    match version {
        0 => Err(StatError::InvalidFile {
            message: "format_version 0".into(),
        }),
        // 1 → 2: kontrol grafiği serileri nokta listesinden sütun biçimine.
        1 => {
            let mut value = value;
            compact_legacy_series(&mut value)?;
            Ok(value)
        }
        // 2 güncel sürüm; dönüşüm gerekmez.
        _ => Ok(value),
    }
}

/// Biçim 1'deki `{kind, points: [{value, center, lcl, ucl, size,
/// failed_tests}]}` serilerini bulup biçim 2'ye ([`CompactSeries`]) çevirir.
///
/// [`CompactSeries`]: crate::spc::charts::CompactSeries
fn compact_legacy_series(value: &mut serde_json::Value) -> StatResult<()> {
    use serde_json::Value;
    match value {
        Value::Object(map) => {
            let legacy = map.len() == 2
                && map.contains_key("kind")
                && map
                    .get("points")
                    .and_then(Value::as_array)
                    .is_some_and(|ps| {
                        ps.first().is_none_or(|p| {
                            p.get("failed_tests").is_some() && p.get("ucl").is_some()
                        })
                    });
            if legacy {
                let old: charts::LegacySeries =
                    serde_json::from_value(Value::Object(std::mem::take(map))).map_err(|e| {
                        StatError::InvalidFile {
                            message: e.to_string(),
                        }
                    })?;
                *value = serde_json::to_value(charts::ChartSeries::from(old))
                    .expect("series is always serializable");
            } else {
                for v in map.values_mut() {
                    compact_legacy_series(v)?;
                }
            }
        }
        // Sayı dizilerinin içine inmeye gerek yok.
        Value::Array(items) if items.first().is_some_and(|v| v.is_object() || v.is_array()) => {
            for v in items {
                compact_legacy_series(v)?;
            }
        }
        _ => {}
    }
    Ok(())
}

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

    /// Dosyaya yazılacak JSON metni.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("project is always serializable")
    }

    /// Proje dosyasını okur. Eski biçimler [`migrate`] ile güncel biçime
    /// dönüştürülür; daha yeni biçimler reddedilir.
    pub fn from_json(text: &str) -> StatResult<Project> {
        let invalid = |e: serde_json::Error| StatError::InvalidFile {
            message: e.to_string(),
        };
        let value: serde_json::Value = serde_json::from_str(text).map_err(invalid)?;
        let version = value
            .get("format_version")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| StatError::InvalidFile {
                message: "format_version missing".into(),
            })? as u32;
        if version > FORMAT_VERSION {
            return Err(StatError::UnsupportedFormat {
                found: version,
                supported: FORMAT_VERSION,
            });
        }
        let mut project: Project =
            serde_json::from_value(migrate(value, version)?).map_err(invalid)?;
        project.format_version = FORMAT_VERSION;
        Ok(project)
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
    /// Korelasyon matrisi (Pearson ya da Spearman), ikili silme.
    Correlation {
        worksheet: WorksheetId,
        columns: Vec<ColumnId>,
        #[serde(default)]
        method: CorrelationMethod,
        #[serde(default = "default_confidence")]
        confidence: f64,
    },
    Descriptive {
        worksheet: WorksheetId,
        columns: Vec<ColumnId>,
    },
    /// Uydurulmuş doğru grafiği (tek tahminci, polinom derecesi 1–3).
    FittedLine {
        worksheet: WorksheetId,
        response: ColumnId,
        predictor: ColumnId,
        #[serde(default = "default_order")]
        order: usize,
        #[serde(default = "default_confidence")]
        confidence: f64,
    },
    Regression {
        worksheet: WorksheetId,
        response: ColumnId,
        predictors: Vec<ColumnId>,
        intercept: bool,
    },
    /// Normal ve parametrik olmayan tolerans aralıkları.
    ToleranceInterval {
        worksheet: WorksheetId,
        column: ColumnId,
        /// Kapsanacak kitle oranı P.
        #[serde(default = "default_confidence")]
        proportion: f64,
        #[serde(default = "default_confidence")]
        confidence: f64,
    },
    /// Adımsal/ileri/geri tahminci seçimi (sabitli model).
    StepwiseRegression {
        worksheet: WorksheetId,
        response: ColumnId,
        predictors: Vec<ColumnId>,
        method: SelectionMethod,
        #[serde(default = "default_alpha_step")]
        alpha_enter: f64,
        #[serde(default = "default_alpha_step")]
        alpha_remove: f64,
    },
    /// Çalışma grafiği ve rastgele olmayan desen testleri.
    RunChart {
        worksheet: WorksheetId,
        column: ColumnId,
        #[serde(default = "default_order")]
        subgroup_size: usize,
    },
    /// İkili lojistik regresyon: iki düzeyli yanıt, sayısal tahminciler.
    LogisticRegression {
        worksheet: WorksheetId,
        response: ColumnId,
        /// Olay (1) kabul edilen yanıt düzeyi; verilmezse sıralamada sonuncu.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        event: Option<String>,
        predictors: Vec<ColumnId>,
        #[serde(default = "default_confidence")]
        confidence: f64,
    },
    ControlChart {
        worksheet: WorksheetId,
        column: ColumnId,
        chart: ChartType,
        subgroup: SubgroupSpec,
        #[serde(default)]
        known: KnownParameters,
        #[serde(default)]
        tests: TestSettings,
    },
    /// Gruplar arası/içi kontrol grafikleri (I-MR-R ya da I-MR-S).
    BetweenWithinChart {
        worksheet: WorksheetId,
        column: ColumnId,
        subgroup: SubgroupSpec,
        /// Alt grup içi grafik: `range` (R̄ ile σ) ya da `std_dev` (S̄ ile σ).
        within: BetweenWithinDispersion,
        #[serde(default)]
        tests: TestSettings,
    },
    /// Zaman ağırlıklı kontrol grafiği (EWMA ya da CUSUM).
    TimeWeightedChart {
        worksheet: WorksheetId,
        column: ColumnId,
        subgroup: SubgroupSpec,
        chart: time_weighted::TimeWeighted,
        #[serde(default)]
        known: KnownParameters,
    },
    Capability {
        worksheet: WorksheetId,
        column: ColumnId,
        subgroup: SubgroupSpec,
        spec: SpecLimits,
        #[serde(default = "default_within_method")]
        within_method: SigmaMethod,
        #[serde(default, skip_serializing_if = "CapabilityTransform::is_none")]
        transform: CapabilityTransform,
    },
    /// Yeterlilik özet raporu: kontrol grafiği (alt grup büyüklüğüne göre
    /// I-MR, X̄-R ya da X̄-S), yeterlilik (grafikle aynı σ_içi yöntemi) ve
    /// normal olasılık grafiği tek çıktıda.
    CapabilityReport {
        worksheet: WorksheetId,
        column: ColumnId,
        subgroup: SubgroupSpec,
        spec: SpecLimits,
    },
    /// Olasılık dağılımı hesaplayıcı; çalışma sayfası gerekmez.
    DistributionCalculator {
        distribution: calculator::CalcDistribution,
        mode: calculator::CalcMode,
        values: Vec<f64>,
    },
    /// Grubbs aykırı değer testi.
    OutlierTest {
        worksheet: WorksheetId,
        column: ColumnId,
        #[serde(default)]
        side: outlier::OutlierSide,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
    /// Dağılım tanılama: normal, lognormal ve Weibull uyumu yan yana.
    DistributionIdentification {
        worksheet: WorksheetId,
        column: ColumnId,
    },
    /// Normal dışı dağılımla (Weibull, lognormal) süreç yeterliliği, yüzdelik yöntemi.
    DistributionCapability {
        worksheet: WorksheetId,
        column: ColumnId,
        spec: SpecLimits,
        distribution: distfit::Distribution,
    },
    /// Nitelik kontrol grafiği (P, NP, C, U).
    AttributeChart {
        worksheet: WorksheetId,
        chart: AttributeChart,
        /// Kusurlu (P, NP) ya da kusur (C, U) sayıları.
        counts: ColumnId,
        /// Örneklem büyüklüğü; C grafiğinde gerekmez.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<SampleSize>,
        #[serde(default = "attributes::attribute_test_defaults")]
        tests: TestSettings,
    },
    /// Nitelik verisi için süreç yeterliliği (binom ya da Poisson).
    AttributeCapability {
        worksheet: WorksheetId,
        distribution: attribute_capability::AttributeDistribution,
        /// Kusurlu (binom) ya da kusur (Poisson) sayıları.
        counts: ColumnId,
        size: SampleSize,
        #[serde(default = "default_confidence")]
        confidence: f64,
        /// Hedef oran (binom) ya da birim başına kusur (Poisson).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<f64>,
        #[serde(default = "attributes::attribute_test_defaults")]
        tests: TestSettings,
    },
    /// Kutu grafiği: birkaç sütun yan yana ya da tek sütun gruplara göre.
    BoxPlot {
        worksheet: WorksheetId,
        columns: Vec<ColumnId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group: Option<ColumnId>,
    },
    Histogram {
        worksheet: WorksheetId,
        column: ColumnId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bins: Option<usize>,
    },
    /// Bireysel değer grafiği: sütunlar ya da tek sütun ve grup.
    IndividualValuePlot {
        worksheet: WorksheetId,
        columns: Vec<ColumnId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group: Option<ColumnId>,
    },
    /// Aralık grafiği: grup ortalamaları ve t güven aralıkları.
    IntervalPlot {
        worksheet: WorksheetId,
        columns: Vec<ColumnId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group: Option<ColumnId>,
        #[serde(default = "default_confidence")]
        confidence: f64,
    },
    /// Zaman serisi grafiği: sütunlar satır sırasıyla, isteğe bağlı zaman
    /// etiketi sütunu.
    TimeSeriesPlot {
        worksheet: WorksheetId,
        columns: Vec<ColumnId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        time: Option<ColumnId>,
    },
    /// Olasılık dağılım grafiği (çalışma sayfası gerekmez).
    DistributionPlot {
        distribution: calculator::CalcDistribution,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shade: Option<calculator::Shade>,
    },
    /// Grafiksel özet: tanımlayıcılar, histogram, kutu, normallik ve güven
    /// aralıkları tek çıktıda.
    GraphicalSummary {
        worksheet: WorksheetId,
        column: ColumnId,
        #[serde(default = "default_confidence")]
        confidence: f64,
    },
    /// Çubuk grafiği: kategori başına sayı, toplam ya da ortalama.
    BarChart {
        worksheet: WorksheetId,
        category: ColumnId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<ColumnId>,
        #[serde(default)]
        statistic: graphs::CategoryStatistic,
    },
    /// Pasta grafiği: kategori başına sayı ya da değer toplamı.
    PieChart {
        worksheet: WorksheetId,
        category: ColumnId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<ColumnId>,
    },
    /// Serpme grafiği (isteğe bağlı grup ve en küçük kareler doğrusu).
    ScatterPlot {
        worksheet: WorksheetId,
        x: ColumnId,
        y: ColumnId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group: Option<ColumnId>,
        #[serde(default)]
        fit_line: bool,
    },
    /// Niteliklere göre kabul örneklemesi: plan oluşturma ya da karşılaştırma.
    AcceptanceSampling {
        plan: crate::acceptance::AcceptanceSpec,
    },
    /// Değişkenlere göre kabul örneklemesi: plan oluşturma ya da karşılaştırma.
    AcceptanceVariables {
        plan: crate::acceptance_var::VarAcceptanceSpec,
    },
    /// Değişkenlere göre kabul örneklemesi: ölçülen örneklemle lot kararı.
    AcceptanceVariablesJudge {
        worksheet: WorksheetId,
        column: ColumnId,
        k: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lsl: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        usl: Option<f64>,
        /// Biliniyorsa süreç standart sapması.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sigma: Option<f64>,
    },
    /// Neden-sonuç (balık kılçığı) diyagramı: her sütun bir ana dal, dolu
    /// hücreler o dalın nedenleri.
    CauseEffect {
        worksheet: WorksheetId,
        branches: Vec<ColumnId>,
        effect: String,
    },
    /// Tek değişkenli say tablosu (her sütun için ayrı tablo).
    Tally {
        worksheet: WorksheetId,
        columns: Vec<ColumnId>,
    },
    /// Pareto grafiği. `counts` yoksa her satır bir olay sayılır.
    Pareto {
        worksheet: WorksheetId,
        labels: ColumnId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        counts: Option<ColumnId>,
        /// Birikimli yüzde bu değere ulaşınca kalanlar "Diğer"de birleşir.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        combine_after: Option<f64>,
        #[serde(default = "default_other_label")]
        other_label: String,
    },
    /// Normal olasılık grafiği (Anderson-Darling testiyle).
    ProbabilityPlot {
        worksheet: WorksheetId,
        column: ColumnId,
    },
    /// Tek yönlü ANOVA; yanıt ve faktör (düzey etiketleri) ayrı sütunlarda.
    OneWayAnova {
        worksheet: WorksheetId,
        response: ColumnId,
        factor: ColumnId,
        #[serde(default = "default_confidence")]
        confidence: f64,
        /// Dunnett karşılaştırmaları için kontrol düzeyi.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        control: Option<String>,
    },
    /// k grubun varyans eşitliği (Bartlett, Levene); yanıt ve faktör sütunları.
    EqualVariances {
        worksheet: WorksheetId,
        response: ColumnId,
        factor: ColumnId,
        #[serde(default = "default_confidence")]
        confidence: f64,
    },
    /// İki yönlü ANOVA (çaprazlı, sabit etkili); etkileşim isteğe bağlı.
    TwoWayAnova {
        worksheet: WorksheetId,
        response: ColumnId,
        factor_a: ColumnId,
        factor_b: ColumnId,
        #[serde(default = "default_true")]
        interaction: bool,
        #[serde(default = "default_confidence")]
        confidence: f64,
    },
    /// Öznitelik uyuşma analizi (uzun biçim: parça, değerlendirici, karar).
    AttributeAgreement {
        worksheet: WorksheetId,
        part: ColumnId,
        appraiser: ColumnId,
        rating: ColumnId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        standard: Option<ColumnId>,
        #[serde(default = "default_confidence")]
        confidence: f64,
    },
    /// Çaprazlı Gage R&R (ANOVA yöntemi).
    GageRr {
        worksheet: WorksheetId,
        measurement: ColumnId,
        part: ColumnId,
        operator: ColumnId,
        #[serde(default)]
        options: GageOptions,
    },
    /// Tip 1 ölçüm cihazı çalışması (Cg, Cgk).
    GageType1 {
        worksheet: WorksheetId,
        measurement: ColumnId,
        options: gage_type1::Type1Options,
    },
    /// Ölçüm sistemi doğrusallık ve sapma çalışması.
    GageLinearity {
        worksheet: WorksheetId,
        reference: ColumnId,
        measurement: ColumnId,
        #[serde(default)]
        options: linearity::LinearityOptions,
    },
    HypothesisTest {
        worksheet: WorksheetId,
        test: HypothesisSpec,
        #[serde(default)]
        alternative: Alternative,
        #[serde(default = "default_confidence")]
        confidence: f64,
    },
    /// Parametrik olmayan testler (Mann-Whitney, Wilcoxon, Kruskal-Wallis).
    Nonparametric {
        worksheet: WorksheetId,
        test: NonparametricSpec,
        #[serde(default)]
        alternative: Alternative,
    },
    /// Güç ve örneklem büyüklüğü (t testleri); çalışma sayfası gerekmez.
    PowerSampleSize {
        test: power::PowerTest,
        /// t testleri ve ANOVA için standart sapma (oranlarda kullanılmaz).
        #[serde(default = "default_sigma")]
        sigma: f64,
        /// Oran testlerinde hipotez oranı p₀ ya da karşılaştırma oranı p₂.
        #[serde(default = "default_baseline")]
        baseline: f64,
        /// Tek yönlü ANOVA'da grup sayısı.
        #[serde(default = "default_levels")]
        levels: usize,
        #[serde(default = "default_alpha")]
        alpha: f64,
        #[serde(default)]
        alternative: Alternative,
        solve: power::PowerSolve,
    },
    /// Oran testi; özet veriyle (olay ve deneme sayıları).
    ProportionTest {
        test: ProportionSpec,
        #[serde(default)]
        alternative: Alternative,
        #[serde(default = "default_confidence")]
        confidence: f64,
    },
    /// Ki-kare bağımsızlık testi.
    ChiSquareIndependence {
        worksheet: WorksheetId,
        data: ContingencySpec,
    },
    /// Ki-kare uyum iyiliği testi; gözlenen sayılar bir sütunda.
    GoodnessOfFit {
        worksheet: WorksheetId,
        observed: ColumnId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        categories: Option<ColumnId>,
        /// Sıfır hipotezindeki oranlar; yoksa eşit oranlar.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        proportions: Option<ColumnId>,
    },
    /// İki düzeyli faktöriyel deneyin analizi. Faktör sütunları kodsuz
    /// düzeyleri içerir; merkez noktaları otomatik tanınır.
    /// Yanıt yüzeyi: tam ikinci derece model (sayısal faktörler).
    ResponseSurface {
        worksheet: WorksheetId,
        response: ColumnId,
        factors: Vec<ColumnId>,
    },
    /// Çok değişkenli (multi-vari) grafik: 1–3 iç içe faktör, dıştan içe.
    MultiVari {
        worksheet: WorksheetId,
        response: ColumnId,
        factors: Vec<ColumnId>,
    },
    /// Genel doğrusal model: kategorik faktörler (etki kodlu), isteğe bağlı
    /// iki faktörlü etkileşimler ve kovaryatlar; Tip III KT.
    GeneralLinearModel {
        worksheet: WorksheetId,
        response: ColumnId,
        #[serde(default)]
        factors: Vec<ColumnId>,
        #[serde(default)]
        covariates: Vec<ColumnId>,
        #[serde(default)]
        interactions: bool,
    },
    /// Her yanıt için ikinci derece model; `goals[i]` `responses[i]` içindir.
    ResponseOptimizer {
        worksheet: WorksheetId,
        responses: Vec<ColumnId>,
        goals: Vec<ResponseGoal>,
        factors: Vec<ColumnId>,
    },
    Factorial {
        worksheet: WorksheetId,
        response: ColumnId,
        factors: Vec<ColumnId>,
        /// Modeldeki en yüksek etkileşim derecesi; yoksa tüm etkileşimler.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_order: Option<usize>,
        #[serde(default = "default_alpha")]
        alpha: f64,
    },
}

/// Oran testinin türü ve özet verisi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProportionSpec {
    One {
        events: u64,
        trials: u64,
        p0: f64,
        #[serde(default)]
        method: ProportionMethod,
    },
    Two {
        events1: u64,
        trials1: u64,
        events2: u64,
        trials2: u64,
        #[serde(default)]
        diff0: f64,
        /// z testinde birleştirilmiş oran (yalnız `diff0 = 0` iken).
        #[serde(default = "default_true")]
        pooled: bool,
    },
}

fn default_true() -> bool {
    true
}

/// Ki-kare bağımsızlık testinin verisi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum ContingencySpec {
    /// Özet tablo: her sütun bir kategori, satırlar diğer değişkenin
    /// düzeyleri; satır adları isteğe bağlı bir etiket sütunundan.
    Table {
        columns: Vec<ColumnId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        row_labels: Option<ColumnId>,
    },
    /// Ham veri: her satır bir gözlem, iki kategorik sütun.
    Raw { rows: ColumnId, columns: ColumnId },
}

fn default_within_method() -> SigmaMethod {
    SigmaMethod::Pooled
}

fn default_other_label() -> String {
    "Diğer".into()
}

fn default_sigma() -> f64 {
    1.0
}

fn default_baseline() -> f64 {
    0.5
}

fn default_levels() -> usize {
    3
}

fn default_alpha() -> f64 {
    0.05
}

fn default_order() -> usize {
    1
}

/// Adımsal seçimde yaygın ekleme/çıkarma eşiği.
fn default_alpha_step() -> f64 {
    0.15
}

fn default_confidence() -> f64 {
    0.95
}

/// Hangi hipotez testinin hangi sütunlara uygulanacağı. İki örneklemli
/// testlerde her örneklem ayrı bir sütundadır; eksik değerler atılır
/// (eşleştirilmiş testte satır bazında).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HypothesisSpec {
    OneSampleT {
        column: ColumnId,
        mu0: f64,
    },
    OneSampleZ {
        column: ColumnId,
        mu0: f64,
        sigma: f64,
    },
    TwoSampleT {
        first: ColumnId,
        second: ColumnId,
        #[serde(default)]
        diff0: f64,
        #[serde(default)]
        equal_variances: bool,
    },
    PairedT {
        first: ColumnId,
        second: ColumnId,
        #[serde(default)]
        diff0: f64,
    },
    OneVariance {
        column: ColumnId,
        sigma0: f64,
    },
    TwoVariances {
        first: ColumnId,
        second: ColumnId,
    },
    /// Anderson-Darling normallik testi.
    Normality {
        column: ColumnId,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BetweenWithinDispersion {
    Range,
    StdDev,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartType {
    /// Bireysel değerler ve hareketli açıklık.
    IMr,
    XbarR,
    XbarS,
}

/// Nitelik grafiklerinde örneklem büyüklüğü.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum SampleSize {
    Constant { size: f64 },
    Column { column: ColumnId },
}

/// Alt grupların nasıl oluşturulacağı.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum SubgroupSpec {
    /// Art arda `size` satır bir alt grup (1 = bireysel değerler).
    Size { size: usize },
    /// Bu sütundaki ardışık eşit değerler bir alt grup.
    Column { column: ColumnId },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnSummary {
    pub column: ColumnId,
    pub name: String,
    pub summary: Summary,
}

/// Yeterlilik raporunun "son alt gruplar" grafiğinde gösterilen alt grup sayısı.
pub const REPORT_LAST_SUBGROUPS: usize = 25;

/// Raporda bir alt grubun sırası (1'den) ve değerleri.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LastSubgroup {
    pub index: usize,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AnalysisOutput {
    Correlation {
        result: CorrelationResult,
    },
    Descriptive {
        columns: Vec<ColumnSummary>,
    },
    FittedLine {
        result: Box<FittedLineResult>,
    },
    Regression {
        result: RegressionResult,
    },
    StepwiseRegression {
        result: Box<SelectionResult>,
    },
    ToleranceInterval {
        result: ToleranceResult,
    },
    RunChart {
        result: RunChartResult,
    },
    LogisticRegression {
        result: Box<logistic::LogisticResult>,
        /// Olay (1) ve referans (0) düzeyleri.
        event: String,
        reference: String,
    },
    ControlChart {
        result: ControlChartResult,
    },
    TimeWeightedChart {
        result: time_weighted::TimeWeightedResult,
    },
    BetweenWithinChart {
        result: charts::BetweenWithinResult,
    },
    Capability {
        result: Box<CapabilityResult>,
    },
    CapabilityReport {
        chart: ChartType,
        control: ControlChartResult,
        capability: Box<CapabilityResult>,
        probability: ProbabilityPlot,
        /// Son (en çok [`REPORT_LAST_SUBGROUPS`]) alt grubun değerleri.
        #[serde(default)]
        last_subgroups: Vec<LastSubgroup>,
        /// Yeterlilik grafiği: σ_içi ve σ_genel ile ±3σ aralıkları.
        #[serde(default)]
        spread: Option<capability::CapabilitySpread>,
    },
    Nonparametric {
        result: nonparametric::NonparametricResult,
    },
    DistributionCalculator {
        result: calculator::CalcResult,
    },
    OutlierTest {
        result: outlier::GrubbsResult,
        /// Sınanan değerin çalışma sayfasındaki satırı (0'dan).
        row: usize,
        /// Nokta grafiği için kullanılan değerler.
        #[serde(default)]
        values: Vec<f64>,
    },
    PowerSampleSize {
        result: power::PowerResult,
    },
    HypothesisTest {
        result: TestResult,
    },
    OneWayAnova {
        result: OneWayResult,
    },
    TwoWayAnova {
        result: Box<anova::TwoWayResult>,
    },
    EqualVariances {
        result: anova::EqualVariancesResult,
    },
    DistributionCapability {
        result: Box<DistributionCapability>,
    },
    DistributionIdentification {
        result: Box<distfit::Identification>,
    },
    AttributeAgreement {
        result: Box<agreement::AttributeAgreementResult>,
    },
    AttributeChart {
        result: AttributeChartResult,
    },
    AttributeCapability {
        result: Box<attribute_capability::AttributeCapabilityResult>,
    },
    BoxPlot {
        result: BoxPlot,
    },
    Histogram {
        result: Histogram,
    },
    IndividualValuePlot {
        result: graphs::IndividualValuePlot,
    },
    IntervalPlot {
        result: graphs::IntervalPlot,
    },
    ScatterPlot {
        result: graphs::ScatterPlot,
    },
    BarChart {
        result: graphs::CategoryChart,
    },
    GraphicalSummary {
        result: Box<graphs::GraphicalSummary>,
    },
    TimeSeriesPlot {
        result: graphs::TimeSeriesPlot,
    },
    DistributionPlot {
        result: calculator::DistPlot,
    },
    PieChart {
        result: graphs::CategoryChart,
    },
    Pareto {
        result: ParetoResult,
    },
    Tally {
        result: Vec<categorical::TallyTable>,
    },
    AcceptanceSampling {
        result: crate::acceptance::AcceptanceResult,
    },
    AcceptanceVariables {
        result: crate::acceptance_var::VarAcceptanceResult,
    },
    AcceptanceVariablesJudge {
        result: crate::acceptance_var::VarJudgement,
    },
    CauseEffect {
        result: graphs::CauseEffect,
    },
    ProbabilityPlot {
        result: ProbabilityPlot,
    },
    GageRr {
        result: Box<GageResult>,
    },
    GageLinearity {
        result: linearity::LinearityResult,
    },
    GageType1 {
        result: gage_type1::Type1Result,
    },
    ProportionTest {
        result: ProportionTestResult,
    },
    ChiSquareIndependence {
        result: ContingencyResult,
    },
    GoodnessOfFit {
        result: GoodnessOfFitResult,
    },
    ResponseSurface {
        result: Box<RsmResult>,
    },
    ResponseOptimizer {
        result: Box<OptimizerResult>,
    },
    GeneralLinearModel {
        result: Box<GlmResult>,
    },
    MultiVari {
        result: MultiVariResult,
    },
    Factorial {
        result: Box<FactorialResult>,
    },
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
            AnalysisSpec::RunChart {
                worksheet,
                column,
                subgroup_size,
            } => {
                let ws = project.worksheet(worksheet)?;
                let x: Vec<f64> = ws
                    .column(column)?
                    .as_numeric()?
                    .iter()
                    .flatten()
                    .copied()
                    .collect();
                Ok(AnalysisOutput::RunChart {
                    result: run_chart::run_chart(&x, *subgroup_size)?,
                })
            }
            AnalysisSpec::FittedLine {
                worksheet,
                response,
                predictor,
                order,
                confidence,
            } => {
                let ws = project.worksheet(worksheet)?;
                let y = ws.column(response)?.as_numeric()?;
                let x = ws.column(predictor)?.as_numeric()?;
                let (xs, ys): (Vec<f64>, Vec<f64>) = x
                    .iter()
                    .zip(y)
                    .filter_map(|(a, b)| Some(((*a)?, (*b)?)))
                    .unzip();
                Ok(AnalysisOutput::FittedLine {
                    result: Box::new(fitted_line::fitted_line(&xs, &ys, *order, *confidence)?),
                })
            }
            AnalysisSpec::Correlation {
                worksheet,
                columns,
                method,
                confidence,
            } => {
                let ws = project.worksheet(worksheet)?;
                let cols = columns
                    .iter()
                    .map(|id| Ok(ws.column(id)?.as_numeric()?.to_vec()))
                    .collect::<StatResult<Vec<_>>>()?;
                Ok(AnalysisOutput::Correlation {
                    result: correlation::correlation(&cols, *method, *confidence)?,
                })
            }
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
            AnalysisSpec::ToleranceInterval {
                worksheet,
                column,
                proportion,
                confidence,
            } => {
                let ws = project.worksheet(worksheet)?;
                let x: Vec<f64> = ws
                    .column(column)?
                    .as_numeric()?
                    .iter()
                    .flatten()
                    .copied()
                    .collect();
                Ok(AnalysisOutput::ToleranceInterval {
                    result: tolerance::tolerance_interval(&x, *proportion, *confidence)?,
                })
            }
            AnalysisSpec::StepwiseRegression {
                worksheet,
                response,
                predictors,
                method,
                alpha_enter,
                alpha_remove,
            } => {
                let ws = project.worksheet(worksheet)?;
                let mut ids = vec![response.clone()];
                ids.extend(predictors.iter().cloned());
                let rows = ws.complete_rows(&ids)?;
                Ok(AnalysisOutput::StepwiseRegression {
                    result: Box::new(stepwise::select(
                        &rows[0],
                        &rows[1..],
                        *method,
                        *alpha_enter,
                        *alpha_remove,
                    )?),
                })
            }
            AnalysisSpec::LogisticRegression {
                worksheet,
                response,
                event,
                predictors,
                confidence,
            } => {
                let ws = project.worksheet(worksheet)?;
                if predictors.is_empty() {
                    return Err(StatError::NotEnoughData { needed: 1, got: 0 });
                }
                let resp = labels(ws, response)?;
                let xs = predictors
                    .iter()
                    .map(|id| Ok(ws.column(id)?.as_numeric()?.to_vec()))
                    .collect::<StatResult<Vec<_>>>()?;
                let mut levels: Vec<String> = resp.iter().flatten().cloned().collect();
                levels.sort_by(|a, b| match (a.parse::<f64>(), b.parse::<f64>()) {
                    (Ok(x), Ok(y)) => x.total_cmp(&y),
                    _ => a.cmp(b),
                });
                levels.dedup();
                if levels.len() != 2 {
                    return Err(StatError::InvalidArgument {
                        name: format!(
                            "response must have exactly 2 levels, found {}",
                            levels.len()
                        ),
                    });
                }
                let event = event.clone().unwrap_or_else(|| levels[1].clone());
                let reference = match levels.iter().find(|l| **l != event) {
                    Some(r) if levels.contains(&event) => r.clone(),
                    _ => {
                        return Err(StatError::InvalidArgument {
                            name: "event level not in response".into(),
                        });
                    }
                };
                let mut y = Vec::new();
                let mut cols: Vec<Vec<f64>> = vec![Vec::new(); xs.len()];
                for (i, label) in resp.iter().enumerate() {
                    let Some(label) = label else { continue };
                    let row: Option<Vec<f64>> =
                        xs.iter().map(|c| c.get(i).copied().flatten()).collect();
                    if let Some(row) = row {
                        y.push(if *label == event { 1.0 } else { 0.0 });
                        for (c, v) in cols.iter_mut().zip(row) {
                            c.push(v);
                        }
                    }
                }
                Ok(AnalysisOutput::LogisticRegression {
                    result: Box::new(logistic::logistic_regression(&y, &cols, *confidence)?),
                    event,
                    reference,
                })
            }
            AnalysisSpec::TimeWeightedChart {
                worksheet,
                column,
                subgroup,
                chart,
                known,
            } => {
                let ws = project.worksheet(worksheet)?;
                let groups = subgroups(ws, column, subgroup)?;
                Ok(AnalysisOutput::TimeWeightedChart {
                    result: time_weighted::time_weighted_chart(&groups, *chart, *known)?,
                })
            }
            AnalysisSpec::ControlChart {
                worksheet,
                column,
                chart,
                subgroup,
                known,
                tests,
            } => {
                let ws = project.worksheet(worksheet)?;
                let groups = subgroups(ws, column, subgroup)?;
                let result = match chart {
                    ChartType::IMr => {
                        if groups.iter().any(|g| g.len() != 1) {
                            return Err(StatError::InvalidArgument {
                                name: "subgroup size must be 1".into(),
                            });
                        }
                        let x: Vec<f64> = groups.into_iter().flatten().collect();
                        charts::individuals_moving_range(&x, *known, tests)?
                    }
                    ChartType::XbarR => charts::xbar_chart(
                        &groups,
                        SeriesKind::Range,
                        SigmaMethod::RBar,
                        *known,
                        tests,
                    )?,
                    ChartType::XbarS => charts::xbar_chart(
                        &groups,
                        SeriesKind::StdDev,
                        SigmaMethod::SBar,
                        *known,
                        tests,
                    )?,
                };
                Ok(AnalysisOutput::ControlChart { result })
            }
            AnalysisSpec::BetweenWithinChart {
                worksheet,
                column,
                subgroup,
                within,
                tests,
            } => {
                let ws = project.worksheet(worksheet)?;
                let groups = subgroups(ws, column, subgroup)?;
                let (kind, method) = match within {
                    BetweenWithinDispersion::Range => (SeriesKind::Range, SigmaMethod::RBar),
                    BetweenWithinDispersion::StdDev => (SeriesKind::StdDev, SigmaMethod::SBar),
                };
                Ok(AnalysisOutput::BetweenWithinChart {
                    result: charts::between_within(&groups, kind, method, tests)?,
                })
            }
            AnalysisSpec::CapabilityReport {
                worksheet,
                column,
                subgroup,
                spec,
            } => {
                let ws = project.worksheet(worksheet)?;
                let groups = subgroups(ws, column, subgroup)?;
                let size = groups.iter().map(|g| g.len()).max().unwrap_or(1);
                let skip = groups.len().saturating_sub(REPORT_LAST_SUBGROUPS);
                let last_subgroups = groups
                    .into_iter()
                    .enumerate()
                    .skip(skip)
                    .map(|(i, values)| LastSubgroup {
                        index: i + 1,
                        values,
                    })
                    .collect();
                let (chart, method) = match size {
                    1 => (ChartType::IMr, SigmaMethod::AverageMovingRange),
                    2..=8 => (ChartType::XbarR, SigmaMethod::RBar),
                    _ => (ChartType::XbarS, SigmaMethod::SBar),
                };
                let control = match (AnalysisSpec::ControlChart {
                    worksheet: worksheet.clone(),
                    column: column.clone(),
                    chart,
                    subgroup: subgroup.clone(),
                    known: KnownParameters::default(),
                    tests: TestSettings::default(),
                })
                .run(project)?
                {
                    AnalysisOutput::ControlChart { result } => result,
                    _ => unreachable!("control chart output"),
                };
                let capability = match (AnalysisSpec::Capability {
                    worksheet: worksheet.clone(),
                    column: column.clone(),
                    subgroup: subgroup.clone(),
                    spec: *spec,
                    within_method: method,
                    transform: CapabilityTransform::default(),
                })
                .run(project)?
                {
                    AnalysisOutput::Capability { result } => result,
                    _ => unreachable!("capability output"),
                };
                let probability = match (AnalysisSpec::ProbabilityPlot {
                    worksheet: worksheet.clone(),
                    column: column.clone(),
                })
                .run(project)?
                {
                    AnalysisOutput::ProbabilityPlot { result } => result,
                    _ => unreachable!("probability plot output"),
                };
                let spread = Some(capability::capability_spread(&capability));
                Ok(AnalysisOutput::CapabilityReport {
                    chart,
                    control,
                    capability,
                    probability,
                    last_subgroups,
                    spread,
                })
            }
            AnalysisSpec::Capability {
                worksheet,
                column,
                subgroup,
                spec,
                within_method,
                transform,
            } => {
                let ws = project.worksheet(worksheet)?;
                let groups = subgroups(ws, column, subgroup)?;
                Ok(AnalysisOutput::Capability {
                    result: Box::new(capability::transformed_capability(
                        &groups,
                        *spec,
                        *within_method,
                        *transform,
                    )?),
                })
            }
            AnalysisSpec::AttributeChart {
                worksheet,
                chart,
                counts,
                size,
                tests,
            } => {
                let ws = project.worksheet(worksheet)?;
                let (c, n) = count_columns(ws, counts, size.as_ref())?;
                Ok(AnalysisOutput::AttributeChart {
                    result: attributes::attribute_chart(*chart, &c, n.as_deref(), tests)?,
                })
            }
            AnalysisSpec::AttributeCapability {
                worksheet,
                distribution,
                counts,
                size,
                confidence,
                target,
                tests,
            } => {
                let ws = project.worksheet(worksheet)?;
                let (c, n) = count_columns(ws, counts, Some(size))?;
                let n = n.unwrap_or_default();
                Ok(AnalysisOutput::AttributeCapability {
                    result: Box::new(attribute_capability::attribute_capability(
                        *distribution,
                        &c,
                        &n,
                        *confidence,
                        *target,
                        tests,
                    )?),
                })
            }
            AnalysisSpec::IndividualValuePlot {
                worksheet,
                columns,
                group,
            } => {
                let ws = project.worksheet(worksheet)?;
                let groups = column_groups(ws, columns, group.as_ref())?;
                Ok(AnalysisOutput::IndividualValuePlot {
                    result: graphs::individual_value(&groups)?,
                })
            }
            AnalysisSpec::IntervalPlot {
                worksheet,
                columns,
                group,
                confidence,
            } => {
                let ws = project.worksheet(worksheet)?;
                let groups = column_groups(ws, columns, group.as_ref())?;
                Ok(AnalysisOutput::IntervalPlot {
                    result: graphs::interval_plot(&groups, *confidence)?,
                })
            }
            AnalysisSpec::TimeSeriesPlot {
                worksheet,
                columns,
                time,
            } => {
                let ws = project.worksheet(worksheet)?;
                if columns.is_empty() {
                    return Err(StatError::NotEnoughData { needed: 1, got: 0 });
                }
                let series = columns
                    .iter()
                    .map(|id| {
                        let c = ws.column(id)?;
                        Ok(graphs::TimeSeries {
                            name: c.name.clone(),
                            values: c.as_numeric()?.to_vec(),
                        })
                    })
                    .collect::<StatResult<Vec<_>>>()?;
                if series.iter().all(|s| s.values.iter().all(Option::is_none)) {
                    return Err(StatError::NotEnoughData { needed: 1, got: 0 });
                }
                let labels = match time {
                    Some(t) => Some(
                        labels(ws, t)?
                            .into_iter()
                            .map(Option::unwrap_or_default)
                            .collect(),
                    ),
                    None => None,
                };
                Ok(AnalysisOutput::TimeSeriesPlot {
                    result: graphs::TimeSeriesPlot { series, labels },
                })
            }
            AnalysisSpec::DistributionPlot {
                distribution,
                shade,
            } => Ok(AnalysisOutput::DistributionPlot {
                result: calculator::distribution_plot(*distribution, *shade)?,
            }),
            AnalysisSpec::GraphicalSummary {
                worksheet,
                column,
                confidence,
            } => {
                let ws = project.worksheet(worksheet)?;
                let x: Vec<f64> = ws
                    .column(column)?
                    .as_numeric()?
                    .iter()
                    .flatten()
                    .copied()
                    .collect();
                Ok(AnalysisOutput::GraphicalSummary {
                    result: Box::new(graphs::graphical_summary(&x, *confidence)?),
                })
            }
            AnalysisSpec::BarChart {
                worksheet,
                category,
                value,
                statistic,
            } => {
                let ws = project.worksheet(worksheet)?;
                let l = labels(ws, category)?;
                let v = value
                    .as_ref()
                    .map(|c| ws.column(c)?.as_numeric())
                    .transpose()?;
                Ok(AnalysisOutput::BarChart {
                    result: graphs::category_chart(&l, v, *statistic)?,
                })
            }
            AnalysisSpec::PieChart {
                worksheet,
                category,
                value,
            } => {
                let ws = project.worksheet(worksheet)?;
                let l = labels(ws, category)?;
                let v = value
                    .as_ref()
                    .map(|c| ws.column(c)?.as_numeric())
                    .transpose()?;
                let statistic = if v.is_some() {
                    graphs::CategoryStatistic::Sum
                } else {
                    graphs::CategoryStatistic::Count
                };
                let result = graphs::category_chart(&l, v, statistic)?;
                if result.categories.iter().any(|c| c.value < 0.0) {
                    return Err(StatError::InvalidArgument {
                        name: "pie chart needs non-negative values".into(),
                    });
                }
                Ok(AnalysisOutput::PieChart { result })
            }
            AnalysisSpec::ScatterPlot {
                worksheet,
                x,
                y,
                group,
                fit_line,
            } => {
                let ws = project.worksheet(worksheet)?;
                let cx = ws.column(x)?;
                let cy = ws.column(y)?;
                let gl = group.as_ref().map(|g| labels(ws, g)).transpose()?;
                let (mut xs, mut ys, mut gs) = (Vec::new(), Vec::new(), Vec::new());
                for (i, (a, b)) in cx
                    .as_numeric()?
                    .iter()
                    .zip(cy.as_numeric()?.iter())
                    .enumerate()
                {
                    let (Some(a), Some(b)) = (a, b) else { continue };
                    let label = match &gl {
                        Some(l) => match l.get(i).cloned().flatten() {
                            Some(v) => Some(v),
                            None => continue,
                        },
                        None => None,
                    };
                    xs.push(*a);
                    ys.push(*b);
                    if let Some(l) = label {
                        gs.push(l);
                    }
                }
                Ok(AnalysisOutput::ScatterPlot {
                    result: graphs::scatter(
                        [&cx.name, &cy.name],
                        xs,
                        ys,
                        gl.map(|_| gs),
                        *fit_line,
                    )?,
                })
            }
            AnalysisSpec::BoxPlot {
                worksheet,
                columns,
                group,
            } => {
                let ws = project.worksheet(worksheet)?;
                if columns.is_empty() {
                    return Err(StatError::NotEnoughData { needed: 1, got: 0 });
                }
                let boxes = column_groups(ws, columns, group.as_ref())?
                    .iter()
                    .map(|(name, x)| graphs::box_stats(name, x))
                    .collect::<StatResult<Vec<_>>>()?;
                Ok(AnalysisOutput::BoxPlot {
                    result: BoxPlot { boxes },
                })
            }
            AnalysisSpec::Histogram {
                worksheet,
                column,
                bins,
            } => {
                let ws = project.worksheet(worksheet)?;
                let x: Vec<f64> = ws
                    .column(column)?
                    .as_numeric()?
                    .iter()
                    .flatten()
                    .copied()
                    .collect();
                Ok(AnalysisOutput::Histogram {
                    result: descriptive::histogram(&x, *bins)?,
                })
            }
            AnalysisSpec::AcceptanceSampling { plan } => Ok(AnalysisOutput::AcceptanceSampling {
                result: crate::acceptance::run(plan)?,
            }),
            AnalysisSpec::AcceptanceVariables { plan } => Ok(AnalysisOutput::AcceptanceVariables {
                result: crate::acceptance_var::run(plan)?,
            }),
            AnalysisSpec::AcceptanceVariablesJudge {
                worksheet,
                column,
                k,
                lsl,
                usl,
                sigma,
            } => {
                let ws = project.worksheet(worksheet)?;
                let x: Vec<f64> = ws
                    .column(column)?
                    .as_numeric()?
                    .iter()
                    .flatten()
                    .copied()
                    .collect();
                Ok(AnalysisOutput::AcceptanceVariablesJudge {
                    result: crate::acceptance_var::judge(&x, *k, *lsl, *usl, *sigma)?,
                })
            }
            AnalysisSpec::CauseEffect {
                worksheet,
                branches,
                effect,
            } => {
                let ws = project.worksheet(worksheet)?;
                let cols = branches
                    .iter()
                    .map(|c| ws.column(c))
                    .collect::<StatResult<Vec<_>>>()?;
                Ok(AnalysisOutput::CauseEffect {
                    result: graphs::cause_effect(effect, &cols)?,
                })
            }
            AnalysisSpec::Tally { worksheet, columns } => {
                let ws = project.worksheet(worksheet)?;
                if columns.is_empty() {
                    return Err(StatError::InvalidArgument {
                        name: "columns".into(),
                    });
                }
                let result = columns
                    .iter()
                    .map(|c| categorical::tally(ws.column(c)?))
                    .collect::<StatResult<_>>()?;
                Ok(AnalysisOutput::Tally { result })
            }
            AnalysisSpec::Pareto {
                worksheet,
                labels: label_col,
                counts,
                combine_after,
                other_label,
            } => {
                let ws = project.worksheet(worksheet)?;
                let result = match counts {
                    Some(c) => {
                        let (v, l) = labelled_values(ws, c, label_col)?;
                        graphs::pareto(&l, Some(&v), *combine_after, other_label)?
                    }
                    None => {
                        let l: Vec<String> = labels(ws, label_col)?.into_iter().flatten().collect();
                        graphs::pareto(&l, None, *combine_after, other_label)?
                    }
                };
                Ok(AnalysisOutput::Pareto { result })
            }
            AnalysisSpec::DistributionCapability {
                worksheet,
                column,
                spec,
                distribution,
            } => {
                let ws = project.worksheet(worksheet)?;
                let x: Vec<f64> = ws
                    .column(column)?
                    .as_numeric()?
                    .iter()
                    .flatten()
                    .copied()
                    .collect();
                Ok(AnalysisOutput::DistributionCapability {
                    result: Box::new(capability::distribution_capability(
                        &x,
                        *spec,
                        *distribution,
                    )?),
                })
            }
            AnalysisSpec::PowerSampleSize {
                test,
                sigma,
                baseline,
                levels,
                alpha,
                alternative,
                solve,
            } => Ok(AnalysisOutput::PowerSampleSize {
                result: power::solve(
                    &power::PowerSetup {
                        test: *test,
                        sigma: *sigma,
                        baseline: *baseline,
                        levels: *levels,
                        alpha: *alpha,
                        alternative: *alternative,
                    },
                    solve,
                )?,
            }),
            AnalysisSpec::Nonparametric {
                worksheet,
                test,
                alternative,
            } => {
                let ws = project.worksheet(worksheet)?;
                let col = |id: &ColumnId| -> StatResult<Vec<f64>> {
                    Ok(ws
                        .column(id)?
                        .as_numeric()?
                        .iter()
                        .flatten()
                        .copied()
                        .collect())
                };
                let name =
                    |id: &ColumnId| ws.column(id).map(|c| c.name.clone()).unwrap_or_default();
                let result = match test {
                    NonparametricSpec::MannWhitney { column1, column2 } => {
                        nonparametric::mann_whitney(
                            &col(column1)?,
                            &col(column2)?,
                            [&name(column1), &name(column2)],
                            *alternative,
                        )?
                    }
                    NonparametricSpec::Wilcoxon { column, median0 } => nonparametric::wilcoxon(
                        &col(column)?,
                        *median0,
                        &name(column),
                        *alternative,
                    )?,
                    NonparametricSpec::WilcoxonPaired { column1, column2 } => {
                        let a = ws.column(column1)?.as_numeric()?;
                        let b = ws.column(column2)?.as_numeric()?;
                        let d: Vec<f64> = a
                            .iter()
                            .zip(b.iter())
                            .filter_map(|(x, y)| Some((*x)? - (*y)?))
                            .collect();
                        let label = format!("{} − {}", name(column1), name(column2));
                        nonparametric::wilcoxon(&d, 0.0, &label, *alternative)?
                    }
                    NonparametricSpec::KruskalWallis { response, factor } => {
                        nonparametric::kruskal_wallis(&grouped(ws, response, factor)?)?
                    }
                    NonparametricSpec::Sign { column, median0 } => nonparametric::sign_test(
                        &col(column)?,
                        *median0,
                        &name(column),
                        *alternative,
                    )?,
                    NonparametricSpec::MoodMedian { response, factor } => {
                        nonparametric::mood_median(&grouped(ws, response, factor)?)?
                    }
                    NonparametricSpec::Friedman {
                        response,
                        treatment,
                        block,
                    } => {
                        let (levels, table) = friedman_table(ws, response, treatment, block)?;
                        nonparametric::friedman(&levels, &table)?
                    }
                };
                Ok(AnalysisOutput::Nonparametric { result })
            }
            AnalysisSpec::DistributionCalculator {
                distribution,
                mode,
                values,
            } => Ok(AnalysisOutput::DistributionCalculator {
                result: calculator::calculate(*distribution, *mode, values)?,
            }),
            AnalysisSpec::OutlierTest {
                worksheet,
                column,
                side,
                alpha,
            } => {
                let ws = project.worksheet(worksheet)?;
                let (rows, x): (Vec<usize>, Vec<f64>) = ws
                    .column(column)?
                    .as_numeric()?
                    .iter()
                    .enumerate()
                    .filter_map(|(i, v)| v.map(|v| (i, v)))
                    .unzip();
                let result = outlier::grubbs(&x, *side, *alpha)?;
                let row = rows[result.index];
                Ok(AnalysisOutput::OutlierTest {
                    result,
                    row,
                    values: x,
                })
            }
            AnalysisSpec::DistributionIdentification { worksheet, column } => {
                let ws = project.worksheet(worksheet)?;
                let x: Vec<f64> = ws
                    .column(column)?
                    .as_numeric()?
                    .iter()
                    .flatten()
                    .copied()
                    .collect();
                Ok(AnalysisOutput::DistributionIdentification {
                    result: Box::new(distfit::identify(&x)?),
                })
            }
            AnalysisSpec::ProbabilityPlot { worksheet, column } => {
                let ws = project.worksheet(worksheet)?;
                let x: Vec<f64> = ws
                    .column(column)?
                    .as_numeric()?
                    .iter()
                    .flatten()
                    .copied()
                    .collect();
                Ok(AnalysisOutput::ProbabilityPlot {
                    result: graphs::normal_probability_plot(&x)?,
                })
            }
            AnalysisSpec::OneWayAnova {
                worksheet,
                response,
                factor,
                confidence,
                control,
            } => {
                let groups = grouped(project.worksheet(worksheet)?, response, factor)?;
                let mut result = anova::one_way(&groups, *confidence)?;
                if let Some(c) = control {
                    anova::add_dunnett(&mut result, &groups, c)?;
                }
                Ok(AnalysisOutput::OneWayAnova { result })
            }
            AnalysisSpec::EqualVariances {
                worksheet,
                response,
                factor,
                confidence,
            } => {
                let groups = grouped(project.worksheet(worksheet)?, response, factor)?;
                Ok(AnalysisOutput::EqualVariances {
                    result: anova::equal_variances(&groups, *confidence)?,
                })
            }
            AnalysisSpec::TwoWayAnova {
                worksheet,
                response,
                factor_a,
                factor_b,
                interaction,
                confidence,
            } => {
                let ws = project.worksheet(worksheet)?;
                let v = ws.column(response)?.as_numeric()?;
                let la = labels(ws, factor_a)?;
                let lb = labels(ws, factor_b)?;
                let (mut y, mut a, mut b) = (Vec::new(), Vec::new(), Vec::new());
                for ((v, x), z) in v.iter().zip(la).zip(lb) {
                    if let (Some(v), Some(x), Some(z)) = (*v, x, z) {
                        y.push(v);
                        a.push(x);
                        b.push(z);
                    }
                }
                Ok(AnalysisOutput::TwoWayAnova {
                    result: Box::new(anova::two_way(&y, &a, &b, *interaction, *confidence)?),
                })
            }
            AnalysisSpec::AttributeAgreement {
                worksheet,
                part,
                appraiser,
                rating,
                standard,
                confidence,
            } => {
                let ws = project.worksheet(worksheet)?;
                let lp = labels(ws, part)?;
                let la = labels(ws, appraiser)?;
                let lr = labels(ws, rating)?;
                let ls = match standard {
                    Some(c) => Some(labels(ws, c)?),
                    None => None,
                };
                let (mut p, mut a, mut r, mut st) =
                    (Vec::new(), Vec::new(), Vec::new(), Vec::new());
                for i in 0..lr.len() {
                    let s = ls.as_ref().map(|v| v[i].clone());
                    if let (Some(x), Some(y), Some(z)) = (&lp[i], &la[i], &lr[i]) {
                        if let Some(None) = s {
                            continue;
                        }
                        p.push(x.clone());
                        a.push(y.clone());
                        r.push(z.clone());
                        if let Some(Some(v)) = s {
                            st.push(v);
                        }
                    }
                }
                let std_slice = ls.as_ref().map(|_| st.as_slice());
                Ok(AnalysisOutput::AttributeAgreement {
                    result: Box::new(agreement::attribute_agreement(
                        &p,
                        &a,
                        &r,
                        std_slice,
                        *confidence,
                    )?),
                })
            }
            AnalysisSpec::GageRr {
                worksheet,
                measurement,
                part,
                operator,
                options,
            } => {
                let ws = project.worksheet(worksheet)?;
                let y = ws.column(measurement)?.as_numeric()?;
                let pl = labels(ws, part)?;
                let ol = labels(ws, operator)?;
                let (mut yy, mut pp, mut oo) = (vec![], vec![], vec![]);
                for i in 0..y.len().min(pl.len()).min(ol.len()) {
                    if let (Some(v), Some(a), Some(b)) = (y[i], &pl[i], &ol[i]) {
                        yy.push(v);
                        pp.push(a.clone());
                        oo.push(b.clone());
                    }
                }
                let result = if options.nested {
                    anova::gage_nested(&yy, &pp, &oo, *options)?
                } else {
                    anova::gage_crossed(&yy, &pp, &oo, *options)?
                };
                Ok(AnalysisOutput::GageRr {
                    result: Box::new(result),
                })
            }
            AnalysisSpec::GageType1 {
                worksheet,
                measurement,
                options,
            } => {
                let ws = project.worksheet(worksheet)?;
                let y: Vec<f64> = ws
                    .column(measurement)?
                    .as_numeric()?
                    .iter()
                    .flatten()
                    .copied()
                    .collect();
                Ok(AnalysisOutput::GageType1 {
                    result: gage_type1::gage_type1(&y, *options)?,
                })
            }
            AnalysisSpec::GageLinearity {
                worksheet,
                reference,
                measurement,
                options,
            } => {
                let ws = project.worksheet(worksheet)?;
                let r = ws.column(reference)?.as_numeric()?;
                let y = ws.column(measurement)?.as_numeric()?;
                let (rr, yy): (Vec<f64>, Vec<f64>) = r
                    .iter()
                    .zip(y.iter())
                    .filter_map(|(r, y)| Some(((*r)?, (*y)?)))
                    .unzip();
                Ok(AnalysisOutput::GageLinearity {
                    result: linearity::gage_linearity(&rr, &yy, *options)?,
                })
            }
            AnalysisSpec::HypothesisTest {
                worksheet,
                test,
                alternative,
                confidence,
            } => {
                let ws = project.worksheet(worksheet)?;
                let values = |id: &ColumnId| -> StatResult<Vec<f64>> {
                    Ok(ws
                        .column(id)?
                        .as_numeric()?
                        .iter()
                        .flatten()
                        .copied()
                        .collect())
                };
                let (alt, conf) = (*alternative, *confidence);
                let result = match test {
                    HypothesisSpec::OneSampleT { column, mu0 } => {
                        hypothesis::one_sample_t(&values(column)?, *mu0, alt, conf)?
                    }
                    HypothesisSpec::OneSampleZ { column, mu0, sigma } => {
                        hypothesis::one_sample_z(&values(column)?, *mu0, *sigma, alt, conf)?
                    }
                    HypothesisSpec::TwoSampleT {
                        first,
                        second,
                        diff0,
                        equal_variances,
                    } => hypothesis::two_sample_t(
                        &values(first)?,
                        &values(second)?,
                        *diff0,
                        *equal_variances,
                        alt,
                        conf,
                    )?,
                    HypothesisSpec::PairedT {
                        first,
                        second,
                        diff0,
                    } => {
                        let rows = ws.complete_rows(&[first.clone(), second.clone()])?;
                        hypothesis::paired_t(&rows[0], &rows[1], *diff0, alt, conf)?
                    }
                    HypothesisSpec::OneVariance { column, sigma0 } => {
                        hypothesis::one_variance(&values(column)?, *sigma0, alt, conf)?
                    }
                    HypothesisSpec::TwoVariances { first, second } => {
                        hypothesis::two_variances(&values(first)?, &values(second)?, alt, conf)?
                    }
                    HypothesisSpec::Normality { column } => {
                        hypothesis::anderson_darling(&values(column)?)?
                    }
                };
                Ok(AnalysisOutput::HypothesisTest { result })
            }
            AnalysisSpec::ResponseSurface {
                worksheet,
                response,
                factors,
            } => {
                let ws = project.worksheet(worksheet)?;
                let y = ws.column(response)?.as_numeric()?;
                let cols = factors
                    .iter()
                    .map(|c| {
                        let col = ws.column(c)?;
                        Ok((col.name.clone(), col.as_numeric()?.to_vec()))
                    })
                    .collect::<StatResult<Vec<_>>>()?;
                // Yanıtı ya da bir faktörü eksik olan satır atılır.
                let rows: Vec<usize> = (0..y.len())
                    .filter(|&i| {
                        y[i].is_some()
                            && cols.iter().all(|c| c.1.get(i).copied().flatten().is_some())
                    })
                    .collect();
                let yy: Vec<f64> = rows.iter().map(|&i| y[i].unwrap_or_default()).collect();
                let data: Vec<(String, Vec<f64>)> = cols
                    .iter()
                    .map(|(n, v)| {
                        (
                            n.clone(),
                            rows.iter().map(|&i| v[i].unwrap_or_default()).collect(),
                        )
                    })
                    .collect();
                Ok(AnalysisOutput::ResponseSurface {
                    result: Box::new(rsm::analyze_rsm(&yy, &data)?),
                })
            }
            AnalysisSpec::MultiVari {
                worksheet,
                response,
                factors,
            } => {
                let ws = project.worksheet(worksheet)?;
                let y = ws.column(response)?.as_numeric()?;
                let fl = factors
                    .iter()
                    .map(|c| Ok((ws.column(c)?.name.clone(), labels(ws, c)?)))
                    .collect::<StatResult<Vec<_>>>()?;
                let rows: Vec<usize> = (0..y.len())
                    .filter(|&i| {
                        y[i].is_some() && fl.iter().all(|f| f.1.get(i).is_some_and(|v| v.is_some()))
                    })
                    .collect();
                let yy: Vec<f64> = rows.iter().map(|&i| y[i].unwrap_or_default()).collect();
                let ff: Vec<(String, Vec<String>)> = fl
                    .iter()
                    .map(|(n, v)| {
                        (
                            n.clone(),
                            rows.iter()
                                .map(|&i| v[i].clone().unwrap_or_default())
                                .collect(),
                        )
                    })
                    .collect();
                Ok(AnalysisOutput::MultiVari {
                    result: multivari::multi_vari(&yy, &ff)?,
                })
            }
            AnalysisSpec::GeneralLinearModel {
                worksheet,
                response,
                factors,
                covariates,
                interactions,
            } => {
                let ws = project.worksheet(worksheet)?;
                let y = ws.column(response)?.as_numeric()?;
                let fl = factors
                    .iter()
                    .map(|c| Ok((ws.column(c)?.name.clone(), labels(ws, c)?)))
                    .collect::<StatResult<Vec<_>>>()?;
                let cv = covariates
                    .iter()
                    .map(|c| {
                        let col = ws.column(c)?;
                        Ok((col.name.clone(), col.as_numeric()?.to_vec()))
                    })
                    .collect::<StatResult<Vec<_>>>()?;
                // Yanıtı, bir faktörü ya da kovaryatı eksik olan satır atılır.
                let rows: Vec<usize> = (0..y.len())
                    .filter(|&i| {
                        y[i].is_some()
                            && fl.iter().all(|f| f.1.get(i).is_some_and(|v| v.is_some()))
                            && cv.iter().all(|c| c.1.get(i).copied().flatten().is_some())
                    })
                    .collect();
                let yy: Vec<f64> = rows.iter().map(|&i| y[i].unwrap_or_default()).collect();
                let ff: Vec<(String, Vec<String>)> = fl
                    .iter()
                    .map(|(n, v)| {
                        (
                            n.clone(),
                            rows.iter()
                                .map(|&i| v[i].clone().unwrap_or_default())
                                .collect(),
                        )
                    })
                    .collect();
                let cc: Vec<(String, Vec<f64>)> = cv
                    .iter()
                    .map(|(n, v)| {
                        (
                            n.clone(),
                            rows.iter().map(|&i| v[i].unwrap_or_default()).collect(),
                        )
                    })
                    .collect();
                Ok(AnalysisOutput::GeneralLinearModel {
                    result: Box::new(glm::fit_glm(&yy, &ff, &cc, *interactions)?),
                })
            }
            AnalysisSpec::ResponseOptimizer {
                worksheet,
                responses,
                goals,
                factors,
            } => {
                let ws = project.worksheet(worksheet)?;
                let named = |ids: &[ColumnId]| {
                    ids.iter()
                        .map(|c| {
                            let col = ws.column(c)?;
                            Ok((col.name.clone(), col.as_numeric()?.to_vec()))
                        })
                        .collect::<StatResult<Vec<_>>>()
                };
                let ys = named(responses)?;
                let xs = named(factors)?;
                // Herhangi bir yanıtı ya da faktörü eksik olan satır atılır;
                // tüm modeller aynı satırlarla kurulur.
                let len = ys.iter().chain(&xs).map(|c| c.1.len()).min().unwrap_or(0);
                let rows: Vec<usize> = (0..len)
                    .filter(|&i| ys.iter().chain(&xs).all(|c| c.1[i].is_some()))
                    .collect();
                let pick = |cols: &[(String, Vec<Option<f64>>)]| -> Vec<(String, Vec<f64>)> {
                    cols.iter()
                        .map(|(n, v)| {
                            (
                                n.clone(),
                                rows.iter().map(|&i| v[i].unwrap_or_default()).collect(),
                            )
                        })
                        .collect()
                };
                Ok(AnalysisOutput::ResponseOptimizer {
                    result: Box::new(optimize::optimize_responses(&pick(&ys), &pick(&xs), goals)?),
                })
            }
            AnalysisSpec::Factorial {
                worksheet,
                response,
                factors,
                max_order,
                alpha,
            } => {
                let ws = project.worksheet(worksheet)?;
                let y = ws.column(response)?.as_numeric()?;
                let cols = factors
                    .iter()
                    .map(|c| ws.column(c))
                    .collect::<StatResult<Vec<_>>>()?;
                // Yanıtı ya da bir faktörü eksik olan satır atılır.
                let rows: Vec<usize> = (0..y.len())
                    .filter(|&i| {
                        y[i].is_some()
                            && cols.iter().all(|c| match &c.data {
                                crate::data::ColumnData::Numeric(v) => {
                                    v.get(i).copied().flatten().is_some()
                                }
                                crate::data::ColumnData::Text(v) => v
                                    .get(i)
                                    .is_some_and(|x| x.as_ref().is_some_and(|s| !s.is_empty())),
                                crate::data::ColumnData::Date(_) => false,
                            })
                    })
                    .collect();
                let data = cols
                    .iter()
                    .map(|c| {
                        let d = match &c.data {
                            crate::data::ColumnData::Numeric(v) => FactorData::Numeric(
                                rows.iter().map(|&i| v[i].unwrap_or_default()).collect(),
                            ),
                            crate::data::ColumnData::Text(v) => FactorData::Text(
                                rows.iter()
                                    .map(|&i| v[i].clone().unwrap_or_default())
                                    .collect(),
                            ),
                            crate::data::ColumnData::Date(_) => {
                                return Err(StatError::WrongColumnType {
                                    id: c.id.0.clone(),
                                    expected: "numeric or text".into(),
                                });
                            }
                        };
                        Ok((c.name.clone(), d))
                    })
                    .collect::<StatResult<Vec<_>>>()?;
                let yy: Vec<f64> = rows.iter().map(|&i| y[i].unwrap_or_default()).collect();
                Ok(AnalysisOutput::Factorial {
                    result: Box::new(doe::analyze_factorial(
                        &yy,
                        &data,
                        max_order.unwrap_or(factors.len()),
                        *alpha,
                    )?),
                })
            }
            AnalysisSpec::ProportionTest {
                test,
                alternative,
                confidence,
            } => {
                let result = match test {
                    ProportionSpec::One {
                        events,
                        trials,
                        p0,
                        method,
                    } => categorical::one_proportion(
                        *events,
                        *trials,
                        *p0,
                        *method,
                        *alternative,
                        *confidence,
                    )?,
                    ProportionSpec::Two {
                        events1,
                        trials1,
                        events2,
                        trials2,
                        diff0,
                        pooled,
                    } => categorical::two_proportions(
                        *events1,
                        *trials1,
                        *events2,
                        *trials2,
                        *diff0,
                        *pooled,
                        *alternative,
                        *confidence,
                    )?,
                };
                Ok(AnalysisOutput::ProportionTest { result })
            }
            AnalysisSpec::ChiSquareIndependence { worksheet, data } => {
                let ws = project.worksheet(worksheet)?;
                let (table, rl, cl) = match data {
                    ContingencySpec::Table {
                        columns,
                        row_labels,
                    } => {
                        let cols = columns
                            .iter()
                            .map(|c| ws.column(c))
                            .collect::<StatResult<Vec<_>>>()?;
                        let values = cols
                            .iter()
                            .map(|c| c.as_numeric())
                            .collect::<StatResult<Vec<_>>>()?;
                        let names = row_labels.as_ref().map(|r| labels(ws, r)).transpose()?;
                        let mut table = Vec::new();
                        let mut rl = Vec::new();
                        for i in 0..ws.row_count() {
                            let row: Vec<Option<f64>> =
                                values.iter().map(|v| v.get(i).copied().flatten()).collect();
                            if row.iter().all(Option::is_none) {
                                continue;
                            }
                            table.push(row.into_iter().map(|v| v.unwrap_or(0.0)).collect());
                            let name = names.as_ref().and_then(|n| n.get(i).cloned().flatten());
                            rl.push(name.unwrap_or_else(|| (i + 1).to_string()));
                        }
                        let cl = cols.iter().map(|c| c.name.clone()).collect();
                        (table, rl, cl)
                    }
                    ContingencySpec::Raw { rows, columns } => {
                        let a = labels(ws, rows)?;
                        let b = labels(ws, columns)?;
                        let (a, b): (Vec<String>, Vec<String>) = a
                            .into_iter()
                            .zip(b)
                            .filter_map(|(a, b)| Some((a?, b?)))
                            .unzip();
                        let t = categorical::cross_tabulate(&a, &b)?;
                        (t.counts, t.row_labels, t.column_labels)
                    }
                };
                Ok(AnalysisOutput::ChiSquareIndependence {
                    result: categorical::chi_square_independence(table, rl, cl)?,
                })
            }
            AnalysisSpec::GoodnessOfFit {
                worksheet,
                observed,
                categories,
                proportions,
            } => {
                let ws = project.worksheet(worksheet)?;
                let o = ws.column(observed)?.as_numeric()?;
                let names = categories.as_ref().map(|c| labels(ws, c)).transpose()?;
                let props = proportions
                    .as_ref()
                    .map(|c| ws.column(c).and_then(|c| c.as_numeric()))
                    .transpose()?;
                let (mut obs, mut cats, mut ps) = (vec![], vec![], vec![]);
                for (i, v) in o.iter().enumerate() {
                    let Some(v) = v else { continue };
                    obs.push(*v);
                    let name = names.as_ref().and_then(|n| n.get(i).cloned().flatten());
                    cats.push(name.unwrap_or_else(|| (i + 1).to_string()));
                    if let Some(p) = props {
                        ps.push(p.get(i).copied().flatten().ok_or_else(|| {
                            StatError::InvalidArgument {
                                name: "missing proportion".into(),
                            }
                        })?);
                    }
                }
                Ok(AnalysisOutput::GoodnessOfFit {
                    result: categorical::chi_square_goodness_of_fit(obs, props.map(|_| ps), cats)?,
                })
            }
        }
    }
}

/// Bir sütunu alt gruplara böler; eksik değerler atılır, boş kalan alt
/// gruplar çıkarılır.
fn subgroups(ws: &Worksheet, column: &ColumnId, spec: &SubgroupSpec) -> StatResult<Vec<Vec<f64>>> {
    let values = ws.column(column)?.as_numeric()?;
    match spec {
        SubgroupSpec::Size { size } => {
            if *size == 0 {
                return Err(StatError::InvalidArgument {
                    name: "subgroup size".into(),
                });
            }
            Ok(values
                .chunks(*size)
                .map(|c| c.iter().flatten().copied().collect::<Vec<f64>>())
                .filter(|g| !g.is_empty())
                .collect())
        }
        SubgroupSpec::Column { column: label_col } => {
            let (x, l) = labelled_values(ws, column, label_col)?;
            charts::split_subgroups(&x, &Subgrouping::Labels(&l))
        }
    }
}

/// Sayım sütunu ve (varsa) örneklem büyüklükleri; sütunla verilmişse iki
/// sütunun da dolu olduğu satırlar.
fn count_columns(
    ws: &Worksheet,
    counts: &ColumnId,
    size: Option<&SampleSize>,
) -> StatResult<(Vec<f64>, Option<Vec<f64>>)> {
    let values = || -> StatResult<Vec<f64>> {
        Ok(ws
            .column(counts)?
            .as_numeric()?
            .iter()
            .flatten()
            .copied()
            .collect())
    };
    Ok(match size {
        Some(SampleSize::Column { column }) => {
            let rows = ws.complete_rows(&[counts.clone(), column.clone()])?;
            let mut it = rows.into_iter();
            (it.next().unwrap_or_default(), it.next())
        }
        Some(SampleSize::Constant { size }) => {
            let c = values()?;
            let n = vec![*size; c.len()];
            (c, Some(n))
        }
        None => (values()?, None),
    })
}

/// Bir sütunun değerlerini düzey etiketi olarak okur (metin, sayı ya da tarih).
fn labels(ws: &Worksheet, column: &ColumnId) -> StatResult<Vec<Option<String>>> {
    Ok(match &ws.column(column)?.data {
        crate::data::ColumnData::Text(v) => v.clone(),
        crate::data::ColumnData::Numeric(v) => v.iter().map(|x| x.map(|x| x.to_string())).collect(),
        crate::data::ColumnData::Date(v) => v.iter().map(|x| x.map(|x| x.to_string())).collect(),
    })
}

/// Parametrik olmayan testin veri düzeni.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NonparametricSpec {
    /// İki bağımsız örneklem, ayrı sütunlarda.
    MannWhitney {
        column1: ColumnId,
        column2: ColumnId,
    },
    /// Tek örneklem medyan testi.
    Wilcoxon {
        column: ColumnId,
        #[serde(default)]
        median0: f64,
    },
    /// Eşleştirilmiş: d = sütun1 − sütun2; ikisi de dolu satırlar.
    WilcoxonPaired {
        column1: ColumnId,
        column2: ColumnId,
    },
    /// k grup: yanıt ve faktör sütunları.
    KruskalWallis {
        response: ColumnId,
        factor: ColumnId,
    },
    /// Tek örneklem işaret testi.
    Sign {
        column: ColumnId,
        #[serde(default)]
        median0: f64,
    },
    /// k grup için Mood medyan testi: yanıt ve faktör sütunları.
    MoodMedian {
        response: ColumnId,
        factor: ColumnId,
    },
    /// Friedman: yanıt, işlem ve blok sütunları; her (blok, işlem) hücresinde
    /// bir gözlem.
    Friedman {
        response: ColumnId,
        treatment: ColumnId,
        block: ColumnId,
    },
}

/// Grafikler için gruplar: grup sütunu yoksa her sütun bir grup (adıyla),
/// varsa tek sütun grup düzeylerine bölünür (ilk görülme sırasıyla). Boş
/// gruplar atlanır.
fn column_groups(
    ws: &Worksheet,
    columns: &[ColumnId],
    group: Option<&ColumnId>,
) -> StatResult<Vec<(String, Vec<f64>)>> {
    if columns.is_empty() {
        return Err(StatError::NotEnoughData { needed: 1, got: 0 });
    }
    let mut out = Vec::new();
    match group {
        None => {
            for id in columns {
                let col = ws.column(id)?;
                let x: Vec<f64> = col.as_numeric()?.iter().flatten().copied().collect();
                out.push((col.name.clone(), x));
            }
        }
        Some(g) => {
            if columns.len() != 1 {
                return Err(StatError::InvalidArgument {
                    name: "grouped graph needs exactly one column".into(),
                });
            }
            let x = ws.column(&columns[0])?.as_numeric()?;
            let labels = labels(ws, g)?;
            let mut levels: Vec<String> = Vec::new();
            for l in labels.iter().flatten() {
                if !levels.contains(l) {
                    levels.push(l.clone());
                }
            }
            for level in levels {
                let v: Vec<f64> = x
                    .iter()
                    .zip(&labels)
                    .filter_map(|(v, l)| match (v, l) {
                        (Some(v), Some(l)) if *l == level => Some(*v),
                        _ => None,
                    })
                    .collect();
                if !v.is_empty() {
                    out.push((level, v));
                }
            }
        }
    }
    Ok(out)
}

/// Friedman tablosu: işlem düzeyleri (ilk görülme sırasıyla) ve her blok
/// için işlem sırasında yanıtlar. Eksik ya da yinelenen hücre hatadır.
fn friedman_table(
    ws: &Worksheet,
    response: &ColumnId,
    treatment: &ColumnId,
    block: &ColumnId,
) -> StatResult<(Vec<String>, Vec<Vec<f64>>)> {
    let y = ws.column(response)?.as_numeric()?;
    let tr = labels(ws, treatment)?;
    let bl = labels(ws, block)?;
    let mut levels: Vec<String> = Vec::new();
    let mut blocks: Vec<String> = Vec::new();
    let mut cells: Vec<(usize, usize, f64)> = Vec::new();
    for ((v, t), b) in y.iter().zip(&tr).zip(&bl) {
        let (Some(v), Some(t), Some(b)) = (v, t, b) else {
            continue;
        };
        let j = match levels.iter().position(|l| l == t) {
            Some(j) => j,
            None => {
                levels.push(t.clone());
                levels.len() - 1
            }
        };
        let i = match blocks.iter().position(|l| l == b) {
            Some(i) => i,
            None => {
                blocks.push(b.clone());
                blocks.len() - 1
            }
        };
        cells.push((i, j, *v));
    }
    let mut table = vec![vec![f64::NAN; levels.len()]; blocks.len()];
    for (i, j, v) in cells {
        if !table[i][j].is_nan() {
            return Err(StatError::InvalidArgument {
                name: "more than one value in a block and treatment cell".into(),
            });
        }
        table[i][j] = v;
    }
    if table.iter().flatten().any(|v| v.is_nan()) {
        return Err(StatError::InvalidArgument {
            name: "missing value in a block and treatment cell".into(),
        });
    }
    Ok((levels, table))
}

/// Yanıtı faktör düzeylerine göre gruplar (ilk görülme sırasıyla).
fn grouped(
    ws: &Worksheet,
    response: &ColumnId,
    factor: &ColumnId,
) -> StatResult<Vec<(String, Vec<f64>)>> {
    let (y, l) = labelled_values(ws, response, factor)?;
    let mut groups: Vec<(String, Vec<f64>)> = Vec::new();
    for (v, label) in y.into_iter().zip(l) {
        match groups.iter_mut().find(|g| g.0 == label) {
            Some(g) => g.1.push(v),
            None => groups.push((label, vec![v])),
        }
    }
    Ok(groups)
}

/// Sayısal sütun ve etiket sütunu; ikisinden birinde eksik olan satırlar atılır.
fn labelled_values(
    ws: &Worksheet,
    values: &ColumnId,
    label_col: &ColumnId,
) -> StatResult<(Vec<f64>, Vec<String>)> {
    let v = ws.column(values)?.as_numeric()?;
    let l = labels(ws, label_col)?;
    Ok(v.iter()
        .zip(l.iter())
        .filter_map(|(v, l)| Some(((*v)?, l.clone()?)))
        .unzip())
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

    fn ws_text(p: &mut Project, id: &str, values: [&str; 5]) {
        p.worksheets[0].columns.push(Column::text(
            id,
            id,
            values.iter().map(|s| Some(s.to_string())).collect(),
        ));
    }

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
    fn time_series_spec_keeps_gaps_and_labels() {
        // Eksik gözlem `None` olarak kalır (çizgi kesilir); etiket sütunu metne çevrilir.
        let mut p = sample_project();
        ws_text(&mut p, "t", ["Oca", "Şub", "Mar", "Nis", "May"]);
        let json =
            r#"{"kind":"time_series_plot","worksheet":"ws1","columns":["x","y"],"time":"t"}"#;
        let spec: AnalysisSpec = serde_json::from_str(json).unwrap();
        let AnalysisOutput::TimeSeriesPlot { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.series.len(), 2);
        assert_eq!(result.series[1].name, "Ağırlık");
        assert_eq!(result.series[1].values[4], None);
        assert_eq!(result.labels.as_ref().unwrap()[1], "Şub");
        let empty = AnalysisSpec::TimeSeriesPlot {
            worksheet: WorksheetId("ws1".into()),
            columns: vec![],
            time: None,
        };
        assert!(empty.run(&p).is_err());
    }

    #[test]
    fn distribution_plot_spec_from_json_runs() {
        // P(Z ≥ 1,96) = 0,024997895148220435 (SciPy norm.sf(1.96)).
        let p = sample_project();
        let json = r#"{"kind":"distribution_plot","distribution":{"type":"normal","mean":0,"std_dev":1},
            "shade":{"type":"right","x":1.96}}"#;
        let spec: AnalysisSpec = serde_json::from_str(json).unwrap();
        let AnalysisOutput::DistributionPlot { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert!((result.probability.unwrap() - 0.024997895148220435).abs() < 1e-9);
        assert_eq!(result.points.len(), 241);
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
    fn hypothesis_spec_from_json_runs() {
        // Arayüzün gönderdiği biçim; eşleştirilmiş testte eksik satır atılır.
        let p = sample_project();
        let json = r#"{"kind":"hypothesis_test","worksheet":"ws1",
            "test":{"type":"paired_t","first":"x","second":"y","diff0":0},
            "alternative":"two_sided","confidence":0.95}"#;
        let spec: AnalysisSpec = serde_json::from_str(json).unwrap();
        let AnalysisOutput::HypothesisTest { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.samples[2].n, 4);

        // Varsayılanlar: alternatif iki yönlü, güven %95.
        let json = r#"{"kind":"hypothesis_test","worksheet":"ws1",
            "test":{"type":"normality","column":"x"}}"#;
        let spec: AnalysisSpec = serde_json::from_str(json).unwrap();
        assert!(spec.run(&p).is_ok());
    }

    #[test]
    fn nonparametric_specs_run() {
        let p = sample_project();
        // Eşleştirilmiş: y'nin eksik satırı atılır → 4 fark
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"nonparametric","worksheet":"ws1","test":{"type":"wilcoxon_paired","column1":"x","column2":"y"}}"#,
        )
        .unwrap();
        let AnalysisOutput::Nonparametric { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.groups[0].n, 4);
        assert_eq!(result.groups[0].label, "Sıcaklık − Ağırlık");
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"nonparametric","worksheet":"ws1","test":{"type":"mann_whitney","column1":"x","column2":"y"},"alternative":"less"}"#,
        )
        .unwrap();
        assert!(spec.run(&p).is_ok());
    }

    /// Serpme grafiği: x, y ya da grubu eksik satırlar atlanır; grup etiketi
    /// noktalarla hizalı kalır. Aralık ve bireysel değer grafikleri grup
    /// sütunuyla düzeylere bölünür.
    #[test]
    fn basic_graph_specs_run() {
        let mut p = Project::new("G", "t");
        let mut ws = Worksheet::new("ws1", "Sayfa 1");
        ws.columns.push(Column::numeric(
            "x",
            "X",
            vec![Some(1.0), Some(2.0), None, Some(4.0), Some(5.0)],
        ));
        ws.columns.push(Column::numeric(
            "y",
            "Y",
            vec![Some(2.0), Some(4.1), Some(6.0), Some(8.2), Some(9.9)],
        ));
        ws.columns.push(Column::text(
            "g",
            "G",
            ["a", "b", "a", "", "b"]
                .iter()
                .map(|s| (!s.is_empty()).then(|| s.to_string()))
                .collect(),
        ));
        p.worksheets.push(ws);
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"scatter_plot","worksheet":"ws1","x":"x","y":"y","group":"g","fit_line":true}"#,
        )
        .unwrap();
        let AnalysisOutput::ScatterPlot { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.x, vec![1.0, 2.0, 5.0]);
        assert_eq!(result.groups.unwrap(), vec!["a", "b", "b"]);
        assert!(result.fit.is_some());
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"interval_plot","worksheet":"ws1","columns":["y"],"group":"g"}"#,
        )
        .unwrap();
        let AnalysisOutput::IntervalPlot { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.groups.len(), 2);
        assert_eq!(result.groups[0].n, 2);
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"individual_value_plot","worksheet":"ws1","columns":["x","y"]}"#,
        )
        .unwrap();
        let AnalysisOutput::IndividualValuePlot { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.groups[0].n, 4);
        assert_eq!(result.groups[1].label, "Y");
    }

    /// Aykırı değer testi eksik satırları atlar ama sonuçta gerçek satırı
    /// verir (NIST örneği, başa bir boş hücre eklenmiş).
    #[test]
    fn outlier_test_reports_worksheet_row() {
        let mut v = vec![None];
        v.extend(
            [
                199.31, 199.53, 200.19, 200.82, 201.92, 201.95, 202.18, 245.57,
            ]
            .iter()
            .map(|x| Some(*x)),
        );
        let mut p = Project::new("O", "t");
        let mut ws = Worksheet::new("ws1", "Sayfa 1");
        ws.columns.push(Column::numeric("x", "Kütle", v));
        p.worksheets.push(ws);
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"outlier_test","worksheet":"ws1","column":"x","side":"largest"}"#,
        )
        .unwrap();
        let AnalysisOutput::OutlierTest { result, row, .. } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.index, 7);
        assert_eq!(row, 8);
        assert_eq!(result.alpha, 0.05);
    }

    /// Dunnett: kontrol "K" (n = 6), işlemler 5, 4, 5 gözlem. Kritik değer ve
    /// p'ler `dunnett_matches_direct_integration` ile aynı (SciPy `quad`);
    /// aralıklar SciPy 1.18 `dunnett(...).confidence_interval(0,95)` ile
    /// 1e-4 içinde (SciPy QMC kullanır).
    #[test]
    fn one_way_dunnett_against_control() {
        let data = [
            ("K", vec![17.6, 17.8, 18.0, 17.5, 17.9, 17.7]),
            ("A", vec![18.2, 17.9, 18.5, 18.1, 18.4]),
            ("B", vec![18.9, 19.2, 18.7, 19.0]),
            ("C", vec![17.4, 17.9, 17.6, 17.3, 17.8]),
        ];
        let (mut y, mut g) = (Vec::new(), Vec::new());
        for (l, v) in &data {
            for x in v {
                y.push(Some(*x));
                g.push(Some(l.to_string()));
            }
        }
        let mut p = Project::new("D", "t");
        let mut ws = Worksheet::new("ws1", "Sayfa 1");
        ws.columns.push(Column::numeric("y", "Yanıt", y));
        ws.columns.push(Column::text("g", "Grup", g));
        p.worksheets.push(ws);
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"one_way_anova","worksheet":"ws1","response":"y","factor":"g","control":"K"}"#,
        )
        .unwrap();
        let AnalysisOutput::OneWayAnova { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        let d = result.dunnett.unwrap();
        assert_eq!(d.control, "K");
        assert!((d.critical - 2.607069291163757).abs() < 1e-8);
        let c = &d.comparisons;
        assert_eq!((c[0].a.as_str(), c[0].b.as_str()), ("A", "K"));
        assert!((c[0].q - 3.4864668514515595).abs() < 1e-10);
        assert!((c[0].p_value - 0.008394872772307327).abs() < 1e-9);
        assert!((c[2].p_value - 0.5738580371027522).abs() < 1e-9);
        assert!((c[0].ci_lower - 0.1185489123934112).abs() < 1e-8);
        assert!((c[1].ci_upper - 1.5746481182084064).abs() < 1e-8);
        assert!((c[0].ci_lower - 0.11850429864373607).abs() < 1e-4);
        // Kontrol düzeyi veride yoksa hata.
        let bad: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"one_way_anova","worksheet":"ws1","response":"y","factor":"g","control":"Z"}"#,
        )
        .unwrap();
        assert!(bad.run(&p).is_err());
    }

    /// Uzun biçimli Friedman verisi `friedman_matches_scipy` ile aynı tabloya
    /// dönüşür (blok sırası karışık girilir); eksik hücre hata verir.
    #[test]
    fn friedman_from_long_columns() {
        let t = [
            [7.0, 9.0, 8.0],
            [6.0, 5.0, 7.0],
            [9.0, 7.0, 6.0],
            [8.0, 5.0, 6.0],
            [7.0, 7.0, 9.0],
            [6.0, 8.0, 8.0],
            [5.0, 6.0, 9.0],
        ];
        let (mut y, mut tr, mut bl) = (Vec::new(), Vec::new(), Vec::new());
        for j in 0..3 {
            for (i, row) in t.iter().enumerate().rev() {
                y.push(Some(row[j]));
                tr.push(Some(["A", "B", "C"][j].to_string()));
                bl.push(Some(format!("b{i}")));
            }
        }
        let mut p = Project::new("F", "t");
        let mut ws = Worksheet::new("ws1", "Sayfa 1");
        ws.columns.push(Column::numeric("y", "Yanıt", y.clone()));
        ws.columns.push(Column::text("t", "İşlem", tr.clone()));
        ws.columns.push(Column::text("b", "Blok", bl.clone()));
        p.worksheets.push(ws);
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"nonparametric","worksheet":"ws1","test":{"type":"friedman","response":"y","treatment":"t","block":"b"}}"#,
        )
        .unwrap();
        let AnalysisOutput::Nonparametric { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert!((result.statistic - 1.4615384615384506).abs() < 1e-12);
        assert_eq!(result.groups[1].label, "B");
        // Bir hücre boşsa tablo kurulamaz.
        p.worksheets[0].columns[0] = Column::numeric("y", "Yanıt", {
            let mut y = y;
            y[4] = None;
            y
        });
        assert!(spec.run(&p).is_err());
    }

    #[test]
    fn anova_and_gage_specs_run() {
        let mut p = sample_project();
        let ws = &mut p.worksheets[0];
        ws.columns.push(Column::text(
            "g",
            "Grup",
            ["a", "a", "b", "b", "b"]
                .iter()
                .map(|s| Some(s.to_string()))
                .collect(),
        ));
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"one_way_anova","worksheet":"ws1","response":"x","factor":"g"}"#,
        )
        .unwrap();
        let AnalysisOutput::OneWayAnova { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.groups.len(), 2);
        assert_eq!(result.groups[1].level, "b");

        // İki yönlü: y'deki eksik satır atılır; etkileşimsiz model 4 gözlemle.
        ws_text(&mut p, "h", ["p", "q", "p", "q", "p"]);
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"two_way_anova","worksheet":"ws1","response":"y","factor_a":"g","factor_b":"h","interaction":false}"#,
        )
        .unwrap();
        let AnalysisOutput::TwoWayAnova { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.n, 4);
        assert!(!result.interaction);
        // Öznitelik uyuşma: her (değerlendirici, parça) hücresinde farklı sayıda karar.
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"attribute_agreement","worksheet":"ws1","part":"g","appraiser":"h","rating":"x"}"#,
        )
        .unwrap();
        assert!(spec.run(&p).is_err(), "dengesiz veri reddedilmeli");
        // Varsayılan etkileşimli: tekrarsız 2×2'de hata SD 0 → hata.
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"two_way_anova","worksheet":"ws1","response":"y","factor_a":"g","factor_b":"h"}"#,
        )
        .unwrap();
        assert!(spec.run(&p).is_err());

        // Dengesiz Gage verisi açık bir hatayla reddedilir.
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"gage_rr","worksheet":"ws1","measurement":"x","part":"g","operator":"g"}"#,
        )
        .unwrap();
        assert!(spec.run(&p).is_err());
    }

    #[test]
    fn between_within_spec_runs() {
        let p = sample_project();
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"between_within_chart","worksheet":"ws1","column":"x",
                "subgroup":{"by":"size","size":2},"within":"std_dev"}"#,
        )
        .unwrap();
        let AnalysisOutput::BetweenWithinChart { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        // Ortalamalar 1,5; 3,5; 5 → merkez 10/3.
        assert!((result.mean - 10.0 / 3.0).abs() < 1e-14);
        assert_eq!(result.means.points.len(), 3);
        assert_eq!(result.within.kind, SeriesKind::StdDev);
    }

    #[test]
    fn attribute_and_histogram_specs_run() {
        let p = sample_project();
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"attribute_chart","worksheet":"ws1","chart":"p","counts":"x",
                "size":{"by":"constant","size":10}}"#,
        )
        .unwrap();
        let AnalysisOutput::AttributeChart { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert!((result.center - 15.0 / 50.0).abs() < 1e-15);
        let spec: AnalysisSpec =
            serde_json::from_str(r#"{"kind":"histogram","worksheet":"ws1","column":"y"}"#).unwrap();
        let AnalysisOutput::Histogram { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.n, 4);
    }

    #[test]
    fn proportion_spec_needs_no_worksheet() {
        let p = sample_project();
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"proportion_test","test":{"type":"one","events":7,"trials":50,"p0":0.25}}"#,
        )
        .unwrap();
        let AnalysisOutput::ProportionTest { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.method, ProportionMethod::Exact);
        assert!((result.p_value - 0.07398900632569533).abs() < 1e-10);
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"proportion_test","test":{"type":"two","events1":45,"trials1":200,"events2":30,"trials2":210}}"#,
        )
        .unwrap();
        let AnalysisOutput::ProportionTest { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert!(result.pooled);
        assert!(result.fisher_p_value.is_some());
    }

    #[test]
    fn chi_square_specs() {
        let mut p = sample_project();
        let text = |v: &[&str]| v.iter().map(|s| Some(s.to_string())).collect();
        let ws = &mut p.worksheets[0];
        ws.columns.push(Column::text(
            "m",
            "Makine",
            text(&["A", "B", "A", "B", "A"]),
        ));
        ws.columns.push(Column::text(
            "s",
            "Sonuç",
            text(&["iyi", "iyi", "kötü", "kötü", "iyi"]),
        ));
        ws.columns.push(Column::text(
            "k",
            "Kusur",
            text(&["çizik", "çapak", "ölçü", "leke", "diğer"]),
        ));
        // Özet tablo: x ve y sütunları; y'nin son satırı boş → 0 sayılır.
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"chi_square_independence","worksheet":"ws1","data":{"by":"table","columns":["x","y"],"row_labels":"k"}}"#,
        )
        .unwrap();
        let AnalysisOutput::ChiSquareIndependence { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.column_labels, ["Sıcaklık", "Ağırlık"]);
        assert_eq!(result.row_labels[0], "çizik");
        assert_eq!(result.observed[4], vec![5.0, 0.0]);
        assert_eq!(result.pearson.df, 4.0);
        // Ham veri: Makine × Sonuç.
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"chi_square_independence","worksheet":"ws1","data":{"by":"raw","rows":"m","columns":"s"}}"#,
        )
        .unwrap();
        let AnalysisOutput::ChiSquareIndependence { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.observed, vec![vec![2.0, 1.0], vec![1.0, 1.0]]);
        assert_eq!(result.low_expected, 4);
        // Uyum iyiliği: x sayıları, k kategorileri, eşit oranlar.
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"goodness_of_fit","worksheet":"ws1","observed":"x","categories":"k"}"#,
        )
        .unwrap();
        let AnalysisOutput::GoodnessOfFit { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.categories[1], "çapak");
        assert_eq!(result.expected, vec![3.0; 5]);
        assert!((result.test.statistic - 10.0 / 3.0).abs() < 1e-12);
    }

    #[test]
    fn factorial_spec_drops_missing_rows() {
        let mut p = Project::new("DOE", "t");
        let mut ws = Worksheet::new("ws1", "Sayfa 1");
        let a = [10.0, 20.0, 10.0, 20.0, 15.0, 10.0];
        let b = ["x", "x", "y", "y", "x", "x"];
        ws.columns.push(Column::numeric(
            "a",
            "Hız",
            a.iter().map(|v| Some(*v)).collect(),
        ));
        ws.columns.push(Column::text(
            "b",
            "Malzeme",
            b.iter().map(|v| Some(v.to_string())).collect(),
        ));
        ws.columns.push(Column::numeric(
            "y",
            "Yanıt",
            vec![Some(1.0), Some(3.0), Some(2.0), Some(6.0), None, None],
        ));
        p.worksheets.push(ws);
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"factorial","worksheet":"ws1","response":"y","factors":["a","b"],"max_order":1}"#,
        )
        .unwrap();
        let AnalysisOutput::Factorial { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.n, 4);
        assert_eq!(result.effects.len(), 2);
        assert!((result.effects[0].effect - 3.0).abs() < 1e-12);
        assert_eq!(result.factors[1].high, "y");
    }

    #[test]
    fn pareto_spec_with_text_labels() {
        let mut p = sample_project();
        p.worksheets[0].columns.push(Column::text(
            "k",
            "Kusur",
            ["çizik", "çapak", "çizik", "çizik", "ölçü"]
                .iter()
                .map(|s| Some(s.to_string()))
                .collect(),
        ));
        let spec: AnalysisSpec =
            serde_json::from_str(r#"{"kind":"pareto","worksheet":"ws1","labels":"k"}"#).unwrap();
        let AnalysisOutput::Pareto { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert_eq!(result.bars[0].label, "çizik");
        assert_eq!(result.bars[0].count, 3.0);
        // Sayı sütunuyla: eksik sayılı satır atılır (y'nin 5. satırı boş).
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"pareto","worksheet":"ws1","labels":"k","counts":"y"}"#,
        )
        .unwrap();
        let AnalysisOutput::Pareto { result } = spec.run(&p).unwrap() else {
            panic!("wrong output kind");
        };
        assert!((result.total - (2.1 + 3.9 + 6.2 + 7.8)).abs() < 1e-12);
    }

    #[test]
    fn file_roundtrip_and_version_checks() {
        let mut p = sample_project();
        let spec = AnalysisSpec::Descriptive {
            worksheet: WorksheetId("ws1".into()),
            columns: vec![ColumnId("x".into())],
        };
        let output = spec.run(&p).unwrap();
        p.analyses.push(AnalysisRecord {
            id: AnalysisId("a1".into()),
            created_at: "t".into(),
            spec,
            output,
        });
        let back = Project::from_json(&p.to_json()).unwrap();
        assert_eq!(back, p);

        let newer = p.to_json().replacen(
            &format!("\"format_version\": {FORMAT_VERSION}"),
            "\"format_version\": 99",
            1,
        );
        assert_eq!(
            Project::from_json(&newer),
            Err(StatError::UnsupportedFormat {
                found: 99,
                supported: FORMAT_VERSION
            })
        );
        assert!(matches!(
            Project::from_json("not json"),
            Err(StatError::InvalidFile { .. })
        ));
        assert!(matches!(
            Project::from_json(r#"{"title":"x"}"#),
            Err(StatError::InvalidFile { .. })
        ));
    }

    /// Biçim 1 → 2: kontrol grafiği serileri sütun biçimine çevrilir ve
    /// bellekteki sonuç aynen geri gelir. Eksik değerli (ilk hareketli
    /// açıklık `null`) ve özel neden işaretli nokta da dönüşüme dahildir.
    #[test]
    fn migrates_v1_chart_series_to_compact_form() {
        let mut p = sample_project();
        let mut ws = Worksheet::new("ws2", "Sayfa 2");
        let mut xs: Vec<Option<f64>> = (0..20).map(|i| Some(10.0 + (i % 3) as f64 * 0.1)).collect();
        xs[12] = Some(14.0); // 1. test işareti
        ws.columns.push(Column::numeric("c", "Çap", xs));
        p.worksheets.push(ws);
        let spec: AnalysisSpec = serde_json::from_str(
            r#"{"kind":"control_chart","worksheet":"ws2","column":"c","chart":"i_mr","subgroup":{"by":"size","size":1}}"#,
        )
        .unwrap();
        let output = spec.run(&p).unwrap();
        let AnalysisOutput::ControlChart { result } = &output else {
            panic!("wrong output kind");
        };
        assert!(
            result
                .location
                .points
                .iter()
                .any(|q| !q.failed_tests.is_empty())
        );
        assert_eq!(result.dispersion.points[0].value, None);
        p.analyses.push(AnalysisRecord {
            id: AnalysisId("a1".into()),
            created_at: "t".into(),
            spec,
            output,
        });

        // Güncel biçim: nokta listesi yok, sabit sınırlar tek değer.
        let json = p.to_json();
        assert!(!json.contains("failed_tests"));
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let loc = &v["analyses"][0]["output"]["result"]["location"];
        assert!(loc["ucl"].is_number());
        assert_eq!(loc["values"].as_array().unwrap().len(), 20);
        assert_eq!(Project::from_json(&json).unwrap(), p);

        // Biçim 1 dosyasını elle üret: serileri eski nokta listesine çevir.
        let mut old = v.clone();
        old["format_version"] = 1.into();
        let AnalysisOutput::ControlChart { result } = &p.analyses[0].output else {
            unreachable!()
        };
        for (key, series) in [
            ("location", &result.location),
            ("dispersion", &result.dispersion),
        ] {
            old["analyses"][0]["output"]["result"][key] = serde_json::json!({
                "kind": series.kind,
                "points": series.points,
            });
        }
        let old_text = serde_json::to_string_pretty(&old).unwrap();
        assert!(old_text.contains("failed_tests"));
        let back = Project::from_json(&old_text).unwrap();
        assert_eq!(back.format_version, FORMAT_VERSION);
        assert_eq!(back, p);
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

#[cfg(test)]
mod spc_spec_tests {
    use super::*;
    use crate::data::Column;

    fn project_with(values: Vec<Option<f64>>, labels: Option<Vec<Option<String>>>) -> Project {
        let mut p = Project::new("SPC", "t");
        let mut ws = Worksheet::new("ws1", "Sayfa 1");
        ws.columns.push(Column::numeric("x", "Çap", values));
        if let Some(l) = labels {
            ws.columns.push(Column::text("g", "Vardiya", l));
        }
        p.worksheets.push(ws);
        p
    }

    /// Yeterlilik raporu alt grup büyüklüğü 3 için X̄-R seçer ve σ_içi'yi
    /// R̄/d₂ ile alır: R̄ = (3+1+2+2)/4 = 2, d₂(3) = 1,692568750643269
    /// (ASTM E2587), Cp = (ÜŞS − AŞS)/(6σ).
    #[test]
    fn capability_report_uses_matching_chart() {
        let v = [1.0, 2.0, 4.0, 2.0, 3.0, 3.0, 5.0, 4.0, 6.0, 3.0, 5.0, 4.0];
        let p = project_with(v.iter().map(|x| Some(*x)).collect(), None);
        let spec = AnalysisSpec::CapabilityReport {
            worksheet: WorksheetId("ws1".into()),
            column: ColumnId("x".into()),
            subgroup: SubgroupSpec::Size { size: 3 },
            spec: SpecLimits {
                lsl: Some(0.0),
                usl: Some(8.0),
                target: None,
            },
        };
        let AnalysisOutput::CapabilityReport {
            chart,
            control,
            capability,
            probability,
            last_subgroups,
            spread,
        } = spec.run(&p).unwrap()
        else {
            panic!()
        };
        assert_eq!(chart, ChartType::XbarR);
        // Dört alt grubun hepsi (25'ten az), sırası 1'den.
        assert_eq!(last_subgroups.len(), 4);
        assert_eq!(last_subgroups[3].index, 4);
        assert_eq!(last_subgroups[3].values, vec![3.0, 5.0, 4.0]);
        // Ortalama 42/12 = 3,5; σ_içi aralığı 3,5 ± 3·2/d₂(3).
        let spread = spread.unwrap();
        assert!((spread.mean - 3.5).abs() < 1e-12);
        let w = 3.0 * 2.0 / 1.692568750643269;
        assert!((spread.within[0] - (3.5 - w)).abs() < 1e-9);
        assert!((spread.within[1] - (3.5 + w)).abs() < 1e-9);
        assert!((spread.overall[1] - (3.5 + 3.0 * capability.sigma_overall)).abs() < 1e-12);
        assert_eq!(control.location.points.len(), 4);
        let sigma = 2.0 / 1.692568750643269;
        assert!((capability.sigma_within - sigma).abs() < 1e-9);
        assert!((capability.cp.unwrap() - 8.0 / (6.0 * sigma)).abs() < 1e-9);
        assert_eq!(probability.x.len(), 12);
    }

    #[test]
    fn xbar_r_from_size_with_missing() {
        let v = vec![
            Some(1.0),
            Some(2.0),
            None,
            Some(4.0),
            Some(2.0),
            Some(3.0),
            Some(3.0),
            Some(5.0),
            Some(2.0),
        ];
        let p = project_with(v, None);
        let spec = AnalysisSpec::ControlChart {
            worksheet: WorksheetId("ws1".into()),
            column: ColumnId("x".into()),
            chart: ChartType::XbarR,
            subgroup: SubgroupSpec::Size { size: 3 },
            known: KnownParameters::default(),
            tests: TestSettings::default(),
        };
        let AnalysisOutput::ControlChart { result } = spec.run(&p).unwrap() else {
            panic!()
        };
        let sizes: Vec<usize> = result.location.points.iter().map(|p| p.size).collect();
        assert_eq!(sizes, vec![2, 3, 3]);
    }

    #[test]
    fn capability_by_label_column() {
        let v = vec![Some(1.0), Some(2.0), Some(4.0), Some(5.0)];
        let l = vec![
            Some("A".to_string()),
            Some("A".to_string()),
            Some("B".to_string()),
            Some("B".to_string()),
        ];
        let p = project_with(v, Some(l));
        let spec = AnalysisSpec::Capability {
            worksheet: WorksheetId("ws1".into()),
            column: ColumnId("x".into()),
            subgroup: SubgroupSpec::Column {
                column: ColumnId("g".into()),
            },
            spec: SpecLimits {
                lsl: Some(0.0),
                usl: Some(6.0),
                target: None,
            },
            within_method: SigmaMethod::Pooled,
            transform: CapabilityTransform::None,
        };
        let AnalysisOutput::Capability { result } = spec.run(&p).unwrap() else {
            panic!()
        };
        assert_eq!(result.subgroup_count, 2);
    }

    #[test]
    fn spec_json_defaults() {
        let json = r#"{"kind":"control_chart","worksheet":"ws1","column":"x","chart":"i_mr","subgroup":{"by":"size","size":1}}"#;
        let spec: AnalysisSpec = serde_json::from_str(json).unwrap();
        let AnalysisSpec::ControlChart { tests, .. } = spec else {
            panic!()
        };
        assert_eq!(tests.enabled.len(), 8);
    }
}
