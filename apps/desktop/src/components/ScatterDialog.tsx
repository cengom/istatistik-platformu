import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { existing, useRemembered } from "../lib/remember";

interface Props {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Serpme grafiği: Y ve X sütunları, isteğe bağlı grup ve doğru. */
export function ScatterDialog({ worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const groupable = worksheet.columns.filter((c) => c.data.type !== "date");
  const [yRaw, setY] = useRemembered("scatter", "y", "");
  const [xRaw, setX] = useRemembered("scatter", "x", "");
  const [gRaw, setG] = useRemembered("scatter", "group", "");
  const [fit, setFit] = useRemembered("scatter", "fit", false);
  const y = existing([yRaw], numeric)[0] ?? "";
  const x = existing([xRaw], numeric)[0] ?? "";
  const group = existing([gRaw], groupable)[0] ?? "";
  const canRun = x !== "" && y !== "" && x !== y;
  const select = (value: string, set: (v: string) => void, label: string, cols: typeof numeric, none: string) => (
    <label className="field">
      <span>{label}</span>
      <select value={value} onChange={(e) => set(e.target.value)}>
        <option value="">{none}</option>
        {cols.map((c) => (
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
        <h2>{t("scatter.title")}</h2>
        {numeric.length < 2 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            <div className="field-row">
              {select(y, setY, t("scatter.y"), numeric, "—")}
              {select(x, setX, t("scatter.x"), numeric, "—")}
            </div>
            <div className="field-row">{select(group, setG, t("box.group"), groupable, t("box.none"))}</div>
            <label className="check">
              <input type="checkbox" checked={fit} onChange={(e) => setFit(e.target.checked)} />
              {t("scatter.withFit")}
            </label>
          </>
        )}
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={!canRun}
            onClick={() => onRun({ kind: "scatter_plot", worksheet: worksheet.id, x, y, group: group || null, fit_line: fit })}
          >
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}
