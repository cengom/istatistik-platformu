import type { AnalysisRecord, AnalysisSpec, RegressionResult, Summary } from "../engine/types";
import { memo, useCallback, useMemo, useRef, useState } from "react";
import { copySection, copySvgImage } from "../lib/clipboard";
import { type ResultSummary, type Tone, summarize } from "../lib/summary";
import { CapabilityView, DistributionCapabilityView } from "./CapabilityView";
import { IdentificationView } from "./IdentificationView";
import { NonparametricView, nonparametricTitle } from "./NonparametricView";
import { OutlierView } from "./OutlierView";
import { CalculatorView, DistPlotView } from "./CalculatorView";
import { IndividualValueView, IntervalPlotView, ScatterView } from "./GroupGraphViews";
import { TimeSeriesView } from "./TimeSeriesView";
import { BarChartView, PieChartView } from "./CategoryCharts";
import { GraphicalSummaryView } from "./GraphicalSummaryView";
import { PowerView } from "./PowerView";
import { AttributeChartView, BetweenWithinView, ControlChartView, type CopyFactory } from "./ControlChartView";
import { HistogramView } from "./HistogramView";
import { ResidualPlots } from "./ResidualPlots";
import { ParetoView, ProbabilityView } from "./GraphViews";
import { HypothesisView, hypothesisTitle } from "./HypothesisView";
import { AgreementView } from "./AgreementView";
import { AttributeCapabilityView } from "./AttributeCapabilityView";
import { LinearityView } from "./LinearityView";
import { CorrelationView } from "./CorrelationView";
import { BoxPlotView } from "./BoxPlotView";
import { FittedLineView } from "./FittedLineView";
import { RunChartView } from "./RunChartView";
import { CapabilityReportView } from "./CapabilityReportView";
import { MultiVariView } from "./MultiVariView";
import { ToleranceView } from "./ToleranceView";
import { LogisticView } from "./LogisticView";
import { StepwiseSteps } from "./StepwiseView";
import { Type1View } from "./Type1View";
import { TimeWeightedView } from "./TimeWeightedView";
import { EqualVariancesView, GageView, OneWayView, TwoWayView } from "./AnovaView";
import { FactorialView } from "./DoeView";
import { RsmView } from "./RsmView";
import { GlmView } from "./GlmView";
import { OptimizerView } from "./OptimizerView";
import { ContingencyView, GoodnessOfFitView, ProportionView, proportionTitle } from "./CategoricalView";
import { TallyView } from "./TallyView";
import { AcceptanceView, VarJudgementView } from "./AcceptanceView";
import { CauseEffectView } from "./CauseEffectView";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";

export interface OutputEntry {
  record?: AnalysisRecord;
  error?: string;
  /** Sütun kimliğinden ada; regresyon terim adları için. */
  names: Record<string, string>;
  /** Analiz çalıştığı andaki çalışma sayfasının parmak izi. */
  dataKey: string;
}

