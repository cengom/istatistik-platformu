import type { Column, Comparison, DataOp, RecodeRule, RowStatisticKind, Standardization, Worksheet } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";
import { existing, useRemembered } from "../lib/remember";
import { parseRowList } from "../sheet";
import { VariablePicker } from "./VariablePicker";

/** Veri ve Hesap menülerindeki işlemler. */
export const DATA_KINDS = [
  "sort",
  "rank",
  "delete_rows",
  "delete_columns",
  "subset",
  "stack",
  "unstack",
  "recode",
  "to_numeric",
  "concatenate",
] as const;
export const CALC_KINDS = ["formula", "sequence", "text_pattern", "row_statistic", "standardize", "indicators"] as const;
export type DataKind = (typeof DATA_KINDS)[number] | (typeof CALC_KINDS)[number];

interface Props {
  kind: DataKind;
  worksheet: Worksheet;
  onApply: (op: DataOp) => void;
  onClose: () => void;
}

const COMPARISONS: Comparison[] = ["eq", "ne", "lt", "le", "gt", "ge", "contains", "missing", "not_missing"];
const ROW_STATS: RowStatisticKind[] = ["mean", "sum", "std_dev", "min", "max", "median", "range", "count", "missing"];
const STANDARDIZATIONS: Standardization[] = ["z_score", "center", "scale", "range01"];

/** Sayı alanı: boşsa ya da sayı değilse `null`. */
const num = (s: string): number | null => {
  const v = parseCell(s);
  return typeof v === "number" ? v : null;
};
const count = (s: string): number | null => {
  const v = num(s);
  return v !== null && Number.isInteger(v) && v >= 1 ? v : null;
};

function ColumnSelect({
  label,
  columns,
  value,
  onChange,
}: {
  label: string;
  columns: Column[];
  value: string;
  onChange: (id: string) => void;
}) {
  return (
    <label className="field">
      <span>{label}</span>
      <select value={value} onChange={(e) => onChange(e.target.value)}>
        <option value="">—</option>
        {columns.map((c) => (
          <option key={c.id} value={c.id}>
            {c.name}
          </option>
        ))}
      </select>
    </label>
  );
}

function TextField({ label, value, onChange }: { label: string; value: string; onChange: (v: string) => void }) {
  return (
    <label className="field">
      <span>{label}</span>
      <input value={value} onChange={(e) => onChange(e.target.value)} />
    </label>
  );
}

interface RuleRow {
  low: string;
  high: string;
  to: string;
}

