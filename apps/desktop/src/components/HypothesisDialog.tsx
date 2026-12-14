import { useState } from "react";
import type { Alternative, AnalysisSpec, HypothesisSpec, HypothesisType, Worksheet } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";
import { VariablePicker } from "./VariablePicker";

interface Props {
  initial: HypothesisType;
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

export const HYPOTHESIS_TYPES: HypothesisType[] = [
  "one_sample_t",
  "one_sample_z",
  "two_sample_t",
  "paired_t",
  "one_variance",
  "two_variances",
  "normality",
];

const TWO_COLUMNS: HypothesisType[] = ["two_sample_t", "paired_t", "two_variances"];

/** Hipotez değeri alanının etiketi; `null` ise alan gösterilmez. */
const VALUE_LABEL: Record<HypothesisType, MessageKey | null> = {
  one_sample_t: "hyp.mu0",
  one_sample_z: "hyp.mu0",
  two_sample_t: "hyp.diff0",
  paired_t: "hyp.diff0",
  one_variance: "hyp.sigma0",
  two_variances: null,
  normality: null,
};

export function HypothesisDialog({ initial, worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [type, setType] = useState<HypothesisType>(initial);
  const [picked, setPicked] = useState<string[]>([]);
  const [value, setValue] = useState(initial === "one_variance" ? "1" : "0");
  const [sigma, setSigma] = useState("");
  const [equalVar, setEqualVar] = useState(false);
  const [alternative, setAlternative] = useState<Alternative>("two_sided");
  const [confidence, setConfidence] = useState("95");

  const two = TWO_COLUMNS.includes(type);
  const need = two ? 2 : 1;
  const valueLabel = VALUE_LABEL[type];
  const v = parseCell(value);
  const s = parseCell(sigma);
  const c = parseCell(confidence);
  const confOk = typeof c === "number" && c > 0 && c < 100;
  const valueOk = valueLabel === null || (typeof v === "number" && (type !== "one_variance" || v > 0));
  const sigmaOk = type !== "one_sample_z" || (typeof s === "number" && s > 0);
  const canRun = picked.length === need && confOk && valueOk && sigmaOk;

  const choose = (next: HypothesisType) => {
    setType(next);
    if (!TWO_COLUMNS.includes(next) && picked.length > 1) setPicked(picked.slice(0, 1));
    if (next === "one_variance" && value === "0") setValue("1");
    if (next !== "one_variance" && value === "1") setValue("0");
  };

  const run = () => {
    const num = typeof v === "number" ? v : 0;
    const [a, b] = picked;
    let test: HypothesisSpec;
    switch (type) {
      case "one_sample_t":
        test = { type, column: a, mu0: num };
        break;
      case "one_sample_z":
        test = { type, column: a, mu0: num, sigma: s as number };
        break;
      case "two_sample_t":
        test = { type, first: a, second: b, diff0: num, equal_variances: equalVar };
        break;
      case "paired_t":
        test = { type, first: a, second: b, diff0: num };
        break;
      case "one_variance":
        test = { type, column: a, sigma0: num };
        break;
      case "two_variances":
        test = { type, first: a, second: b };
        break;
      case "normality":
        test = { type, column: a };
        break;
    }
    onRun({
      kind: "hypothesis_test",
      worksheet: worksheet.id,
      test,
      alternative: type === "normality" ? "two_sided" : alternative,
      confidence: (c as number) / 100,
    });
  };

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("hyp.title")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            <label className="field">
              <span>{t("hyp.test")}</span>
              <select value={type} onChange={(e) => choose(e.target.value as HypothesisType)}>
                {HYPOTHESIS_TYPES.map((h) => (
                  <option key={h} value={h}>
                    {t(`hyp.type.${h}` as MessageKey)}
                  </option>
                ))}
              </select>
            </label>
            <VariablePicker
              columns={numeric}
              selected={picked}
              onChange={setPicked}
              label={two ? t("hyp.samplesTwo") : t("dialog.column")}
              single={!two}
              max={two ? 2 : undefined}
            />
            {type !== "normality" && (
              <div className="field-row">
                {valueLabel && (
                  <label className="field">
                    <span>{t(valueLabel)}</span>
                    <input value={value} onChange={(e) => setValue(e.target.value)} />
                  </label>
                )}
                {type === "one_sample_z" && (
                  <label className="field">
                    <span>{t("hyp.sigmaKnown")}</span>
                    <input value={sigma} onChange={(e) => setSigma(e.target.value)} />
                  </label>
                )}
                <label className="field">
                  <span>{t("hyp.alternative")}</span>
                  <select value={alternative} onChange={(e) => setAlternative(e.target.value as Alternative)}>
                    <option value="two_sided">{t("hyp.alt.two_sided")}</option>
                    <option value="less">{t("hyp.alt.less")}</option>
                    <option value="greater">{t("hyp.alt.greater")}</option>
                  </select>
                </label>
                <label className="field">
                  <span>{t("hyp.confidence")}</span>
                  <input className="small" value={confidence} onChange={(e) => setConfidence(e.target.value)} />
                </label>
              </div>
            )}
            {type === "two_sample_t" && (
              <label className="check">
                <input type="checkbox" checked={equalVar} onChange={(e) => setEqualVar(e.target.checked)} />
                {t("hyp.equalVar")}
              </label>
            )}
            {/* Yer tutucu satır: uyarı çıkıp kaybolunca diyalog kaymasın. */}
            <p className="muted hint reserve">{type === "one_sample_z" && !sigmaOk ? t("hyp.needSigma") : " "}</p>
          </>
        )}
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
