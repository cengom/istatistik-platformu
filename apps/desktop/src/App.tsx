import { useMemo, useState } from "react";
import { AnalysisDialog, type DialogKind } from "./components/AnalysisDialog";
import { MenuButton } from "./components/MenuButton";
import { OutputPane, type OutputEntry } from "./components/OutputPane";
import { QualityDialog, type QualityKind } from "./components/QualityDialog";
import { SAMPLES, sampleSheet } from "./samples";
import { WorksheetGrid } from "./components/WorksheetGrid";
import { putWorksheet, runAnalysis } from "./engine/api";
import type { AnalysisSpec, CommandError } from "./engine/types";
import { I18nContext, type Lang, localeOf, makeTranslator, type Translate } from "./i18n";
import { emptySheet, newColumnId, toWorksheet, type SheetState } from "./sheet";
import "./App.css";

function describeError(e: unknown, t: Translate): string {
  const err = e as CommandError;
  if (err && err.source === "engine") {
    const { code, ...vars } = err;
    return t(`err.${code}`, vars as Record<string, string | number>);
  }
  if (err && err.source === "internal") return t("err.internal", { message: err.message });
  return t("err.internal", { message: String(e) });
}

export default function App() {
  const [lang, setLang] = useState<Lang>("tr");
  const i18n = useMemo(() => ({ lang, t: makeTranslator(lang), locale: localeOf[lang] }), [lang]);
  const { t } = i18n;

  const [sheet, setSheet] = useState<SheetState>(() => emptySheet(6, 40, t("sheet.columnDefault")));
  const [dialog, setDialog] = useState<DialogKind | null>(null);
  const [quality, setQuality] = useState<QualityKind | null>(null);
  const [entries, setEntries] = useState<OutputEntry[]>([]);
  const [note, setNote] = useState<string | null>(null);
  const worksheet = useMemo(() => toWorksheet(sheet), [sheet]);
  const dataKey = useMemo(() => JSON.stringify(worksheet), [worksheet]);

  const run = async (spec: AnalysisSpec) => {
    setDialog(null);
    setQuality(null);
    const names = Object.fromEntries(worksheet.columns.map((c) => [c.id, c.name]));
    try {
      await putWorksheet(worksheet);
      const record = await runAnalysis(spec);
      setEntries((es) => [{ record, names, dataKey }, ...es]);
    } catch (e) {
      setEntries((es) => [{ error: describeError(e, t), names, dataKey }, ...es]);
    }
  };

  const loadSample = (id: string) => {
    const sample = SAMPLES.find((s) => s.id === id);
    if (!sample) return;
    setSheet(sampleSheet(sample, i18n.locale));
    setNote(sample.note[lang]);
  };

  const addColumn = () =>
    setSheet((s) => ({
      ...s,
      columns: [
        ...s.columns,
        { id: newColumnId(), name: `${t("sheet.columnDefault")} ${s.columns.length + 1}`, cells: Array(s.rows).fill("") },
      ],
    }));

  const addRows = () =>
    setSheet((s) => ({
      ...s,
      rows: s.rows + 10,
      columns: s.columns.map((c) => ({ ...c, cells: [...c.cells, ...Array(10).fill("")] })),
    }));

  return (
    <I18nContext.Provider value={i18n}>
      <div className="app">
        <nav className="menubar">
          <span className="brand">
            {t("app.title")} <small>({t("app.workingName")})</small>
          </span>
          <div className="menu">
            <MenuButton
              label={t("menu.stats")}
              items={[
                { label: t("menu.descriptive"), onSelect: () => setDialog("descriptive") },
                { label: t("menu.regression"), onSelect: () => setDialog("regression") },
              ]}
            />
            <MenuButton
              label={t("menu.quality")}
              items={[
                { label: t("menu.controlChart"), onSelect: () => setQuality("control_chart") },
                { label: t("menu.capability"), onSelect: () => setQuality("capability") },
              ]}
            />
          </div>
          <select className="samples" value="" onChange={(e) => loadSample(e.target.value)} aria-label={t("menu.samples")}>
            <option value="">{t("menu.samples")}</option>
            {SAMPLES.map((s) => (
              <option key={s.id} value={s.id}>
                {s.title[lang]}
              </option>
            ))}
          </select>
          <button className="lang" onClick={() => setLang(lang === "tr" ? "en" : "tr")}>
            {t("menu.language")}
          </button>
        </nav>
        <main className="panes">
          <section className="pane output-pane">
            <h2>{t("output.title")}</h2>
            <OutputPane entries={entries} currentDataKey={dataKey} onRerun={run} />
          </section>
          <section className="pane sheet-pane">
            <div className="pane-header">
              <h2>{t("sheet.title")}</h2>
              <button onClick={addColumn}>{t("sheet.addColumn")}</button>
              <button onClick={addRows}>{t("sheet.addRows")}</button>
            </div>
            {note ? <p className="sample-note">{note}</p> : <p className="muted hint">{t("sheet.hint")}</p>}
            <WorksheetGrid sheet={sheet} onChange={setSheet} />
          </section>
        </main>
        {quality && (
          <QualityDialog kind={quality} worksheet={worksheet} onRun={run} onClose={() => setQuality(null)} />
        )}
        {dialog && (
          <AnalysisDialog kind={dialog} worksheet={worksheet} onRun={run} onClose={() => setDialog(null)} />
        )}
      </div>
    </I18nContext.Provider>
  );
}
