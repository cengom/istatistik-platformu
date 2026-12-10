//! İstatistiksel süreç kontrolü (SPC): kontrol grafikleri, özel neden testleri
//! ve süreç yeterliliği.

pub mod capability;
pub mod charts;
pub mod constants;
pub mod tests;

pub use charts::{ChartPoint, ChartSeries, ControlChartResult, SigmaMethod};
