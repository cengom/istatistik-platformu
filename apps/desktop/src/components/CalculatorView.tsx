import { useRef } from "react";
import type { AnalysisSpec, CalcDistribution, CalcMode, CalcResult, DistPlot, Shade } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, parseCell } from "../lib/numbers";
import { useRemembered } from "../lib/remember";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";

type CalcKind = CalcDistribution["type"];

/** Her dağılımın parametreleri: anahtar, i18n etiketi, varsayılan. */
const PARAMS: Record<CalcKind, [string, MessageKey, string][]> = {
  normal: [
    ["mean", "calc.p.mean", "0"],
    ["std_dev", "calc.p.stdDev", "1"],
  ],
  student_t: [["df", "calc.p.df", "10"]],
  chi_square: [["df", "calc.p.df", "5"]],
  f: [
    ["df1", "calc.p.df1", "3"],
    ["df2", "calc.p.df2", "20"],
  ],
  exponential: [["scale", "calc.p.scaleMean", "1"]],
  lognormal: [
    ["location", "calc.p.location", "0"],
    ["scale", "calc.p.scale", "1"],
  ],
  weibull: [
    ["shape", "calc.p.shape", "2"],
    ["scale", "calc.p.scale", "1"],
  ],
  uniform: [
    ["lower", "calc.p.lower", "0"],
    ["upper", "calc.p.upper", "1"],
  ],
  binomial: [
    ["trials", "calc.p.trials", "10"],
    ["p", "calc.p.prob", "0.5"],
  ],
  poisson: [["mean", "calc.p.mean", "3"]],
};
const KINDS = Object.keys(PARAMS) as CalcKind[];

/** Boşluk, noktalı virgül ya da satır sonuyla ayrılmış sayılar. */
function parseList(text: string): number[] | null {
  const parts = text.split(/[\s;]+/).filter((s) => s !== "");
  if (parts.length === 0) return null;
  const out: number[] = [];
  for (const p of parts) {
    const v = parseCell(p);
    if (typeof v !== "number") return null;
    out.push(v);
  }
  return out;
}

