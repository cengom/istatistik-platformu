//! Motor hataları.
//!
//! Hatalar dil bağımsız birer koddur; kullanıcıya gösterilecek Türkçe/İngilizce
//! metin arayüz katmanında bu kodlardan üretilir.

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum StatError {
    /// Hesap için yeterli gözlem yok (`needed` en az gereken sayı).
    NotEnoughData { needed: usize, got: usize },
    /// Sütunlar arasında uzunluk uyuşmazlığı.
    LengthMismatch { expected: usize, got: usize },
    /// Tasarım matrisi tam ranklı değil (tümleşik değişkenler).
    RankDeficient { rank: usize, columns: usize },
    /// Geçersiz parametre (ör. olasılık 0-1 dışında).
    InvalidArgument { name: String },
    /// Sütun bulunamadı.
    ColumnNotFound { id: String },
    /// Sütun beklenen türde değil (ör. sayısal bekleniyordu).
    WrongColumnType { id: String, expected: String },
    /// Proje dosyası bu sürümden daha yeni bir biçimde.
    UnsupportedFormat { found: u32, supported: u32 },
    /// Proje dosyası okunamadı (bozuk ya da proje dosyası değil).
    InvalidFile { message: String },
    /// Formül çözümlenemedi ya da hesaplanamadı. `position` 1 tabanlı
    /// karakter sırası (bilinmiyorsa 1), `token` sorunlu parça.
    Formula {
        position: usize,
        reason: crate::formula::FormulaReason,
        token: String,
    },
}

impl fmt::Display for StatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StatError::NotEnoughData { needed, got } => {
                write!(f, "not enough data: needed {needed}, got {got}")
            }
            StatError::LengthMismatch { expected, got } => {
                write!(f, "length mismatch: expected {expected}, got {got}")
            }
            StatError::RankDeficient { rank, columns } => {
                write!(
                    f,
                    "design matrix is rank deficient: rank {rank} < {columns}"
                )
            }
            StatError::InvalidArgument { name } => write!(f, "invalid argument: {name}"),
            StatError::ColumnNotFound { id } => write!(f, "column not found: {id}"),
            StatError::WrongColumnType { id, expected } => {
                write!(f, "column {id} is not of type {expected}")
            }
            StatError::UnsupportedFormat { found, supported } => {
                write!(f, "file format {found} is newer than supported {supported}")
            }
            StatError::InvalidFile { message } => write!(f, "invalid project file: {message}"),
            StatError::Formula {
                position,
                reason,
                token,
            } => write!(f, "formula error at {position}: {reason:?} ({token})"),
        }
    }
}

impl std::error::Error for StatError {}

pub type StatResult<T> = Result<T, StatError>;
