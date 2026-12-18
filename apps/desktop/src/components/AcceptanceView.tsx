import { useRef } from "react";
import type { AcceptanceResult, AnalysisSpec, VarAcceptanceResult, VarJudgement, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, parseCell } from "../lib/numbers";
import { linePath, maxOf } from "../lib/plot";
import { existing, useRemembered } from "../lib/remember";
import type { CopyFactory } from "./ControlChartView";
import { VariablePicker } from "./VariablePicker";

const FONT = "-apple-system, Segoe UI, sans-serif";
const COLORS = ["#2f5d8a", "#b45309", "#3f7d4e", "#8a3f7d", "#6b7280"];

type Props =
  | { variables?: false; result: AcceptanceResult; copyButton?: CopyFactory }
  | { variables: true; result: VarAcceptanceResult; copyButton?: CopyFactory };

/**
 * Kabul örneklemesi sonucu (nitelikler ya da değişkenler): plan tablosu,
 * işletim karakteristiği (OC) ve AOQ eğrileri.
 */
export function AcceptanceView(props: Props) {
  const { result: r, copyButton } = props;
  const variables = props.variables === true;
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const aoqRef = useRef<SVGSVGElement>(null);
  const f = (v: number | null | undefined, d = 4) => formatNumber(v, locale, d);
  const W = 640;
  const H = 300;
  const P = { l: 64, r: 16, t: 14, b: 44 };
  const iw = W - P.l - P.r;
  const ih = H - P.t - P.b;
  const plans: { n: number; second: number; pa_aql: number | null; pa_ltpd: number | null; aoql: number | null; aoql_at: number | null; curve: AcceptanceResult["plans"][number]["curve"] }[] =
    props.variables === true
      ? props.result.plans.map((p) => ({ ...p, n: p.plan.n, second: p.plan.k }))
      : props.result.plans.map((p) => ({ ...p, n: p.plan.n, second: p.plan.c }));
  const pmax = maxOf(plans.map((p) => p.curve[p.curve.length - 1].p));
  const x = (p: number) => P.l + (p / pmax) * iw;
  const y = (v: number, top = 1) => P.t + ih - (v / top) * ih;
  const ticks = [0, 0.25, 0.5, 0.75, 1].map((k) => k * pmax);
  const aoqTop = maxOf(plans.flatMap((p) => p.curve.map((c) => c.aoq ?? 0))) * 1.1 || 1;
  const curvePath = (p: (typeof plans)[number], v: (c: (typeof plans)[number]["curve"][number]) => number) =>
    linePath(
      p.curve.map((c) => x(c.p)),
      p.curve.map((c) => v(c)),
      iw,
    );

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
            <th>{variables ? "k" : "c"}</th>
            {r.aql !== null && <th>{t("acc.paAql", { p: f(r.aql) })}</th>}
            {r.ltpd !== null && <th>{t("acc.paLtpd", { p: f(r.ltpd) })}</th>}
            {r.lot_size !== null && <th>AOQL</th>}
          </tr>
        </thead>
        <tbody>
          {plans.map((p, i) => (
            <tr key={i}>
              <th style={{ color: COLORS[i % COLORS.length] }}>{i + 1}</th>
              <td>{p.n}</td>
              <td>{variables ? f(p.second) : p.second}</td>
              {r.aql !== null && <td>{f(p.pa_aql)}</td>}
              {r.ltpd !== null && <td>{f(p.pa_ltpd)}</td>}
              {r.lot_size !== null && <td>{t("acc.aoqlAt", { v: f(p.aoql), p: f(p.aoql_at) })}</td>}
            </tr>
          ))}
        </tbody>
      </table>
      {r.alpha !== null && r.beta !== null && plans[0] && (
        <p className="muted hint">
          {t(variables ? "accv.createNote" : "acc.createNote", {
            n: plans[0].n,
            c: plans[0].second,
            k: f(plans[0].second),
            alpha: f(1 - (plans[0].pa_aql ?? 1)),
            beta: f(plans[0].pa_ltpd),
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
          {plans.map((p, i) => (
            <path
              key={i}
              d={curvePath(p, (c) => y(c.pa))}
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
            {plans.map((p, i) => (
              <path
                key={i}
                d={curvePath(p, (c) => y(c.aoq ?? 0, aoqTop))}
                stroke={COLORS[i % COLORS.length]}
                strokeWidth={1.6}
                fill="none"
              />
            ))}
          </svg>
        </figure>
      )}
      <p className="muted hint">
        {variables
          ? t(props.result.sigma_known ? "accv.noteKnown" : "accv.noteUnknown")
          : t("acc.binomialNote")}
      </p>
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

/** Değişkenlere göre kabul örneklemesinde ölçülen lotun kararı. */
export function VarJudgementView({ result: r }: { result: VarJudgement }) {
  const { t, locale } = useI18n();
  const f = (v: number | null | undefined, d = 4) => formatNumber(v, locale, d);
  return (
    <>
      <table className="result">
        <tbody>
          <tr>
            <th>N</th>
            <td>{r.n}</td>
          </tr>
          <tr>
            <th>{t("accv.mean")}</th>
            <td>{f(r.mean)}</td>
          </tr>
          <tr>
            <th>{t(r.sigma_known ? "accv.sigmaKnownValue" : "accv.sd")}</th>
            <td>{f(r.sigma)}</td>
          </tr>
          {r.lsl !== null && (
            <tr>
              <th>{t("accv.zlsl", { v: f(r.lsl) })}</th>
              <td>{f(r.z_lsl)}</td>
            </tr>
          )}
          {r.usl !== null && (
            <tr>
              <th>{t("accv.zusl", { v: f(r.usl) })}</th>
              <td>{f(r.z_usl)}</td>
            </tr>
          )}
          <tr>
            <th>k</th>
            <td>{f(r.k)}</td>
          </tr>
        </tbody>
      </table>
      <p>
        <strong>{t(r.accept ? "accv.accept" : "accv.reject")}</strong>
      </p>
      <p className="muted hint">{t("accv.judgeNote")}</p>
    </>
  );
}

type VarMode = "create" | "compare" | "judge";

export function VarAcceptanceDialog({ worksheet, onRun, onClose }: DialogProps & { worksheet: Worksheet }) {
  const { t } = useI18n();
  const [mode, setMode] = useRemembered<VarMode>("acceptanceVar", "mode", "create");
  const [aql, setAql] = useRemembered("acceptanceVar", "aql", "1");
  const [ltpd, setLtpd] = useRemembered("acceptanceVar", "ltpd", "5");
  const [alpha, setAlpha] = useRemembered("acceptanceVar", "alpha", "0,05");
  const [beta, setBeta] = useRemembered("acceptanceVar", "beta", "0,10");
  const [lot, setLot] = useRemembered("acceptanceVar", "lot", "");
  const [known, setKnown] = useRemembered("acceptanceVar", "sigmaKnown", false);
  const [plans, setPlans] = useRemembered("acceptanceVar", "plans", "54 1,943");
  const [column, setColumn] = useRemembered<string[]>("acceptanceVar", "column", []);
  const [k, setK] = useRemembered("acceptanceVar", "k", "");
  const [lsl, setLsl] = useRemembered("acceptanceVar", "lsl", "");
  const [usl, setUsl] = useRemembered("acceptanceVar", "usl", "");
  const [sigma, setSigma] = useRemembered("acceptanceVar", "sigma", "");
  const col = existing(column, worksheet.columns);

  const num = (s: string) => {
    const v = parseCell(s);
    return typeof v === "number" ? v : null;
  };
  const optional = (s: string) => (s.trim() === "" ? undefined : num(s));
  const lotNum = lot.trim() === "" ? null : num(lot);
  const lotOk = lot.trim() === "" || (lotNum !== null && Number.isInteger(lotNum) && lotNum > 0);
  const lotSize = lot.trim() === "" ? null : lotNum;
  const risk = (s: string) => {
    const v = num(s);
    return v !== null && v > 0 && v < 1 ? v : null;
  };
  const parsedPlans = plans
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l !== "")
    .map((l) => {
      const [n, kk] = l.split(/[\s;/]+/);
      const nv = Number(n);
      const kv = num(kk ?? "");
      return Number.isInteger(nv) && nv >= (known ? 1 : 2) && kv !== null ? { n: nv, k: kv } : null;
    });

  let spec: AnalysisSpec | null = null;
  if (mode === "create") {
    const [a, l, al, be] = [rate(aql), rate(ltpd), risk(alpha), risk(beta)];
    if (a !== null && l !== null && al !== null && be !== null && a < l && lotOk)
      spec = {
        kind: "acceptance_variables",
        plan: { mode: "create", aql: a, ltpd: l, alpha: al, beta: be, sigma_known: known, lot_size: lotSize },
      };
  } else if (mode === "compare") {
    if (parsedPlans.length > 0 && parsedPlans.every((p) => p !== null) && lotOk)
      spec = {
        kind: "acceptance_variables",
        plan: {
          mode: "compare",
          plans: parsedPlans as { n: number; k: number }[],
          sigma_known: known,
          aql: aql.trim() ? rate(aql) : null,
          ltpd: ltpd.trim() ? rate(ltpd) : null,
          lot_size: lotSize,
        },
      };
  } else {
    const [kv, lo, hi, sg] = [num(k), optional(lsl), optional(usl), optional(sigma)];
    const limitsOk = lo !== null && hi !== null && (lo !== undefined || hi !== undefined);
    const sigmaOk = sg === undefined || (sg !== null && sg > 0);
    if (col.length === 1 && kv !== null && limitsOk && sigmaOk)
      spec = {
        kind: "acceptance_variables_judge",
        worksheet: worksheet.id,
        column: col[0],
        k: kv,
        ...(lo !== undefined && lo !== null ? { lsl: lo } : {}),
        ...(hi !== undefined && hi !== null ? { usl: hi } : {}),
        ...(sg !== undefined && sg !== null ? { sigma: sg } : {}),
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
        <h2>{t("accv.title")}</h2>
        <label className="field">
          <span>{t("acc.mode")}</span>
          <select value={mode} onChange={(e) => setMode(e.target.value as VarMode)}>
            <option value="create">{t("acc.modeCreate")}</option>
            <option value="compare">{t("acc.modeCompare")}</option>
            <option value="judge">{t("accv.modeJudge")}</option>
          </select>
        </label>
        {mode === "judge" ? (
          <>
            <VariablePicker columns={worksheet.columns} selected={col} onChange={setColumn} label={t("accv.column")} single />
            <div className="field-row">
              {field(t("accv.lsl"), lsl, setLsl)}
              {field(t("accv.usl"), usl, setUsl)}
            </div>
            <div className="field-row">
              {field(t("accv.k"), k, setK)}
              {field(t("accv.sigma"), sigma, setSigma)}
            </div>
            <p className="muted hint">{t("accv.hintJudge")}</p>
          </>
        ) : (
          <>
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
                <span>{t("accv.plans")}</span>
                <textarea rows={4} value={plans} onChange={(e) => setPlans(e.target.value)} />
              </label>
            )}
            {field(t("acc.lot"), lot, setLot)}
            <label className="check">
              <input type="checkbox" checked={known} onChange={(e) => setKnown(e.target.checked)} />
              {t("accv.sigmaKnown")}
            </label>
            <p className="muted hint">{t(mode === "create" ? "accv.hintCreate" : "acc.hintCompare")}</p>
          </>
        )}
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
