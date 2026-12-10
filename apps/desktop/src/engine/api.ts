import { invoke } from "@tauri-apps/api/core";
import type { AnalysisRecord, AnalysisSpec, Worksheet } from "./types";

const now = () => new Date().toISOString();

export function putWorksheet(worksheet: Worksheet): Promise<void> {
  return invoke("worksheet_put", { worksheet, now: now() });
}

export function runAnalysis(spec: AnalysisSpec): Promise<AnalysisRecord> {
  return invoke("analysis_run", { spec, now: now() });
}
