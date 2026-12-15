import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { existing, useRemembered } from "../lib/remember";

interface Props {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Çalışma grafiği: tek sütun (zaman sırasında) ve alt grup büyüklüğü. */
export function RunChartDialog({ worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [columnRaw, setColumn] = useRemembered("run_chart", "column", "");
  const [size, setSize] = useRemembered("run_chart", "size", "1");
  const column = existing([columnRaw], numeric)[0] ?? "";
  const sizeNum = Number(size);
  const canRun = column !== "" && Number.isInteger(sizeNum) && sizeNum >= 1;

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("run.title")}</h2>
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
            <span>{t("run.subgroup")}</span>
            <input value={size} onChange={(e) => setSize(e.target.value)} />
          </label>
        </div>
        <p className="muted hint">{t("run.subgroupHint")}</p>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={!canRun}
            onClick={() => onRun({ kind: "run_chart", worksheet: worksheet.id, column, subgroup_size: sizeNum })}
          >
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}
