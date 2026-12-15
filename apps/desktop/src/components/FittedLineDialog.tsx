import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";
import { existing, useRemembered } from "../lib/remember";

interface Props {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Uydurulmuş doğru: yanıt, tahminci, model derecesi ve güven düzeyi. */
export function FittedLineDialog({ worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [responseRaw, setResponse] = useRemembered("fitted_line", "response", "");
  const [predictorRaw, setPredictor] = useRemembered("fitted_line", "predictor", "");
  const [order, setOrder] = useRemembered("fitted_line", "order", "1");
  const [confidence, setConfidence] = useRemembered("fitted_line", "confidence", "95");
  const response = existing([responseRaw], numeric)[0] ?? "";
  const predictor = existing([predictorRaw], numeric)[0] ?? "";
  const conf = parseCell(confidence);
  const confOk = typeof conf === "number" && conf > 0 && conf < 100;
  const canRun = response !== "" && predictor !== "" && response !== predictor && confOk;

  const select = (value: string, set: (v: string) => void, label: string) => (
    <label className="field">
      <span>{label}</span>
      <select value={value} onChange={(e) => set(e.target.value)}>
        <option value="">—</option>
        {numeric.map((c) => (
          <option key={c.id} value={c.id}>
            {c.name}
          </option>
        ))}
      </select>
    </label>
  );

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("fit.title")}</h2>
        {numeric.length < 2 ? (
          <p>{t("corr.needTwo")}</p>
        ) : (
          <div className="field-row">
            {select(response, setResponse, t("fit.response"))}
            {select(predictor, setPredictor, t("fit.predictor"))}
          </div>
        )}
        <div className="field-row">
          <label className="field">
            <span>{t("fit.order")}</span>
            <select value={order} onChange={(e) => setOrder(e.target.value)}>
              <option value="1">{t("fit.linear")}</option>
              <option value="2">{t("fit.quadratic")}</option>
              <option value="3">{t("fit.cubic")}</option>
            </select>
          </label>
          <label className="field">
            <span>{t("hyp.confidence")}</span>
            <input value={confidence} onChange={(e) => setConfidence(e.target.value)} />
          </label>
        </div>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={!canRun}
            onClick={() =>
              onRun({
                kind: "fitted_line",
                worksheet: worksheet.id,
                response,
                predictor,
                order: Number(order),
                confidence: (conf as number) / 100,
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
