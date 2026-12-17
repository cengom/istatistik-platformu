import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";
import { existing, useRemembered } from "../lib/remember";

/** Yüzde girdisini (0, 100) aralığında orana çevirir; geçersizse `null`. */
export function percentToUnit(text: string): number | null {
  const v = parseCell(text);
  return typeof v === "number" && v > 0 && v < 100 ? v / 100 : null;
}

export function ToleranceDialog({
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
  const [columnRaw, setColumn] = useRemembered("tolerance", "column", "");
  const [pText, setP] = useRemembered("tolerance", "p", "95");
  const [gText, setG] = useRemembered("tolerance", "g", "95");
  const column = existing([columnRaw], numeric)[0] ?? "";
  const p = percentToUnit(pText);
  const g = percentToUnit(gText);
  const canRun = column !== "" && p !== null && g !== null;

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("tol.title")}</h2>
        <div className="field-row">
          <label className="field">
            <span>{t("dialog.column")}</span>
            <select value={column} onChange={(e) => setColumn(e.target.value)}>
              <option value="">—</option>
              {numeric.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>{t("tol.proportion")}</span>
            <input className="small" value={pText} onChange={(e) => setP(e.target.value)} />
          </label>
          <label className="field">
            <span>{t("tol.confidence")}</span>
            <input className="small" value={gText} onChange={(e) => setG(e.target.value)} />
          </label>
        </div>
        <p className="muted hint reserve">{p === null || g === null ? t("tol.bad") : " "}</p>
        <p className="muted">{t("tol.note")}</p>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={!canRun}
            onClick={() =>
              onRun({ kind: "tolerance_interval", worksheet: worksheet.id, column, proportion: p as number, confidence: g as number })
            }
          >
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}
