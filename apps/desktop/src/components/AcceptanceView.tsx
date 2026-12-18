import { useRef } from "react";
import type { AcceptanceResult, AnalysisSpec } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, parseCell } from "../lib/numbers";
import { useRemembered } from "../lib/remember";
import type { CopyFactory } from "./ControlChartView";

const FONT = "-apple-system, Segoe UI, sans-serif";
const COLORS = ["#2f5d8a", "#b45309", "#3f7d4e", "#8a3f7d", "#6b7280"];

/** Kabul örneklemesi sonucu: plan tablosu ve işletim karakteristiği (OC) eğrisi. */
export function AcceptanceView({ result: r, copyButton }: { result: AcceptanceResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const aoqRef = useRef<SVGSVGElement>(null);
  const f = (v: number | null | undefined, d = 4) => formatNumber(v, locale, d);
  const W = 640;
  const H = 300;
  const P = { l: 52, r: 16, t: 14, b: 44 };
  const iw = W - P.l - P.r;
  const ih = H - P.t - P.b;
  const pmax = Math.max(...r.plans.map((p) => p.curve[p.curve.length - 1].p));
  const x = (p: number) => P.l + (p / pmax) * iw;
  const y = (v: number, top = 1) => P.t + ih - (v / top) * ih;
  const ticks = [0, 0.25, 0.5, 0.75, 1].map((k) => k * pmax);
  const aoqTop = Math.max(...r.plans.flatMap((p) => p.curve.map((c) => c.aoq ?? 0))) * 1.1 || 1;

  const axes = (top: number, label: string) => (
    <>
      <line x1={P.l} x2={P.l} y1={P.t} y2={P.t + ih} stroke="#c9c4ba" />
      <line x1={P.l} x2={P.l + iw} y1={P.t + ih} y2={P.t + ih} stroke="#c9c4ba" />
      {ticks.map((p) => (
        <text key={`x${p}`} x={x(p)} y={P.t + ih + 14} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
          {f(p, 3)}
        </text>
      ))}
      {[0, 0.5, 1].map((k) => (
        <text key={`y${k}`} x={P.l - 6} y={y(k * top, top) + 4} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="end">
          {f(k * top, 3)}
        </text>
      ))}
      <text x={P.l + iw / 2} y={H - 8} fontSize={11} fill="#374151" fontFamily={FONT} textAnchor="middle">
        {t("acc.defectRate")}
      </text>
      <text x={12} y={P.t + ih / 2} fontSize={11} fill="#374151" fontFamily={FONT} textAnchor="middle" transform={`rotate(-90 12 ${P.t + ih / 2})`}>
        {label}
      </text>
    </>
  );

  return (
    <>
      <table className="result">
        <thead>
          <tr>
            <th>{t("acc.plan")}</th>
            <th>n</th>
            <th>c</th>
            {r.aql !== null && <th>{t("acc.paAql", { p: f(r.aql) })}</th>}
            {r.ltpd !== null && <th>{t("acc.paLtpd", { p: f(r.ltpd) })}</th>}
            {r.lot_size !== null && <th>AOQL</th>}
          </tr>
        </thead>
        <tbody>
          {r.plans.map((p, i) => (
            <tr key={i}>
              <th style={{ color: COLORS[i % COLORS.length] }}>{i + 1}</th>
              <td>{p.plan.n}</td>
              <td>{p.plan.c}</td>
              {r.aql !== null && <td>{f(p.pa_aql)}</td>}
              {r.ltpd !== null && <td>{f(p.pa_ltpd)}</td>}
              {r.lot_size !== null && <td>{t("acc.aoqlAt", { v: f(p.aoql), p: f(p.aoql_at) })}</td>}
            </tr>
          ))}
        </tbody>
      </table>
      {r.alpha !== null && r.beta !== null && r.plans[0] && (
        <p className="muted hint">
          {t("acc.createNote", {
            n: r.plans[0].plan.n,
            c: r.plans[0].plan.c,
            alpha: f(1 - (r.plans[0].pa_aql ?? 1)),
            beta: f(r.plans[0].pa_ltpd),
            alphaMax: f(r.alpha),
            betaMax: f(r.beta),
          })}
        </p>
      )}
      <figure className="chart">
        <figcaption>
          {t("acc.ocTitle")}
          {copyButton && copyButton(() => ref.current!)}
        </figcaption>
        <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("acc.ocTitle")}>
          <rect width={W} height={H} fill="#ffffff" />
          {axes(1, t("acc.paAxis"))}
          {[r.aql, r.ltpd].map((p, k) =>
            p === null || p > pmax ? null : (
              <line key={k} x1={x(p)} x2={x(p)} y1={P.t} y2={P.t + ih} stroke="#e5d3bf" strokeDasharray="3 3" />
            ),
          )}
          {r.plans.map((p, i) => (
            <path
              key={i}
              d={p.curve.map((c, j) => `${j ? "L" : "M"}${x(c.p)},${y(c.pa)}`).join(" ")}
              stroke={COLORS[i % COLORS.length]}
              strokeWidth={1.6}
              fill="none"
            />
          ))}
        </svg>
      </figure>
      {r.lot_size !== null && (
        <figure className="chart">
          <figcaption>
            {t("acc.aoqTitle", { lot: r.lot_size })}
            {copyButton && copyButton(() => aoqRef.current!)}
          </figcaption>
          <svg ref={aoqRef} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("acc.aoqTitle", { lot: r.lot_size })}>
            <rect width={W} height={H} fill="#ffffff" />
            {axes(aoqTop, "AOQ")}
            {r.plans.map((p, i) => (
              <path
                key={i}
                d={p.curve.map((c, j) => `${j ? "L" : "M"}${x(c.p)},${y(c.aoq ?? 0, aoqTop)}`).join(" ")}
                stroke={COLORS[i % COLORS.length]}
                strokeWidth={1.6}
                fill="none"
              />
            ))}
          </svg>
        </figure>
      )}
      <p className="muted hint">{t("acc.binomialNote")}</p>
    </>
  );
}

