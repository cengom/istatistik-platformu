import { useEffect, useMemo, useRef, useState } from "react";
import { AnalysisDialog, type DialogKind } from "./components/AnalysisDialog";
import { AttributeDialog } from "./components/AttributeDialog";
import { FactorDialog, type FactorKind } from "./components/FactorDialog";
import { HYPOTHESIS_TYPES, HypothesisDialog } from "./components/HypothesisDialog";
import { MenuButton } from "./components/MenuButton";
import { OutputPane, type OutputEntry } from "./components/OutputPane";
import { QualityDialog, type QualityKind } from "./components/QualityDialog";
import { SAMPLES, sampleSheet } from "./samples";
import { WorksheetGrid } from "./components/WorksheetGrid";
import { putWorksheet, runAnalysis } from "./engine/api";
import type { AnalysisSpec, CommandError, HypothesisType } from "./engine/types";
import { I18nContext, type Lang, type MessageKey, localeOf, makeTranslator, type Translate } from "./i18n";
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

/** Hata mesajında hangi analizin başarısız olduğunu göstermek için. */
function specTitle(spec: AnalysisSpec): MessageKey {
  switch (spec.kind) {
    case "descriptive":
      return "desc.title";
    case "regression":
      return "reg.title";
    case "control_chart":
      return "chart.title";
    case "capability":
      return "cap.title";
    case "hypothesis_test":
      return `hyp.type.${spec.test.type}` as MessageKey;
    case "one_way_anova":
      return "anova.title";
    case "attribute_chart":
      return "attr.title";
    case "histogram":
      return "hist.title";
    case "gage_rr":
      return "gage.title";
  }
}

