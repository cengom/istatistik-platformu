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
use stat_engine::import::{self, Cell, DelimitedOptions, Imported};
use stat_engine::manipulate::{self, Transform, TransformResult};
use stat_engine::project::{AnalysisId, AnalysisRecord, AnalysisSpec, Project};
use stat_engine::rsm::{self, RsmDesignSpec};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

/// Proje dosyası uzantısı (ürün adı kesinleşince değişebilir).
const EXTENSION: &str = "istp";

// Eşzamanlı (async olmayan) komutlar Tauri'de pencerenin ana iş parçacığında
// çalışır ve hesap sürerken arayüzü dondurur. Bu yüzden hesap ya da veri
// taşıyan bütün komutlar `#[tauri::command(async)]` ile arka planda çalışır.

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

#[tauri::command(async)]
fn project_get(state: State<'_, AppState>) -> Result<Project, CommandError> {
    Ok(state.project.lock().map_err(lock_err)?.clone())
}

/// Çalışma sayfasını (arayüzdeki tablonun güncel hali) projeye yazar.
#[tauri::command(async)]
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
#[tauri::command(async)]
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
#[tauri::command(async)]
fn design_create(spec: FactorialDesignSpec) -> Result<DesignTable, CommandError> {
    Ok(doe::full_factorial(&spec)?)
}

/// Yanıt yüzeyi tasarımı (merkez bileşik ya da Box-Behnken) oluşturur.
#[tauri::command(async)]
fn rsm_design_create(spec: RsmDesignSpec) -> Result<DesignTable, CommandError> {
    Ok(rsm::rsm_design(&spec)?)
}

