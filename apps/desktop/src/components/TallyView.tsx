import type { AnalysisSpec, TallyTable, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";
import { existing, useRemembered } from "../lib/remember";
import { VariablePicker } from "./VariablePicker";

/** Say tablosu: her sütun için düzey, sayı, yüzde ve birikimli değerler. */
export function TallyView({ result, names }: { result: TallyTable[]; names: Record<string, string> }) {
  const { t, locale } = useI18n();
  const pct = (v: number) => formatNumber(v, locale, 4);
  return (
    <>
      {result.map((tab) => (
        <div key={tab.column}>
          <h4>{names[tab.column] ?? tab.column}</h4>
          <table className="result">
            <thead>
              <tr>
                <th>{t("tally.level")}</th>
                <th>{t("tally.count")}</th>
                <th>{t("tally.percent")}</th>
                <th>{t("tally.cumCount")}</th>
                <th>{t("tally.cumPercent")}</th>
              </tr>
            </thead>
            <tbody>
              {tab.rows.map((r) => (
                <tr key={r.label}>
                  <td>{r.value !== null ? formatNumber(r.value, locale, 12) : r.label}</td>
                  <td>{r.count}</td>
                  <td>{pct(r.percent)}</td>
                  <td>{r.cumulative_count}</td>
                  <td>{pct(r.cumulative_percent)}</td>
                </tr>
              ))}
              <tr className="total">
                <td>{t("tally.total")}</td>
                <td>{tab.n}</td>
                <td>100</td>
                <td />
                <td />
              </tr>
            </tbody>
          </table>
          {tab.n_missing > 0 && <p className="muted hint">{t("tally.missing", { n: tab.n_missing })}</p>}
        </div>
      ))}
    </>
  );
}

interface DialogProps {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

export function TallyDialog({ worksheet, onRun, onClose }: DialogProps) {
  const { t } = useI18n();
  const [raw, setColumns] = useRemembered<string[]>("tally", "columns", []);
  const columns = existing(raw, worksheet.columns);
  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("tally.title")}</h2>
        <VariablePicker columns={worksheet.columns} selected={columns} onChange={setColumns} label={t("data.columns")} />
        <p className="muted hint">{t("tally.hint")}</p>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={columns.length === 0}
            onClick={() => onRun({ kind: "tally", worksheet: worksheet.id, columns })}
          >
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}
