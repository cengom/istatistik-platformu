import type { AnalysisSpec, Column, OptimizeGoal, ResponseGoal, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, parseCell } from "../lib/numbers";
import { existing, useRemembered } from "../lib/remember";
import { VariablePicker } from "./VariablePicker";
import { minOf, maxOf } from "../lib/plot";

interface GoalRow {
  goal: OptimizeGoal;
  lower: string;
  target: string;
  upper: string;
  weight: string;
  importance: string;
}

/** Sütunun gözlenen aralığından başlangıç sınırları. */
export function defaultGoal(values: (number | null)[], goal: OptimizeGoal, fmt: (v: number) => string): GoalRow {
  const v = values.filter((x): x is number => x !== null);
  const lo = v.length ? minOf(v) : 0;
  const hi = v.length ? maxOf(v) : 1;
  const mid = (lo + hi) / 2;
  const base = { goal, weight: "1", importance: "1" };
  if (goal === "maximize") return { ...base, lower: fmt(lo), target: fmt(hi), upper: "" };
  if (goal === "minimize") return { ...base, lower: "", target: fmt(lo), upper: fmt(hi) };
  return { ...base, lower: fmt(lo), target: fmt(mid), upper: fmt(hi) };
}

/** Satırı motorun beklediği hedefe çevirir; geçersizse `null`. */
export function parseGoal(r: GoalRow): ResponseGoal | null {
  const num = (s: string) => {
    const v = parseCell(s);
    return typeof v === "number" && Number.isFinite(v) ? v : null;
  };
  const target = num(r.target);
  const weight = num(r.weight);
  const importance = num(r.importance);
  if (target === null || weight === null || importance === null) return null;
  if (weight < 0.1 || weight > 10 || importance < 0.1 || importance > 10) return null;
  const lower = num(r.lower);
  const upper = num(r.upper);
  const g: ResponseGoal = { goal: r.goal, target, weight, importance };
  if (r.goal !== "minimize") {
    if (lower === null || !(lower < target)) return null;
    g.lower = lower;
  }
  if (r.goal !== "maximize") {
    if (upper === null || !(target < upper)) return null;
    g.upper = upper;
  }
  return g;
}

/** Bir ya da daha çok yanıt için istenebilirlik optimizasyonu. */
export function OptimizerDialog({
  worksheet,
  onRun,
  onClose,
}: {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}) {
  const { t, locale } = useI18n();
  const fmt = (v: number) => formatNumber(v, locale, 6);
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [responsesMem, setResponses] = useRemembered<string[]>("optimizer", "responses", []);
  const [factorsMem, setFactors] = useRemembered<string[]>("optimizer", "factors", []);
  const [goalsMem, setGoals] = useRemembered<Record<string, GoalRow>>("optimizer", "goals", {});
  const responses = existing(responsesMem, numeric);
  const factorCols = numeric.filter((c) => !responses.includes(c.id));
  const factors = existing(factorsMem, factorCols);
  const byId = (id: string) => numeric.find((c) => c.id === id) as Column;
  const values = (id: string) => byId(id).data.values as (number | null)[];
  const rowOf = (id: string): GoalRow => goalsMem[id] ?? defaultGoal(values(id), "maximize", fmt);
  const edit = (id: string, patch: Partial<GoalRow>) => {
    const cur = rowOf(id);
    const next =
      patch.goal && patch.goal !== cur.goal
        ? { ...defaultGoal(values(id), patch.goal, fmt), weight: cur.weight, importance: cur.importance }
        : { ...cur, ...patch };
    setGoals({ ...goalsMem, [id]: next });
  };
  const parsed = responses.map((id) => parseGoal(rowOf(id)));
  const goalsOk = parsed.every((g) => g !== null);
  const canRun = responses.length >= 1 && responses.length <= 10 && factors.length >= 2 && factors.length <= 5 && goalsOk;

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog wide">
        <h2>{t("opt.dialogTitle")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            <VariablePicker columns={numeric} selected={responses} onChange={setResponses} label={t("opt.responses")} max={10} />
            <VariablePicker columns={factorCols} selected={factors} onChange={setFactors} label={t("rsm.factors")} max={5} />
            {responses.length > 0 && (
              <table className="factor-table goal-table">
                <thead>
                  <tr>
                    <th>{t("doe.response")}</th>
                    <th>{t("opt.goal")}</th>
                    <th>{t("opt.lower")}</th>
                    <th>{t("opt.targetValue")}</th>
                    <th>{t("opt.upper")}</th>
                    <th>{t("opt.weight")}</th>
                    <th>{t("opt.importance")}</th>
                  </tr>
                </thead>
                <tbody>
                  {responses.map((id) => {
                    const r = rowOf(id);
                    const input = (key: keyof GoalRow, disabled = false) => (
                      <input
                        className="small"
                        aria-label={`${byId(id).name} ${key}`}
                        value={disabled ? "" : r[key]}
                        disabled={disabled}
                        onChange={(e) => edit(id, { [key]: e.target.value })}
                      />
                    );
                    return (
                      <tr key={id}>
                        <th>{byId(id).name}</th>
                        <td>
                          <select value={r.goal} onChange={(e) => edit(id, { goal: e.target.value as OptimizeGoal })}>
                            <option value="maximize">{t("opt.maximize")}</option>
                            <option value="minimize">{t("opt.minimize")}</option>
                            <option value="target">{t("opt.target")}</option>
                          </select>
                        </td>
                        <td>{input("lower", r.goal === "minimize")}</td>
                        <td>{input("target")}</td>
                        <td>{input("upper", r.goal === "maximize")}</td>
                        <td>{input("weight")}</td>
                        <td>{input("importance")}</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            )}
            <p className="muted hint reserve">{responses.length > 0 && !goalsOk ? t("opt.badGoals") : " "}</p>
            <p className="muted">{t("opt.note")}</p>
          </>
        )}
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={!canRun}
            onClick={() =>
              onRun({
                kind: "response_optimizer",
                worksheet: worksheet.id,
                responses,
                goals: parsed as ResponseGoal[],
                factors,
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