/// Çalışma sayfasına veri işlemi uygular (sırala, süz, yığ, yeniden kodla...).
/// Proje durumuna dokunmaz; arayüz dönen sayfayı tabloya yazar, geri alma
/// için eskisini saklar.
#[tauri::command(async)]
fn worksheet_transform(
    worksheet: Worksheet,
    transform: Transform,
) -> Result<TransformResult, CommandError> {
    Ok(manipulate::apply(&worksheet, &transform)?)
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
#[tauri::command(async)]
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

/// İçe aktarılan dosyanın arayüze dönen özeti.
#[derive(Debug, Serialize)]
struct ImportedFile {
    #[serde(flatten)]
    imported: Imported,
    file_name: String,
    /// Hesap tablosundan okunduysa okunan sayfanın adı.
    #[serde(skip_serializing_if = "Option::is_none")]
    sheet: Option<String>,
}

const TEXT_EXTENSIONS: [&str; 3] = ["csv", "txt", "tsv"];
const SHEET_EXTENSIONS: [&str; 5] = ["xlsx", "xlsm", "xls", "xlsb", "ods"];

fn sheet_cell(d: &calamine::Data) -> Cell {
    use calamine::Data;
    match d {
        Data::Int(v) => Cell::Number(*v as f64),
        Data::Float(v) if v.is_finite() => Cell::Number(*v),
        Data::String(s) | Data::DateTimeIso(s) | Data::DurationIso(s) => Cell::Text(s.clone()),
        Data::Bool(b) => Cell::Text(if *b { "Doğru" } else { "Yanlış" }.into()),
        Data::DateTime(dt) if dt.is_duration() => Cell::Number(dt.as_f64()),
        Data::DateTime(dt) => Cell::Text(import::excel_serial_text(dt.as_f64())),
        _ => Cell::Empty,
    }
}

/// Hesap tablosunun veri içeren ilk sayfasını hücre tablosu olarak okur.
fn read_spreadsheet(path: &std::path::Path) -> Result<(String, Vec<Vec<Cell>>), CommandError> {
    use calamine::Reader;
    let mut book = calamine::open_workbook_auto(path).map_err(io_err)?;
    for name in book.sheet_names() {
        let range = book.worksheet_range(&name).map_err(io_err)?;
        if range.is_empty() {
            continue;
        }
        let cells = range
            .rows()
            .map(|r| r.iter().map(sheet_cell).collect())
            .collect();
        return Ok((name, cells));
    }
    Err(CommandError::Internal {
        message: "hesap tablosunda veri bulunan sayfa yok".into(),
    })
}

/// Kullanıcının seçtiği CSV/metin ya da Excel/ODS dosyasını yeni çalışma
/// sayfası olarak okur. Projeye yazmaz; arayüz tabloyu gösterir ve analizden
/// önce `worksheet_put` ile gönderir. Vazgeçilirse `None` döner.
#[tauri::command]
async fn worksheet_import(
    app: AppHandle,
    options: DelimitedOptions,
) -> Result<Option<ImportedFile>, CommandError> {
    let all: Vec<&str> = TEXT_EXTENSIONS
        .iter()
        .chain(&SHEET_EXTENSIONS)
        .copied()
        .collect();
    let picked = app
        .dialog()
        .file()
        .add_filter("Veri dosyası", &all)
        .blocking_pick_file();
    let Some(p) = picked else { return Ok(None) };
    let path = p.into_path().map_err(io_err)?;
    let stem = path
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Veri".into());
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let (imported, sheet) = if SHEET_EXTENSIONS.contains(&ext.as_str()) {
        let (sheet, cells) = read_spreadsheet(&path)?;
        (
            import::import_cells(cells, options.header, "ws1", &stem)?,
            Some(sheet),
        )
    } else {
        let bytes = std::fs::read(&path).map_err(io_err)?;
        (
            import::import_delimited(&bytes, &options, "ws1", &stem)?,
            None,
        )
    };
    Ok(Some(ImportedFile {
        imported,
        file_name: file_name(&path),
        sheet,
    }))
}

/// Arayüzün ürettiği rapor dosyasını (PDF ya da Word) kullanıcının seçtiği
/// yere yazar. Yol yalnızca işletim sistemi iletişim kutusundan gelir.
/// Vazgeçilirse `None`, yazılırsa dosya adı döner.
#[tauri::command]
async fn report_save(
    app: AppHandle,
    data_base64: String,
    kind: String,
    suggested_name: String,
) -> Result<Option<String>, CommandError> {
    use base64::Engine as _;
    let (label, ext) = match kind.as_str() {
        "pdf" => ("PDF", "pdf"),
        "docx" => ("Word", "docx"),
        _ => {
            return Err(CommandError::Internal {
                message: format!("bilinmeyen rapor türü: {kind}"),
            });
        }
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_base64)
        .map_err(io_err)?;
    let picked = app
        .dialog()
        .file()
        .add_filter(label, &[ext])
        .set_file_name(format!("{suggested_name}.{ext}"))
        .blocking_save_file();
    let Some(p) = picked else { return Ok(None) };
    let mut path = p.into_path().map_err(io_err)?;
    if path.extension().is_none() {
        path.set_extension(ext);
    }
    std::fs::write(&path, bytes).map_err(io_err)?;
    Ok(Some(file_name(&path)))
}

/// Excel çalışma kitabı: ilk satır kalın sütun adları; sayılar sayı, metin
/// metin olarak yazılır, boş hücreler boş kalır.
fn xlsx_bytes(ws: &Worksheet) -> Result<Vec<u8>, rust_xlsxwriter::XlsxError> {
    use rust_xlsxwriter::{Format, Workbook};
    use stat_engine::data::ColumnData;
    let mut wb = Workbook::new();
    let sheet = wb.add_worksheet();
    // Excel sayfa adı: en çok 31 karakter, []:*?/\ olamaz.
    let name: String = ws
        .name
        .chars()
        .filter(|c| !"[]:*?/\\".contains(*c))
        .take(31)
        .collect();
    if !name.trim().is_empty() {
        sheet.set_name(name.trim())?;
    }
    let bold = Format::new().set_bold();
    for (j, col) in ws.columns.iter().enumerate() {
        let c = j as u16;
        sheet.write_string_with_format(0, c, &col.name, &bold)?;
        match &col.data {
            ColumnData::Numeric(v) => {
                for (i, x) in v.iter().enumerate() {
                    if let Some(x) = x {
                        sheet.write_number(i as u32 + 1, c, *x)?;
                    }
                }
            }
            ColumnData::Date(v) => {
                for (i, x) in v.iter().enumerate() {
                    if let Some(x) = x {
                        sheet.write_number(i as u32 + 1, c, *x as f64)?;
                    }
                }
            }
            ColumnData::Text(v) => {
                for (i, x) in v.iter().enumerate() {
                    if let Some(x) = x {
                        sheet.write_string(i as u32 + 1, c, x)?;
                    }
                }
            }
        }
    }
    wb.save_to_buffer()
}

/// Çalışma sayfasını CSV ya da Excel dosyası olarak kaydeder. CSV, Excel'in
/// Türkçe karakterleri tanıması için UTF-8 BOM ile yazılır; ondalık virgülde
/// alan ayırıcı `;` olur. Kullanıcı vazgeçerse `None`.
#[tauri::command]
async fn worksheet_export(
    app: AppHandle,
    worksheet: Worksheet,
    kind: String,
    decimal: manipulate::Decimal,
    suggested_name: String,
) -> Result<Option<String>, CommandError> {
    let (label, ext) = match kind.as_str() {
        "csv" => ("CSV", "csv"),
        "xlsx" => ("Excel", "xlsx"),
        _ => {
            return Err(CommandError::Internal {
                message: format!("bilinmeyen dosya türü: {kind}"),
            });
        }
    };
    let bytes = if ext == "csv" {
        let mut b = "\u{FEFF}".as_bytes().to_vec();
        b.extend(stat_engine::export::to_delimited(&worksheet, decimal).into_bytes());
        b
    } else {
        xlsx_bytes(&worksheet).map_err(io_err)?
    };
    let picked = app
        .dialog()
        .file()
        .add_filter(label, &[ext])
        .set_file_name(format!("{suggested_name}.{ext}"))
        .blocking_save_file();
    let Some(p) = picked else { return Ok(None) };
    let mut path = p.into_path().map_err(io_err)?;
    if path.extension().is_none() {
        path.set_extension(ext);
    }
    std::fs::write(&path, bytes).map_err(io_err)?;
    Ok(Some(file_name(&path)))
}

/// Projedeki analiz kayıtlarını siler ("Çıktıyı temizle").
#[tauri::command(async)]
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
            rsm_design_create,
            worksheet_transform,
            worksheet_export,
            worksheet_import,
            report_save
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
