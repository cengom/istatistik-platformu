import { useState } from "react";
import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { VariablePicker } from "./VariablePicker";

export type DialogKind = "descriptive" | "regression" | "histogram" | "probability_plot" | "distribution_identification";

interface Props {
  kind: DialogKind;
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

export function AnalysisDialog({ kind, worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [selected, setSelected] = useState<string[]>([]);
  const [response, setResponse] = useState<string[]>([]);
  const [intercept, setIntercept] = useState(true);

  const canRun =
    kind === "regression" ? response.length === 1 && selected.length > 0 : (kind === "histogram" || kind === "probability_plot" || kind === "distribution_identification") ? selected.length === 1 : selected.length > 0;

  const run = () => {
    if (kind === "descriptive") {
      onRun({ kind, worksheet: worksheet.id, columns: selected });
    } else if ((kind === "histogram" || kind === "probability_plot" || kind === "distribution_identification")) {
      onRun({ kind, worksheet: worksheet.id, column: selected[0] });
    } else {
      onRun({ kind, worksheet: worksheet.id, response: response[0], predictors: selected, intercept });
    }
  };

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{kind === "descriptive" ? t("desc.title") : kind === "histogram" ? t("hist.title") : kind === "probability_plot" ? t("prob.title") : kind === "distribution_identification" ? t("distid.title") : t("reg.title")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : kind === "descriptive" ? (
          <VariablePicker columns={numeric} selected={selected} onChange={setSelected} label={t("dialog.variables")} />
        ) : (kind === "histogram" || kind === "probability_plot" || kind === "distribution_identification") ? (
          <VariablePicker columns={numeric} selected={selected} onChange={setSelected} label={t("dialog.column")} single />
        ) : (
          <>
            <VariablePicker
              columns={numeric.filter((c) => !selected.includes(c.id))}
              selected={response}
              onChange={setResponse}
              label={t("dialog.response")}
              single
            />
            <VariablePicker
              columns={numeric.filter((c) => !response.includes(c.id))}
              selected={selected}
              onChange={setSelected}
              label={t("dialog.predictors")}
            />
            <label className="check">
              <input type="checkbox" checked={intercept} onChange={(e) => setIntercept(e.target.checked)} />
              {t("dialog.intercept")}
            </label>
          </>
        )}
        <p className="muted hint">{t("picker.hint")}</p>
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