/** Sonucun kullandığı gözlem sayısı (başlıkta gösterilir). */
function observations(r: AnalysisRecord): number | null {
  switch (r.output.kind) {
    case "descriptive": {
      // Sütunların N'i eşitse başlıkta göster; farklıysa tablo zaten veriyor.
      const ns = r.output.columns.map((c) => c.summary.n);
      return ns.length > 0 && ns.every((n) => n === ns[0]) ? ns[0] : null;
    }
    case "regression":
    case "logistic_regression":
      return r.output.result.n;
    case "stepwise_regression":
      return r.output.result.fit.n;
    case "fitted_line":
      return r.output.result.n;
    case "run_chart":
      return r.output.result.values.length * r.output.result.subgroup_size;
    case "multi_vari":
    case "tolerance_interval":
      return r.output.result.n;
    case "box_plot":
      return r.output.result.boxes.reduce((a, b) => a + b.n, 0);
    case "correlation": {
      const ns = r.output.result.pairs.map((p) => p.n);
      return ns.length > 0 && ns.every((n) => n === ns[0]) ? ns[0] : null;
    }
    case "capability_report":
      return r.output.capability.n;
    case "capability":
    case "distribution_capability":
    case "distribution_identification":
      return r.output.result.n;
    case "control_chart":
      return r.output.result.location.points.reduce((a, p) => a + p.size, 0);
    case "one_way_anova":
    case "equal_variances":
    case "two_way_anova":
      return r.output.result.n;
    case "nonparametric":
      return r.output.result.groups.reduce((a, g) => a + g.n, 0);
    case "outlier_test":
      return r.output.result.n;
    case "distribution_calculator":
    case "distribution_plot":
      return null;
    case "time_series_plot":
      return Math.max(...r.output.result.series.map((s) => s.values.filter((v) => v !== null).length));
    case "individual_value_plot":
    case "interval_plot":
      return r.output.result.groups.reduce((a, g) => a + g.n, 0);
    case "scatter_plot":
      return r.output.result.x.length;
    case "bar_chart":
    case "pie_chart":
      return r.output.result.categories.reduce((a, c) => a + c.n, 0);
    case "graphical_summary":
      return r.output.result.summary.n;
    case "power_sample_size":
      return null;
    case "histogram":
      return r.output.result.n;
    case "pareto":
      return null;
    case "acceptance_sampling":
    case "acceptance_variables":
    case "cause_effect":
      return null;
    case "acceptance_variables_judge":
      return r.output.result.n;
    case "tally": {
      const ns = r.output.result.map((x) => x.n);
      return ns.length > 0 && ns.every((n) => n === ns[0]) ? ns[0] : null;
    }
    case "probability_plot":
      return r.output.result.x.length;
    case "attribute_chart":
      return r.output.result.series.points.length;
    case "attribute_capability":
      return r.output.result.rates.length;
    case "attribute_agreement": {
      const a = r.output.result;
      return a.parts * a.appraisers.length * a.trials;
    }
    case "gage_linearity":
      return r.output.result.n;
    case "gage_type1":
      return r.output.result.n;
    case "time_weighted_chart":
      return r.output.result.points.reduce((a, p) => a + p.size, 0);
    case "between_within_chart":
      return r.output.result.within.points.reduce((a, p) => a + p.size, 0);
    case "gage_rr": {
      const g = r.output.result;
      return g.parts * g.operators * g.replicates;
    }
    case "hypothesis_test": {
      const s = r.output.result.samples;
      // Eşleştirilmiş testte son satır farklardır; N onun N'idir.
      if (r.spec.kind === "hypothesis_test" && r.spec.test.type === "paired_t") return s[s.length - 1].n;
      return s.reduce((a, x) => a + x.n, 0);
    }
    case "proportion_test":
      return r.output.result.samples.reduce((a, x) => a + x.trials, 0);
    case "chi_square_independence":
      return r.output.result.total;
    case "goodness_of_fit":
      return r.output.result.total;
    case "factorial":
    case "response_surface":
    case "response_optimizer":
    case "general_linear_model":
      return r.output.result.n;
  }
}

const TITLES: Record<AnalysisRecord["output"]["kind"], MessageKey> = {
  descriptive: "desc.title",
  regression: "reg.title",
  stepwise_regression: "step.title",
  correlation: "corr.title",
  box_plot: "box.title",
  fitted_line: "fit.title",
  run_chart: "run.title",
  multi_vari: "mv.title",
  tolerance_interval: "tol.title",
  logistic_regression: "logit.title",
  control_chart: "chart.title",
  capability: "cap.title",
  capability_report: "capr.title",
  distribution_capability: "cap.dist.title",
  distribution_identification: "distid.title",
  hypothesis_test: "hyp.title",
  one_way_anova: "anova.title",
  two_way_anova: "anova2.title",
  equal_variances: "eqvar.title",
  nonparametric: "np.title",
  outlier_test: "outlier.title",
  distribution_calculator: "calc.title",
  individual_value_plot: "ivp.title",
  interval_plot: "ivl.title",
  scatter_plot: "scatter.title",
  time_series_plot: "ts.title",
  distribution_plot: "dplot.title",
  bar_chart: "bar.title",
  pie_chart: "pie.title",
  graphical_summary: "gsum.title",
  power_sample_size: "power.title",
  attribute_chart: "attr.title",
  attribute_capability: "acap.title",
  histogram: "hist.title",
  gage_rr: "gage.title",
  pareto: "pareto.title",
  tally: "tally.title",
  acceptance_sampling: "acc.title",
  acceptance_variables: "accv.title",
  acceptance_variables_judge: "accv.title",
  cause_effect: "ce.title",
  attribute_agreement: "agree.title",
  gage_linearity: "lin.title",
  gage_type1: "t1.title",
  time_weighted_chart: "tw.title",
  between_within_chart: "bw.title",
  probability_plot: "prob.title",
  proportion_test: "cat.type.proportion_one",
  chi_square_independence: "cat.type.chi_independence",
  goodness_of_fit: "cat.type.goodness_of_fit",
  factorial: "doe.title",
  response_surface: "rsm.title",
  general_linear_model: "glm.title",
  response_optimizer: "opt.title",
};

