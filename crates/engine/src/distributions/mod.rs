//! Olasılık dağılımları.
//!
//! Normal, ki-kare, Student t ve F. Studentized range (Tukey) ve diğerleri
//! ihtiyaç oldukça eklenecek.

pub mod continuous;
pub mod dunnett;
pub mod normal;
pub mod special;
pub mod studentized_range;

pub use continuous::{chi_squared, fisher_f, students_t};
