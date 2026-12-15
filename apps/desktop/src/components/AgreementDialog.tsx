import { useState } from "react";
import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";

interface Props {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Öznitelik uyuşma analizi: uzun biçimde parça, değerlendirici, karar ve (isteğe bağlı) standart sütunları. */
export function AgreementDialog({ worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const [part, setPart] = useState("");
  const [appraiser, setAppraiser] = useState("");
  const [rating, setRating] = useState("");
  const [standard, setStandard] = useState("");
  const chosen = [part, appraiser, rating, standard].filter((v) => v !== "");
  const distinct = new Set(chosen).size === chosen.length;
  const canRun = part !== "" && appraiser !== "" && rating !== "" && distinct;

  const run = () =>
    onRun({
      kind: "attribute_agreement",
      worksheet: worksheet.id,
      part,
      appraiser,
      rating,
      ...(standard ? { standard } : {}),
    });

  const select = (value: string, set: (v: string) => void, label: string, optional = false) => (
    <label className="field">
      <span>{label}</span>
      <select value={value} onChange={(e) => set(e.target.value)}>
        <option value="">{optional ? t("agree.none") : "—"}</option>
        {worksheet.columns.map((c) => (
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
        <h2>{t("agree.title")}</h2>
        <p className="muted hint">{t("agree.layout")}</p>
        <div className="field-row">
          {select(part, setPart, t("agree.part"))}
          {select(appraiser, setAppraiser, t("agree.appraiser"))}
        </div>
        <div className="field-row">
          {select(rating, setRating, t("agree.rating"))}
          {select(standard, setStandard, t("agree.standard"), true)}
        </div>
        <p className="muted hint reserve">{distinct ? " " : t("agree.sameColumn")}</p>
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