function titleOf(r: AnalysisRecord): MessageKey {
  if (r.spec.kind === "hypothesis_test") return hypothesisTitle(r.spec);
  if (r.spec.kind === "proportion_test") return proportionTitle(r.spec);
  if (r.spec.kind === "nonparametric") return nonparametricTitle(r.spec);
  if (r.spec.kind === "correlation") return r.spec.method === "spearman" ? "corr.titleSpearman" : "corr.titlePearson";
  if (r.spec.kind === "time_weighted_chart") return r.spec.chart.type === "ewma" ? "tw.ewma" : "tw.cusum";
  if (r.spec.kind === "attribute_capability")
    return r.spec.distribution === "binomial" ? "acap.titleBinomial" : "acap.titlePoisson";
  if (r.output.kind === "capability" && r.output.result.transform) return "cap.titleBoxCox";
  if (r.output.kind === "gage_rr" && r.output.result.options.nested) return "gage.titleNested";
  return TITLES[r.output.kind];
}

const SUMMARY_ROWS: [MessageKey, keyof Summary][] = [
  ["desc.n", "n"],
  ["desc.missing", "n_missing"],
  ["desc.mean", "mean"],
  ["desc.seMean", "se_mean"],
  ["desc.stdev", "std_dev"],
  ["desc.variance", "variance"],
  ["desc.cv", "cv_percent"],
  ["desc.min", "min"],
  ["desc.q1", "q1"],
  ["desc.median", "median"],
  ["desc.q3", "q3"],
  ["desc.max", "max"],
  ["desc.range", "range"],
  ["desc.iqr", "iqr"],
  ["desc.skewness", "skewness"],
  ["desc.kurtosis", "kurtosis"],
];

