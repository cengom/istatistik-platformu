import { invoke } from "@tauri-apps/api/core";
import { expandAllSeries } from "../lib/series";
import type { AnalysisRecord, Transform, TransformResult, ImportedFile, ImportOptions, AnalysisSpec, DesignTable, FactorialDesignSpec, RsmDesignSpec, Worksheet } from "./types";

const now = () => new Date().toISOString();

export function putWorksheet(worksheet: Worksheet): Promise<void> {
  return invoke("worksheet_put", { worksheet, now: now() });
}

export function runAnalysis(spec: AnalysisSpec): Promise<AnalysisRecord> {
  return invoke<AnalysisRecord>("analysis_run", { spec, now: now() }).then(expandAllSeries);
}

export interface Project {
  format_version: number;
  title: string;
  created_at: string;
  modified_at: string;
  worksheets: Worksheet[];
  analyses: AnalysisRecord[];
}

export function newProject(): Promise<Project> {
  return invoke<Project>("project_new", { now: now() }).then(expandAllSeries);
}

/** Kaydedilen dosyanın adı; kullanıcı vazgeçerse `null`. */
export function saveProject(saveAs: boolean): Promise<string | null> {
  return invoke("project_save", { now: now(), saveAs });
}

/** Açılan proje ve dosya adı; kullanıcı vazgeçerse `null`. */
export function openProject(): Promise<{ project: Project; file_name: string } | null> {
  return invoke<{ project: Project; file_name: string } | null>("project_open").then(expandAllSeries);
}

export function clearAnalyses(): Promise<void> {
  return invoke("analyses_clear");
}

export function createDesign(spec: FactorialDesignSpec): Promise<DesignTable> {
  return invoke("design_create", { spec });
}

export function createRsmDesign(spec: RsmDesignSpec): Promise<DesignTable> {
  return invoke("rsm_design_create", { spec });
}

/** CSV/metin ya da Excel/ODS dosyasından okunan çalışma sayfası; vazgeçilirse `null`. */
export function importWorksheet(options: ImportOptions = {}): Promise<ImportedFile | null> {
  return invoke("worksheet_import", { options });
}

/** Rapor baytlarını (base64) kullanıcının seçtiği dosyaya yazar; vazgeçilirse `null`. */
export function saveReport(dataBase64: string, kind: "pdf" | "docx", suggestedName: string): Promise<string | null> {
  return invoke("report_save", { dataBase64, kind, suggestedName });
}

/** Çalışma sayfasına veri işlemi uygular; proje durumuna dokunmaz. */
export function transformWorksheet(worksheet: Worksheet, transform: Transform): Promise<TransformResult> {
  return invoke("worksheet_transform", { worksheet, transform });
}

/** Çalışma sayfasını CSV ya da Excel dosyası olarak kaydeder; vazgeçilirse `null`. */
export function exportWorksheet(
  worksheet: Worksheet,
  kind: "csv" | "xlsx",
  decimal: "dot" | "comma",
  suggestedName: string,
): Promise<string | null> {
  return invoke("worksheet_export", { worksheet, kind, decimal, suggestedName });
}
