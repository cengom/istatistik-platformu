//! Olasılık dağılımları.
//!
//! Normal, ki-kare, Student t ve F. Studentized range (Tukey) ve diğerleri
//! ihtiyaç oldukça eklenecek.

pub mod continuous;
pub mod normal;
pub mod special;

pub use continuous::{chi_squared, fisher_f, students_t};
