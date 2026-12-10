import { useState } from "react";
import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { VariablePicker } from "./VariablePicker";

export type DialogKind = "descriptive" | "regression";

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

  const canRun = kind === "descriptive" ? selected.length > 0 : response.length === 1 && selected.length > 0;

  const run = () => {
    if (kind === "descriptive") {
      onRun({ kind, worksheet: worksheet.id, columns: selected });
    } else {
      onRun({ kind, worksheet: worksheet.id, response: response[0], predictors: selected, intercept });
    }
  };

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{kind === "descriptive" ? t("desc.title") : t("reg.title")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : kind === "descriptive" ? (
          <VariablePicker columns={numeric} selected={selected} onChange={setSelected} label={t("dialog.variables")} />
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
