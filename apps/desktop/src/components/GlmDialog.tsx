import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { existing, useRemembered } from "../lib/remember";
import { VariablePicker } from "./VariablePicker";

/** Genel doğrusal model: yanıt, kategorik faktörler ve kovaryatlar. */
export function GlmDialog({
  worksheet,
  onRun,
  onClose,
}: {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const categorical = worksheet.columns.filter((c) => c.data.type !== "date");
  const [responseMem, setResponse] = useRemembered<string[]>("glm", "response", []);
  const [factorsMem, setFactors] = useRemembered<string[]>("glm", "factors", []);
  const [covMem, setCov] = useRemembered<string[]>("glm", "covariates", []);
  const [interactions, setInteractions] = useRemembered("glm", "interactions", true);
  const response = existing(responseMem, numeric);
  const factors = existing(factorsMem, categorical).filter((id) => !response.includes(id));
  const covariates = existing(covMem, numeric).filter((id) => !response.includes(id) && !factors.includes(id));
  const canRun = response.length === 1 && factors.length + covariates.length >= 1;

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("glm.title")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            <VariablePicker
              columns={numeric.filter((c) => !factors.includes(c.id) && !covariates.includes(c.id))}
              selected={response}
              onChange={setResponse}
              label={t("dialog.response")}
              single
            />
            <VariablePicker
              columns={categorical.filter((c) => !response.includes(c.id) && !covariates.includes(c.id))}
              selected={factors}
              onChange={setFactors}
              label={t("glm.factors")}
              max={6}
            />
            <VariablePicker
              columns={numeric.filter((c) => !response.includes(c.id) && !factors.includes(c.id))}
              selected={covariates}
              onChange={setCov}
              label={t("glm.covariates")}
            />
            <label className="check">
              <input
                type="checkbox"
                checked={interactions}
                disabled={factors.length < 2}
                onChange={(e) => setInteractions(e.target.checked)}
              />
              {t("glm.interactions")}
            </label>
            <p className="muted">{t("glm.note")}</p>
          </>
        )}
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={!canRun}
            onClick={() =>
              onRun({
                kind: "general_linear_model",
                worksheet: worksheet.id,
                response: response[0],
                factors,
                covariates,
                interactions: interactions && factors.length >= 2,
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
