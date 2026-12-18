import { useState } from "react";
import type { AnalysisSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";
import { VariablePicker } from "./VariablePicker";

export type FactorKind = "one_way_anova" | "equal_variances" | "two_way_anova" | "gage_rr";

interface Props {
  kind: FactorKind;
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Bir yanıt sütunu ve etiket (faktör) sütunları isteyen analizler. */
export function FactorDialog({ kind, worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [picked, setPicked] = useState<string[]>([]);
  const response = picked[0] ?? "";
  const others = worksheet.columns.filter((c) => c.id !== response);
  const [factor, setFactor] = useState("");
  const [factorB, setFactorB] = useState("");
  const [interaction, setInteraction] = useState(true);
  const [part, setPart] = useState("");
  const [operator, setOperator] = useState("");
  const [tolerance, setTolerance] = useState("");
  const [multiplier, setMultiplier] = useState<"6" | "5.15">("6");
  const [keepInteraction, setKeepInteraction] = useState(false);
  const [nested, setNested] = useState(false);
  const [control, setControl] = useState("");
  // Dunnett için faktör düzeyleri (motorun etiketleriyle aynı yazım: sayılar
  // gereksiz ondalıksız).
  const levels = (() => {
    if (kind !== "one_way_anova") return [];
    const col = worksheet.columns.find((c) => c.id === factor);
    if (!col || col.data.type === "date") return [];
    const seen = new Set<string>();
    for (const v of col.data.values) if (v !== null && v !== "") seen.add(String(v));
    return [...seen].slice(0, 200);
  })();

  const tol = parseCell(tolerance);
  const tolOk = tol === null || (typeof tol === "number" && tol > 0);
  const canRun =
    response !== "" &&
    (kind === "one_way_anova" || kind === "equal_variances"
      ? factor !== ""
      : kind === "two_way_anova"
        ? factor !== "" && factorB !== "" && factor !== factorB
        : part !== "" && operator !== "" && part !== operator && tolOk);

  const run = () => {
    if (kind === "one_way_anova") {
      const c = levels.includes(control) ? control : "";
      onRun({ kind, worksheet: worksheet.id, response, factor, ...(c ? { control: c } : {}) });
    } else if (kind === "equal_variances") {
      onRun({ kind, worksheet: worksheet.id, response, factor });
    } else if (kind === "two_way_anova") {
      onRun({ kind, worksheet: worksheet.id, response, factor_a: factor, factor_b: factorB, interaction });
    } else {
      onRun({
        kind,
        worksheet: worksheet.id,
        measurement: response,
        part,
        operator,
        options: {
          tolerance: typeof tol === "number" ? tol : null,
          study_multiplier: Number(multiplier),
          interaction_alpha: keepInteraction ? 1 : 0.05,
          nested,
        },
      });
    }
  };

  const select = (value: string, set: (v: string) => void, label: string) => (
    <label className="field">
      <span>{label}</span>
      <select value={value} onChange={(e) => set(e.target.value)}>
        <option value="">—</option>
        {others.map((c) => (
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
        <h2>{kind === "one_way_anova" ? t("anova.title") : kind === "equal_variances" ? t("eqvar.title") : kind === "two_way_anova" ? t("anova2.title") : t("gage.title")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            <VariablePicker
              columns={numeric}
              selected={picked}
              onChange={setPicked}
              label={kind === "gage_rr" ? t("gage.measurement") : t("dialog.response")}
              single
            />
            {kind === "one_way_anova" ? (
              <div className="field-row">
                {select(factor, setFactor, t("anova.factor"))}
                <label className="field">
                  <span>{t("anova.control")}</span>
                  <select value={control} onChange={(e) => setControl(e.target.value)} disabled={levels.length < 2}>
                    <option value="">{t("anova.noControl")}</option>
                    {levels.map((l) => (
                      <option key={l} value={l}>
                        {l}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
            ) : kind === "equal_variances" ? (
              <div className="field-row">{select(factor, setFactor, t("anova.factor"))}</div>
            ) : kind === "two_way_anova" ? (
              <>
                <div className="field-row">
                  {select(factor, setFactor, t("anova2.factorA"))}
                  {select(factorB, setFactorB, t("anova2.factorB"))}
                </div>
                <label className="check">
                  <input type="checkbox" checked={interaction} onChange={(e) => setInteraction(e.target.checked)} />
                  {t("anova2.includeInteraction")}
                </label>
              </>
            ) : (
              <>
                <div className="field-row">
                  {select(part, setPart, t("gage.part"))}
                  {select(operator, setOperator, t("gage.operator"))}
                </div>
                <div className="field-row">
                  <label className="field">
                    <span>{t("gage.tolerance")}</span>
                    <input value={tolerance} onChange={(e) => setTolerance(e.target.value)} />
                  </label>
                  <label className="field">
                    <span>{t("gage.multiplier")}</span>
                    <select value={multiplier} onChange={(e) => setMultiplier(e.target.value as "6" | "5.15")}>
                      <option value="6">6 σ</option>
                      <option value="5.15">5,15 σ</option>
                    </select>
                  </label>
                </div>
                <label className="check">
                  <input type="checkbox" checked={nested} onChange={(e) => setNested(e.target.checked)} />
                  {t("gage.nested")}
                </label>
                {nested ? (
                  <p className="muted hint">{t("gage.nestedHint")}</p>
                ) : (
                  <label className="check">
                    <input type="checkbox" checked={keepInteraction} onChange={(e) => setKeepInteraction(e.target.checked)} />
                    {t("gage.keepInteraction")}
                  </label>
                )}
              </>
            )}
            <p className="muted hint reserve">
              {kind === "gage_rr" && part !== "" && part === operator
                ? t("gage.sameColumn")
                : kind === "two_way_anova" && factor !== "" && factor === factorB
                  ? t("anova2.sameColumn")
                  : " "}
            </p>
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
