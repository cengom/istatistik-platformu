import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { existing, useRemembered } from "../lib/remember";
import { VariablePicker } from "./VariablePicker";

export function MultiVariDialog({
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
  const [responseMem, setResponse] = useRemembered<string[]>("multivari", "response", []);
  const [factorsMem, setFactors] = useRemembered<string[]>("multivari", "factors", []);
  const response = existing(responseMem, numeric);
  const factors = existing(factorsMem, categorical).filter((id) => !response.includes(id));
  const canRun = response.length === 1 && factors.length >= 1 && factors.length <= 3;

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("mv.title")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            <VariablePicker
              columns={numeric.filter((c) => !factors.includes(c.id))}
              selected={response}
              onChange={setResponse}
              label={t("dialog.response")}
              single
            />
            <VariablePicker
              columns={categorical.filter((c) => !response.includes(c.id))}
              selected={factors}
              onChange={setFactors}
              label={t("mv.factors")}
              max={3}
            />
            <p className="muted">{t("mv.note")}</p>
          </>
        )}
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={!canRun}
            onClick={() => onRun({ kind: "multi_vari", worksheet: worksheet.id, response: response[0], factors })}
          >
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}
