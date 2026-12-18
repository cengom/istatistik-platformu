import { useEffect, useMemo, useRef, useState } from "react";
import { AnalysisDialog, type DialogKind } from "./components/AnalysisDialog";
import { AttributeDialog } from "./components/AttributeDialog";
import { ParetoDialog } from "./components/ParetoDialog";
import { AgreementDialog } from "./components/AgreementDialog";
import { LinearityDialog } from "./components/LinearityDialog";
import { CorrelationDialog } from "./components/CorrelationDialog";
import { BoxPlotDialog, type GroupGraphKind } from "./components/BoxPlotDialog";
import { ScatterDialog } from "./components/ScatterDialog";
import { TimeSeriesDialog } from "./components/TimeSeriesView";
import { GraphicalSummaryDialog } from "./components/GraphicalSummaryView";
import { CategoryChartDialog, type CategoryKind } from "./components/CategoryCharts";
import { FittedLineDialog } from "./components/FittedLineDialog";
import { RunChartDialog } from "./components/RunChartDialog";
import { MultiVariDialog } from "./components/MultiVariDialog";
import { ToleranceDialog } from "./components/ToleranceDialog";
import { StepwiseDialog } from "./components/StepwiseDialog";
import { LogisticDialog } from "./components/LogisticDialog";
import { Type1Dialog } from "./components/Type1Dialog";
import { PowerDialog } from "./components/PowerDialog";
import { NONPARAMETRIC_KINDS, NonparametricDialog, type NonparametricKind } from "./components/NonparametricDialog";
import { FactorDialog, type FactorKind } from "./components/FactorDialog";
import { HYPOTHESIS_TYPES, HypothesisDialog } from "./components/HypothesisDialog";
import { DesignDialog, FactorialDialog } from "./components/DoeDialog";
import { RsmAnalyzeDialog, RsmDesignDialog } from "./components/RsmDialog";
import { OptimizerDialog } from "./components/OptimizerDialog";
import { GlmDialog } from "./components/GlmDialog";
import { CATEGORICAL_KINDS, type CategoricalKind, CategoricalDialog } from "./components/CategoricalDialog";
import { MenuButton } from "./components/MenuButton";
import { CALC_KINDS, DATA_KINDS, DataDialog, type DataKind } from "./components/DataDialog";
import { GageSheetDialog, type GageSheetKind } from "./components/GageSheetDialog";
import { useUndoable } from "./lib/history";
import { TallyDialog } from "./components/TallyView";
import { OutlierDialog } from "./components/OutlierView";
import { CalculatorDialog, DistPlotDialog } from "./components/CalculatorView";
import { AcceptanceDialog, VarAcceptanceDialog } from "./components/AcceptanceView";
import { CauseEffectDialog } from "./components/CauseEffectView";
import { entryKey, isStale, OutputPane, type OutputEntry } from "./components/OutputPane";
import { type AnalysisGroup, ICONS, type ResultItem, Sidebar } from "./components/Sidebar";
import { QualityDialog, type QualityKind } from "./components/QualityDialog";
import { SAMPLES, sampleSheet } from "./samples";
import { WorksheetGrid } from "./components/WorksheetGrid";
import { clearAnalyses, createDesign, createRsmDesign, importWorksheet, newProject, saveReport, openProject, putWorksheet, runAnalysis, saveProject, transformWorksheet, exportWorksheet } from "./engine/api";
import type { AnalysisSpec, CommandError, DataOp, DesignTable, HypothesisType } from "./engine/types";
import { I18nContext, type Lang, type MessageKey, localeOf, makeTranslator, type Translate } from "./i18n";
import { emptySheet, fromWorksheet, mergeTransformed, newColumnId, toWorksheet, worksheetKey, type SheetState } from "./sheet";
import { THEME_CHOICES, type ThemeChoice, useTheme } from "./lib/theme";
import "./App.css";

/** Kısayol gösterimi: macOS'ta ⌘, diğerlerinde Ctrl. */
const IS_MAC = typeof navigator !== "undefined" && /Mac/.test(navigator.platform);
const shortcut = (key: string, shift = false) => (IS_MAC ? `${shift ? "⇧" : ""}⌘${key}` : `Ctrl+${shift ? "Shift+" : ""}${key}`);

