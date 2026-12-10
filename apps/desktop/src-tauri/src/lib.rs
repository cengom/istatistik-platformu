//! Masaüstü kabuğu: arayüz ile istatistik motoru arasındaki ince katman.
//!
//! Hiçbir hesap burada yapılmaz; komutlar yalnızca proje durumunu tutar ve
//! motoru çağırır.

use std::sync::Mutex;

use serde::Serialize;
use stat_engine::StatError;
use stat_engine::data::Worksheet;
use stat_engine::project::{AnalysisId, AnalysisRecord, AnalysisSpec, Project};
use tauri::State;

struct AppState {
    project: Mutex<Project>,
    next_analysis: Mutex<u64>,
}

/// Arayüze dönen hata: motor hatası (kodlu) ya da genel hata.
#[derive(Debug, Serialize)]
#[serde(tag = "source", rename_all = "snake_case")]
enum CommandError {
    Engine(StatError),
    Internal { message: String },
}

impl From<StatError> for CommandError {
    fn from(e: StatError) -> Self {
        CommandError::Engine(e)
    }
}

fn lock_err<T>(_: T) -> CommandError {
    CommandError::Internal {
        message: "state lock poisoned".into(),
    }
}

#[tauri::command]
fn project_get(state: State<'_, AppState>) -> Result<Project, CommandError> {
    Ok(state.project.lock().map_err(lock_err)?.clone())
}

/// Çalışma sayfasını (arayüzdeki tablonun güncel hali) projeye yazar.
#[tauri::command]
fn worksheet_put(
    state: State<'_, AppState>,
    worksheet: Worksheet,
    now: String,
) -> Result<(), CommandError> {
    let mut project = state.project.lock().map_err(lock_err)?;
    match project.worksheets.iter_mut().find(|w| w.id == worksheet.id) {
        Some(w) => *w = worksheet,
        None => project.worksheets.push(worksheet),
    }
    project.modified_at = now;
    Ok(())
}

/// Bir analiz tanımını çalıştırır, sonucu projeye ekler ve döndürür.
#[tauri::command]
fn analysis_run(
    state: State<'_, AppState>,
    spec: AnalysisSpec,
    now: String,
) -> Result<AnalysisRecord, CommandError> {
    let mut project = state.project.lock().map_err(lock_err)?;
    let output = spec.run(&project)?;
    let mut counter = state.next_analysis.lock().map_err(lock_err)?;
    *counter += 1;
    let record = AnalysisRecord {
        id: AnalysisId(format!("a{}", *counter)),
        created_at: now.clone(),
        spec,
        output,
    };
    project.analyses.push(record.clone());
    project.modified_at = now;
    Ok(record)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState {
            project: Mutex::new(Project::new("Adsız proje", "")),
            next_analysis: Mutex::new(0),
        })
        .invoke_handler(tauri::generate_handler![
            project_get,
            worksheet_put,
            analysis_run
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
