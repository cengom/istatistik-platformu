import { useState } from "react";
import type { Alternative, AnalysisSpec, ProportionMethod, Worksheet } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";
import { VariablePicker } from "./VariablePicker";

export type CategoricalKind = "proportion_one" | "proportion_two" | "chi_independence" | "goodness_of_fit";

export const CATEGORICAL_KINDS: CategoricalKind[] = [
  "proportion_one",
  "proportion_two",
  "chi_independence",
  "goodness_of_fit",
];

interface Props {
  kind: CategoricalKind;
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Negatif olmayan tam sayı ya da `null`. */
function count(text: string): number | null {
  const v = parseCell(text);
  return typeof v === "number" && Number.isInteger(v) && v >= 0 ? v : null;
}

function num(text: string): number | null {
  const v = parseCell(text);
  return typeof v === "number" ? v : null;
}

/** Oran testleri (özet veri) ve ki-kare testleri. */
export function CategoricalDialog({ kind, worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const all = worksheet.columns;

  // Oran testleri
  const [events1, setEvents1] = useState("");
  const [trials1, setTrials1] = useState("");
  const [events2, setEvents2] = useState("");
  const [trials2, setTrials2] = useState("");
  const [value, setValue] = useState(kind === "proportion_one" ? "0,5" : "0");
  const [method, setMethod] = useState<ProportionMethod>("exact");
  const [pooled, setPooled] = useState(true);
  const [alternative, setAlternative] = useState<Alternative>("two_sided");
  const [confidence, setConfidence] = useState("95");

  // Ki-kare
  const [layout, setLayout] = useState<"table" | "raw">("table");
  const [tableCols, setTableCols] = useState<string[]>([]);
  const [rowLabels, setRowLabels] = useState("");
  const [rowVar, setRowVar] = useState("");
  const [colVar, setColVar] = useState("");
  const [observed, setObserved] = useState<string[]>([]);
  const [categories, setCategories] = useState("");
  const [proportions, setProportions] = useState("");

  const x1 = count(events1);
  const n1 = count(trials1);
  const x2 = count(events2);
  const n2 = count(trials2);
  const v = num(value);
  const c = num(confidence);
  const confOk = c !== null && c > 0 && c < 100;
  const sample1Ok = x1 !== null && n1 !== null && n1 > 0 && x1 <= n1;
  const sample2Ok = x2 !== null && n2 !== null && n2 > 0 && x2 <= n2;
  const diffZero = v === 0;

  let canRun = false;
  let hint = " ";
  switch (kind) {
    case "proportion_one":
      canRun = sample1Ok && confOk && v !== null && v > 0 && v < 1;
      if ((events1 || trials1) && !sample1Ok) hint = t("prop.badCounts");
      else if (v !== null && !(v > 0 && v < 1)) hint = t("prop.badP0");
      break;
    case "proportion_two":
      canRun = sample1Ok && sample2Ok && confOk && v !== null && Math.abs(v) < 1;
      if ((events1 || trials1 || events2 || trials2) && !(sample1Ok && sample2Ok)) hint = t("prop.badCounts");
      break;
    case "chi_independence":
      canRun =
        layout === "table"
          ? tableCols.length >= 2 && !tableCols.includes(rowLabels)
          : rowVar !== "" && colVar !== "" && rowVar !== colVar;
      break;
    case "goodness_of_fit":
      canRun = observed.length === 1 && proportions !== observed[0];
      break;
  }

  const run = () => {
    const alt = alternative;
    const conf = (c ?? 95) / 100;
    switch (kind) {
      case "proportion_one":
        onRun({
          kind: "proportion_test",
          test: { type: "one", events: x1!, trials: n1!, p0: v!, method },
          alternative: alt,
          confidence: conf,
        });
        break;
      case "proportion_two":
        onRun({
          kind: "proportion_test",
          test: {
            type: "two",
            events1: x1!,
            trials1: n1!,
            events2: x2!,
            trials2: n2!,
            diff0: v!,
            pooled: pooled && diffZero,
          },
          alternative: alt,
          confidence: conf,
        });
        break;
      case "chi_independence":
        onRun({
          kind: "chi_square_independence",
          worksheet: worksheet.id,
          data:
            layout === "table"
              ? { by: "table", columns: tableCols, ...(rowLabels ? { row_labels: rowLabels } : {}) }
              : { by: "raw", rows: rowVar, columns: colVar },
        });
        break;
      case "goodness_of_fit":
        onRun({
          kind: "goodness_of_fit",
          worksheet: worksheet.id,
          observed: observed[0],
          ...(categories ? { categories } : {}),
          ...(proportions ? { proportions } : {}),
        });
        break;
    }
  };

  const select = (
    val: string,
    set: (v: string) => void,
    label: string,
    columns = all,
    optional = false,
  ) => (
    <label className="field">
      <span>{label}</span>
      <select value={val} onChange={(e) => set(e.target.value)}>
        <option value="">{optional ? t("chi.none") : "—"}</option>
        {columns.map((col) => (
          <option key={col.id} value={col.id}>
            {col.name}
          </option>
        ))}
      </select>
    </label>
  );

  const input = (val: string, set: (v: string) => void, label: string) => (
    <label className="field">
      <span>{label}</span>
      <input className="small" value={val} onChange={(e) => set(e.target.value)} />
    </label>
  );

  const proportion = kind === "proportion_one" || kind === "proportion_two";

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t(`cat.type.${kind}` as MessageKey)}</h2>
        {proportion && (
          <>
            <p className="muted">{t("prop.summaryNote")}</p>
            <div className="field-row">
              {input(events1, setEvents1, kind === "proportion_two" ? t("prop.events1") : t("prop.events"))}
              {input(trials1, setTrials1, kind === "proportion_two" ? t("prop.trials1") : t("prop.trials"))}
            </div>
            {kind === "proportion_two" && (
              <div className="field-row">
                {input(events2, setEvents2, t("prop.events2"))}
                {input(trials2, setTrials2, t("prop.trials2"))}
              </div>
            )}
            <div className="field-row">
              {input(value, setValue, kind === "proportion_one" ? t("prop.p0") : t("prop.diff0"))}
              <label className="field">
                <span>{t("hyp.alternative")}</span>
                <select value={alternative} onChange={(e) => setAlternative(e.target.value as Alternative)}>
                  <option value="two_sided">{t("hyp.alt.two_sided")}</option>
                  <option value="less">{t("hyp.alt.less")}</option>
                  <option value="greater">{t("hyp.alt.greater")}</option>
                </select>
              </label>
              {input(confidence, setConfidence, t("hyp.confidence"))}
            </div>
            {kind === "proportion_one" && (
              <label className="field">
                <span>{t("prop.method")}</span>
                <select value={method} onChange={(e) => setMethod(e.target.value as ProportionMethod)}>
                  <option value="exact">{t("prop.method.exact")}</option>
                  <option value="normal">{t("prop.method.normal")}</option>
                </select>
              </label>
            )}
            {kind === "proportion_two" && (
              <label className="check">
                <input
                  type="checkbox"
                  checked={pooled && diffZero}
                  disabled={!diffZero}
                  onChange={(e) => setPooled(e.target.checked)}
                />
                {t("prop.pooled")}
              </label>
            )}
          </>
        )}
        {kind === "chi_independence" && (
          <>
            <div className="field-row">
              <label className="check">
                <input type="radio" checked={layout === "table"} onChange={() => setLayout("table")} />
                {t("chi.layout.table")}
              </label>
              <label className="check">
                <input type="radio" checked={layout === "raw"} onChange={() => setLayout("raw")} />
                {t("chi.layout.raw")}
              </label>
            </div>
            {layout === "table" ? (
              numeric.length < 2 ? (
                <p>{t("dialog.noNumeric")}</p>
              ) : (
                <>
                  <VariablePicker
                    columns={numeric}
                    selected={tableCols}
                    onChange={setTableCols}
                    label={t("chi.tableColumns")}
                  />
                  {select(rowLabels, setRowLabels, t("chi.rowLabels"), all.filter((c) => !tableCols.includes(c.id)), true)}
                </>
              )
            ) : (
              <div className="field-row">
                {select(rowVar, setRowVar, t("chi.rowVar"))}
                {select(colVar, setColVar, t("chi.colVar"))}
              </div>
            )}
          </>
        )}
        {kind === "goodness_of_fit" &&
          (numeric.length === 0 ? (
            <p>{t("dialog.noNumeric")}</p>
          ) : (
            <>
              <VariablePicker
                columns={numeric}
                selected={observed}
                onChange={setObserved}
                label={t("gof.observed")}
                single
              />
              <div className="field-row">
                {select(categories, setCategories, t("gof.categories"), all.filter((c) => c.id !== observed[0]), true)}
                {select(
                  proportions,
                  setProportions,
                  t("gof.proportions"),
                  numeric.filter((c) => c.id !== observed[0]),
                  true,
                )}
              </div>
              <p className="muted">{t("gof.equalNote")}</p>
            </>
          ))}
        <p className="muted hint reserve">{hint}</p>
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
