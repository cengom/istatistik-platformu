import { existing, useRemembered } from "../lib/remember";
import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";

interface Props {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Doğrusallık ve sapma çalışması: referans değeri ve ölçüm sütunları, isteğe bağlı süreç varyasyonu. */
export function LinearityDialog({ worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [referenceRaw, setReference] = useRemembered("linearity", "reference", "");
  const [measurementRaw, setMeasurement] = useRemembered("linearity", "measurement", "");
  const [pv, setPv] = useRemembered("linearity", "pv", "");
  const reference = existing([referenceRaw], worksheet.columns)[0] ?? "";
  const measurement = existing([measurementRaw], worksheet.columns)[0] ?? "";
  const pvValue = parseCell(pv);
  const pvOk = pv.trim() === "" || (typeof pvValue === "number" && pvValue > 0);
  const canRun = reference !== "" && measurement !== "" && reference !== measurement && pvOk;

  const run = () =>
    onRun({
      kind: "gage_linearity",
      worksheet: worksheet.id,
      reference,
      measurement,
      options: { process_variation: typeof pvValue === "number" ? pvValue : null },
    });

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
        <h2>{t("lin.title")}</h2>
        <p className="muted hint">{t("lin.layout")}</p>
        <div className="field-row">
          {select(reference, setReference, t("lin.reference"))}
          {select(measurement, setMeasurement, t("lin.measurement"))}
        </div>
        <div className="field-row">
          <label className="field">
            <span>{t("lin.processVariation")}</span>
            <input value={pv} placeholder={t("lin.optional")} onChange={(e) => setPv(e.target.value)} />
          </label>
        </div>
        <p className="muted hint">{t("lin.pvHint")}</p>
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
