import { useState } from "react";
import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";

interface Props {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

export function ParetoDialog({ worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const [labels, setLabels] = useState("");
  const [counts, setCounts] = useState("");
  const [combine, setCombine] = useState(false);
  const [limit, setLimit] = useState("95");
  const lim = parseCell(limit);
  const limOk = !combine || (typeof lim === "number" && lim > 0 && lim < 100);
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric" && c.id !== labels);
  const canRun = labels !== "" && limOk;

  const run = () =>
    onRun({
      kind: "pareto",
      worksheet: worksheet.id,
      labels,
      ...(counts ? { counts } : {}),
      ...(combine && typeof lim === "number" ? { combine_after: lim } : {}),
      other_label: t("pareto.other"),
    });

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("pareto.title")}</h2>
        {worksheet.columns.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            <div className="field-row">
              <label className="field">
                <span>{t("pareto.labels")}</span>
                <select value={labels} onChange={(e) => setLabels(e.target.value)}>
                  <option value="">—</option>
                  {worksheet.columns.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field">
                <span>{t("pareto.counts")}</span>
                <select value={counts} onChange={(e) => setCounts(e.target.value)}>
                  <option value="">{t("pareto.countRows")}</option>
                  {numeric.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name}
                    </option>
                  ))}
                </select>
              </label>
            </div>
            <div className="field-row">
              <label className="check">
                <input type="checkbox" checked={combine} onChange={(e) => setCombine(e.target.checked)} />
                {t("pareto.combine")}
              </label>
              <input className="small" value={limit} disabled={!combine} onChange={(e) => setLimit(e.target.value)} aria-label={t("pareto.combine")} />
              <span>%</span>
            </div>
            <p className="muted hint reserve">{t("pareto.help")}</p>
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