export function CalculatorDialog({ onRun, onClose }: { onRun: (spec: AnalysisSpec) => void; onClose: () => void }) {
  const { t } = useI18n();
  const [kind, setKind] = useRemembered<CalcKind>("calc", "kind", "normal");
  const [mode, setMode] = useRemembered<CalcMode>("calc", "mode", "cumulative");
  const [params, setParams] = useRemembered<Record<string, string>>("calc", "params", {});
  const [valuesText, setValuesText] = useRemembered("calc", "values", "");
  const spec = PARAMS[kind];
  const value = (key: string, def: string) => params[`${kind}.${key}`] ?? def;
  const parsed = spec.map(([key, , def]) => [key, parseCell(value(key, def))] as const);
  const paramsOk = parsed.every(([key, v]) => typeof v === "number" && (key !== "trials" || (Number.isInteger(v) && v >= 1)));
  const values = parseList(valuesText);
  const run = () => {
    const dist = { type: kind, ...Object.fromEntries(parsed) } as CalcDistribution;
    onRun({ kind: "distribution_calculator", distribution: dist, mode, values: values ?? [] });
  };
  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("calc.title")}</h2>
        <div className="field-row">
          <label className="field">
            <span>{t("calc.distribution")}</span>
            <select value={kind} onChange={(e) => setKind(e.target.value as CalcKind)}>
              {KINDS.map((k) => (
                <option key={k} value={k}>
                  {t(`calc.d.${k}` as MessageKey)}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>{t("calc.mode")}</span>
            <select value={mode} onChange={(e) => setMode(e.target.value as CalcMode)}>
              {(["density", "cumulative", "inverse"] as const).map((m) => (
                <option key={m} value={m}>
                  {t(`calc.m.${m}` as MessageKey)}
                </option>
              ))}
            </select>
          </label>
        </div>
        <div className="field-row">
          {spec.map(([key, label, def]) => (
            <label className="field" key={`${kind}.${key}`}>
              <span>{t(label)}</span>
              <input
                value={value(key, def)}
                onChange={(e) => setParams({ ...params, [`${kind}.${key}`]: e.target.value })}
                aria-invalid={typeof parseCell(value(key, def)) !== "number"}
              />
            </label>
          ))}
        </div>
        <label className="field">
          <span>{t(mode === "inverse" ? "calc.inputsP" : "calc.inputsX")}</span>
          <input value={valuesText} onChange={(e) => setValuesText(e.target.value)} placeholder={mode === "inverse" ? "0.9 0.95 0.99" : "1 2 3"} />
        </label>
        <p className="muted hint">{t("calc.hint")}</p>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button className="primary" disabled={!paramsOk || values === null} onClick={run}>
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Dağılım ve parametreleri tek satır metin olarak. */
export function calcDistText(d: CalcDistribution, t: ReturnType<typeof useI18n>["t"], locale: string): string {
  const parts = PARAMS[d.type].map(([key, label]) => `${t(label)} = ${formatNumber((d as unknown as Record<string, number>)[key], locale, 6)}`);
  return `${t(`calc.d.${d.type}` as MessageKey)} (${parts.join("; ")})`;
}

export function CalculatorView({ result: r }: { result: CalcResult }) {
  const { t, locale } = useI18n();
  const head: Record<CalcMode, [string, string]> = {
    density: ["x", r.discrete ? "P(X = x)" : "f(x)"],
    cumulative: ["x", "P(X ≤ x)"],
    inverse: ["P(X ≤ x)", "x"],
  };
  const [h1, h2] = head[r.mode];
  return (
    <>
      <p className="muted">{calcDistText(r.distribution, t, locale)}</p>
      <table className="result">
        <thead>
          <tr>
            <th>{h1}</th>
            <th>{h2}</th>
            {r.mode === "inverse" && r.discrete && <th>{t("calc.cumAt")}</th>}
          </tr>
        </thead>
        <tbody>
          {r.rows.map((row, i) => (
            <tr key={i}>
              <td>{formatNumber(row.input, locale, 6)}</td>
              <td>{formatNumber(row.output, locale, 6)}</td>
              {r.mode === "inverse" && r.discrete && <td>{formatNumber(row.cumulative_at ?? null, locale, 6)}</td>}
            </tr>
          ))}
        </tbody>
      </table>
      {r.mode === "inverse" && r.discrete && <p className="muted hint">{t("calc.discreteNote")}</p>}
    </>
  );
}

// ------------------------------------------------------ dağılım grafiği

type ShadeKind = "none" | Shade["type"];
const SHADES: ShadeKind[] = ["none", "left", "right", "between", "outside"];

/** Olasılık dağılım grafiği iletişim kutusu: dağılım, parametreler ve taranacak bölge. */
export function DistPlotDialog({ onRun, onClose }: { onRun: (spec: AnalysisSpec) => void; onClose: () => void }) {
  const { t } = useI18n();
  const [kind, setKind] = useRemembered<CalcKind>("distribution_plot", "kind", "normal");
  const [params, setParams] = useRemembered<Record<string, string>>("distribution_plot", "params", {});
  const [shadeKind, setShadeKind] = useRemembered<ShadeKind>("distribution_plot", "shade", "none");
  const [xText, setX] = useRemembered("distribution_plot", "x", "1.96");
  const [loText, setLo] = useRemembered("distribution_plot", "lower", "-1");
  const [hiText, setHi] = useRemembered("distribution_plot", "upper", "1");
  const spec = PARAMS[kind];
  const value = (key: string, def: string) => params[`${kind}.${key}`] ?? def;
  const parsed = spec.map(([key, , def]) => [key, parseCell(value(key, def))] as const);
  const paramsOk = parsed.every(([key, v]) => typeof v === "number" && (key !== "trials" || (Number.isInteger(v) && v >= 1)));
  const num = (s: string) => {
    const v = parseCell(s);
    return typeof v === "number" ? v : null;
  };
  const [x, lo, hi] = [num(xText), num(loText), num(hiText)];
  const two = shadeKind === "between" || shadeKind === "outside";
  const shade: Shade | null =
    shadeKind === "none"
      ? null
      : two
        ? lo !== null && hi !== null && lo <= hi
          ? { type: shadeKind, lower: lo, upper: hi }
          : null
        : x !== null
          ? { type: shadeKind, x }
          : null;
  const shadeOk = shadeKind === "none" || shade !== null;
  const run = () => {
    const dist = { type: kind, ...Object.fromEntries(parsed) } as CalcDistribution;
    onRun({ kind: "distribution_plot", distribution: dist, shade });
  };
  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("dplot.title")}</h2>
        <label className="field">
          <span>{t("calc.distribution")}</span>
          <select value={kind} onChange={(e) => setKind(e.target.value as CalcKind)}>
            {KINDS.map((k) => (
              <option key={k} value={k}>
                {t(`calc.d.${k}` as MessageKey)}
              </option>
            ))}
          </select>
        </label>
        <div className="field-row">
          {spec.map(([key, label, def]) => (
            <label className="field" key={`${kind}.${key}`}>
              <span>{t(label)}</span>
              <input
                value={value(key, def)}
                onChange={(e) => setParams({ ...params, [`${kind}.${key}`]: e.target.value })}
                aria-invalid={typeof parseCell(value(key, def)) !== "number"}
              />
            </label>
          ))}
        </div>
        <div className="field-row">
          <label className="field">
            <span>{t("dplot.shade")}</span>
            <select value={shadeKind} onChange={(e) => setShadeKind(e.target.value as ShadeKind)}>
              {SHADES.map((s) => (
                <option key={s} value={s}>
                  {t(`dplot.s.${s}` as MessageKey)}
                </option>
              ))}
            </select>
          </label>
          {(shadeKind === "left" || shadeKind === "right") && (
            <label className="field">
              <span>x</span>
              <input value={xText} onChange={(e) => setX(e.target.value)} aria-invalid={x === null} />
            </label>
          )}
          {two && (
            <>
              <label className="field">
                <span>{t("dplot.lower")}</span>
                <input value={loText} onChange={(e) => setLo(e.target.value)} aria-invalid={lo === null} />
              </label>
              <label className="field">
                <span>{t("dplot.upper")}</span>
                <input value={hiText} onChange={(e) => setHi(e.target.value)} aria-invalid={hi === null || (lo !== null && hi < lo)} />
              </label>
            </>
          )}
        </div>
        {(kind === "binomial" || kind === "poisson") && shadeKind !== "none" && <p className="muted hint">{t("dplot.discreteHint")}</p>}
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button className="primary" disabled={!paramsOk || !shadeOk} onClick={run}>
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}

const PLOT_FONT = "-apple-system, Segoe UI, sans-serif";
const PLOT_INK = "#1f2a44";
const PLOT_MUTED = "#6b7280";
const PLOT_FILL = "#1f4e8c";
const PLOT_SHADE = "#c2410c";

/** Taranan aralıklar (uçlar sonsuz olabilir). */
function shadeIntervals(s: Shade | undefined): [number, number][] {
  if (!s) return [];
  switch (s.type) {
    case "left":
      return [[-Infinity, s.x]];
    case "right":
      return [[s.x, Infinity]];
    case "between":
      return [[s.lower, s.upper]];
    case "outside":
      return [
        [-Infinity, s.lower],
        [s.upper, Infinity],
      ];
  }
}

/** Yoğunluk eğrisi (kesiklide çubuklar) ve taralı bölge. */
export function DistPlotView({ result: r, title, copyButton }: { result: DistPlot; title: string; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const W = 600;
  const H = 320;
  const P = { l: 62, r: 16, t: 26, b: 40 };
  const pts = r.points;
  const xlo = pts[0][0] - (r.discrete ? 0.6 : 0);
  const xhi = pts[pts.length - 1][0] + (r.discrete ? 0.6 : 0);
  const ymax = Math.max(...pts.map((p) => p[1])) * 1.08 || 1;
  const X = (v: number) => P.l + ((v - xlo) / (xhi - xlo)) * (W - P.l - P.r);
  const Y = (v: number) => P.t + (1 - v / ymax) * (H - P.t - P.b);
  const intervals = shadeIntervals(r.shade);
  const inside = (x: number) => intervals.some(([a, b]) => x >= a && x <= b);
  // Sürekli dağılımda her aralık için doğrusal ara değerli alan yolu.
  const interp = (x: number) => {
    for (let i = 1; i < pts.length; i++) {
      if (pts[i][0] >= x) {
        const [x0, y0] = pts[i - 1];
        const [x1, y1] = pts[i];
        return y0 + ((y1 - y0) * (x - x0)) / (x1 - x0 || 1);
      }
    }
    return pts[pts.length - 1][1];
  };
  const areas = r.discrete
    ? []
    : intervals.flatMap(([a, b]) => {
        const lo = Math.max(a, pts[0][0]);
        const hi = Math.min(b, pts[pts.length - 1][0]);
        if (lo >= hi) return [];
        const seg: [number, number][] = [[lo, interp(lo)], ...pts.filter((p) => p[0] > lo && p[0] < hi), [hi, interp(hi)]];
        const d = `M${X(lo)},${Y(0)}` + seg.map(([x, y]) => `L${X(x).toFixed(1)},${Y(y).toFixed(1)}`).join("") + `L${X(hi)},${Y(0)}Z`;
        return [d];
      });
  const curve = pts.map(([x, y], i) => `${i ? "L" : "M"}${X(x).toFixed(1)},${Y(y).toFixed(1)}`).join("");
  const edges = intervals.flatMap(([a, b]) => [a, b]).filter((v) => Number.isFinite(v) && v >= xlo && v <= xhi);
  const barW = Math.max(1.5, Math.min(18, ((W - P.l - P.r) / pts.length) * 0.7));
  return (
    <>
      <p className="muted">{calcDistText(r.distribution, t, locale)}</p>
      <figure className="chart">
        <figcaption>
          {title}
          {copyButton && copyButton(() => ref.current!)}
        </figcaption>
        <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={title}>
          <rect width={W} height={H} fill="#ffffff" />
          <rect x={P.l} y={P.t} width={W - P.l - P.r} height={H - P.t - P.b} fill="none" stroke="#d8d4cc" />
          {niceTicks(0, ymax, 5).map((v) => (
            <g key={`y${v}`}>
              <line x1={P.l} x2={W - P.r} y1={Y(v)} y2={Y(v)} stroke="#f0eee9" />
              <text x={P.l - 5} y={Y(v) + 3} fontSize={9.5} fill={PLOT_MUTED} fontFamily={PLOT_FONT} textAnchor="end">
                {formatNumber(v, locale, 4)}
              </text>
            </g>
          ))}
          {niceTicks(xlo, xhi, 8)
            .filter((v) => v >= xlo && v <= xhi && (!r.discrete || Number.isInteger(v)))
            .map((v) => (
              <g key={`x${v}`}>
                <line x1={X(v)} x2={X(v)} y1={H - P.b} y2={H - P.b + 3} stroke="#9ca3af" />
                <text x={X(v)} y={H - P.b + 14} fontSize={9.5} fill={PLOT_MUTED} fontFamily={PLOT_FONT} textAnchor="middle">
                  {formatNumber(v, locale, 4)}
                </text>
              </g>
            ))}
          {r.discrete ? (
            pts.map(([x, y]) => (
              <rect key={x} x={X(x) - barW / 2} y={Y(y)} width={barW} height={Y(0) - Y(y)} fill={inside(x) ? PLOT_SHADE : PLOT_FILL} fillOpacity={inside(x) ? 0.85 : 0.55}>
                <title>{`P(X = ${x}) = ${formatNumber(y, locale, 5)}`}</title>
              </rect>
            ))
          ) : (
            <>
              {areas.map((d, i) => (
                <path key={i} d={d} fill={PLOT_SHADE} fillOpacity={0.35} />
              ))}
              <path d={curve} fill="none" stroke={PLOT_FILL} strokeWidth={1.6} />
            </>
          )}
          {edges.map((v, i) => (
            <g key={`e${i}`}>
              <line x1={X(v)} x2={X(v)} y1={P.t} y2={H - P.b} stroke={PLOT_SHADE} strokeDasharray="4 3" strokeWidth={1} />
              <text x={X(v)} y={P.t - 6} fontSize={10} fill={PLOT_SHADE} fontFamily={PLOT_FONT} textAnchor="middle">
                {formatNumber(v, locale, 4)}
              </text>
            </g>
          ))}
          <text x={12} y={(P.t + H - P.b) / 2} fontSize={10.5} fill={PLOT_INK} fontFamily={PLOT_FONT} textAnchor="middle" transform={`rotate(-90 12 ${(P.t + H - P.b) / 2})`}>
            {r.discrete ? t("dplot.mass") : t("dplot.density")}
          </text>
        </svg>
      </figure>
      {r.probability !== undefined && r.shade && (
        <p>
          <strong>{t("dplot.prob")}</strong> {formatNumber(r.probability, locale, 6)}
        </p>
      )}
    </>
  );
}
