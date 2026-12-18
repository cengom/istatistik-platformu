import { useRef } from "react";
import type { LinearityResult } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";
import { minOf, maxOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";

/** Sapma–referans grafiği: noktalar, referans ortalamaları, regresyon doğrusu ve %95 güven bandı. */
function LinearityPlot({ r, copyButton }: { r: LinearityResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const W = 620;
  const H = 340;
  const P = { l: 60, r: 20, t: 14, b: 62 };
  const xs = r.points.map((p) => p[0]);
  const ys = [...r.points.map((p) => p[1]), ...r.band.flatMap((b) => [b[2], b[3]]), 0];
  const pad = (lo: number, hi: number) => {
    const d = (hi - lo) * 0.08 || 1;
    return [lo - d, hi + d];
  };
  const [xl, xh] = pad(minOf(xs), maxOf(xs));
  const [yl, yh] = pad(minOf(ys), maxOf(ys));
  const x = (v: number) => P.l + ((v - xl) / (xh - xl)) * (W - P.l - P.r);
  const y = (v: number) => P.t + (1 - (v - yl) / (yh - yl)) * (H - P.t - P.b);
  const line = (k: 1 | 2 | 3) => r.band.map((b) => `${x(b[0])},${y(b[k])}`).join(" ");
  const means = r.bias.filter((b) => b.reference !== null);
  const legend: [string, string, boolean][] = [
    ["#1f4e8c", t("lin.fit"), false],
    ["#1f4e8c", t("lin.band"), true],
    ["#b42318", t("lin.avgBias"), false],
  ];
  return (
    <figure className="chart">
      <figcaption>
        {t("lin.chart")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("lin.chart")}>
        <rect width={W} height={H} fill="#ffffff" />
        <rect x={P.l} y={P.t} width={W - P.l - P.r} height={H - P.t - P.b} fill="none" stroke="#d8d4cc" />
        {niceTicks(yl, yh, 5).map((v) => (
          <g key={`y${v}`}>
            <line x1={P.l} x2={W - P.r} y1={y(v)} y2={y(v)} stroke="#f0eee9" />
            <text x={P.l - 5} y={y(v) + 3} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
              {formatNumber(v, locale, 3)}
            </text>
          </g>
        ))}
        {niceTicks(xl, xh, 6).map((v) => (
          <text key={`x${v}`} x={x(v)} y={H - P.b + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {formatNumber(v, locale, 4)}
          </text>
        ))}
        <text x={(P.l + W - P.r) / 2} y={H - P.b + 30} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
          {t("lin.referenceAxis")}
        </text>
        <text x={14} y={(P.t + H - P.b) / 2} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle" transform={`rotate(-90 14 ${(P.t + H - P.b) / 2})`}>
          {t("lin.biasAxis")}
        </text>
        <line x1={P.l} x2={W - P.r} y1={y(0)} y2={y(0)} stroke="#6b7280" strokeDasharray="2 3" />
        <polyline points={line(2)} fill="none" stroke="#1f4e8c" strokeDasharray="5 4" strokeWidth={1.2} />
        <polyline points={line(3)} fill="none" stroke="#1f4e8c" strokeDasharray="5 4" strokeWidth={1.2} />
        <polyline points={line(1)} fill="none" stroke="#1f4e8c" strokeWidth={1.8} />
        {r.points.map(([px, py], i) => (
          <circle key={i} cx={x(px)} cy={y(py)} r={2.6} fill="#9ca3af" fillOpacity={0.8} />
        ))}
        {means.map((m) => (
          <rect key={m.reference} x={x(m.reference!) - 4} y={y(m.bias) - 4} width={8} height={8} fill="#b42318" stroke="#fff">
            <title>
              {formatNumber(m.reference, locale)}: {formatNumber(m.bias, locale, 4)}
            </title>
          </rect>
        ))}
        {legend.map(([color, label, dashed], i) => (
          <g key={label} transform={`translate(${P.l + i * 170}, ${H - 12})`}>
            {i === 2 ? (
              <rect x={6} y={-7} width={8} height={8} fill={color} />
            ) : (
              <line x1={0} x2={20} y1={-3} y2={-3} stroke={color} strokeWidth={1.6} strokeDasharray={dashed ? "5 4" : undefined} />
            )}
            <text x={26} y={0} fontSize={9.5} fill="#1f2a44" fontFamily={FONT}>
              {label}
            </text>
          </g>
        ))}
      </svg>
    </figure>
  );
}

export function LinearityView({ result: r, copyButton }: { result: LinearityResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const hasPv = r.process_variation !== null;
  const sig = (p: number | null) => (p !== null && p < 0.05 ? "signal" : "");
  return (
    <>
      <h4>{t("lin.linearity")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("lin.term")}</th>
            <th>{t("lin.coef")}</th>
            <th>{t("lin.se")}</th>
            <th>t</th>
            <th>{t("lin.p")}</th>
          </tr>
        </thead>
        <tbody>
          {(
            [
              [t("lin.intercept"), r.intercept],
              [t("lin.slope"), r.slope],
            ] as const
          ).map(([name, c]) => (
            <tr key={name}>
              <td>{name}</td>
              <td>{formatNumber(c.estimate, locale, 5)}</td>
              <td>{formatNumber(c.se, locale, 4)}</td>
              <td>{formatNumber(c.t, locale, 4)}</td>
              <td className={sig(c.p_value)}>{formatP(c.p_value, locale)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="muted hint">
        {t("lin.fitSummary", {
          s: formatNumber(r.s, locale, 4),
          r2: formatNumber(100 * r.r_squared, locale, 3),
          pct: formatNumber(r.percent_linearity, locale, 4),
        })}
        {r.linearity !== null && ` · ${t("lin.linValue", { v: formatNumber(r.linearity, locale, 4) })}`}
      </p>
      <h4>{t("lin.bias")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("lin.reference")}</th>
            <th>N</th>
            <th>{t("lin.biasCol")}</th>
            {hasPv && <th>{t("lin.pctBias")}</th>}
            <th>{t("lin.sd")}</th>
            <th>t</th>
            <th>{t("lin.p")}</th>
          </tr>
        </thead>
        <tbody>
          {r.bias.map((b, i) => (
            <tr key={i}>
              <td>{b.reference === null ? t("lin.overall") : formatNumber(b.reference, locale)}</td>
              <td>{b.n}</td>
              <td>{formatNumber(b.bias, locale, 5)}</td>
              {hasPv && <td>{formatNumber(b.percent_bias, locale, 3)}</td>}
              <td>{formatNumber(b.sd, locale, 4)}</td>
              <td>{b.t === null ? "—" : formatNumber(b.t, locale, 4)}</td>
              <td className={sig(b.p_value)}>{b.p_value === null ? "—" : formatP(b.p_value, locale)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="muted hint">{t(r.slope.p_value < 0.05 ? "lin.verdictLinear" : "lin.verdictFlat")}</p>
      <p className="muted hint">{t("lin.note")}</p>
      <LinearityPlot r={r} copyButton={copyButton} />
    </>
  );
}
