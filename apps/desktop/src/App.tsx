import { useMemo, useState } from "react";
import { AnalysisDialog, type DialogKind } from "./components/AnalysisDialog";
import { OutputPane, type OutputEntry } from "./components/OutputPane";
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
  const [entries, setEntries] = useState<OutputEntry[]>([]);
  const worksheet = useMemo(() => toWorksheet(sheet), [sheet]);

  const run = async (spec: AnalysisSpec) => {
    setDialog(null);
    const names = Object.fromEntries(worksheet.columns.map((c) => [c.id, c.name]));
    try {
      await putWorksheet(worksheet);
      const record = await runAnalysis(spec);
      setEntries((es) => [{ record, names }, ...es]);
    } catch (e) {
      setEntries((es) => [{ error: describeError(e, t), names }, ...es]);
    }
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
            <span className="menu-label">{t("menu.stats")}</span>
            <button onClick={() => setDialog("descriptive")}>{t("menu.descriptive")}</button>
            <button onClick={() => setDialog("regression")}>{t("menu.regression")}</button>
          </div>
          <button className="lang" onClick={() => setLang(lang === "tr" ? "en" : "tr")}>
            {t("menu.language")}
          </button>
        </nav>
        <main className="panes">
          <section className="pane output-pane">
            <h2>{t("output.title")}</h2>
            <OutputPane entries={entries} />
          </section>
          <section className="pane sheet-pane">
            <div className="pane-header">
              <h2>{t("sheet.title")}</h2>
              <button onClick={addColumn}>{t("sheet.addColumn")}</button>
              <button onClick={addRows}>{t("sheet.addRows")}</button>
            </div>
            <p className="muted hint">{t("sheet.hint")}</p>
            <WorksheetGrid sheet={sheet} onChange={setSheet} />
          </section>
        </main>
        {dialog && (
          <AnalysisDialog kind={dialog} worksheet={worksheet} onRun={run} onClose={() => setDialog(null)} />
        )}
      </div>
    </I18nContext.Provider>
  );
}
