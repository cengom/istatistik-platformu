import { useRemembered, existing } from "../lib/remember";
import type { AnalysisSpec, AttributeChartType, AttributeDistribution, SampleSize, Worksheet } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";
import { VariablePicker } from "./VariablePicker";

interface Props {
  /** chart: nitelik kontrol grafiği; capability: nitelik yeterliliği. */
  mode?: "chart" | "capability";
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

const CHARTS: AttributeChartType[] = ["p", "np", "c", "u", "laney_p", "laney_u"];

export function AttributeDialog({ mode = "chart", worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const capability = mode === "capability";
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [chartChoice, setChart] = useRemembered<AttributeChartType>(`attribute:${mode}`, "chartChoice", "p");
  const [distribution, setDistribution] = useRemembered<AttributeDistribution>(`attribute:${mode}`, "distribution", "binomial");
  const [target, setTarget] = useRemembered(`attribute:${mode}`, "target", "");
  const chart: AttributeChartType = capability ? (distribution === "binomial" ? "p" : "u") : chartChoice;
  const [pickedRaw, setPicked] = useRemembered<string[]>(`attribute:${mode}`, "picked", []);
  const picked = existing(pickedRaw, numeric);
  const [by, setBy] = useRemembered<"constant" | "column">(`attribute:${mode}`, "by", "constant");
  const [size, setSize] = useRemembered(`attribute:${mode}`, "size", "");
  const [sizeColRaw, setSizeCol] = useRemembered(`attribute:${mode}`, "sizeCol", "");
  const sizeCol = existing([sizeColRaw], numeric)[0] ?? "";
  const counts = picked[0] ?? "";
  const needsSize = chart !== "c";
  const n = parseCell(size);
  const sizeSpec: SampleSize | null = !needsSize
    ? null
    : by === "constant"
      ? typeof n === "number" && n > 0
        ? { by, size: n }
        : null
      : sizeCol
        ? { by, column: sizeCol }
        : null;
  const targetValue = parseCell(target);
  const targetOk = target.trim() === "" || (typeof targetValue === "number" && targetValue >= 0);
  const canRun = counts !== "" && (!needsSize || sizeSpec !== null) && (!capability || targetOk);

  const run = () => {
    if (capability) {
      // Binom hedefi yüzde olarak girilir.
      const tv = typeof targetValue === "number" ? (distribution === "binomial" ? targetValue / 100 : targetValue) : undefined;
      onRun({
        kind: "attribute_capability",
        worksheet: worksheet.id,
        distribution,
        counts,
        size: sizeSpec!,
        ...(tv !== undefined ? { target: tv } : {}),
      });
      return;
    }
    onRun({ kind: "attribute_chart", worksheet: worksheet.id, chart, counts, ...(sizeSpec ? { size: sizeSpec } : {}) });
  };

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t(capability ? "acap.title" : "attr.title")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            {capability ? (
              <label className="field">
                <span>{t("acap.distribution")}</span>
                <select value={distribution} onChange={(e) => setDistribution(e.target.value as AttributeDistribution)}>
                  <option value="binomial">{t("acap.binomial")}</option>
                  <option value="poisson">{t("acap.poisson")}</option>
                </select>
              </label>
            ) : (
              <label className="field">
                <span>{t("dialog.chartType")}</span>
                <select value={chart} onChange={(e) => setChart(e.target.value as AttributeChartType)}>
                  {CHARTS.map((c) => (
                    <option key={c} value={c}>
                      {t(`attr.chart.${c}` as MessageKey)}
                    </option>
                  ))}
                </select>
              </label>
            )}
            <VariablePicker
              columns={numeric}
              selected={picked}
              onChange={setPicked}
              label={chart === "p" || chart === "np" || chart === "laney_p" ? t("attr.defectives") : t("attr.defects")}
              single
            />
            {needsSize && (
              // İki seçenek ayrı satırlarda ve sabit genişlikte: sütun seçimi
              // listeyi değiştirdiğinde yerleşim kaymasın.
              <div className="size-grid">
                <label className="check">
                  <input type="radio" checked={by === "constant"} onChange={() => setBy("constant")} />
                  {t("attr.sizeConstant")}
                </label>
                <input className="small" value={size} disabled={by !== "constant"} onChange={(e) => setSize(e.target.value)} aria-label={t("attr.sizeConstant")} />
                <label className="check">
                  <input type="radio" checked={by === "column"} onChange={() => setBy("column")} />
                  {t("attr.sizeColumn")}
                </label>
                <select value={sizeCol} disabled={by !== "column"} onChange={(e) => setSizeCol(e.target.value)} aria-label={t("attr.sizeColumn")}>
                  <option value="">—</option>
                  {numeric
                    .filter((c) => c.id !== counts)
                    .map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.name}
                      </option>
                    ))}
                </select>
              </div>
            )}
            {capability && (
              <label className="field">
                <span>{t(distribution === "binomial" ? "acap.targetPct" : "acap.targetDpu")}</span>
                <input value={target} placeholder={t("lin.optional")} onChange={(e) => setTarget(e.target.value)} />
              </label>
            )}
            <p className="muted hint reserve">{t(`attr.help.${chart}` as MessageKey)}</p>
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