export default function App() {
  const [lang, setLang] = useState<Lang>("tr");
  const i18n = useMemo(() => ({ lang, t: makeTranslator(lang), locale: localeOf[lang] }), [lang]);
  const { t } = i18n;

  const [sheet, setSheet] = useState<SheetState>(() => emptySheet(6, 40, t("sheet.columnDefault")));
  const [dialog, setDialog] = useState<DialogKind | null>(null);
  const [quality, setQuality] = useState<QualityKind | null>(null);
  const [hypothesis, setHypothesis] = useState<HypothesisType | null>(null);
  const [factorDialog, setFactorDialog] = useState<FactorKind | null>(null);
  const [attrOpen, setAttrOpen] = useState(false);
  const [entries, setEntries] = useState<OutputEntry[]>([]);
  const [note, setNote] = useState<string | null>(null);
  const worksheet = useMemo(() => toWorksheet(sheet), [sheet]);
  const dataKey = useMemo(() => JSON.stringify(worksheet), [worksheet]);

  const run = async (spec: AnalysisSpec) => {
    setDialog(null);
    setQuality(null);
    setHypothesis(null);
    setFactorDialog(null);
    setAttrOpen(false);
    const names = Object.fromEntries(worksheet.columns.map((c) => [c.id, c.name]));
    try {
      await putWorksheet(worksheet);
      const record = await runAnalysis(spec);
      setEntries((es) => [{ record, names, dataKey }, ...es]);
    } catch (e) {
      const message = t("output.errorIn", { title: t(specTitle(spec)), message: describeError(e, t) });
      setEntries((es) => [{ error: message, names, dataKey }, ...es]);
    }
  };

  // Yeni sonuç en üste eklenir; çıktı aşağı kaydırılmışsa başa dön.
  const outputRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    outputRef.current?.scrollTo({ top: 0, behavior: "smooth" });
  }, [entries.length]);

  // Bölme boyutları: çıktı bölmesinin yüksekliği oranı ve büyütülmüş bölme.
  const [split, setSplit] = useState(0.45);
  const [maxed, setMaxed] = useState<"output" | "sheet" | null>(null);
  const panesRef = useRef<HTMLElement>(null);
  const paneStyle =
    maxed === null ? { gridTemplateRows: `${split}fr 10px ${1 - split}fr` } : { gridTemplateRows: "1fr" };
  const startDrag = (e: React.MouseEvent) => {
    e.preventDefault();
    const rect = panesRef.current!.getBoundingClientRect();
    const move = (ev: MouseEvent) => {
      const f = (ev.clientY - rect.top) / rect.height;
      setSplit(Math.min(0.85, Math.max(0.12, f)));
    };
    const up = () => {
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", up);
      document.body.style.cursor = "";
    };
    document.body.style.cursor = "row-resize";
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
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
                { label: t("menu.histogram"), onSelect: () => setDialog("histogram") },
                { label: t("menu.regression"), onSelect: () => setDialog("regression") },
                { label: t("menu.anova"), onSelect: () => setFactorDialog("one_way_anova") },
              ]}
            />
            <MenuButton
              label={t("menu.basic")}
              items={HYPOTHESIS_TYPES.map((h) => ({
                label: `${t(`hyp.type.${h}` as MessageKey)}…`,
                onSelect: () => setHypothesis(h),
              }))}
            />
            <MenuButton
              label={t("menu.quality")}
              items={[
                { label: t("menu.controlChart"), onSelect: () => setQuality("control_chart") },
                { label: t("menu.attributeChart"), onSelect: () => setAttrOpen(true) },
                { label: t("menu.capability"), onSelect: () => setQuality("capability") },
                { label: t("menu.gage"), onSelect: () => setFactorDialog("gage_rr") },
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
        <main className="panes" ref={panesRef} style={paneStyle}>
          {maxed !== "sheet" && (
            <section className="pane output-pane">
              <div className="pane-header">
                <h2>{t("output.title")}</h2>
                {entries.length > 0 && <button onClick={() => setEntries([])}>{t("output.clear")}</button>}
                <button onClick={() => setMaxed(maxed === "output" ? null : "output")}>
                  {maxed === "output" ? t("pane.restore") : t("pane.maximize")}
                </button>
              </div>
              <div className="pane-body" ref={outputRef}>
                <OutputPane entries={entries} currentDataKey={dataKey} onRerun={run} />
              </div>
            </section>
          )}
          {maxed === null && (
            <div
              className="splitter"
              role="separator"
              aria-orientation="horizontal"
              onMouseDown={startDrag}
              onDoubleClick={() => setSplit(0.45)}
            />
          )}
          {maxed !== "output" && (
            <section className="pane sheet-pane">
              <div className="pane-header">
                <h2>{t("sheet.title")}</h2>
                <button onClick={addColumn}>{t("sheet.addColumn")}</button>
                <button onClick={addRows}>{t("sheet.addRows")}</button>
                <button onClick={() => setMaxed(maxed === "sheet" ? null : "sheet")}>
                  {maxed === "sheet" ? t("pane.restore") : t("pane.maximize")}
                </button>
              </div>
              {note ? <p className="sample-note">{note}</p> : <p className="muted hint">{t("sheet.hint")}</p>}
              <WorksheetGrid sheet={sheet} onChange={setSheet} />
            </section>
          )}
        </main>
        {quality && (
          <QualityDialog kind={quality} worksheet={worksheet} onRun={run} onClose={() => setQuality(null)} />
        )}
        {attrOpen && <AttributeDialog worksheet={worksheet} onRun={run} onClose={() => setAttrOpen(false)} />}
        {factorDialog && (
          <FactorDialog kind={factorDialog} worksheet={worksheet} onRun={run} onClose={() => setFactorDialog(null)} />
        )}
        {hypothesis && (
          <HypothesisDialog initial={hypothesis} worksheet={worksheet} onRun={run} onClose={() => setHypothesis(null)} />
        )}
        {dialog && (
          <AnalysisDialog kind={dialog} worksheet={worksheet} onRun={run} onClose={() => setDialog(null)} />
        )}
      </div>
    </I18nContext.Provider>
  );
}
