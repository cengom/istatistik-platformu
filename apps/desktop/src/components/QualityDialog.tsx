import { useRemembered, existing } from "../lib/remember";
import type { AnalysisSpec, ChartType, FitDistribution, SubgroupSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";
import { VariablePicker } from "./VariablePicker";

export type QualityKind = "control_chart" | "capability" | "capability_report" | "time_weighted";

/** Kontrol grafiği seçimi: motorun ChartType'ı ya da gruplar arası/içi. */
type ChartChoice = ChartType | "imr_r" | "imr_s";

interface Props {
  kind: QualityKind;
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Boş metin → null, sayı → sayı, geçersiz → undefined. */
const num = (s: string) => parseCell(s);

export function QualityDialog({ kind, worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [pickedRaw, setPicked] = useRemembered<string[]>(`quality:${kind}`, "picked", []);
  const picked = existing(pickedRaw, numeric);
  const column = picked[0] ?? "";
  const [chart, setChart] = useRemembered<ChartChoice>(`quality:${kind}`, "chart", "i_mr");
  const [by, setBy] = useRemembered<"size" | "column">(`quality:${kind}`, "by", "size");
  const [size, setSize] = useRemembered(`quality:${kind}`, "size", "1");
  const [groupColRaw, setGroupCol] = useRemembered(`quality:${kind}`, "groupCol", "");
  // Hatırlanan sütun artık yoksa ilk sütuna dön.
  const groupCol = existing([groupColRaw], worksheet.columns)[0] ?? worksheet.columns[0]?.id ?? "";
  const [mean, setMean] = useRemembered(`quality:${kind}`, "mean", "");
  const [sigma, setSigma] = useRemembered(`quality:${kind}`, "sigma", "");
  const [lsl, setLsl] = useRemembered(`quality:${kind}`, "lsl", "");
  const [usl, setUsl] = useRemembered(`quality:${kind}`, "usl", "");
  const [target, setTarget] = useRemembered(`quality:${kind}`, "target", "");
  const [transform, setTransform] = useRemembered<"none" | "auto" | "fixed" | "johnson">(`quality:${kind}`, "transform", "none");
  const [lambda, setLambda] = useRemembered(`quality:${kind}`, "lambda", "0");
  const [distribution, setDistribution] = useRemembered<FitDistribution>(`quality:${kind}`, "distribution", "normal");
  const [bwSigma, setBwSigma] = useRemembered(`quality:${kind}`, "betweenWithin", false);
  const [twChart, setTwChart] = useRemembered<"ewma" | "cusum">(`quality:${kind}`, "twChart", "ewma");
  const [ewmaLambda, setEwmaLambda] = useRemembered(`quality:${kind}`, "ewmaLambda", "0,2");
  const [ewmaL, setEwmaL] = useRemembered(`quality:${kind}`, "ewmaL", "3");
  const [cusumK, setCusumK] = useRemembered(`quality:${kind}`, "cusumK", "0,5");
  const [cusumH, setCusumH] = useRemembered(`quality:${kind}`, "cusumH", "4");
  const timeWeighted = kind === "time_weighted";
  const betweenWithin = kind === "control_chart" && (chart === "imr_r" || chart === "imr_s");
  const known = (kind === "control_chart" && !betweenWithin) || timeWeighted;

  const sizeNum = Number(size);
  const subgroup: SubgroupSpec | null =
    by === "column"
      ? groupCol
        ? { by: "column", column: groupCol }
        : null
      : Number.isInteger(sizeNum) && sizeNum >= 1
        ? { by: "size", size: sizeNum }
        : null;

  const values = [mean, sigma, lsl, usl, target].map(num);
  const allValid = values.every((v) => v !== undefined);
  const [m, s, l, u, tg] = values as (number | null)[];
  const specOk = known || betweenWithin || l !== null || u !== null;
  const twParams = (twChart === "ewma" ? [ewmaLambda, ewmaL] : [cusumK, cusumH]).map(num);
  const twOk =
    !timeWeighted ||
    (twChart === "ewma"
      ? typeof twParams[0] === "number" && twParams[0] > 0 && twParams[0] <= 1 && typeof twParams[1] === "number" && twParams[1] > 0
      : typeof twParams[0] === "number" && twParams[0] >= 0 && typeof twParams[1] === "number" && twParams[1] > 0);

  const lam = num(lambda);
  const lambdaOk = transform !== "fixed" || typeof lam === "number";
  const canRun = column !== "" && subgroup !== null && allValid && specOk && lambdaOk && twOk;

  const run = () => {
    if (!subgroup) return;
    if (timeWeighted) {
      const [a, b] = twParams as number[];
      onRun({
        kind: "time_weighted_chart",
        worksheet: worksheet.id,
        column,
        subgroup,
        chart: twChart === "ewma" ? { type: "ewma", lambda: a, l: b } : { type: "cusum", k: a, h: b },
        known: { mean: m, sigma: s },
      });
    } else if (kind === "control_chart" && (chart === "imr_r" || chart === "imr_s")) {
      onRun({
        kind: "between_within_chart",
        worksheet: worksheet.id,
        column,
        subgroup,
        within: chart === "imr_r" ? "range" : "std_dev",
      });
    } else if (kind === "control_chart") {
      onRun({ kind, worksheet: worksheet.id, column, chart: chart as ChartType, subgroup, known: { mean: m, sigma: s } });
    } else if (kind === "capability_report") {
      onRun({ kind, worksheet: worksheet.id, column, subgroup, spec: { lsl: l, usl: u, target: tg } });
    } else if (distribution !== "normal") {
      onRun({ kind: "distribution_capability", worksheet: worksheet.id, column, spec: { lsl: l, usl: u, target: tg }, distribution });
    } else {
      onRun({
        kind,
        worksheet: worksheet.id,
        column,
        subgroup,
        spec: { lsl: l, usl: u, target: tg },
        ...(bwSigma && !(subgroup.by === "size" && subgroup.size === 1) ? { within_method: "between_within" as const } : {}),
        ...(transform === "none"
          ? {}
          : transform === "johnson"
            ? { transform: { type: "johnson" as const } }
            : { transform: { type: "box_cox" as const, ...(transform === "fixed" ? { lambda: lam as number } : {}) } }),
      });
    }
  };

  const chooseChart = (c: ChartChoice) => {
    setChart(c);
    if (c === "i_mr") {
      setBy("size");
      setSize("1");
    } else if (size === "1") {
      setSize("5");
    }
  };

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>
          {timeWeighted
            ? t("tw.title")
            : kind === "control_chart"
              ? t("chart.title")
              : kind === "capability_report"
                ? t("capr.title")
                : distribution !== "normal"
                ? t("cap.dist.title")
                : t("cap.title")}
        </h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            {kind === "control_chart" && (
              <label className="field">
                <span>{t("dialog.chartType")}</span>
                <select value={chart} onChange={(e) => chooseChart(e.target.value as ChartChoice)}>
                  <option value="i_mr">{t("dialog.chart.i_mr")}</option>
                  <option value="xbar_r">{t("dialog.chart.xbar_r")}</option>
                  <option value="xbar_s">{t("dialog.chart.xbar_s")}</option>
                  <option value="imr_r">{t("dialog.chart.imr_r")}</option>
                  <option value="imr_s">{t("dialog.chart.imr_s")}</option>
                </select>
              </label>
            )}
            {timeWeighted && (
              <div className="field-row">
                <label className="field">
                  <span>{t("dialog.chartType")}</span>
                  <select value={twChart} onChange={(e) => setTwChart(e.target.value as "ewma" | "cusum")}>
                    <option value="ewma">{t("tw.ewma")}</option>
                    <option value="cusum">{t("tw.cusum")}</option>
                  </select>
                </label>
                {twChart === "ewma" ? (
                  <>
                    <label className="field">
                      <span>{t("tw.lambda")}</span>
                      <input className="small" value={ewmaLambda} onChange={(e) => setEwmaLambda(e.target.value)} />
                    </label>
                    <label className="field">
                      <span>{t("tw.l")}</span>
                      <input className="small" value={ewmaL} onChange={(e) => setEwmaL(e.target.value)} />
                    </label>
                  </>
                ) : (
                  <>
                    <label className="field">
                      <span>{t("tw.k")}</span>
                      <input className="small" value={cusumK} onChange={(e) => setCusumK(e.target.value)} />
                    </label>
                    <label className="field">
                      <span>{t("tw.h")}</span>
                      <input className="small" value={cusumH} onChange={(e) => setCusumH(e.target.value)} />
                    </label>
                  </>
                )}
              </div>
            )}
            <VariablePicker columns={numeric} selected={picked} onChange={setPicked} label={t("dialog.column")} single />
            {!(kind === "control_chart" && chart === "i_mr") && (
              <div className="field-row">
                <label className="check">
                  <input type="radio" checked={by === "size"} onChange={() => setBy("size")} />
                  {t("dialog.subgroupBySize")}
                </label>
                <input className="small" value={size} disabled={by !== "size"} onChange={(e) => setSize(e.target.value)} aria-label={t("dialog.subgroupSize")} />
                <label className="check">
                  <input type="radio" checked={by === "column"} onChange={() => setBy("column")} />
                  {t("dialog.subgroupByColumn")}
                </label>
                <select value={groupCol} disabled={by !== "column"} onChange={(e) => setGroupCol(e.target.value)} aria-label={t("dialog.subgroupColumn")}>
                  {worksheet.columns
                    .filter((c) => c.id !== column)
                    .map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.name}
                      </option>
                    ))}
                </select>
              </div>
            )}
            {betweenWithin ? null : known ? (
              <fieldset>
                <legend>{t("dialog.known")}</legend>
                <div className="field-row">
                  <label className="field">
                    <span>{t("dialog.knownMean")}</span>
                    <input value={mean} onChange={(e) => setMean(e.target.value)} />
                  </label>
                  <label className="field">
                    <span>{t("dialog.knownSigma")}</span>
                    <input value={sigma} onChange={(e) => setSigma(e.target.value)} />
                  </label>
                </div>
              </fieldset>
            ) : (
              <div className="field-row">
                <label className="field">
                  <span>{t("dialog.lsl")}</span>
                  <input value={lsl} onChange={(e) => setLsl(e.target.value)} />
                </label>
                <label className="field">
                  <span>{t("dialog.usl")}</span>
                  <input value={usl} onChange={(e) => setUsl(e.target.value)} />
                </label>
                <label className="field">
                  <span>{t("dialog.target")}</span>
                  <input value={target} onChange={(e) => setTarget(e.target.value)} />
                </label>
              </div>
            )}
            {kind === "capability" && (
              <div className="field-row">
                <label className="field">
                  <span>{t("cap.distribution")}</span>
                  <select value={distribution} onChange={(e) => setDistribution(e.target.value as typeof distribution)}>
                    <option value="normal">{t("cap.dist.normal")}</option>
                    <option value="weibull">{t("cap.dist.weibull")}</option>
                    <option value="lognormal">{t("cap.dist.lognormal")}</option>
                    <option value="exponential">{t("cap.dist.exponential")}</option>
                    <option value="smallest_extreme_value">{t("cap.dist.smallest_extreme_value")}</option>
                    <option value="largest_extreme_value">{t("cap.dist.largest_extreme_value")}</option>
                  </select>
                </label>
                {distribution === "normal" && (
                <label className="field">
                  <span>{t("cap.transform")}</span>
                  <select value={transform} onChange={(e) => setTransform(e.target.value as typeof transform)}>
                    <option value="none">{t("cap.transform.none")}</option>
                    <option value="auto">{t("cap.transform.auto")}</option>
                    <option value="fixed">{t("cap.transform.fixed")}</option>
                    <option value="johnson">{t("cap.transform.johnson")}</option>
                  </select>
                </label>
                )}
                {distribution === "normal" && transform === "fixed" && (
                  <label className="field">
                    <span>λ</span>
                    <input className="small" value={lambda} onChange={(e) => setLambda(e.target.value)} />
                  </label>
                )}
              </div>
            )}
            {kind === "capability" && distribution === "normal" && (
              <label className="check">
                <input type="checkbox" checked={bwSigma} onChange={(e) => setBwSigma(e.target.checked)} />
                {t("cap.betweenWithin")}
              </label>
            )}
            {/* Yer tutucu satır: uyarı çıkıp kaybolunca diyalog kaymasın. */}
            {kind === "capability_report" && <p className="muted hint">{t("capr.hint")}</p>}
            <p className="muted hint reserve">{!specOk ? t("dialog.needSpec") : timeWeighted ? t(`tw.help.${twChart}`) : " "}</p>
          </>
        )}
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button className="primary" disabled={!canRun} onClick={run}>
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}
