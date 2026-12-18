import { useRef } from "react";
import type { CorrelationResult } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";
import { minOf, maxOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";

function Scatter({ points, xName, yName, copyButton }: { points: [number, number][]; xName: string; yName: string; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const W = 520;
  const H = 340;
  const P = { l: 58, r: 16, t: 12, b: 46 };
  const pad = (v: number[]) => {
    const lo = minOf(v);
    const hi = maxOf(v);
    const d = (hi - lo) * 0.06 || 1;
    return [lo - d, hi + d];
  };
  const [xl, xh] = pad(points.map((p) => p[0]));
  const [yl, yh] = pad(points.map((p) => p[1]));
  const x = (v: number) => P.l + ((v - xl) / (xh - xl)) * (W - P.l - P.r);
  const y = (v: number) => P.t + (1 - (v - yl) / (yh - yl)) * (H - P.t - P.b);
  const label = `${t("corr.scatter")}: ${yName} – ${xName}`;
  return (
    <figure className="chart">
      <figcaption>
        {label}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={label}>
        <rect width={W} height={H} fill="#ffffff" />
        <rect x={P.l} y={P.t} width={W - P.l - P.r} height={H - P.t - P.b} fill="none" stroke="#d8d4cc" />
        {niceTicks(yl, yh, 5).map((v) => (
          <g key={`y${v}`}>
            <line x1={P.l} x2={W - P.r} y1={y(v)} y2={y(v)} stroke="#f0eee9" />
            <text x={P.l - 5} y={y(v) + 3} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
              {formatNumber(v, locale, 4)}
            </text>
          </g>
        ))}
        {niceTicks(xl, xh, 6).map((v) => (
          <text key={`x${v}`} x={x(v)} y={H - P.b + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {formatNumber(v, locale, 4)}
          </text>
        ))}
        <text x={(P.l + W - P.r) / 2} y={H - P.b + 32} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
          {xName}
        </text>
        <text x={14} y={(P.t + H - P.b) / 2} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle" transform={`rotate(-90 14 ${(P.t + H - P.b) / 2})`}>
          {yName}
        </text>
        {points.map(([px, py], i) => (
          <circle key={i} cx={x(px)} cy={y(py)} r={3} fill="#1f4e8c" fillOpacity={0.7} />
        ))}
      </svg>
    </figure>
  );
}

export function CorrelationView({ result: r, names, copyButton }: { result: CorrelationResult; names: string[]; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const alpha = 1 - r.confidence;
  const pct = formatNumber(100 * r.confidence, locale, 3);
  const at = (i: number, j: number) => r.pairs.find((p) => p.i === i && p.j === j);
  const sig = (p: number | null) => (p !== null && p < alpha ? "signal" : "");
  return (
    <>
      {names.length > 2 && (
        <>
          <h4>{t("corr.matrix")}</h4>
          <table className="result">
            <thead>
              <tr>
                <th />
                {names.slice(0, -1).map((n) => (
                  <th key={n}>{n}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {names.slice(1).map((rowName, k) => {
                const j = k + 1;
                return (
                  <tr key={rowName}>
                    <th>{rowName}</th>
                    {names.slice(0, -1).map((_, i) => {
                      const p = i < j ? at(i, j) : undefined;
                      return (
                        <td key={i} className={p ? sig(p.p_value) : ""}>
                          {p && (
                            <>
                              {formatNumber(p.r, locale, 3)}
                              <br />
                              <span className="muted">{formatP(p.p_value, locale)}</span>
                            </>
                          )}
                        </td>
                      );
                    })}
                  </tr>
                );
              })}
            </tbody>
          </table>
        </>
      )}
      <h4>{t("corr.pairs")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("corr.pair")}</th>
            <th>N</th>
            <th>{t("corr.coef")}</th>
            <th>{t("corr.interval", { pct })}</th>
            <th>{t("lin.p")}</th>
          </tr>
        </thead>
        <tbody>
          {r.pairs.map((p) => (
            <tr key={`${p.i}-${p.j}`}>
              <td>
                {names[p.i]} – {names[p.j]}
              </td>
              <td>{p.n}</td>
              <td>{formatNumber(p.r, locale, 4)}</td>
              <td>{p.lower === null || p.upper === null ? "—" : `${formatNumber(p.lower, locale, 4)}; ${formatNumber(p.upper, locale, 4)}`}</td>
              <td className={sig(p.p_value)}>{formatP(p.p_value, locale)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="muted hint">{t("corr.note")}</p>
      {r.points && r.points.length > 0 && names.length === 2 && (
        <Scatter points={r.points} xName={names[0]} yName={names[1]} copyButton={copyButton} />
      )}
    </>
  );
}
