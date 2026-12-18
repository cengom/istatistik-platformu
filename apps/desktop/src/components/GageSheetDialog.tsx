import type { DataOp } from "../engine/types";
import { useI18n } from "../i18n";
import { useRemembered } from "../lib/remember";

export type GageSheetKind = "gage_sheet" | "agreement_sheet";

interface Props {
  kind: GageSheetKind;
  onApply: (op: DataOp) => void;
  onClose: () => void;
}

/**
 * Ölçüm sistemi çalışma sayfası oluşturma: parça × operatör × tekrar
 * satırları ve boş ölçüm sütunu sayfanın sonuna eklenir.
 */
export function GageSheetDialog({ kind, onApply, onClose }: Props) {
  const { t } = useI18n();
  const scope = `gageSheet:${kind}`;
  const [parts, setParts] = useRemembered(scope, "parts", "10");
  const [operators, setOperators] = useRemembered(scope, "operators", "A\nB\nC");
  const [replicates, setReplicates] = useRemembered(scope, "replicates", kind === "gage_sheet" ? "2" : "2");
  const [randomize, setRandomize] = useRemembered(scope, "randomize", true);

  const p = Number(parts);
  const r = Number(replicates);
  const ops = operators
    .split("\n")
    .map((o) => o.trim())
    .filter((o) => o !== "");
  const ok = Number.isInteger(p) && p >= 2 && p <= 10000 && Number.isInteger(r) && r >= 1 && r <= 100 && ops.length > 0;
  const total = ok ? p * r * ops.length : 0;

  const apply = () =>
    onApply({
      op: "gage_worksheet",
      parts: p,
      operators: ops,
      replicates: r,
      randomize,
      seed: Math.floor(Math.random() * 2 ** 31),
      names: {
        run: t("gsheet.colRun"),
        part: t("gsheet.colPart"),
        operator: t("gsheet.colOperator"),
        response: t(kind === "gage_sheet" ? "gsheet.colMeasurement" : "gsheet.colRating"),
      },
      text_response: kind === "agreement_sheet",
    });

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t(`data.title.${kind}`)}</h2>
        <div className="field-row">
          <label className="field">
            <span>{t("gsheet.parts")}</span>
            <input className="small" value={parts} onChange={(e) => setParts(e.target.value)} />
          </label>
          <label className="field">
            <span>{t(kind === "gage_sheet" ? "gsheet.replicates" : "gsheet.trials")}</span>
            <input className="small" value={replicates} onChange={(e) => setReplicates(e.target.value)} />
          </label>
        </div>
        <label className="field">
          <span>{t(kind === "gage_sheet" ? "gsheet.operators" : "gsheet.appraisers")}</span>
          <textarea rows={4} value={operators} onChange={(e) => setOperators(e.target.value)} />
        </label>
        <label className="check">
          <input type="checkbox" checked={randomize} onChange={(e) => setRandomize(e.target.checked)} />
          {t("gsheet.randomize")}
        </label>
        <p className="muted hint reserve">{ok ? t("gsheet.summary", { n: total }) : t("gsheet.invalid")}</p>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button className="primary" disabled={!ok} onClick={apply}>
            {t("gsheet.create")}
          </button>
        </div>
      </div>
    </div>
  );
}
