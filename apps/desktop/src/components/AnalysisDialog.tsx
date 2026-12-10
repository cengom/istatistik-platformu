import { useState } from "react";
import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";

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
  const [response, setResponse] = useState<string>(numeric[0]?.id ?? "");
  const [intercept, setIntercept] = useState(true);

  const toggle = (id: string) =>
    setSelected((s) => (s.includes(id) ? s.filter((x) => x !== id) : [...s, id]));

  const canRun =
    kind === "descriptive" ? selected.length > 0 : response !== "" && selected.filter((x) => x !== response).length > 0;

  const run = () => {
    if (kind === "descriptive") {
      onRun({ kind, worksheet: worksheet.id, columns: selected });
    } else {
      onRun({
        kind,
        worksheet: worksheet.id,
        response,
        predictors: selected.filter((x) => x !== response),
        intercept,
      });
    }
  };

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{kind === "descriptive" ? t("desc.title") : t("reg.title")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            {kind === "regression" && (
              <label className="field">
                <span>{t("dialog.response")}</span>
                <select value={response} onChange={(e) => setResponse(e.target.value)}>
                  {numeric.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name}
                    </option>
                  ))}
                </select>
              </label>
            )}
            <fieldset>
              <legend>{kind === "descriptive" ? t("dialog.variables") : t("dialog.predictors")}</legend>
              {numeric
                .filter((c) => kind === "descriptive" || c.id !== response)
                .map((c) => (
                  <label key={c.id} className="check">
                    <input type="checkbox" checked={selected.includes(c.id)} onChange={() => toggle(c.id)} />
                    {c.name}
                  </label>
                ))}
            </fieldset>
            {kind === "regression" && (
              <label className="check">
                <input type="checkbox" checked={intercept} onChange={(e) => setIntercept(e.target.checked)} />
                {t("dialog.intercept")}
              </label>
            )}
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
