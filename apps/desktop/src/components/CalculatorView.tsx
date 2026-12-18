import type { AnalysisSpec, CalcDistribution, CalcMode, CalcResult } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, parseCell } from "../lib/numbers";
import { useRemembered } from "../lib/remember";

type CalcKind = CalcDistribution["type"];

/** Her dağılımın parametreleri: anahtar, i18n etiketi, varsayılan. */
const PARAMS: Record<CalcKind, [string, MessageKey, string][]> = {
  normal: [
    ["mean", "calc.p.mean", "0"],
    ["std_dev", "calc.p.stdDev", "1"],
  ],
  student_t: [["df", "calc.p.df", "10"]],
  chi_square: [["df", "calc.p.df", "5"]],
  f: [
    ["df1", "calc.p.df1", "3"],
    ["df2", "calc.p.df2", "20"],
  ],
  exponential: [["scale", "calc.p.scaleMean", "1"]],
  lognormal: [
    ["location", "calc.p.location", "0"],
    ["scale", "calc.p.scale", "1"],
  ],
  weibull: [
    ["shape", "calc.p.shape", "2"],
    ["scale", "calc.p.scale", "1"],
  ],
  uniform: [
    ["lower", "calc.p.lower", "0"],
    ["upper", "calc.p.upper", "1"],
  ],
  binomial: [
    ["trials", "calc.p.trials", "10"],
    ["p", "calc.p.prob", "0.5"],
  ],
  poisson: [["mean", "calc.p.mean", "3"]],
};
const KINDS = Object.keys(PARAMS) as CalcKind[];

/** Boşluk, noktalı virgül ya da satır sonuyla ayrılmış sayılar. */
function parseList(text: string): number[] | null {
  const parts = text.split(/[\s;]+/).filter((s) => s !== "");
  if (parts.length === 0) return null;
  const out: number[] = [];
  for (const p of parts) {
    const v = parseCell(p);
    if (typeof v !== "number") return null;
    out.push(v);
  }
  return out;
}

export function CalculatorDialog({ onRun, onClose }: { onRun: (spec: AnalysisSpec) => void; onClose: () => void }) {
  const { t } = useI18n();
  const [kind, setKind] = useRemembered<CalcKind>("calc", "kind", "normal");
  const [mode, setMode] = useRemembered<CalcMode>("calc", "mode", "cumulative");
  const [params, setParams] = useRemembered<Record<string, string>>("calc", "params", {});
  const [valuesText, setValuesText] = useRemembered("calc", "values", "");
  const spec = PARAMS[kind];
  const value = (key: string, def: string) => params[`${kind}.${key}`] ?? def;
  const parsed = spec.map(([key, , def]) => [key, parseCell(value(key, def))] as const);
  const paramsOk = parsed.every(([key, v]) => typeof v === "number" && (key !== "trials" || (Number.isInteger(v) && v >= 1)));
  const values = parseList(valuesText);
  const run = () => {
    const dist = { type: kind, ...Object.fromEntries(parsed) } as CalcDistribution;
    onRun({ kind: "distribution_calculator", distribution: dist, mode, values: values ?? [] });
  };
  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("calc.title")}</h2>
        <div className="field-row">
          <label className="field">
            <span>{t("calc.distribution")}</span>
            <select value={kind} onChange={(e) => setKind(e.target.value as CalcKind)}>
              {KINDS.map((k) => (
                <option key={k} value={k}>
                  {t(`calc.d.${k}` as MessageKey)}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>{t("calc.mode")}</span>
            <select value={mode} onChange={(e) => setMode(e.target.value as CalcMode)}>
              {(["density", "cumulative", "inverse"] as const).map((m) => (
                <option key={m} value={m}>
                  {t(`calc.m.${m}` as MessageKey)}
                </option>
              ))}
            </select>
          </label>
        </div>
        <div className="field-row">
          {spec.map(([key, label, def]) => (
            <label className="field" key={`${kind}.${key}`}>
              <span>{t(label)}</span>
              <input
                value={value(key, def)}
                onChange={(e) => setParams({ ...params, [`${kind}.${key}`]: e.target.value })}
                aria-invalid={typeof parseCell(value(key, def)) !== "number"}
              />
            </label>
          ))}
        </div>
        <label className="field">
          <span>{t(mode === "inverse" ? "calc.inputsP" : "calc.inputsX")}</span>
          <input value={valuesText} onChange={(e) => setValuesText(e.target.value)} placeholder={mode === "inverse" ? "0.9 0.95 0.99" : "1 2 3"} />
        </label>
        <p className="muted hint">{t("calc.hint")}</p>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button className="primary" disabled={!paramsOk || values === null} onClick={run}>
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Dağılım ve parametreleri tek satır metin olarak. */
export function calcDistText(d: CalcDistribution, t: ReturnType<typeof useI18n>["t"], locale: string): string {
  const parts = PARAMS[d.type].map(([key, label]) => `${t(label)} = ${formatNumber((d as unknown as Record<string, number>)[key], locale, 6)}`);
  return `${t(`calc.d.${d.type}` as MessageKey)} (${parts.join("; ")})`;
}

export function CalculatorView({ result: r }: { result: CalcResult }) {
  const { t, locale } = useI18n();
  const head: Record<CalcMode, [string, string]> = {
    density: ["x", r.discrete ? "P(X = x)" : "f(x)"],
    cumulative: ["x", "P(X ≤ x)"],
    inverse: ["P(X ≤ x)", "x"],
  };
  const [h1, h2] = head[r.mode];
  return (
    <>
      <p className="muted">{calcDistText(r.distribution, t, locale)}</p>
      <table className="result">
        <thead>
          <tr>
            <th>{h1}</th>
            <th>{h2}</th>
            {r.mode === "inverse" && r.discrete && <th>{t("calc.cumAt")}</th>}
          </tr>
        </thead>
        <tbody>
          {r.rows.map((row, i) => (
            <tr key={i}>
              <td>{formatNumber(row.input, locale, 6)}</td>
              <td>{formatNumber(row.output, locale, 6)}</td>
              {r.mode === "inverse" && r.discrete && <td>{formatNumber(row.cumulative_at ?? null, locale, 6)}</td>}
            </tr>
          ))}
        </tbody>
      </table>
      {r.mode === "inverse" && r.discrete && <p className="muted hint">{t("calc.discreteNote")}</p>}
    </>
  );
}