/** Yüzde alanı ("1,5" ya da "%1,5") → oran. */
function rate(s: string): number | null {
  const v = parseCell(s.replace("%", ""));
  if (typeof v !== "number") return null;
  const p = v / 100;
  return p > 0 && p < 1 ? p : null;
}

interface DialogProps {
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

export function AcceptanceDialog({ onRun, onClose }: DialogProps) {
  const { t } = useI18n();
  const [mode, setMode] = useRemembered<"create" | "compare">("acceptance", "mode", "create");
  const [aql, setAql] = useRemembered("acceptance", "aql", "1");
  const [ltpd, setLtpd] = useRemembered("acceptance", "ltpd", "5");
  const [alpha, setAlpha] = useRemembered("acceptance", "alpha", "0,05");
  const [beta, setBeta] = useRemembered("acceptance", "beta", "0,10");
  const [lot, setLot] = useRemembered("acceptance", "lot", "");
  const [plans, setPlans] = useRemembered("acceptance", "plans", "89 2\n125 3");

  const lotNum = lot.trim() === "" ? null : parseCell(lot);
  const lotOk = lotNum === null || (typeof lotNum === "number" && Number.isInteger(lotNum) && lotNum > 0);
  const lotSize = typeof lotNum === "number" ? lotNum : null;
  const risk = (s: string) => {
    const v = parseCell(s);
    return typeof v === "number" && v > 0 && v < 1 ? v : null;
  };
  const parsedPlans = plans
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l !== "")
    .map((l) => l.split(/[\s;/]+/).map(Number))
    .map(([n, c]) => (Number.isInteger(n) && Number.isInteger(c) && n > 0 && c >= 0 && c < n ? { n, c } : null));

  let spec: AnalysisSpec | null = null;
  if (mode === "create") {
    const [a, l, al, be] = [rate(aql), rate(ltpd), risk(alpha), risk(beta)];
    if (a !== null && l !== null && al !== null && be !== null && a < l && lotOk)
      spec = { kind: "acceptance_sampling", plan: { mode: "create", aql: a, ltpd: l, alpha: al, beta: be, lot_size: lotSize } };
  } else if (parsedPlans.length > 0 && parsedPlans.every((p) => p !== null) && lotOk) {
    spec = {
      kind: "acceptance_sampling",
      plan: {
        mode: "compare",
        plans: parsedPlans as { n: number; c: number }[],
        aql: aql.trim() ? rate(aql) : null,
        ltpd: ltpd.trim() ? rate(ltpd) : null,
        lot_size: lotSize,
      },
    };
  }

  const field = (label: string, value: string, set: (v: string) => void) => (
    <label className="field">
      <span>{label}</span>
      <input value={value} onChange={(e) => set(e.target.value)} />
    </label>
  );

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("acc.title")}</h2>
        <label className="field">
          <span>{t("acc.mode")}</span>
          <select value={mode} onChange={(e) => setMode(e.target.value as "create" | "compare")}>
            <option value="create">{t("acc.modeCreate")}</option>
            <option value="compare">{t("acc.modeCompare")}</option>
          </select>
        </label>
        <div className="field-row">
          {field(t("acc.aql"), aql, setAql)}
          {field(t("acc.ltpd"), ltpd, setLtpd)}
        </div>
        {mode === "create" ? (
          <div className="field-row">
            {field(t("acc.alpha"), alpha, setAlpha)}
            {field(t("acc.beta"), beta, setBeta)}
          </div>
        ) : (
          <label className="field">
            <span>{t("acc.plans")}</span>
            <textarea rows={4} value={plans} onChange={(e) => setPlans(e.target.value)} />
          </label>
        )}
        {field(t("acc.lot"), lot, setLot)}
        <p className="muted hint">{t(mode === "create" ? "acc.hintCreate" : "acc.hintCompare")}</p>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button className="primary" disabled={spec === null} onClick={() => spec && onRun(spec)}>
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}
