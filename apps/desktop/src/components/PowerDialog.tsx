import { useState } from "react";
import type { Alternative, AnalysisSpec, PowerSolve, PowerTest } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";

interface Props {
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

type SolveFor = PowerSolve["solve_for"];

const TESTS: PowerTest[] = ["one_sample_t", "paired_t", "two_sample_t", "one_proportion", "two_proportions", "one_way_anova"];

/** Teste göre etki listesinin ve karşılaştırma oranının varsayılanı. */
const DEFAULTS: Partial<Record<PowerTest, { effects: string; baseline: string }>> = {
  one_proportion: { effects: "0,6", baseline: "0,5" },
  two_proportions: { effects: "0,3", baseline: "0,2" },
};

export const isProportion = (t: PowerTest) => t === "one_proportion" || t === "two_proportions";
export const isPerGroup = (t: PowerTest) => t === "two_sample_t" || t === "two_proportions" || t === "one_way_anova";

/** Boşluk ya da noktalı virgülle ayrılmış sayı listesi; geçersizse null. */
function parseList(text: string): number[] | null {
  const parts = text.split(/[\s;]+/).filter((p) => p !== "");
  if (parts.length === 0) return null;
  const out: number[] = [];
  for (const p of parts) {
    const v = parseCell(p);
    if (typeof v !== "number") return null;
    out.push(v);
  }
  return out;
}

/** Güç ve örneklem büyüklüğü: üç büyüklükten ikisi verilir, üçüncüsü hesaplanır. */
export function PowerDialog({ onRun, onClose }: Props) {
  const { t } = useI18n();
  const [test, setTest] = useState<PowerTest>("two_sample_t");
  const [solveFor, setSolveFor] = useState<SolveFor>("sample_size");
  const [sizes, setSizes] = useState("10 20 30");
  const [diffs, setDiffs] = useState("1");
  const [powers, setPowers] = useState("0,8 0,9");
  const [sigma, setSigma] = useState("1");
  const [baseline, setBaseline] = useState("0,5");
  const [levels, setLevels] = useState("3");
  const [alpha, setAlpha] = useState("0,05");
  const [alternative, setAlternative] = useState<Alternative>("two_sided");

  const n = parseList(sizes);
  const d = parseList(diffs);
  const p = parseList(powers);
  const s = parseCell(sigma);
  const a = parseCell(alpha);
  const b = parseCell(baseline);
  const k = parseCell(levels);
  const prop = isProportion(test);
  const anova = test === "one_way_anova";
  const sizesOk = n !== null && n.every((v) => Number.isInteger(v) && v >= 2);
  const powersOk = p !== null && p.every((v) => v > 0 && v < 1);
  const baseOk = typeof b === "number" && b > 0 && b < 1;
  const diffsOk =
    d !== null &&
    (prop ? d.every((v) => v > 0 && v < 1 && v !== b) : anova ? d.every((v) => v > 0) : d.every((v) => v !== 0));
  const alphaOk = typeof a === "number" && a > 0 && a < 1;
  const common =
    alphaOk &&
    (prop ? baseOk : typeof s === "number" && s > 0) &&
    (!anova || (typeof k === "number" && Number.isInteger(k) && k >= 2));
  const canRun =
    common &&
    (solveFor === "power" ? sizesOk && diffsOk : solveFor === "sample_size" ? diffsOk && powersOk : sizesOk && powersOk);

  const run = () => {
    const solve: PowerSolve =
      solveFor === "power"
        ? { solve_for: "power", sample_sizes: n!, differences: d! }
        : solveFor === "sample_size"
          ? { solve_for: "sample_size", differences: d!, powers: p! }
          : { solve_for: "difference", sample_sizes: n!, powers: p! };
    onRun({
      kind: "power_sample_size",
      test,
      sigma: prop ? 1 : (s as number),
      baseline: prop ? (b as number) : 0.5,
      levels: anova ? (k as number) : 3,
      alpha: a as number,
      alternative: anova ? "greater" : alternative,
      solve,
    });
  };

  const changeTest = (next: PowerTest) => {
    const def = DEFAULTS[next];
    if (isProportion(next) !== prop || next === "one_way_anova" || anova) {
      setDiffs(def?.effects ?? "1");
    }
    if (def) setBaseline(def.baseline);
    setTest(next);
  };

  const field = (label: string, value: string, set: (v: string) => void, disabled: boolean) => (
    <label className="field">
      <span>{label}</span>
      <input value={disabled ? t("power.computed") : value} disabled={disabled} onChange={(e) => set(e.target.value)} />
    </label>
  );

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("power.title")}</h2>
        <div className="field-row">
          <label className="field">
            <span>{t("power.test")}</span>
            <select value={test} onChange={(e) => changeTest(e.target.value as PowerTest)}>
              {TESTS.map((k) => (
                <option key={k} value={k}>
                  {t(`power.test.${k}` as MessageKey)}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>{t("power.solveFor")}</span>
            <select value={solveFor} onChange={(e) => setSolveFor(e.target.value as SolveFor)}>
              {(["sample_size", "power", "difference"] as const).map((k) => (
                <option key={k} value={k}>
                  {t(k === "difference" && prop ? "power.solve.proportion" : (`power.solve.${k}` as MessageKey))}
                </option>
              ))}
            </select>
          </label>
        </div>
        <div className="field-row">
          {field(isPerGroup(test) ? t("power.sizesPerGroup") : t("power.sizes"), sizes, setSizes, solveFor === "sample_size")}
          {field(
            prop || anova ? t(`power.effects.${test}` as MessageKey) : t("power.differences"),
            diffs,
            setDiffs,
            solveFor === "difference",
          )}
          {field(t("power.powers"), powers, setPowers, solveFor === "power")}
        </div>
        <div className="field-row">
          {prop
            ? field(t(`power.baseline.${test}` as MessageKey), baseline, setBaseline, false)
            : field(t("power.sigma"), sigma, setSigma, false)}
          {anova && field(t("power.levels"), levels, setLevels, false)}
          {field(t("power.alpha"), alpha, setAlpha, false)}
          {!anova && (
            <label className="field">
              <span>{t("hyp.alternative")}</span>
              <select value={alternative} onChange={(e) => setAlternative(e.target.value as Alternative)}>
                <option value="two_sided">{t("hyp.alt.two_sided")}</option>
                <option value="less">{t("hyp.alt.less")}</option>
                <option value="greater">{t("hyp.alt.greater")}</option>
              </select>
            </label>
          )}
        </div>
        <p className="muted hint">{t("power.listHint")}</p>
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
