import { useState } from "react";
import type { AnalysisSpec, AttributeChartType, SampleSize, Worksheet } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";
import { VariablePicker } from "./VariablePicker";

interface Props {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

const CHARTS: AttributeChartType[] = ["p", "np", "c", "u"];

export function AttributeDialog({ worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [chart, setChart] = useState<AttributeChartType>("p");
  const [picked, setPicked] = useState<string[]>([]);
  const [by, setBy] = useState<"constant" | "column">("constant");
  const [size, setSize] = useState("");
  const [sizeCol, setSizeCol] = useState("");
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
  const canRun = counts !== "" && (!needsSize || sizeSpec !== null);

  const run = () =>
    onRun({ kind: "attribute_chart", worksheet: worksheet.id, chart, counts, ...(sizeSpec ? { size: sizeSpec } : {}) });

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("attr.title")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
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
            <VariablePicker
              columns={numeric}
              selected={picked}
              onChange={setPicked}
              label={chart === "p" || chart === "np" ? t("attr.defectives") : t("attr.defects")}
              single
            />
            {needsSize && (
              <div className="field-row">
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
