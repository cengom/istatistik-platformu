import { useState } from "react";
import type { AnalysisSpec, FactorialDesignSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";
import { VariablePicker } from "./VariablePicker";

const LETTERS = "ABCDEFG";
const DEFAULT_NAMES = ["Sıcaklık", "Süre", "Basınç", "Hız", "Konsantrasyon", "Nem", "Kuvvet"];

interface FactorRow {
  name: string;
  low: string;
  high: string;
}

interface DesignProps {
  onCreate: (spec: FactorialDesignSpec) => void;
  onClose: () => void;
}

/** İki düzeyli tam faktöriyel tasarım oluşturma. */
export function DesignDialog({ onCreate, onClose }: DesignProps) {
  const { t, lang } = useI18n();
  const [count, setCount] = useState(3);
  const [rows, setRows] = useState<FactorRow[]>(() =>
    DEFAULT_NAMES.map((n, i) => ({ name: lang === "tr" ? n : `Factor ${LETTERS[i]}`, low: "-1", high: "1" })),
  );
  const [replicates, setReplicates] = useState("1");
  const [centers, setCenters] = useState("0");
  const [randomize, setRandomize] = useState(true);

  const reps = parseCell(replicates);
  const ctr = parseCell(centers);
  const repsOk = typeof reps === "number" && Number.isInteger(reps) && reps >= 1 && reps <= 20;
  const ctrOk = typeof ctr === "number" && Number.isInteger(ctr) && ctr >= 0 && ctr <= 100;
  const active = rows.slice(0, count);
  const parsed = active.map((r) => ({ name: r.name.trim(), low: parseCell(r.low), high: parseCell(r.high) }));
  const factorsOk = parsed.every(
    (f) => f.name !== "" && typeof f.low === "number" && typeof f.high === "number" && f.low < f.high,
  );
  const namesUnique = new Set(parsed.map((f) => f.name)).size === parsed.length;
  const runs = repsOk && ctrOk ? (1 << count) * (reps as number) + (ctr as number) : null;
  const canRun = repsOk && ctrOk && factorsOk && namesUnique;

  const edit = (i: number, patch: Partial<FactorRow>) =>
    setRows((rs) => rs.map((r, j) => (j === i ? { ...r, ...patch } : r)));

  const create = () =>
    onCreate({
      factors: parsed.map((f) => ({ name: f.name, low: f.low as number, high: f.high as number })),
      replicates: reps as number,
      center_points: ctr as number,
      randomize,
      // Her oluşturmada farklı ama kaydedilebilir bir sıra.
      seed: Math.floor(Math.random() * 2 ** 32),
    });

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("doe.createTitle")}</h2>
        <div className="field-row">
          <label className="field">
            <span>{t("doe.factorCount")}</span>
            <select value={count} onChange={(e) => setCount(Number(e.target.value))}>
              {[2, 3, 4, 5, 6, 7].map((k) => (
                <option key={k} value={k}>
                  {k} ({t("doe.cornerRuns", { n: 1 << k })})
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>{t("doe.replicates")}</span>
            <input className="small" value={replicates} onChange={(e) => setReplicates(e.target.value)} />
          </label>
          <label className="field">
            <span>{t("doe.centerPoints")}</span>
            <input className="small" value={centers} onChange={(e) => setCenters(e.target.value)} />
          </label>
        </div>
        <table className="factor-table">
          <thead>
            <tr>
              <th />
              <th>{t("doe.factorName")}</th>
              <th>{t("doe.low")}</th>
              <th>{t("doe.high")}</th>
            </tr>
          </thead>
          <tbody>
            {active.map((r, i) => (
              <tr key={i}>
                <th>{LETTERS[i]}</th>
                <td>
                  <input value={r.name} onChange={(e) => edit(i, { name: e.target.value })} />
                </td>
                <td>
                  <input className="small" value={r.low} onChange={(e) => edit(i, { low: e.target.value })} />
                </td>
                <td>
                  <input className="small" value={r.high} onChange={(e) => edit(i, { high: e.target.value })} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        <label className="check">
          <input type="checkbox" checked={randomize} onChange={(e) => setRandomize(e.target.checked)} />
          {t("doe.randomize")}
        </label>
        <p className="muted hint reserve">
          {!factorsOk
            ? t("doe.badLevels")
            : !namesUnique
              ? t("doe.duplicateNames")
              : runs !== null
                ? t("doe.totalRuns", { n: runs })
                : " "}
        </p>
        <p className="muted">{t("doe.replaceNote")}</p>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button className="primary" disabled={!canRun} onClick={create}>
            {t("doe.create")}
          </button>
        </div>
      </div>
    </div>
  );
}

interface AnalyzeProps {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Faktöriyel deney analizi: yanıt, faktörler ve modeldeki etkileşim derecesi. */
export function FactorialDialog({ worksheet, onRun, onClose }: AnalyzeProps) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [response, setResponse] = useState<string[]>([]);
  const factorCols = worksheet.columns.filter((c) => c.id !== response[0] && c.data.type !== "date");
  const [factors, setFactors] = useState<string[]>([]);
  const [order, setOrder] = useState<number | "all">("all");
  const k = factors.length;
  const canRun = response.length === 1 && k >= 1 && k <= 7 && !factors.includes(response[0]);

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("doe.analyzeTitle")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            <VariablePicker columns={numeric} selected={response} onChange={setResponse} label={t("doe.response")} single />
            <VariablePicker
              columns={factorCols}
              selected={factors}
              onChange={setFactors}
              label={t("doe.factors")}
              max={7}
            />
            <label className="field">
              <span>{t("doe.maxOrder")}</span>
              <select
                value={order}
                onChange={(e) => setOrder(e.target.value === "all" ? "all" : Number(e.target.value))}
              >
                <option value="all">{t("doe.allInteractions")}</option>
                {Array.from({ length: Math.max(0, k - 1) }, (_, i) => i + 1).map((o) => (
                  <option key={o} value={o}>
                    {o === 1 ? t("doe.mainOnly") : t("doe.upToOrder", { n: o })}
                  </option>
                ))}
              </select>
            </label>
            <p className="muted">{t("doe.analyzeNote")}</p>
          </>
        )}
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={!canRun}
            onClick={() =>
              onRun({
                kind: "factorial",
                worksheet: worksheet.id,
                response: response[0],
                factors,
                ...(order === "all" || order >= k ? {} : { max_order: order }),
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