/** Her veri işlemi için tek iletişim kutusu; alanlar türe göre değişir. */
export function DataDialog({ kind, worksheet, onApply, onClose }: Props) {
  const { t } = useI18n();
  const cols = worksheet.columns;
  const numeric = cols.filter((c) => c.data.type === "numeric");
  const text = cols.filter((c) => c.data.type === "text");
  const nameOf = (id: string) => cols.find((c) => c.id === id)?.name ?? "";
  const mem = (key: string, init: string) => useRemembered(`data_${kind}`, key, init);

  // Ortak alanlar. Kanca sırası her türde aynı kalsın diye hepsi burada.
  const [colA, setColA] = mem("a", "");
  const [colB, setColB] = mem("b", "");
  const [colC, setColC] = mem("c", "");
  const [descA, setDescA] = useRemembered(`data_${kind}`, "da", false);
  const [descB, setDescB] = useRemembered(`data_${kind}`, "db", false);
  const [descC, setDescC] = useRemembered(`data_${kind}`, "dc", false);
  const [many, setMany] = useRemembered<string[]>(`data_${kind}`, "many", []);
  const [name, setName] = mem("name", "");
  const [name2, setName2] = mem("name2", "");
  const [rows, setRows] = mem("rows", "");
  const [conds, setConds] = useRemembered(`data_${kind}`, "conds", [
    { column: "", comparison: "eq" as Comparison, value: "" },
  ]);
  const [combine, setCombine] = useRemembered<"all" | "any">(`data_${kind}`, "combine", "all");
  const [keep, setKeep] = useRemembered(`data_${kind}`, "keep", true);
  const [rules, setRules] = useRemembered<RuleRow[]>(`data_${kind}`, "rules", [{ low: "", high: "", to: "" }]);
  const [unmatched, setUnmatched] = useRemembered<"keep" | "missing">(`data_${kind}`, "unmatched", "keep");
  const [sep, setSep] = mem("sep", " ");
  const [from, setFrom] = mem("from", "1");
  const [to, setTo] = mem("to", "10");
  const [step, setStep] = mem("step", "1");
  const [each, setEach] = mem("each", "1");
  const [times, setTimes] = mem("times", "1");
  const [values, setValues] = mem("values", "");
  const [stat, setStat] = useRemembered<RowStatisticKind>(`data_${kind}`, "stat", "mean");
  const [method, setMethod] = useRemembered<Standardization>(`data_${kind}`, "method", "z_score");

  const a = existing([colA], cols)[0] ?? "";
  const b = existing([colB], cols)[0] ?? "";
  const c = existing([colC], cols)[0] ?? "";
  const picked = existing(many, cols);
  const nm = name.trim();

  /** Geçerli işlem ya da eksik alan varsa `null`. */
  const build = (): DataOp | null => {
    switch (kind) {
      case "sort": {
        const keys = [
          { column: a, descending: descA },
          { column: b, descending: descB },
          { column: c, descending: descC },
        ].filter((k) => k.column !== "");
        return keys.length > 0 ? { op: "sort", keys } : null;
      }
      case "rank":
        return a && nm ? { op: "rank", column: a, name: nm } : null;
      case "delete_rows": {
        const list = parseRowList(rows);
        return list ? { op: "delete_rows", rows: list } : null;
      }
      case "delete_columns":
        return picked.length > 0 ? { op: "delete_columns", columns: picked } : null;
      case "subset": {
        const cs = conds
          .filter((x) => existing([x.column], cols).length > 0)
          .map((x) => ({ ...x, value: x.value.trim() }));
        const needsValue = (x: { comparison: Comparison; value: string }) =>
          x.comparison !== "missing" && x.comparison !== "not_missing";
        if (cs.length === 0 || cs.some((x) => needsValue(x) && x.value === "")) return null;
        return { op: "subset", conditions: cs, combine, keep };
      }
      case "stack":
        return picked.length > 0 && nm
          ? { op: "stack", columns: picked, name: nm, subscripts: name2.trim() || null }
          : null;
      case "unstack":
        return a && b && a !== b ? { op: "unstack", data: a, by: b } : null;
      case "recode": {
        const rs: RecodeRule[] = [];
        for (const r of rules) {
          if (r.low.trim() === "" && r.high.trim() === "") continue;
          if (r.high.trim() === "") rs.push({ from: { type: "value", value: r.low.trim() }, to: r.to });
          else {
            const lo = num(r.low);
            const hi = num(r.high);
            if (lo === null || hi === null || hi < lo) return null;
            rs.push({ from: { type: "range", low: lo, high: hi }, to: r.to });
          }
        }
        return a && nm && rs.length > 0 ? { op: "recode", column: a, rules: rs, unmatched, name: nm } : null;
      }
      case "to_numeric":
        return a ? { op: "to_numeric", column: a } : null;
      case "concatenate":
        return picked.length > 0 && nm ? { op: "concatenate", columns: picked, separator: sep, name: nm } : null;
      case "sequence": {
        const f = num(from);
        const tt = num(to);
        const s = num(step);
        const e = count(each);
        const k = count(times);
        if (f === null || tt === null || s === null || s === 0 || e === null || k === null || !nm) return null;
        return { op: "sequence", name: nm, from: f, to: tt, step: Math.abs(s), each: e, times: k };
      }
      case "text_pattern": {
        const vs = values
          .split("\n")
          .map((v) => v.trim())
          .filter((v) => v !== "");
        const e = count(each);
        const k = count(times);
        return vs.length > 0 && e !== null && k !== null && nm
          ? { op: "text_pattern", name: nm, values: vs, each: e, times: k }
          : null;
      }
      case "row_statistic":
        return picked.length > 0 && nm ? { op: "row_statistic", columns: picked, statistic: stat, name: nm } : null;
      case "standardize":
        return a && nm ? { op: "standardize", column: a, method, name: nm } : null;
      case "indicators":
        return a ? { op: "indicators", column: a } : null;
      case "formula":
        return values.trim() && nm ? { op: "formula", expression: values.trim(), name: nm } : null;
    }
  };
  const op = build();

  /** Yeni sütun adı boşsa seçilen sütundan önerilir. */
  const suggest = (id: string, suffixKey: MessageKey) => {
    if (name.trim() === "" && id) setName(`${nameOf(id)}_${t(suffixKey)}`);
  };

  const body = () => {
    switch (kind) {
      case "sort":
        return (
          <>
            {(
              [
                [a, setColA, descA, setDescA],
                [b, setColB, descB, setDescB],
                [c, setColC, descC, setDescC],
              ] as const
            ).map(([v, setV, d, setD], i) => (
              <div className="field-row" key={i}>
                <ColumnSelect label={t("data.sortKey", { n: i + 1 })} columns={cols} value={v} onChange={setV} />
                <label className="check">
                  <input type="checkbox" checked={d} onChange={(e) => setD(e.target.checked)} />
                  {t("data.descending")}
                </label>
              </div>
            ))}
            <p className="muted hint">{t("data.sortHint")}</p>
          </>
        );
      case "rank":
      case "standardize":
        return (
          <>
            <div className="field-row">
              <ColumnSelect
                label={t("dialog.column")}
                columns={numeric}
                value={a}
                onChange={(id) => {
                  setColA(id);
                  suggest(id, kind === "rank" ? "data.suffixRank" : "data.suffixStd");
                }}
              />
              <TextField label={t("data.newName")} value={name} onChange={setName} />
            </div>
            {kind === "standardize" && (
              <label className="field">
                <span>{t("data.method")}</span>
                <select value={method} onChange={(e) => setMethod(e.target.value as Standardization)}>
                  {STANDARDIZATIONS.map((m) => (
                    <option key={m} value={m}>
                      {t(`data.std.${m}` as MessageKey)}
                    </option>
                  ))}
                </select>
              </label>
            )}
            <p className="muted hint">{t(kind === "rank" ? "data.rankHint" : "data.stdHint")}</p>
          </>
        );
      case "delete_rows":
        return (
          <>
            <TextField label={t("data.rowList")} value={rows} onChange={setRows} />
            <p className="muted hint">{t("data.rowListHint")}</p>
          </>
        );
      case "delete_columns":
      case "stack":
      case "concatenate":
      case "row_statistic":
        return (
          <>
            <VariablePicker
              columns={kind === "row_statistic" ? numeric : cols}
              selected={picked}
              onChange={setMany}
              label={t("data.columns")}
            />
            {kind !== "delete_columns" && (
              <div className="field-row">
                <TextField label={t("data.newName")} value={name} onChange={setName} />
                {kind === "stack" && <TextField label={t("data.subscripts")} value={name2} onChange={setName2} />}
                {kind === "concatenate" && <TextField label={t("data.separator")} value={sep} onChange={setSep} />}
                {kind === "row_statistic" && (
                  <label className="field">
                    <span>{t("data.statistic")}</span>
                    <select value={stat} onChange={(e) => setStat(e.target.value as RowStatisticKind)}>
                      {ROW_STATS.map((s) => (
                        <option key={s} value={s}>
                          {t(`data.stat.${s}` as MessageKey)}
                        </option>
                      ))}
                    </select>
                  </label>
                )}
              </div>
            )}
            <p className="muted hint">{t(`data.hint.${kind}` as MessageKey)}</p>
          </>
        );
      case "subset":
        return (
          <>
            {conds.map((x, i) => (
              <div className="field-row" key={i}>
                <ColumnSelect
                  label={t("dialog.column")}
                  columns={cols}
                  value={existing([x.column], cols)[0] ?? ""}
                  onChange={(id) => setConds(conds.map((y, j) => (j === i ? { ...y, column: id } : y)))}
                />
                <label className="field">
                  <span>{t("data.comparison")}</span>
                  <select
                    value={x.comparison}
                    onChange={(e) =>
                      setConds(conds.map((y, j) => (j === i ? { ...y, comparison: e.target.value as Comparison } : y)))
                    }
                  >
                    {COMPARISONS.map((k) => (
                      <option key={k} value={k}>
                        {t(`data.cmp.${k}` as MessageKey)}
                      </option>
                    ))}
                  </select>
                </label>
                <TextField
                  label={t("data.value")}
                  value={x.value}
                  onChange={(v) => setConds(conds.map((y, j) => (j === i ? { ...y, value: v } : y)))}
                />
                {conds.length > 1 && (
                  <button aria-label={t("data.removeRow")} onClick={() => setConds(conds.filter((_, j) => j !== i))}>
                    ×
                  </button>
                )}
              </div>
            ))}
            {conds.length < 5 && (
              <button onClick={() => setConds([...conds, { column: "", comparison: "eq", value: "" }])}>
                {t("data.addCondition")}
              </button>
            )}
            <div className="field-row">
              <label className="field">
                <span>{t("data.combine")}</span>
                <select value={combine} onChange={(e) => setCombine(e.target.value as "all" | "any")}>
                  <option value="all">{t("data.combineAll")}</option>
                  <option value="any">{t("data.combineAny")}</option>
                </select>
              </label>
              <label className="field">
                <span>{t("data.action")}</span>
                <select value={keep ? "keep" : "drop"} onChange={(e) => setKeep(e.target.value === "keep")}>
                  <option value="keep">{t("data.keepRows")}</option>
                  <option value="drop">{t("data.dropRows")}</option>
                </select>
              </label>
            </div>
            <p className="muted hint">{t("data.subsetHint")}</p>
          </>
        );
      case "unstack":
        return (
          <>
            <div className="field-row">
              <ColumnSelect label={t("data.dataColumn")} columns={cols} value={a} onChange={setColA} />
              <ColumnSelect label={t("data.byColumn")} columns={cols} value={b} onChange={setColB} />
            </div>
            <p className="muted hint">{t("data.unstackHint")}</p>
          </>
        );
      case "recode":
        return (
          <>
            <div className="field-row">
              <ColumnSelect
                label={t("dialog.column")}
                columns={cols}
                value={a}
                onChange={(id) => {
                  setColA(id);
                  suggest(id, "data.suffixRecode");
                }}
              />
              <TextField label={t("data.newName")} value={name} onChange={setName} />
            </div>
            <table className="rules">
              <thead>
                <tr>
                  <th>{t("data.ruleFrom")}</th>
                  <th>{t("data.ruleTo")}</th>
                  <th>{t("data.ruleNew")}</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {rules.map((r, i) => (
                  <tr key={i}>
                    {(["low", "high", "to"] as const).map((f) => (
                      <td key={f}>
                        <input
                          value={r[f]}
                          aria-label={`${t(f === "low" ? "data.ruleFrom" : f === "high" ? "data.ruleTo" : "data.ruleNew")} ${i + 1}`}
                          onChange={(e) => setRules(rules.map((y, j) => (j === i ? { ...y, [f]: e.target.value } : y)))}
                        />
                      </td>
                    ))}
                    <td>
                      {rules.length > 1 && (
                        <button aria-label={t("data.removeRow")} onClick={() => setRules(rules.filter((_, j) => j !== i))}>
                          ×
                        </button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            <button onClick={() => setRules([...rules, { low: "", high: "", to: "" }])}>{t("data.addRule")}</button>
            <label className="field">
              <span>{t("data.unmatched")}</span>
              <select value={unmatched} onChange={(e) => setUnmatched(e.target.value as "keep" | "missing")}>
                <option value="keep">{t("data.unmatchedKeep")}</option>
                <option value="missing">{t("data.unmatchedMissing")}</option>
              </select>
            </label>
            <p className="muted hint">{t("data.recodeHint")}</p>
          </>
        );
      case "to_numeric":
        return (
          <>
            <ColumnSelect label={t("dialog.column")} columns={text} value={a} onChange={setColA} />
            <p className="muted hint">{t("data.toNumericHint")}</p>
          </>
        );
      case "indicators":
        return (
          <>
            <ColumnSelect label={t("dialog.column")} columns={cols} value={a} onChange={setColA} />
            <p className="muted hint">{t("data.indicatorsHint")}</p>
          </>
        );
      case "formula": {
        // Sütun adı sade bir kelime değilse köşeli parantezle eklenir.
        const ref = (n: string) => (/^[\p{L}_][\p{L}\p{N}_]*$/u.test(n) ? n : `[${n}]`);
        return (
          <>
            <TextField label={t("data.newName")} value={name} onChange={setName} />
            <label className="field">
              <span>{t("data.expression")}</span>
              <textarea rows={3} value={values} onChange={(e) => setValues(e.target.value)} spellCheck={false} />
            </label>
            <div className="chips" aria-label={t("data.insertColumn")}>
              {cols.map((col) => (
                <button key={col.id} onClick={() => setValues(`${values}${values && !values.endsWith(" ") ? " " : ""}${ref(col.name)}`)}>
                  {col.name}
                </button>
              ))}
            </div>
            <p className="muted hint">{t("data.formulaHint")}</p>
          </>
        );
      }
      case "sequence":
      case "text_pattern":
        return (
          <>
            <TextField label={t("data.newName")} value={name} onChange={setName} />
            {kind === "sequence" ? (
              <div className="field-row">
                <TextField label={t("data.from")} value={from} onChange={setFrom} />
                <TextField label={t("data.to")} value={to} onChange={setTo} />
                <TextField label={t("data.step")} value={step} onChange={setStep} />
              </div>
            ) : (
              <label className="field">
                <span>{t("data.patternValues")}</span>
                <textarea rows={5} value={values} onChange={(e) => setValues(e.target.value)} />
              </label>
            )}
            <div className="field-row">
              <TextField label={t("data.each")} value={each} onChange={setEach} />
              <TextField label={t("data.times")} value={times} onChange={setTimes} />
            </div>
            <p className="muted hint">{t(kind === "sequence" ? "data.sequenceHint" : "data.patternHint")}</p>
          </>
        );
    }
  };

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t(`data.title.${kind}` as MessageKey)}</h2>
        {body()}
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={op === null}
            onClick={() => {
              if (op) onApply(op);
            }}
          >
            {t("data.apply")}
          </button>
        </div>
      </div>
    </div>
  );
}
