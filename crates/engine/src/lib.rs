//! İstatistik motoru.
//!
//! Bu crate arayüzden (Tauri/React) tamamen bağımsızdır: dosya sistemi, ağ veya
//! iş parçacığı kullanmaz. Böylece aynı kod ileride WebAssembly'e derlenip
//! tarayıcıda da çalışabilir.
//!
//! Sayısal doğruluk ilkeleri (ayrıntı: `docs/SAYISAL-DOGRULAMA.md`):
//! - Toplamlar telafili (Neumaier) toplama ile yapılır.
//! - Ortalama ve varyans iki geçişli, düzeltme terimli algoritmayla hesaplanır.
//! - Regresyon normal denklemlerle değil, Householder QR ayrıştırmasıyla çözülür.
//! - Her yöntem NIST StRD sertifikalı değerleriyle otomatik test edilir.

pub mod acceptance;
pub mod acceptance_var;
pub mod agreement;
pub mod anova;
pub mod calculator;
pub mod categorical;
pub mod correlation;
pub mod data;
pub mod descriptive;
pub mod distfit;
pub mod distributions;
pub mod doe;
pub mod error;
pub mod export;
pub mod fitted_line;
pub mod formula;
pub mod gage_type1;
pub mod glm;
pub mod graphs;
pub mod hypothesis;
pub mod import;
pub mod johnson;
pub mod linearity;
pub mod logistic;
pub mod manipulate;
pub mod multivari;
pub mod nonparametric;
pub mod numeric;
pub mod optimize;
pub mod outlier;
pub mod power;
pub mod project;
pub mod regression;
pub mod rsm;
pub mod run_chart;
pub mod spc;
pub mod stepwise;
pub mod tolerance;
pub mod transform;

pub use error::{StatError, StatResult};
