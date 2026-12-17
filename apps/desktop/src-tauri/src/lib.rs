//! Masaüstü kabuğu: arayüz ile istatistik motoru arasındaki ince katman.
//!
//! Hiçbir hesap burada yapılmaz; komutlar yalnızca proje durumunu tutar ve
//! motoru çağırır.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use stat_engine::StatError;
use stat_engine::data::Worksheet;
use stat_engine::doe::{self, DesignTable, FactorialDesignSpec};
use stat_engine::project::{AnalysisId, AnalysisRecord, AnalysisSpec, Project};
use stat_engine::rsm::{self, RsmDesignSpec};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

/// Proje dosyası uzantısı (ürün adı kesinleşince değişebilir).
const EXTENSION: &str = "istp";

struct AppState {
    project: Mutex<Project>,
    next_analysis: Mutex<u64>,
    /// Projenin kayıtlı olduğu dosya; hiç kaydedilmediyse `None`.
    path: Mutex<Option<PathBuf>>,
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

/// Faktöriyel tasarım oluşturur. Proje durumuna dokunmaz; arayüz sonucu
/// çalışma sayfasına yazar.
#[tauri::command]
fn design_create(spec: FactorialDesignSpec) -> Result<DesignTable, CommandError> {
    Ok(doe::full_factorial(&spec)?)
}

/// Yanıt yüzeyi tasarımı (merkez bileşik ya da Box-Behnken) oluşturur.
#[tauri::command]
fn rsm_design_create(spec: RsmDesignSpec) -> Result<DesignTable, CommandError> {
    Ok(rsm::rsm_design(&spec)?)
}

fn io_err(e: impl std::fmt::Display) -> CommandError {
    CommandError::Internal {
        message: e.to_string(),
    }
}

/// Kaydedilen ya da açılan dosyanın arayüze dönen özeti.
#[derive(Debug, Serialize)]
struct OpenedProject {
    project: Project,
    /// Pencere başlığında gösterilecek dosya adı.
    file_name: String,
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Boş bir projeyle baştan başlar.
#[tauri::command]
fn project_new(state: State<'_, AppState>, now: String) -> Result<Project, CommandError> {
    let project = Project::new("Adsız proje", now);
    *state.project.lock().map_err(lock_err)? = project.clone();
    *state.next_analysis.lock().map_err(lock_err)? = 0;
    *state.path.lock().map_err(lock_err)? = None;
    Ok(project)
}

/// Projeyi diske yazar. Dosya yolu yalnızca kullanıcının işletim sistemi
/// iletişim kutusunda seçtiği yoldur; arayüz yol gönderemez. `save_as` ya da
/// henüz yol yoksa iletişim kutusu açılır. Vazgeçilirse `None` döner.
#[tauri::command]
async fn project_save(
    app: AppHandle,
    state: State<'_, AppState>,
    now: String,
    save_as: bool,
) -> Result<Option<String>, CommandError> {
    let current = state.path.lock().map_err(lock_err)?.clone();
    let path = match current {
        Some(p) if !save_as => p,
        _ => {
            let picked = app
                .dialog()
                .file()
                .add_filter("Proje", &[EXTENSION])
                .set_file_name(format!("proje.{EXTENSION}"))
                .blocking_save_file();
            let Some(p) = picked else { return Ok(None) };
            let mut p = p.into_path().map_err(io_err)?;
            if p.extension().is_none() {
                p.set_extension(EXTENSION);
            }
            p
        }
    };
    let json = {
        let mut project = state.project.lock().map_err(lock_err)?;
        project.modified_at = now;
        project.to_json()
    };
    // Önce geçici dosyaya yaz, sonra taşı: yazma yarıda kalırsa eski dosya bozulmaz.
    let tmp = path.with_extension(format!("{EXTENSION}.tmp"));
    std::fs::write(&tmp, json).map_err(io_err)?;
    std::fs::rename(&tmp, &path).map_err(io_err)?;
    let name = file_name(&path);
    *state.path.lock().map_err(lock_err)? = Some(path);
    Ok(Some(name))
}

/// Kullanıcının seçtiği proje dosyasını açar. Vazgeçilirse `None` döner.
#[tauri::command]
async fn project_open(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<OpenedProject>, CommandError> {
    let picked = app
        .dialog()
        .file()
        .add_filter("Proje", &[EXTENSION])
        .blocking_pick_file();
    let Some(p) = picked else { return Ok(None) };
    let path = p.into_path().map_err(io_err)?;
    let text = std::fs::read_to_string(&path).map_err(io_err)?;
    let project = Project::from_json(&text)?;
    // Yeni analiz kimlikleri dosyadakilerle çakışmasın.
    let next = project
        .analyses
        .iter()
        .filter_map(|a| a.id.0.strip_prefix('a')?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    *state.project.lock().map_err(lock_err)? = project.clone();
    *state.next_analysis.lock().map_err(lock_err)? = next;
    let name = file_name(&path);
    *state.path.lock().map_err(lock_err)? = Some(path);
    Ok(Some(OpenedProject {
        project,
        file_name: name,
    }))
}

/// Projedeki analiz kayıtlarını siler ("Çıktıyı temizle").
#[tauri::command]
fn analyses_clear(state: State<'_, AppState>) -> Result<(), CommandError> {
    state.project.lock().map_err(lock_err)?.analyses.clear();
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState {
            project: Mutex::new(Project::new("Adsız proje", "")),
            next_analysis: Mutex::new(0),
            path: Mutex::new(None),
        })
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            project_get,
            worksheet_put,
            analysis_run,
            project_new,
            project_save,
            project_open,
            analyses_clear,
            design_create,
            rsm_design_create
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