function describeError(e: unknown, t: Translate): string {
  const err = e as CommandError;
  if (err && err.source === "engine") {
    const { code, ...vars } = err;
    if (code === "formula") {
      const f = vars as unknown as { position: number; reason: string; token: string };
      return t("err.formula", { position: f.position, reason: t(`formula.reason.${f.reason}` as MessageKey, { token: f.token }) });
    }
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
    case "box_plot":
      return "box.title";
    case "fitted_line":
      return "fit.title";
    case "run_chart":
      return "run.title";
    case "multi_vari":
      return "mv.title";
    case "tolerance_interval":
      return "tol.title";
    case "correlation":
      return spec.method === "spearman" ? "corr.titleSpearman" : "corr.titlePearson";
    case "regression":
      return "reg.title";
    case "stepwise_regression":
      return "step.title";
    case "logistic_regression":
      return "logit.title";
    case "control_chart":
      return "chart.title";
    case "capability_report":
      return "capr.title";
    case "capability":
      return "cap.title";
    case "distribution_capability":
      return "cap.dist.title";
    case "distribution_identification":
      return "distid.title";
    case "hypothesis_test":
      return `hyp.type.${spec.test.type}` as MessageKey;
    case "one_way_anova":
      return "anova.title";
    case "two_way_anova":
      return "anova2.title";
    case "equal_variances":
      return "eqvar.title";
    case "nonparametric":
      return `np.type.${spec.test.type}` as MessageKey;
    case "outlier_test":
      return "outlier.title";
    case "distribution_calculator":
      return "calc.title";
    case "individual_value_plot":
      return "ivp.title";
    case "interval_plot":
      return "ivl.title";
    case "scatter_plot":
      return "scatter.title";
    case "time_series_plot":
      return "ts.title";
    case "distribution_plot":
      return "dplot.title";
    case "bar_chart":
      return "bar.title";
    case "pie_chart":
      return "pie.title";
    case "graphical_summary":
      return "gsum.title";
    case "power_sample_size":
      return "power.title";
    case "attribute_chart":
      return "attr.title";
    case "histogram":
      return "hist.title";
    case "pareto":
      return "pareto.title";
    case "tally":
      return "tally.title";
    case "acceptance_sampling":
      return "acc.title";
    case "acceptance_variables":
    case "acceptance_variables_judge":
      return "accv.title";
    case "cause_effect":
      return "ce.title";
    case "probability_plot":
      return "prob.title";
    case "gage_rr":
      return spec.options?.nested ? "gage.titleNested" : "gage.title";
    case "attribute_agreement":
      return "agree.title";
    case "gage_linearity":
      return "lin.title";
    case "gage_type1":
      return "t1.title";
    case "time_weighted_chart":
      return spec.chart.type === "ewma" ? "tw.ewma" : "tw.cusum";
    case "between_within_chart":
      return "bw.title";
    case "attribute_capability":
      return spec.distribution === "binomial" ? "acap.titleBinomial" : "acap.titlePoisson";
    case "proportion_test":
      return spec.test.type === "one" ? "cat.type.proportion_one" : "cat.type.proportion_two";
    case "chi_square_independence":
      return "cat.type.chi_independence";
    case "goodness_of_fit":
      return "cat.type.goodness_of_fit";
    case "factorial":
      return "doe.title";
    case "response_surface":
      return "rsm.title";
    case "general_linear_model":
      return "glm.title";
    case "response_optimizer":
      return "opt.title";
  }
}