function DescriptiveTable({ columns }: { columns: { name: string; summary: Summary }[] }) {
  const { t, locale } = useI18n();
  return (
    <table className="result">
      <thead>
        <tr>
          <th>{t("desc.variable")}</th>
          {SUMMARY_ROWS.map(([label]) => (
            <th key={label}>{t(label)}</th>
          ))}
        </tr>
      </thead>
      <tbody>
        {columns.map((c) => (
          <tr key={c.name}>
            <th>{c.name}</th>
            {SUMMARY_ROWS.map(([label, key]) => (
              <td key={label}>{formatNumber(c.summary[key], locale)}</td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function RegressionView({
  result,
  terms,
  response,
  copyButton,
}: {
  result: RegressionResult;
  terms: string[];
  response: string;
  copyButton?: CopyFactory;
}) {
  const { t, locale } = useI18n();
  const f = (v: number) => formatNumber(v, locale);
  const termName = (p: number | null) => (p === null ? t("reg.constant") : terms[p]);
  const equation =
    `${response} = ` +
    result.coefficients
      .map((c, i) => {
        const v = f(Math.abs(c.estimate));
        const sign = c.estimate < 0 ? "- " : i === 0 ? "" : "+ ";
        return c.predictor === null ? `${sign}${v}` : `${sign}${v} ${termName(c.predictor)}`;
      })
      .join(" ");
  const total = { df: result.regression.df + result.residual.df, ss: result.regression.ss + result.residual.ss };
  const d = result.diagnostics ?? null;
  const hasVif = !!d && d.vif.some((v) => v !== null);
  const vifOf = (p: number | null) => (p === null || !d ? null : d.vif[p]);
  return (
    <>
      <h4>{t("reg.equation")}</h4>
      <p className="equation">{equation}</p>
      <h4>{t("reg.coefficients")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("reg.term")}</th>
            <th>{t("reg.coef")}</th>
            <th>{t("reg.se")}</th>
            <th>{t("reg.t")}</th>
            <th>{t("hyp.p")}</th>
            {hasVif && <th>VIF</th>}
          </tr>
        </thead>
        <tbody>
          {result.coefficients.map((c) => {
            const vif = vifOf(c.predictor);
            return (
              <tr key={String(c.predictor)}>
                <th>{termName(c.predictor)}</th>
                <td>{f(c.estimate)}</td>
                <td>{f(c.std_error)}</td>
                <td>{f(c.t_value)}</td>
                <td>{formatP(c.p_value, locale)}</td>
                {hasVif && <td className={vif !== null && vif > 10 ? "signal" : ""}>{vif === null ? "" : formatNumber(vif, locale, 4)}</td>}
              </tr>
            );
          })}
        </tbody>
      </table>
      <h4>{t("reg.summary")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("reg.s")}</th>
            <th>{t("reg.r2")}</th>
            <th>{t("reg.adjR2")}</th>
            <th>{t("reg.n")}</th>
            {d && <th>Durbin-Watson</th>}
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>{f(result.residual_std_dev)}</td>
            <td>{formatNumber(result.r_squared * 100, locale, 4)}%</td>
            <td>{formatNumber(result.adj_r_squared * 100, locale, 4)}%</td>
            <td>{result.n}</td>
            {d && <td>{formatNumber(d.durbin_watson, locale, 4)}</td>}
          </tr>
        </tbody>
      </table>
      <h4>{t("reg.anova")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("reg.source")}</th>
            <th>{t("reg.df")}</th>
            <th>{t("reg.ss")}</th>
            <th>{t("reg.ms")}</th>
            <th>{t("reg.f")}</th>
            <th>{t("hyp.p")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <th>{t("reg.regression")}</th>
            <td>{result.regression.df}</td>
            <td>{f(result.regression.ss)}</td>
            <td>{f(result.regression.ms)}</td>
            <td>{f(result.f_value)}</td>
            <td>{formatP(result.f_p_value, locale)}</td>
          </tr>
          <tr>
            <th>{t("reg.error")}</th>
            <td>{result.residual.df}</td>
            <td>{f(result.residual.ss)}</td>
            <td>{f(result.residual.ms)}</td>
            <td />
            <td />
          </tr>
          <tr>
            <th>{t("reg.total")}</th>
            <td>{total.df}</td>
            <td>{f(total.ss)}</td>
            <td />
            <td />
            <td />
          </tr>
        </tbody>
      </table>
      {hasVif && <p className="muted">{t("reg.vifNote")}</p>}
      {d && d.unusual.length > 0 && (
        <>
          <h4>{t("reg.unusual")}</h4>
          <table className="result">
            <thead>
              <tr>
                <th>{t("reg.obs")}</th>
                <th>{response}</th>
                <th>{t("reg.fitted")}</th>
                <th>{t("reg.residual")}</th>
                <th>{t("reg.stdResidual")}</th>
                <th>{t("reg.leverage")}</th>
                <th>Cook D</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {d.unusual.map((u) => (
                <tr key={u.index}>
                  <th>{u.index + 1}</th>
                  <td>{f(result.fitted[u.index] + result.residuals[u.index])}</td>
                  <td>{f(result.fitted[u.index])}</td>
                  <td>{f(result.residuals[u.index])}</td>
                  <td className={u.large_residual ? "signal" : ""}>{formatNumber(d.standardized[u.index], locale, 4)}</td>
                  <td className={u.high_leverage ? "signal" : ""}>{formatNumber(d.leverage[u.index], locale, 4)}</td>
                  <td>{formatNumber(d.cooks_distance[u.index], locale, 4)}</td>
                  <td className="text">
                    {[u.large_residual ? "R" : "", u.high_leverage ? "X" : ""].filter(Boolean).join(" ")}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="muted">{t("reg.unusualNote")}</p>
        </>
      )}
      {d && <ResidualPlots fitted={result.fitted} diagnostics={d} copyButton={copyButton} />}
    </>
  );
}

interface PaneProps {
  entries: OutputEntry[];
  currentDataKey: string;
  onRerun: (spec: AnalysisSpec) => void;
}

function CopyButton({ action, label }: { action: () => Promise<void>; label: string }) {
  const { t } = useI18n();
  const [state, setState] = useState<"idle" | "busy" | "done" | "failed">("idle");
  const run = async () => {
    setState("busy");
    try {
      await action();
      setState("done");
    } catch {
      setState("failed");
    }
    setTimeout(() => setState("idle"), 1800);
  };
  return (
    <button className="copy" onClick={run} disabled={state === "busy"}>
      {state === "busy"
        ? t("output.copying")
        : state === "done"
          ? t("output.copied")
          : state === "failed"
            ? t("output.copyFailed")
            : label}
    </button>
  );
}

const TONE_ICON: Record<Tone, string> = { good: "✓", warn: "!", bad: "✕", signal: "●", neutral: "○" };

/** Kartın başı: önce karar cümlesi, sonra ana değerler. */
function SummaryCard({ summary }: { summary: ResultSummary }) {
  const { t } = useI18n();
  return (
    <div className={`summary tone-${summary.tone}`} role="group" aria-label={t("sum.label")}>
      <p className="verdict">
        <span className="tone-icon" aria-hidden>
          {TONE_ICON[summary.tone]}
        </span>
        {summary.verdict}
      </p>
      {summary.kpis.length > 0 && (
        <dl className="kpis">
          {summary.kpis.map((k) => (
            <div key={k.label} className={k.tone ? `kpi tone-${k.tone}` : "kpi"}>
              <dt>{k.label}</dt>
              <dd>{k.value}</dd>
            </div>
          ))}
        </dl>
      )}
    </div>
  );
}

/**
 * Tek çıktı kartı. `memo`: çalışma sayfasında her tuşta App yeniden çizilir;
 * kayıt ve "güncel değil" durumu değişmedikçe kartlar (grafikler, tablolar)
 * yeniden çizilmez.
 */
const Entry = memo(function Entry({ e, stale, onRerun }: { e: OutputEntry; stale: boolean; onRerun: (spec: AnalysisSpec) => void }) {
  const { t, locale } = useI18n();
  const ref = useRef<HTMLElement>(null);
  const r = e.record!;
  const when = new Date(r.created_at).toLocaleString(locale);
  const n = observations(r);
  const summary = useMemo(() => summarize(r, t, locale), [r, t, locale]);
  return (
    <section ref={ref} className={stale ? "output-entry stale" : "output-entry"}>
      <header>
        <h3>{t(titleOf(r))}</h3>
        {n !== null && <span className="badge">{t("output.n", { n })}</span>}
        <time>{when}</time>
        <span className="spacer" />
        <CopyButton label={t("output.copy")} action={() => copySection(ref.current!)} />
      </header>
      {stale && (
        <p className="stale-note" data-no-copy>
          {t("output.stale")} <button onClick={() => onRerun(r.spec)}>{t("output.rerun")}</button>
        </p>
      )}
      {summary && <SummaryCard summary={summary} />}
      {r.output.kind === "descriptive" && <DescriptiveTable columns={r.output.columns} />}
      {r.output.kind === "regression" && r.spec.kind === "regression" && (
        <RegressionView
          result={r.output.result}
          response={e.names[r.spec.response] ?? r.spec.response}
          terms={r.spec.predictors.map((p) => e.names[p] ?? p)}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "stepwise_regression" && r.spec.kind === "stepwise_regression" && (() => {
        const names = r.spec.predictors.map((p) => e.names[p] ?? p);
        const res = r.output.result;
        return (
          <>
            <StepwiseSteps result={res} names={names} />
            <RegressionView
              result={res.fit}
              response={e.names[r.spec.response] ?? r.spec.response}
              terms={res.selected.map((i) => names[i])}
              copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
            />
          </>
        );
      })()}
      {r.output.kind === "multi_vari" && r.spec.kind === "multi_vari" && (
        <MultiVariView
          result={r.output.result}
          response={e.names[r.spec.response] ?? r.spec.response}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "tolerance_interval" && r.spec.kind === "tolerance_interval" && (
        <ToleranceView
          result={r.output.result}
          title={`${t("tol.title")}: ${e.names[r.spec.column] ?? r.spec.column}`}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "run_chart" && r.spec.kind === "run_chart" && (
        <RunChartView
          result={r.output.result}
          title={`${t("run.title")}: ${e.names[r.spec.column] ?? r.spec.column}`}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "fitted_line" && r.spec.kind === "fitted_line" && (
        <FittedLineView
          result={r.output.result}
          yName={e.names[r.spec.response] ?? r.spec.response}
          xName={e.names[r.spec.predictor] ?? r.spec.predictor}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "box_plot" && r.spec.kind === "box_plot" && (
        <BoxPlotView
          boxes={r.output.result.boxes}
          title={`${t("box.title")}: ${r.spec.columns.map((c) => e.names[c] ?? c).join(", ")}${r.spec.group ? ` / ${e.names[r.spec.group] ?? r.spec.group}` : ""}`}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "correlation" && r.spec.kind === "correlation" && (
        <CorrelationView
          result={r.output.result}
          names={r.spec.columns.map((c) => e.names[c] ?? c)}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "logistic_regression" && r.spec.kind === "logistic_regression" && (
        <LogisticView
          result={r.output.result}
          response={e.names[r.spec.response] ?? r.spec.response}
          terms={r.spec.predictors.map((p) => e.names[p] ?? p)}
          event={r.output.event}
          reference={r.output.reference}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "control_chart" && (
        <ControlChartView result={r.output.result} copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />} />
      )}
      {r.output.kind === "capability_report" && r.spec.kind === "capability_report" && (
        <CapabilityReportView
          control={r.output.control}
          capability={r.output.capability}
          probability={r.output.probability}
          lastSubgroups={r.output.last_subgroups}
          spread={r.output.spread}
          title={`${t("prob.title")}: ${e.names[r.spec.column] ?? r.spec.column}`}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "capability" && (
        <CapabilityView
          result={r.output.result}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "distribution_identification" && (
        <IdentificationView
          result={r.output.result}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "distribution_capability" && (
        <DistributionCapabilityView
          result={r.output.result}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "attribute_chart" && (
        <AttributeChartView result={r.output.result} copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />} />
      )}
      {r.output.kind === "attribute_capability" && (
        <AttributeCapabilityView
          result={r.output.result}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "acceptance_sampling" && (
        <AcceptanceView result={r.output.result} copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />} />
      )}
      {r.output.kind === "acceptance_variables" && (
        <AcceptanceView
          variables
          result={r.output.result}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "acceptance_variables_judge" && <VarJudgementView result={r.output.result} />}
      {r.output.kind === "cause_effect" && (
        <CauseEffectView result={r.output.result} copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />} />
      )}
      {r.output.kind === "tally" && <TallyView result={r.output.result} names={e.names} />}
      {r.output.kind === "pareto" && (
        <ParetoView result={r.output.result} copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />} />
      )}
      {r.output.kind === "probability_plot" && (
        <ProbabilityView
          result={r.output.result}
          title={r.spec.kind === "probability_plot" ? `${t("prob.title")}: ${e.names[r.spec.column] ?? r.spec.column}` : undefined}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "histogram" && (
        <HistogramView
          result={r.output.result}
          title={r.spec.kind === "histogram" ? (e.names[r.spec.column] ?? r.spec.column) : undefined}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "one_way_anova" && r.spec.kind === "one_way_anova" && (
        <OneWayView result={r.output.result} factorName={e.names[r.spec.factor] ?? r.spec.factor} />
      )}
      {r.output.kind === "nonparametric" && <NonparametricView result={r.output.result} />}
      {r.output.kind === "distribution_calculator" && <CalculatorView result={r.output.result} />}
      {r.output.kind === "individual_value_plot" && r.spec.kind === "individual_value_plot" && (
        <IndividualValueView
          result={r.output.result}
          title={`${t("ivp.title")}: ${r.spec.columns.map((c) => e.names[c] ?? c).join(", ")}${r.spec.group ? ` / ${e.names[r.spec.group] ?? r.spec.group}` : ""}`}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "interval_plot" && r.spec.kind === "interval_plot" && (
        <IntervalPlotView
          result={r.output.result}
          title={`${t("ivl.title")}: ${r.spec.columns.map((c) => e.names[c] ?? c).join(", ")}${r.spec.group ? ` / ${e.names[r.spec.group] ?? r.spec.group}` : ""}`}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "graphical_summary" && (
        <GraphicalSummaryView result={r.output.result} copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />} />
      )}
      {r.output.kind === "bar_chart" && r.spec.kind === "bar_chart" && (
        <BarChartView
          result={r.output.result}
          title={`${t("bar.title")}: ${e.names[r.spec.category] ?? r.spec.category}${r.spec.value ? ` / ${e.names[r.spec.value] ?? r.spec.value}` : ""}`}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "pie_chart" && r.spec.kind === "pie_chart" && (
        <PieChartView
          result={r.output.result}
          title={`${t("pie.title")}: ${e.names[r.spec.category] ?? r.spec.category}${r.spec.value ? ` / ${e.names[r.spec.value] ?? r.spec.value}` : ""}`}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "time_series_plot" && (
        <TimeSeriesView
          result={r.output.result}
          title={`${t("ts.title")}: ${r.output.result.series.map((x) => x.name).join(", ")}`}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "distribution_plot" && (
        <DistPlotView
          result={r.output.result}
          title={t("dplot.title")}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "scatter_plot" && (
        <ScatterView
          result={r.output.result}
          title={`${t("scatter.title")}: ${r.output.result.y_name} – ${r.output.result.x_name}`}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "outlier_test" && (
        <OutlierView
          result={r.output.result}
          row={r.output.row}
          values={r.output.values}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "power_sample_size" && (
        <PowerView
          result={r.output.result}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "equal_variances" && r.spec.kind === "equal_variances" && (
        <EqualVariancesView
          result={r.output.result}
          factorName={e.names[r.spec.factor] ?? r.spec.factor}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "two_way_anova" && r.spec.kind === "two_way_anova" && (
        <TwoWayView
          result={r.output.result}
          nameA={e.names[r.spec.factor_a] ?? r.spec.factor_a}
          nameB={e.names[r.spec.factor_b] ?? r.spec.factor_b}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "gage_rr" && <GageView result={r.output.result} />}
      {r.output.kind === "between_within_chart" && (
        <BetweenWithinView
          result={r.output.result}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "time_weighted_chart" && (
        <TimeWeightedView
          result={r.output.result}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "gage_type1" && (
        <Type1View
          result={r.output.result}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "gage_linearity" && (
        <LinearityView
          result={r.output.result}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "attribute_agreement" && (
        <AgreementView
          result={r.output.result}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "hypothesis_test" && r.spec.kind === "hypothesis_test" && (
        <HypothesisView spec={r.spec} result={r.output.result} names={e.names} />
      )}
      {r.output.kind === "proportion_test" && r.spec.kind === "proportion_test" && (
        <ProportionView spec={r.spec} result={r.output.result} />
      )}
      {r.output.kind === "chi_square_independence" && <ContingencyView result={r.output.result} />}
      {r.output.kind === "goodness_of_fit" && <GoodnessOfFitView result={r.output.result} />}
      {r.output.kind === "response_optimizer" && r.spec.kind === "response_optimizer" && (
        <OptimizerView
          result={r.output.result}
          goals={r.spec.goals}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "general_linear_model" && <GlmView result={r.output.result} />}
      {r.output.kind === "response_surface" && r.spec.kind === "response_surface" && (
        <RsmView
          result={r.output.result}
          response={e.names[r.spec.response] ?? r.spec.response}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
      {r.output.kind === "factorial" && r.spec.kind === "factorial" && (
        <FactorialView
          result={r.output.result}
          responseName={e.names[r.spec.response] ?? r.spec.response}
          copyButton={(svg) => <CopyButton label={t("output.copyChart")} action={() => copySvgImage(svg())} />}
        />
      )}
    </section>
  );
});

/** Çıktı kaydının sayfadaki kimliği (hata kayıtlarında sıra numarası). */
export const entryKey = (e: OutputEntry, i: number) => e.record?.id ?? `err${i}`;

/** Analizden sonra veri değişti mi? Özet veriyle çalışan oran testi ve güç analizi sayfaya bağlı değil; eskimez. */
export const isStale = (e: OutputEntry, currentDataKey: string) =>
  !!e.record &&
  e.record.spec.kind !== "proportion_test" &&
  e.record.spec.kind !== "power_sample_size" &&
  e.record.spec.kind !== "distribution_calculator" &&
  e.record.spec.kind !== "distribution_plot" &&
  e.dataKey !== currentDataKey;

export function OutputPane({ entries, currentDataKey, onRerun }: PaneProps) {
  const { t } = useI18n();
  // Kartlara sabit bir geri çağırma verilir ki `memo` işe yarasın.
  const rerunRef = useRef(onRerun);
  rerunRef.current = onRerun;
  const rerun = useCallback((spec: AnalysisSpec) => rerunRef.current(spec), []);
  if (entries.length === 0) return <p className="muted">{t("output.empty")}</p>;
  return (
    <div className="output-list">
      {entries.map((e, i) => (
        // `data-entry`: kenar çubuğundaki sonuç listesi bu kimlikle kaydırır.
        <div key={entryKey(e, i)} data-entry={entryKey(e, i)}>
          {e.error ? (
            <section className="output-entry error">{e.error}</section>
          ) : (
            <Entry e={e} stale={isStale(e, currentDataKey)} onRerun={rerun} />
          )}
        </div>
      ))}
    </div>
  );
}
