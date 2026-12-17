import type { AnalysisSpec, SelectionMethod, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, parseCell } from "../lib/numbers";
import { existing, useRemembered } from "../lib/remember";
import { VariablePicker } from "./VariablePicker";

/** α girdilerinin geçerliliği; motordaki `stepwise::select` denetimiyle aynı. */
export function alphasValid(method: SelectionMethod, enter: number | null, remove: number | null): boolean {
  const ok = (a: number | null) => a !== null && a > 0 && a < 1;
  if (!ok(enter) || !ok(remove)) return false;
  return method !== "stepwise" || (remove as number) >= (enter as number);
}

export function StepwiseDialog({
  worksheet,
  onRun,
  onClose,
}: {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}) {
  const { t, locale } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [responseMem, setResponse] = useRemembered<string[]>("stepwise", "response", []);
  const [predictorsMem, setPredictors] = useRemembered<string[]>("stepwise", "predictors", []);
  const [method, setMethod] = useRemembered<SelectionMethod>("stepwise", "method", "stepwise");
  const [enterText, setEnter] = useRemembered("stepwise", "enter", formatNumber(0.15, locale));
  const [removeText, setRemove] = useRemembered("stepwise", "remove", formatNumber(0.15, locale));
  const response = existing(responseMem, numeric);
  const predictors = existing(predictorsMem, numeric).filter((id) => !response.includes(id));
  const num = (s: string) => {
    const v = parseCell(s);
    return typeof v === "number" ? v : null;
  };
  const enter = num(enterText);
  const remove = num(removeText);
  const alphaOk = alphasValid(method, enter, remove);
  const canRun = response.length === 1 && predictors.length >= 1 && alphaOk;

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("step.title")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            <VariablePicker
              columns={numeric.filter((c) => !predictors.includes(c.id))}
              selected={response}
              onChange={setResponse}
              label={t("dialog.response")}
              single
            />
            <VariablePicker
              columns={numeric.filter((c) => !response.includes(c.id))}
              selected={predictors}
              onChange={setPredictors}
              label={t("dialog.predictors")}
            />
            <div className="field-row">
              <label className="field">
                <span>{t("step.method")}</span>
                <select value={method} onChange={(e) => setMethod(e.target.value as SelectionMethod)}>
                  <option value="stepwise">{t("step.stepwise")}</option>
                  <option value="forward">{t("step.forward")}</option>
                  <option value="backward">{t("step.backward")}</option>
                </select>
              </label>
              <label className="field">
                <span>{t("step.alphaEnter")}</span>
                <input className="small" value={enterText} disabled={method === "backward"} onChange={(e) => setEnter(e.target.value)} />
              </label>
              <label className="field">
                <span>{t("step.alphaRemove")}</span>
                <input className="small" value={removeText} disabled={method === "forward"} onChange={(e) => setRemove(e.target.value)} />
              </label>
            </div>
            <p className="muted hint reserve">{alphaOk ? " " : t("step.badAlpha")}</p>
            <p className="muted">{t("step.note")}</p>
          </>
        )}
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={!canRun}
            onClick={() =>
              onRun({
                kind: "stepwise_regression",
                worksheet: worksheet.id,
                response: response[0],
                predictors,
                method,
                alpha_enter: enter as number,
                alpha_remove: remove as number,
              })
            }
          >
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}