export default function App() {
  const [lang, setLang] = useState<Lang>("tr");
  const [theme, setTheme] = useTheme();
  const i18n = useMemo(() => ({ lang, t: makeTranslator(lang), locale: localeOf[lang] }), [lang]);
  const { t } = i18n;

  // Çalışma sayfası geri al / yinele geçmişiyle tutulur.
  const sheetHistory = useUndoable<SheetState>(() => emptySheet(6, 40, t("sheet.columnDefault")));
  const sheet = sheetHistory.state;
  const setSheet = sheetHistory.set;
  const [dataKind, setDataKind] = useState<DataKind | null>(null);
  const [gageSheet, setGageSheet] = useState<GageSheetKind | null>(null);
  const [dialog, setDialog] = useState<DialogKind | null>(null);
  const [quality, setQuality] = useState<QualityKind | null>(null);
  const [hypothesis, setHypothesis] = useState<HypothesisType | null>(null);
  const [factorDialog, setFactorDialog] = useState<FactorKind | null>(null);
  const [categorical, setCategorical] = useState<CategoricalKind | null>(null);
  const [doeDialog, setDoeDialog] = useState<"create" | "analyze" | "rsmCreate" | "rsmAnalyze" | "optimizer" | null>(null);
  const [attrOpen, setAttrOpen] = useState(false);
  const [attrCapOpen, setAttrCapOpen] = useState(false);
  const [paretoOpen, setParetoOpen] = useState(false);
  const [agreeOpen, setAgreeOpen] = useState(false);
  const [linOpen, setLinOpen] = useState(false);
  const [corrOpen, setCorrOpen] = useState(false);
  const [boxOpen, setBoxOpen] = useState(false);
  const [groupGraph, setGroupGraph] = useState<GroupGraphKind | null>(null);
  const [scatterOpen, setScatterOpen] = useState(false);
  const [tsOpen, setTsOpen] = useState(false);
  const [dplotOpen, setDplotOpen] = useState(false);
  const [categoryChart, setCategoryChart] = useState<CategoryKind | null>(null);
  const [gsumOpen, setGsumOpen] = useState(false);
  const [mvOpen, setMvOpen] = useState(false);
  const [tolOpen, setTolOpen] = useState(false);
  const [glmOpen, setGlmOpen] = useState(false);
  const [stepOpen, setStepOpen] = useState(false);
  const [fitOpen, setFitOpen] = useState(false);
  const [runOpen, setRunOpen] = useState(false);
  const [logitOpen, setLogitOpen] = useState(false);
  const [type1Open, setType1Open] = useState(false);
  const [npKind, setNpKind] = useState<NonparametricKind | null>(null);
  const [powerOpen, setPowerOpen] = useState(false);
  const [tallyOpen, setTallyOpen] = useState(false);
  const [outlierOpen, setOutlierOpen] = useState(false);
  const [calcOpen, setCalcOpen] = useState(false);
  const [accOpen, setAccOpen] = useState(false);
  const [accvOpen, setAccvOpen] = useState(false);
  const [ceOpen, setCeOpen] = useState(false);
  const [entries, setEntries] = useState<OutputEntry[]>([]);
  const [note, setNote] = useState<string | null>(null);
  const worksheet = useMemo(() => toWorksheet(sheet), [sheet]);
  const dataKey = useMemo(() => worksheetKey(sheet), [sheet]);

  // Dosya durumu: kaydedilen andaki veri ve çıktı parmak izi ile karşılaştırılır.
  const [fileName, setFileName] = useState<string | null>(null);
  const contentKey = `${dataKey}|${entries.map((e) => e.record?.id ?? "x").join(",")}`;
  const [savedKey, setSavedKey] = useState(contentKey);
  const dirty = contentKey !== savedKey;
  const [pending, setPending] = useState<null | (() => void)>(null);
  const [flash, setFlash] = useState<string | null>(null);
  /** Süren analiz sayısı; hesap arka planda yapıldığı için arayüz bu sırada kullanılabilir. */
  const [running, setRunning] = useState(0);

  // Motordaki çalışma sayfası bu anahtarla aynıysa yeniden gönderilmez: 100 bin
  // satırda her analizde ~4 MB JSON ve ~50 ms tasarruf. Yeni/aç projeyi
  // değiştirdiği için anahtar orada sıfırlanır.
  const sentKey = useRef<string | null>(null);
  const syncWorksheet = async () => {
    if (sentKey.current === dataKey) return;
    await putWorksheet(worksheet);
    sentKey.current = dataKey;
  };

  const fileError = (e: unknown) => {
    const message = describeError(e, t);
    setEntries((es) => [{ error: t("file.error", { message }), names: {}, dataKey }, ...es]);
  };

  /** Kaydedilmemiş değişiklik varsa önce sorar. */
  const guard = (action: () => void) => (dirty ? setPending(() => action) : action());

  const save = async (saveAs: boolean): Promise<boolean> => {
    try {
      await syncWorksheet();
      const name = await saveProject(saveAs);
      if (!name) return false;
      setFileName(name);
      setSavedKey(contentKey);
      setFlash(t("file.saved", { name }));
      setTimeout(() => setFlash(null), 2500);
      return true;
    } catch (e) {
      fileError(e);
      return false;
    }
  };

  const startNew = async () => {
    try {
      sentKey.current = null;
      await newProject();
      const fresh = emptySheet(6, 40, t("sheet.columnDefault"));
      sheetHistory.reset(fresh);
      setEntries([]);
      setNote(null);
      setFileName(null);
      setSavedKey(`${worksheetKey(fresh)}|`);
    } catch (e) {
      fileError(e);
    }
  };

  const open = async () => {
    try {
      sentKey.current = null;
      const r = await openProject();
      if (!r) return;
      const ws = r.project.worksheets[0];
      const next = ws ? fromWorksheet(ws, i18n.locale) : emptySheet(6, 40, t("sheet.columnDefault"));
      const key = worksheetKey(next);
      const names = Object.fromEntries((ws?.columns ?? []).map((c) => [c.id, c.name]));
      const loaded = [...r.project.analyses].reverse().map((record) => ({ record, names, dataKey: key }));
      sheetHistory.reset(next);
      setEntries(loaded);
      setNote(null);
      setFileName(r.file_name);
      setSavedKey(`${key}|${loaded.map((e) => e.record.id).join(",")}`);
    } catch (e) {
      fileError(e);
    }
  };

  // ⌘S / Ctrl+S kaydet, ⇧ ile farklı kaydet; ⌘O aç.
  const searchRef = useRef<HTMLInputElement>(null);
  const keyRef = useRef({ save, open: () => guard(open), undo: sheetHistory.undo, redo: sheetHistory.redo });
  keyRef.current = { save, open: () => guard(open), undo: sheetHistory.undo, redo: sheetHistory.redo };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey)) return;
      const k = e.key.toLowerCase();
      if (k === "s") {
        e.preventDefault();
        void keyRef.current.save(e.shiftKey);
      } else if (k === "o") {
        e.preventDefault();
        keyRef.current.open();
      } else if (k === "k") {
        // Analiz arama kutusu (kenar çubuğu).
        e.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
      } else if (k === "z" || k === "y") {
        // İletişim kutularındaki alanlarda tarayıcının kendi geri alması çalışır.
        if (document.activeElement?.closest(".dialog")) return;
        e.preventDefault();
        if (k === "y" || e.shiftKey) keyRef.current.redo();
        else keyRef.current.undo();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const run = async (spec: AnalysisSpec) => {
    setDialog(null);
    setQuality(null);
    setHypothesis(null);
    setFactorDialog(null);
    setCategorical(null);
    setDoeDialog(null);
    setAttrOpen(false);
    setAttrCapOpen(false);
    setParetoOpen(false);
    setAgreeOpen(false);
    setLinOpen(false);
    setCorrOpen(false);
    setBoxOpen(false);
    setGroupGraph(null);
    setScatterOpen(false);
    setTsOpen(false);
    setDplotOpen(false);
    setCategoryChart(null);
    setGsumOpen(false);
    setMvOpen(false);
    setTolOpen(false);
    setGlmOpen(false);
    setStepOpen(false);
    setFitOpen(false);
    setRunOpen(false);
    setLogitOpen(false);
    setType1Open(false);
    setNpKind(null);
    setPowerOpen(false);
    setTallyOpen(false);
    setOutlierOpen(false);
    setCalcOpen(false);
    setAccOpen(false);
    setAccvOpen(false);
    setCeOpen(false);
    const names = Object.fromEntries(worksheet.columns.map((c) => [c.id, c.name]));
    setRunning((n) => n + 1);
    try {
      await syncWorksheet();
      const record = await runAnalysis(spec);
      setEntries((es) => [{ record, names, dataKey }, ...es]);
    } catch (e) {
      const message = t("output.errorIn", { title: t(specTitle(spec)), message: describeError(e, t) });
      setEntries((es) => [{ error: message, names, dataKey }, ...es]);
    } finally {
      setRunning((n) => n - 1);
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

  /** Çıktı penceresindeki analizleri eski→yeni sırayla rapor dosyasına yazar. */
  const exportReport = async (kind: "pdf" | "docx") => {
    const sections = [...document.querySelectorAll<HTMLElement>(".output-entry:not(.error)")].reverse();
    if (sections.length === 0) {
      setFlash(t("report.empty"));
      setTimeout(() => setFlash(null), 2500);
      return;
    }
    try {
      setFlash(t("report.working"));
      const report = await import("./lib/report");
      const blocks = (await Promise.all(sections.map(report.entryBlocks))).flat();
      const meta = {
        title: t("report.title"),
        subtitle: [t("app.title"), fileName ?? t("file.untitled"), new Date().toLocaleString(i18n.locale)].join(" · "),
      };
      const bytes = kind === "pdf" ? await report.buildPdf(meta, blocks) : await report.buildDocx(meta, blocks);
      const name = await saveReport(report.toBase64(bytes), kind, t("report.fileName"));
      setFlash(name ? t("report.saved", { name }) : null);
      if (name) setTimeout(() => setFlash(null), 2500);
    } catch (e) {
      setFlash(null);
      fileError(e);
    }
  };

  /** Çalışma sayfasını CSV ya da Excel dosyasına yazar. */
  const exportData = async (kind: "csv" | "xlsx") => {
    try {
      const name = await exportWorksheet(
        worksheet,
        kind,
        i18n.locale.startsWith("tr") ? "comma" : "dot",
        sheet.name || t("file.untitled"),
      );
      if (name) {
        setFlash(t("file.exported", { name }));
        setTimeout(() => setFlash(null), 2500);
      }
    } catch (e) {
      fileError(e);
    }
  };

  /** Dış dosyayı okur ve çalışma sayfasının yerine koyar. */
  const importData = async () => {
    try {
      const r = await importWorksheet();
      if (!r) return;
      const parts = [
        t("import.done", { file: r.file_name, rows: r.rows, cols: r.worksheet.columns.length }),
      ];
      if (r.sheet) parts.push(t("import.sheet", { name: r.sheet }));
      if (r.delimiter) parts.push(t("import.delimiter", { d: r.delimiter === "\t" ? t("import.tab") : r.delimiter }));
      if (r.decimal) parts.push(t(r.decimal === "comma" ? "import.decimalComma" : "import.decimalDot"));
      if (r.encoding) parts.push(r.encoding);
      if (!r.header) parts.push(t("import.noHeader"));
      setSheet(fromWorksheet(r.worksheet, i18n.locale));
      setNote(parts.join(" · "));
    } catch (e) {
      fileError(e);
    }
  };

  const loadSample = (id: string) => {
    const sample = SAMPLES.find((s) => s.id === id);
    if (!sample) return;
    guard(() => {
      setSheet(sampleSheet(sample, i18n.locale));
      setNote(sample.note[lang]);
    });
  };

  /** Motorda tasarımı oluşturur ve yeni çalışma sayfası olarak yazar. */
  const makeDesign = async (produce: () => Promise<DesignTable>, sheetName: string, title: string, note: string) => {
    try {
      const d = await produce();
      const nf = new Intl.NumberFormat(i18n.locale, { useGrouping: false, maximumFractionDigits: 10 });
      const rows = Math.max(40, d.run_order.length + 5);
      const col = (name: string, values: (number | string)[]) => {
        const cells = values.map((v) => (typeof v === "number" ? nf.format(v) : v));
        while (cells.length < rows) cells.push("");
        return { id: newColumnId(), name, cells };
      };
      setSheet({
        id: "ws1",
        name: sheetName,
        rows,
        columns: [
          col(t("doe.colStdOrder"), d.std_order),
          col(t("doe.colRunOrder"), d.run_order),
          col(t("doe.colPointType"), d.point_type),
          ...d.factor_names.map((n, j) => col(n, d.values[j])),
          col(t("doe.colResponse"), []),
        ],
      });
      const info =
        d.resolution !== null
          ? `${t("doe.designInfo", {
              res: ["", "", "", "III", "IV", "V", "VI", "VII"][d.resolution] ?? String(d.resolution),
              gens: d.generators.join(", "),
              rel: d.defining_relation.join(" = "),
            })} `
          : "";
      setNote(info + note);
    } catch (e) {
      setEntries((es) => [
        { error: t("output.errorIn", { title, message: describeError(e, t) }), names: {}, dataKey },
        ...es,
      ]);
    }
  };

  /** Veri işlemini motorda uygular; sonuç geri alınabilir bir adım olarak yazılır. */
  const applyData = async (op: DataOp, kind: DataKind | GageSheetKind) => {
    setDataKind(null);
    setGageSheet(null);
    const title = t(`data.title.${kind}` as MessageKey);
    try {
      const r = await transformWorksheet(worksheet, {
        op,
        id_seed: newColumnId(),
        decimal: i18n.locale.startsWith("tr") ? "comma" : "dot",
      });
      setSheet((s) => mergeTransformed(s, r.worksheet, i18n.locale));
      const parts = [t("data.done", { title })];
      if (r.rows_affected > 0) parts.push(t("data.rowsRemoved", { n: r.rows_affected }));
      if (r.lost > 0) parts.push(t("data.lost", { n: r.lost }));
      if (r.undefined > 0) parts.push(t("data.undefined", { n: r.undefined }));
      setNote(parts.join(" "));
    } catch (e) {
      setEntries((es) => [
        { error: t("output.errorIn", { title, message: describeError(e, t) }), names: {}, dataKey },
        ...es,
      ]);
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

  // Kenar çubuğundaki sonuç listesi: çıktıyla aynı sıra (en yeni üstte).
  const results: ResultItem[] = entries.map((e, i) => ({
    key: entryKey(e, i),
    title: e.record ? t(specTitle(e.record.spec)) : t("side.error"),
    time: e.record ? new Date(e.record.created_at).toLocaleTimeString(i18n.locale, { hour: "2-digit", minute: "2-digit" }) : "",
    state: e.error ? "error" : isStale(e, dataKey) ? "stale" : "ok",
  }));
  const showResult = (key: string) => {
    if (maxed === "sheet") setMaxed(null);
    requestAnimationFrame(() =>
      outputRef.current?.querySelector(`[data-entry="${CSS.escape(key)}"]`)?.scrollIntoView({ behavior: "smooth", block: "start" }),
    );
  };

  // Analiz grupları: kenar çubuğunda listelenir ve aranır.
  const analysisGroups: AnalysisGroup[] = [
    {
      id: "stats",
      label: t("menu.stats"),
      icon: ICONS.stats,
      items: [
        { label: t("menu.descriptive"), onSelect: () => setDialog("descriptive") },
        { label: `${t("tally.title")}…`, onSelect: () => setTallyOpen(true) },
        { label: t("menu.histogram"), onSelect: () => setDialog("histogram") },
        { label: t("menu.boxplot"), onSelect: () => setBoxOpen(true) },
        { label: `${t("gsum.title")}…`, onSelect: () => setGsumOpen(true) },
        { label: `${t("ivp.title")}…`, onSelect: () => setGroupGraph("individual_value_plot") },
        { label: `${t("ivl.title")}…`, onSelect: () => setGroupGraph("interval_plot") },
        { label: `${t("scatter.title")}…`, onSelect: () => setScatterOpen(true) },
        { label: `${t("ts.title")}…`, onSelect: () => setTsOpen(true) },
        { label: `${t("bar.title")}…`, onSelect: () => setCategoryChart("bar_chart") },
        { label: `${t("pie.title")}…`, onSelect: () => setCategoryChart("pie_chart") },
        { label: t("menu.probability"), onSelect: () => setDialog("probability_plot") },
        { label: t("menu.distid"), onSelect: () => setDialog("distribution_identification") },
        { label: t("menu.correlation"), onSelect: () => setCorrOpen(true) },
        { label: t("menu.regression"), onSelect: () => setDialog("regression") },
        { label: t("menu.stepwise"), onSelect: () => setStepOpen(true) },
        { label: t("menu.fittedLine"), onSelect: () => setFitOpen(true) },
        { label: t("menu.logistic"), onSelect: () => setLogitOpen(true) },
        { label: t("menu.anova"), onSelect: () => setFactorDialog("one_way_anova") },
        { label: t("menu.anova2"), onSelect: () => setFactorDialog("two_way_anova") },
        { label: t("menu.glm"), onSelect: () => setGlmOpen(true) },
        { label: t("menu.eqvar"), onSelect: () => setFactorDialog("equal_variances") },
      ],
    },
    {
      id: "basic",
      label: t("menu.basic"),
      icon: ICONS.tests,
      items: [
        ...HYPOTHESIS_TYPES.map((h) => ({
          label: `${t(`hyp.type.${h}` as MessageKey)}…`,
          onSelect: () => setHypothesis(h),
        })),
        ...CATEGORICAL_KINDS.map((k) => ({
          label: `${t(`cat.type.${k}` as MessageKey)}…`,
          onSelect: () => setCategorical(k),
        })),
        ...NONPARAMETRIC_KINDS.map((k) => ({
          label: `${t(`np.type.${k}` as MessageKey)}…`,
          onSelect: () => setNpKind(k),
        })),
        { label: `${t("outlier.title")}…`, onSelect: () => setOutlierOpen(true) },
        { label: `${t("calc.title")}…`, onSelect: () => setCalcOpen(true) },
        { label: `${t("dplot.title")}…`, onSelect: () => setDplotOpen(true) },
        { label: t("menu.power"), onSelect: () => setPowerOpen(true) },
      ],
    },
    {
      id: "quality",
      label: t("menu.quality"),
      icon: ICONS.quality,
      items: [
        { label: t("menu.runChart"), onSelect: () => setRunOpen(true) },
        { label: t("menu.multiVari"), onSelect: () => setMvOpen(true) },
        { label: t("menu.controlChart"), onSelect: () => setQuality("control_chart") },
        { label: t("menu.attributeChart"), onSelect: () => setAttrOpen(true) },
        { label: t("menu.timeWeighted"), onSelect: () => setQuality("time_weighted") },
        { label: t("menu.capability"), onSelect: () => setQuality("capability") },
        { label: t("menu.capReport"), onSelect: () => setQuality("capability_report") },
        { label: t("menu.attrCapability"), onSelect: () => setAttrCapOpen(true) },
        { label: t("menu.tolerance"), onSelect: () => setTolOpen(true) },
        { label: `${t("data.title.gage_sheet")}…`, onSelect: () => setGageSheet("gage_sheet") },
        { label: t("menu.gage"), onSelect: () => setFactorDialog("gage_rr") },
        { label: t("menu.type1"), onSelect: () => setType1Open(true) },
        { label: t("menu.linearity"), onSelect: () => setLinOpen(true) },
        { label: `${t("data.title.agreement_sheet")}…`, onSelect: () => setGageSheet("agreement_sheet") },
        { label: t("menu.agreement"), onSelect: () => setAgreeOpen(true) },
        { label: t("menu.pareto"), onSelect: () => setParetoOpen(true) },
        { label: `${t("ce.title")}…`, onSelect: () => setCeOpen(true) },
        { label: `${t("acc.title")}…`, onSelect: () => setAccOpen(true) },
        { label: `${t("accv.title")}…`, onSelect: () => setAccvOpen(true) },
      ],
    },
    {
      id: "doe",
      label: t("menu.doe"),
      icon: ICONS.doe,
      items: [
        { label: t("menu.doeCreate"), onSelect: () => setDoeDialog("create") },
        { label: t("menu.doeAnalyze"), onSelect: () => setDoeDialog("analyze") },
        { label: t("menu.rsmCreate"), onSelect: () => setDoeDialog("rsmCreate") },
        { label: t("menu.rsmAnalyze"), onSelect: () => setDoeDialog("rsmAnalyze") },
        { label: t("menu.optimizer"), onSelect: () => setDoeDialog("optimizer") },
      ],
    },
  ];

  return (
    <I18nContext.Provider value={i18n}>
      <div className="app">
        <nav className="menubar">
          <span className="brand">
            {t("app.title")} <small>({t("app.workingName")})</small>
          </span>
          <div className="menu">
            <MenuButton
              label={t("menu.file")}
              items={[
                { label: t("menu.new"), onSelect: () => guard(startNew) },
                { label: `${t("menu.open")}  ${shortcut("O")}`, onSelect: () => guard(open) },
                { label: `${t("menu.save")}  ${shortcut("S")}`, onSelect: () => void save(false) },
                { label: `${t("menu.saveAs")}  ${shortcut("S", true)}`, onSelect: () => void save(true) },
                { label: t("menu.import"), onSelect: () => guard(() => void importData()) },
                { label: t("menu.exportCsv"), onSelect: () => void exportData("csv") },
                { label: t("menu.exportXlsx"), onSelect: () => void exportData("xlsx") },
                { label: t("menu.exportPdf"), onSelect: () => void exportReport("pdf") },
                { label: t("menu.exportDocx"), onSelect: () => void exportReport("docx") },
              ]}
            />
            <MenuButton
              label={t("menu.edit")}
              items={[
                { label: `${t("menu.undo")}  ${shortcut("Z")}`, onSelect: sheetHistory.undo },
                { label: `${t("menu.redo")}  ${shortcut("Z", true)}`, onSelect: sheetHistory.redo },
              ]}
            />
            <MenuButton
              label={t("menu.data")}
              items={DATA_KINDS.map((k) => ({
                label: `${t(`data.title.${k}` as MessageKey)}…`,
                onSelect: () => setDataKind(k),
              }))}
            />
            <MenuButton
              label={t("menu.calc")}
              items={CALC_KINDS.map((k) => ({
                label: `${t(`data.title.${k}` as MessageKey)}…`,
                onSelect: () => setDataKind(k),
              }))}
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
          <span className="file-state" title={dirty ? t("file.unsaved") : undefined}>
            {flash ?? `${fileName ?? t("file.untitled")}${dirty ? " •" : ""}`}
          </span>
          <select className="theme" value={theme} onChange={(e) => setTheme(e.target.value as ThemeChoice)} aria-label={t("theme.label")}>
            {THEME_CHOICES.map((c) => (
              <option key={c} value={c}>
                {t(`theme.${c}`)}
              </option>
            ))}
          </select>
          <button className="lang" onClick={() => setLang(lang === "tr" ? "en" : "tr")}>
            {t("menu.language")}
          </button>
        </nav>
        <div className="workspace">
        <Sidebar ref={searchRef} groups={analysisGroups} results={results} onShowResult={showResult} />
        <main className="panes" ref={panesRef} style={paneStyle}>
          {maxed !== "sheet" && (
            <section className="pane output-pane">
              <div className="pane-header">
                <h2>{t("output.title")}</h2>
                {running > 0 && (
                  <span className="running" role="status">
                    {t("output.running")}
                  </span>
                )}
                {entries.length > 0 && (
                  <button
                    onClick={() => {
                      setEntries([]);
                      void clearAnalyses().catch(fileError);
                    }}
                  >
                    {t("output.clear")}
                  </button>
                )}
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
                <button onClick={sheetHistory.undo} disabled={!sheetHistory.canUndo} title={shortcut("Z")}>
                  {t("menu.undo")}
                </button>
                <button onClick={sheetHistory.redo} disabled={!sheetHistory.canRedo} title={shortcut("Z", true)}>
                  {t("menu.redo")}
                </button>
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
        </div>
        {gageSheet && (
          <GageSheetDialog
            key={gageSheet}
            kind={gageSheet}
            onApply={(op) => void applyData(op, gageSheet)}
            onClose={() => setGageSheet(null)}
          />
        )}
        {dataKind && (
          <DataDialog
            key={dataKind}
            kind={dataKind}
            worksheet={worksheet}
            onApply={(op) => void applyData(op, dataKind)}
            onClose={() => setDataKind(null)}
          />
        )}
        {quality && (
          <QualityDialog kind={quality} worksheet={worksheet} onRun={run} onClose={() => setQuality(null)} />
        )}
        {pending && (
          <div className="dialog-backdrop" role="dialog" aria-modal="true">
            <div className="dialog confirm">
              <h2>{t("file.confirmTitle")}</h2>
              <p>{t("file.confirmBody")}</p>
              <div className="dialog-actions">
                <button onClick={() => setPending(null)}>{t("dialog.cancel")}</button>
                <button
                  onClick={() => {
                    const action = pending;
                    setPending(null);
                    action();
                  }}
                >
                  {t("file.discard")}
                </button>
                <button
                  className="primary"
                  onClick={async () => {
                    const action = pending;
                    setPending(null);
                    if (await save(false)) action();
                  }}
                >
                  {t("file.saveFirst")}
                </button>
              </div>
            </div>
          </div>
        )}
        {paretoOpen && <ParetoDialog worksheet={worksheet} onRun={run} onClose={() => setParetoOpen(false)} />}
        {agreeOpen && <AgreementDialog worksheet={worksheet} onRun={run} onClose={() => setAgreeOpen(false)} />}
        {linOpen && <LinearityDialog worksheet={worksheet} onRun={run} onClose={() => setLinOpen(false)} />}
        {runOpen && <RunChartDialog worksheet={worksheet} onRun={run} onClose={() => setRunOpen(false)} />}
        {fitOpen && <FittedLineDialog worksheet={worksheet} onRun={run} onClose={() => setFitOpen(false)} />}
        {glmOpen && <GlmDialog worksheet={worksheet} onRun={run} onClose={() => setGlmOpen(false)} />}
        {stepOpen && <StepwiseDialog worksheet={worksheet} onRun={run} onClose={() => setStepOpen(false)} />}
        {mvOpen && <MultiVariDialog worksheet={worksheet} onRun={run} onClose={() => setMvOpen(false)} />}
        {tolOpen && <ToleranceDialog worksheet={worksheet} onRun={run} onClose={() => setTolOpen(false)} />}
        {boxOpen && <BoxPlotDialog worksheet={worksheet} onRun={run} onClose={() => setBoxOpen(false)} />}
        {groupGraph && <BoxPlotDialog key={groupGraph} kind={groupGraph} worksheet={worksheet} onRun={run} onClose={() => setGroupGraph(null)} />}
        {gsumOpen && <GraphicalSummaryDialog worksheet={worksheet} onRun={run} onClose={() => setGsumOpen(false)} />}
        {scatterOpen && <ScatterDialog worksheet={worksheet} onRun={run} onClose={() => setScatterOpen(false)} />}
        {tsOpen && <TimeSeriesDialog worksheet={worksheet} onRun={run} onClose={() => setTsOpen(false)} />}
        {categoryChart && (
          <CategoryChartDialog key={categoryChart} kind={categoryChart} worksheet={worksheet} onRun={run} onClose={() => setCategoryChart(null)} />
        )}
        {corrOpen && <CorrelationDialog worksheet={worksheet} onRun={run} onClose={() => setCorrOpen(false)} />}
        {logitOpen && <LogisticDialog worksheet={worksheet} onRun={run} onClose={() => setLogitOpen(false)} />}
        {type1Open && <Type1Dialog worksheet={worksheet} onRun={run} onClose={() => setType1Open(false)} />}
        {accOpen && <AcceptanceDialog onRun={run} onClose={() => setAccOpen(false)} />}
        {accvOpen && <VarAcceptanceDialog worksheet={worksheet} onRun={run} onClose={() => setAccvOpen(false)} />}
        {ceOpen && <CauseEffectDialog worksheet={worksheet} onRun={run} onClose={() => setCeOpen(false)} />}
        {tallyOpen && <TallyDialog worksheet={worksheet} onRun={run} onClose={() => setTallyOpen(false)} />}
        {outlierOpen && <OutlierDialog worksheet={worksheet} onRun={run} onClose={() => setOutlierOpen(false)} />}
        {calcOpen && <CalculatorDialog onRun={run} onClose={() => setCalcOpen(false)} />}
        {dplotOpen && <DistPlotDialog onRun={run} onClose={() => setDplotOpen(false)} />}
        {powerOpen && <PowerDialog onRun={run} onClose={() => setPowerOpen(false)} />}
        {npKind && <NonparametricDialog kind={npKind} worksheet={worksheet} onRun={run} onClose={() => setNpKind(null)} />}
        {attrOpen && <AttributeDialog worksheet={worksheet} onRun={run} onClose={() => setAttrOpen(false)} />}
        {attrCapOpen && <AttributeDialog mode="capability" worksheet={worksheet} onRun={run} onClose={() => setAttrCapOpen(false)} />}
        {factorDialog && (
          <FactorDialog kind={factorDialog} worksheet={worksheet} onRun={run} onClose={() => setFactorDialog(null)} />
        )}
        {doeDialog === "create" && (
          <DesignDialog
            onCreate={(spec) => {
              setDoeDialog(null);
              guard(() => void makeDesign(() => createDesign(spec), t("doe.sheetName"), t("doe.createTitle"), t("doe.replaceNote")));
            }}
            onClose={() => setDoeDialog(null)}
          />
        )}
        {doeDialog === "analyze" && (
          <FactorialDialog worksheet={worksheet} onRun={run} onClose={() => setDoeDialog(null)} />
        )}
        {doeDialog === "rsmCreate" && (
          <RsmDesignDialog
            onCreate={(spec) => {
              setDoeDialog(null);
              guard(() => void makeDesign(() => createRsmDesign(spec), t("rsm.sheetName"), t("rsm.createTitle"), t("rsm.replaceNote")));
            }}
            onClose={() => setDoeDialog(null)}
          />
        )}
        {doeDialog === "rsmAnalyze" && (
          <RsmAnalyzeDialog worksheet={worksheet} onRun={run} onClose={() => setDoeDialog(null)} />
        )}
        {doeDialog === "optimizer" && (
          <OptimizerDialog worksheet={worksheet} onRun={run} onClose={() => setDoeDialog(null)} />
        )}
        {categorical && (
          <CategoricalDialog
            key={categorical}
            kind={categorical}
            worksheet={worksheet}
            onRun={run}
            onClose={() => setCategorical(null)}
          />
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
