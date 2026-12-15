import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { existing, useRemembered } from "../lib/remember";
import { VariablePicker } from "./VariablePicker";

interface Props {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Kutu grafiği: sütunlar yan yana ya da tek sütun bir gruplama sütununa göre. */
export function BoxPlotDialog({ worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const groupable = worksheet.columns.filter((c) => c.data.type !== "date");
  const [pickedRaw, setPicked] = useRemembered<string[]>("box_plot", "picked", []);
  const [groupRaw, setGroup] = useRemembered("box_plot", "group", "");
  const group = existing([groupRaw], groupable)[0] ?? "";
  const picked = existing(pickedRaw, numeric).filter((id) => id !== group);
  const canRun = group ? picked.length === 1 : picked.length > 0;

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("box.title")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <VariablePicker
            columns={numeric.filter((c) => c.id !== group)}
            selected={picked}
            onChange={setPicked}
            label={t("dialog.variables")}
            single={group !== ""}
          />
        )}
        <div className="field-row">
          <label className="field">
            <span>{t("box.group")}</span>
            <select value={group} onChange={(e) => setGroup(e.target.value)}>
              <option value="">{t("box.none")}</option>
              {groupable.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>
          </label>
        </div>
        <p className="muted hint">{t("box.groupHint")}</p>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={!canRun}
            onClick={() => onRun({ kind: "box_plot", worksheet: worksheet.id, columns: picked, group: group || null })}
          >
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}
