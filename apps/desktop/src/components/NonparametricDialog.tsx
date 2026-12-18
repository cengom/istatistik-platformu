import { useState } from "react";
import type { Alternative, AnalysisSpec, NonparametricSpec, Worksheet } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";

export const NONPARAMETRIC_KINDS = ["sign", "wilcoxon", "mann_whitney", "wilcoxon_paired", "kruskal_wallis", "mood_median", "friedman"] as const;
export type NonparametricKind = (typeof NONPARAMETRIC_KINDS)[number];

interface Props {
  kind: NonparametricKind;
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Parametrik olmayan testler: sütun seçimi, sınanan medyan ve alternatif hipotez. */
export function NonparametricDialog({ kind, worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [c1, setC1] = useState("");
  const [c2, setC2] = useState("");
  const [factor, setFactor] = useState("");
  const [block, setBlock] = useState("");
  const [median0, setMedian0] = useState("0");
  const [alternative, setAlternative] = useState<Alternative>("two_sided");
  const m0 = parseCell(median0);

  const two = kind === "mann_whitney" || kind === "wilcoxon_paired";
  const oneSample = kind === "wilcoxon" || kind === "sign";
  const grouped = kind === "kruskal_wallis" || kind === "mood_median";
  // k grup testlerinde H₁ hep "en az biri farklı"dır.
  const twoSidedOnly = grouped || kind === "friedman";
  const canRun = oneSample
    ? c1 !== "" && typeof m0 === "number"
    : grouped
      ? c1 !== "" && factor !== "" && c1 !== factor
      : kind === "friedman"
        ? c1 !== "" && factor !== "" && block !== "" && new Set([c1, factor, block]).size === 3
        : c1 !== "" && c2 !== "" && c1 !== c2;

  const run = () => {
    const test: NonparametricSpec =
      kind === "wilcoxon" || kind === "sign"
        ? { type: kind, column: c1, median0: m0 as number }
        : kind === "kruskal_wallis" || kind === "mood_median"
          ? { type: kind, response: c1, factor }
          : kind === "friedman"
            ? { type: "friedman", response: c1, treatment: factor, block }
            : { type: kind, column1: c1, column2: c2 };
    onRun({ kind: "nonparametric", worksheet: worksheet.id, test, alternative: twoSidedOnly ? "two_sided" : alternative });
  };

  const select = (value: string, set: (v: string) => void, label: string, cols = numeric) => (
    <label className="field">
      <span>{label}</span>
      <select value={value} onChange={(e) => set(e.target.value)}>
        <option value="">—</option>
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
        <h2>{t(`np.type.${kind}` as MessageKey)}</h2>
        <p className="muted hint">{t(`np.about.${kind}` as MessageKey)}</p>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            <div className="field-row">
              {grouped ? (
                <>
                  {select(c1, setC1, t("dialog.response"))}
                  {select(factor, setFactor, t("anova.factor"), worksheet.columns)}
                </>
              ) : kind === "friedman" ? (
                <>
                  {select(c1, setC1, t("dialog.response"))}
                  {select(factor, setFactor, t("np.treatment"), worksheet.columns)}
                  {select(block, setBlock, t("np.block"), worksheet.columns)}
                </>
              ) : two ? (
                <>
                  {select(c1, setC1, t(kind === "wilcoxon_paired" ? "np.first" : "np.sample1"))}
                  {select(c2, setC2, t(kind === "wilcoxon_paired" ? "np.second" : "np.sample2"))}
                </>
              ) : (
                <>
                  {select(c1, setC1, t("dialog.column"))}
                  <label className="field">
                    <span>{t("np.median0")}</span>
                    <input value={median0} onChange={(e) => setMedian0(e.target.value)} />
                  </label>
                </>
              )}
            </div>
            {!twoSidedOnly && (
              <div className="field-row">
                <label className="field">
                  <span>{t("hyp.alternative")}</span>
                  <select value={alternative} onChange={(e) => setAlternative(e.target.value as Alternative)}>
                    <option value="two_sided">{t("hyp.alt.two_sided")}</option>
                    <option value="less">{t("hyp.alt.less")}</option>
                    <option value="greater">{t("hyp.alt.greater")}</option>
                  </select>
                </label>
              </div>
            )}
            <p className="muted hint reserve">{" "}</p>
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
