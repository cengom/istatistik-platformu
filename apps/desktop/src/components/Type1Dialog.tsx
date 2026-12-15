import { existing, useRemembered } from "../lib/remember";
import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";

interface Props {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Tip 1 ölçüm cihazı çalışması: tek referans parçanın tekrarlı ölçümleri. */
export function Type1Dialog({ worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [measurementRaw, setMeasurement] = useRemembered("type1", "measurement", "");
  const [reference, setReference] = useRemembered("type1", "reference", "");
  const [tolerance, setTolerance] = useRemembered("type1", "tolerance", "");
  const [k, setK] = useRemembered("type1", "k", "20");
  const [l, setL] = useRemembered("type1", "l", "6");
  const [resolution, setResolution] = useRemembered("type1", "resolution", "");
  const measurement = existing([measurementRaw], worksheet.columns)[0] ?? "";
  const ref = parseCell(reference);
  const tol = parseCell(tolerance);
  const kv = parseCell(k);
  const res = parseCell(resolution);
  const pos = (v: unknown) => typeof v === "number" && v > 0;
  const canRun =
    measurement !== "" && typeof ref === "number" && pos(tol) && pos(kv) && (l === "6" || l === "4") && (resolution.trim() === "" || pos(res));

  const run = () =>
    onRun({
      kind: "gage_type1",
      worksheet: worksheet.id,
      measurement,
      options: {
        reference: ref as number,
        tolerance: tol as number,
        k_percent: kv as number,
        spread: Number(l),
        resolution: pos(res) ? (res as number) : null,
      },
    });

  const input = (label: string, value: string, set: (v: string) => void, placeholder?: string) => (
    <label className="field">
      <span>{label}</span>
      <input value={value} placeholder={placeholder} onChange={(e) => set(e.target.value)} />
    </label>
  );

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("t1.title")}</h2>
        <p className="muted hint">{t("t1.layout")}</p>
        <div className="field-row">
          <label className="field">
            <span>{t("lin.measurement")}</span>
            <select value={measurement} onChange={(e) => setMeasurement(e.target.value)}>
              <option value="">—</option>
              {numeric.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>
          </label>
          {input(t("t1.reference"), reference, setReference)}
          {input(t("t1.tolerance"), tolerance, setTolerance)}
        </div>
        <div className="field-row">
          {input(t("t1.k"), k, setK)}
          <label className="field">
            <span>{t("t1.spread")}</span>
            <select value={l} onChange={(e) => setL(e.target.value)}>
              <option value="6">6 s</option>
              <option value="4">4 s</option>
            </select>
          </label>
          {input(t("t1.resolution"), resolution, setResolution, t("lin.optional"))}
        </div>
        <p className="muted hint">{t("t1.hint")}</p>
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
