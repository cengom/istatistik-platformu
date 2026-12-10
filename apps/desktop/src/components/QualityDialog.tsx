import { useState } from "react";
import type { AnalysisSpec, ChartType, SubgroupSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";

export type QualityKind = "control_chart" | "capability";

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
  const [column, setColumn] = useState(numeric[numeric.length - 1]?.id ?? "");
  const [chart, setChart] = useState<ChartType>("i_mr");
  const [by, setBy] = useState<"size" | "column">("size");
  const [size, setSize] = useState("1");
  const [groupCol, setGroupCol] = useState(worksheet.columns[0]?.id ?? "");
  const [mean, setMean] = useState("");
  const [sigma, setSigma] = useState("");
  const [lsl, setLsl] = useState("");
  const [usl, setUsl] = useState("");
  const [target, setTarget] = useState("");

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
  const specOk = kind === "control_chart" || l !== null || u !== null;

  const canRun = column !== "" && subgroup !== null && allValid && specOk;

  const run = () => {
    if (!subgroup) return;
    if (kind === "control_chart") {
      onRun({ kind, worksheet: worksheet.id, column, chart, subgroup, known: { mean: m, sigma: s } });
    } else {
      onRun({ kind, worksheet: worksheet.id, column, subgroup, spec: { lsl: l, usl: u, target: tg } });
    }
  };

  const chooseChart = (c: ChartType) => {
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
        <h2>{kind === "control_chart" ? t("chart.title") : t("cap.title")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            {kind === "control_chart" && (
              <label className="field">
                <span>{t("dialog.chartType")}</span>
                <select value={chart} onChange={(e) => chooseChart(e.target.value as ChartType)}>
                  <option value="i_mr">{t("dialog.chart.i_mr")}</option>
                  <option value="xbar_r">{t("dialog.chart.xbar_r")}</option>
                  <option value="xbar_s">{t("dialog.chart.xbar_s")}</option>
                </select>
              </label>
            )}
            <label className="field">
              <span>{t("dialog.column")}</span>
              <select value={column} onChange={(e) => setColumn(e.target.value)}>
                {numeric.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </label>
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
            {kind === "control_chart" ? (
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
            {!specOk && <p className="muted">{t("dialog.needSpec")}</p>}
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
