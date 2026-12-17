import { useState } from "react";
import type { AnalysisSpec, RsmDesignSpec, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, parseCell } from "../lib/numbers";
import { existing, useRemembered } from "../lib/remember";
import { VariablePicker } from "./VariablePicker";

const LETTERS = "ABCDE";
const DEFAULT_NAMES = ["Sıcaklık", "Süre", "Basınç", "Hız", "Konsantrasyon"];

type Kind = "ccd_rotatable" | "ccd_face" | "box_behnken";

/** Motordaki `rsm::default_center_points` ile aynı olmalı. */
export function defaultCenters(kind: Kind, k: number): number {
  if (kind === "box_behnken") return k <= 4 ? 3 : 6;
  return k === 2 ? 5 : k === 3 ? 6 : k === 4 ? 7 : 10;
}

/** Merkez noktaları dışındaki çalışma sayısı. */
export function designRuns(kind: Kind, k: number): number {
  if (kind === "box_behnken") return 2 * k * (k - 1);
  return (1 << k) + 2 * k;
}

interface FactorRow {
  name: string;
  low: string;
  high: string;
}

/** Merkezi bileşik ya da Box–Behnken tasarımı oluşturma. */
export function RsmDesignDialog({ onCreate, onClose }: { onCreate: (spec: RsmDesignSpec) => void; onClose: () => void }) {
  const { t, lang, locale } = useI18n();
  const [count, setCount] = useRemembered("rsmDesign", "count", 2);
  const [kind, setKind] = useRemembered<Kind>("rsmDesign", "kind", "ccd_rotatable");
  const [rows, setRows] = useRemembered<FactorRow[]>(
    "rsmDesign",
    "rows",
    DEFAULT_NAMES.map((n, i) => ({ name: lang === "tr" ? n : `Factor ${LETTERS[i]}`, low: "-1", high: "1" })),
  );
  const [centers, setCenters] = useState("");
  const [randomize, setRandomize] = useRemembered("rsmDesign", "randomize", true);

  const bbBad = kind === "box_behnken" && count < 3;
  const ctr = centers.trim() === "" ? null : parseCell(centers);
  const ctrOk = ctr === null || (typeof ctr === "number" && Number.isInteger(ctr) && ctr >= 0 && ctr <= 100);
  const active = rows.slice(0, count);
  const parsed = active.map((r) => ({ name: r.name.trim(), low: parseCell(r.low), high: parseCell(r.high) }));
  const factorsOk = parsed.every(
    (f) => f.name !== "" && typeof f.low === "number" && typeof f.high === "number" && f.low < f.high,
  );
  const namesUnique = new Set(parsed.map((f) => f.name)).size === parsed.length;
  const nCenters = ctr === null ? defaultCenters(kind, count) : (ctr as number);
  const runs = designRuns(kind, count) + nCenters;
  const canRun = !bbBad && ctrOk && factorsOk && namesUnique;
  const alpha = formatNumber(Math.pow(1 << count, 0.25), locale, 4);

  const edit = (i: number, patch: Partial<FactorRow>) => setRows(rows.map((r, j) => (j === i ? { ...r, ...patch } : r)));

  const create = () =>
    onCreate({
      factors: parsed.map((f) => ({ name: f.name, low: f.low as number, high: f.high as number })),
      design:
        kind === "box_behnken"
          ? { type: "box_behnken" }
          : { type: "central_composite", alpha: kind === "ccd_face" ? "face_centered" : "rotatable" },
      ...(ctr === null ? {} : { center_points: ctr as number }),
      randomize,
      seed: Math.floor(Math.random() * 2 ** 32),
    });

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("rsm.createTitle")}</h2>
        <div className="field-row">
          <label className="field">
            <span>{t("doe.factorCount")}</span>
            <select value={count} onChange={(e) => setCount(Number(e.target.value))}>
              {[2, 3, 4, 5].map((k) => (
                <option key={k} value={k}>
                  {k}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>{t("doe.designType")}</span>
            <select value={kind} onChange={(e) => setKind(e.target.value as Kind)}>
              <option value="ccd_rotatable">{t("rsm.ccdRotatable", { alpha })}</option>
              <option value="ccd_face">{t("rsm.ccdFace")}</option>
              <option value="box_behnken">{t("rsm.boxBehnken")}</option>
            </select>
          </label>
          <label className="field">
            <span>{t("doe.centerPoints")}</span>
            <input
              className="small"
              value={centers}
              placeholder={t("rsm.centerDefault", { n: defaultCenters(kind, count) })}
              onChange={(e) => setCenters(e.target.value)}
            />
          </label>
        </div>
        <table className="factor-table">
          <thead>
            <tr>
              <th />
              <th>{t("doe.factorName")}</th>
              <th>{t("doe.low")} (−1)</th>
              <th>{t("doe.high")} (+1)</th>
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
        <p className="muted hint">{t("rsm.factorsHint")}</p>
        <label className="check">
          <input type="checkbox" checked={randomize} onChange={(e) => setRandomize(e.target.checked)} />
          {t("doe.randomize")}
        </label>
        <p className="muted hint reserve">
          {bbBad
            ? t("rsm.bbNeeds3")
            : !factorsOk
              ? t("doe.badLevels")
              : !namesUnique
                ? t("doe.duplicateNames")
                : ctrOk
                  ? t("doe.totalRuns", { n: runs })
                  : " "}
        </p>
        <p className="muted">{t("rsm.replaceNote")}</p>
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

/** Yanıt yüzeyi analizi: yanıt ve 2–5 sürekli faktör. */
export function RsmAnalyzeDialog({
  worksheet,
  onRun,
  onClose,
}: {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [responseMem, setResponse] = useRemembered<string[]>("rsmAnalyze", "response", []);
  const [factorsMem, setFactors] = useRemembered<string[]>("rsmAnalyze", "factors", []);
  const response = existing(responseMem, numeric);
  const factorCols = numeric.filter((c) => c.id !== response[0]);
  const factors = existing(factorsMem, factorCols);
  const canRun = response.length === 1 && factors.length >= 2 && factors.length <= 5;

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("rsm.analyzeTitle")}</h2>
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <>
            <VariablePicker columns={numeric} selected={response} onChange={setResponse} label={t("doe.response")} single />
            <VariablePicker columns={factorCols} selected={factors} onChange={setFactors} label={t("rsm.factors")} max={5} />
            <p className="muted">{t("rsm.analyzeNote")}</p>
          </>
        )}
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={!canRun}
            onClick={() => onRun({ kind: "response_surface", worksheet: worksheet.id, response: response[0], factors })}
          >
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}
