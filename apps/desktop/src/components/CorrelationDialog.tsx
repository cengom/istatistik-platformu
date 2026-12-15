import type { AnalysisSpec, CorrelationMethod, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";
import { existing, useRemembered } from "../lib/remember";
import { VariablePicker } from "./VariablePicker";

interface Props {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Korelasyon: en az iki sayısal sütun, yöntem ve güven düzeyi. */
export function CorrelationDialog({ worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [pickedRaw, setPicked] = useRemembered<string[]>("correlation", "picked", []);
  const picked = existing(pickedRaw, numeric);
  const [method, setMethod] = useRemembered<CorrelationMethod>("correlation", "method", "pearson");
  const [confidence, setConfidence] = useRemembered("correlation", "confidence", "95");
  const conf = parseCell(confidence);
  const confOk = typeof conf === "number" && conf > 0 && conf < 100;
  const canRun = picked.length >= 2 && confOk;

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("corr.title")}</h2>
        {numeric.length < 2 ? (
          <p>{t("corr.needTwo")}</p>
        ) : (
          <VariablePicker columns={numeric} selected={picked} onChange={setPicked} label={t("dialog.variables")} />
        )}
        <div className="field-row">
          <label className="field">
            <span>{t("corr.method")}</span>
            <select value={method} onChange={(e) => setMethod(e.target.value as CorrelationMethod)}>
              <option value="pearson">{t("corr.pearson")}</option>
              <option value="spearman">{t("corr.spearman")}</option>
            </select>
          </label>
          <label className="field">
            <span>{t("hyp.confidence")}</span>
            <input value={confidence} onChange={(e) => setConfidence(e.target.value)} />
          </label>
        </div>
        <p className="muted hint">{t("picker.hint")}</p>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={!canRun}
            onClick={() =>
              onRun({ kind: "correlation", worksheet: worksheet.id, columns: picked, method, confidence: (conf as number) / 100 })
            }
          >
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}
