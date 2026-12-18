import { useRef } from "react";
import type { Type1Result } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";
import { linePath, MARKER_LIMIT, maxOf, minOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";

/** Ölçümlerin sıra grafiği: referans, referans ± K/200·T ve x̄ ± L/2·s çizgileri. */
function RunPlot({ r, copyButton }: { r: Type1Result; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const W = 640;
  const H = 300;
  const P = { l: 64, r: 130, t: 14, b: 40 };
  const o = r.options;
  const half = (o.k_percent / 200) * o.tolerance;
  const spread = (o.spread / 2) * r.std_dev;
  const lines: [number, string, string, boolean][] = [
    [o.reference, "#2f7d4a", `${t("t1.ref")} = ${formatNumber(o.reference, locale)}`, false],
    [o.reference + half, "#b42318", `${t("t1.ref")} + ${formatNumber(half, locale, 4)}`, true],
    [o.reference - half, "#b42318", `${t("t1.ref")} − ${formatNumber(half, locale, 4)}`, true],
    [r.mean + spread, "#6b7280", `x̄ + ${o.spread / 2}s`, true],
    [r.mean - spread, "#6b7280", `x̄ − ${o.spread / 2}s`, true],
  ];
  const ys = [...r.values, ...lines.map((l) => l[0])];
  const lo = minOf(ys);
  const hi = maxOf(ys);
  const d = (hi - lo) * 0.08 || 1;
  const [yl, yh] = [lo - d, hi + d];
  const n = r.values.length;
  const x = (i: number) => P.l + (n === 1 ? 0.5 : i / (n - 1)) * (W - P.l - P.r);
  const y = (v: number) => P.t + (1 - (v - yl) / (yh - yl)) * (H - P.t - P.b);
  return (
    <figure className="chart">
      <figcaption>
        {t("t1.chart")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("t1.chart")}>
        <rect width={W} height={H} fill="#ffffff" />
        <rect x={P.l} y={P.t} width={W - P.l - P.r} height={H - P.t - P.b} fill="none" stroke="#d8d4cc" />
        {niceTicks(yl, yh, 5).map((v) => (
          <g key={v}>
            <line x1={P.l} x2={W - P.r} y1={y(v)} y2={y(v)} stroke="#f0eee9" />
            <text x={P.l - 5} y={y(v) + 3} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
              {formatNumber(v, locale, 5)}
            </text>
          </g>
        ))}
        {niceTicks(1, n, 6)
          .filter((v) => Number.isInteger(v))
          .map((v) => (
            <text key={v} x={x(v - 1)} y={H - P.b + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
              {v}
            </text>
          ))}
        <text x={(P.l + W - P.r) / 2} y={H - 6} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
          {t("t1.observation")}
        </text>
        {lines.map(([v, color, label, dashed]) => (
          <g key={label}>
            <line x1={P.l} x2={W - P.r} y1={y(v)} y2={y(v)} stroke={color} strokeWidth={1.2} strokeDasharray={dashed ? "5 4" : undefined} />
            <text x={W - P.r + 6} y={y(v) + 3} fontSize={9.5} fill={color} fontFamily={FONT}>
              {label}
            </text>
          </g>
        ))}
        <path d={linePath(r.values.map((_, i) => x(i)), r.values.map(y), W)} fill="none" stroke="#1f2a44" strokeWidth={1.2} />
        {r.values.length <= MARKER_LIMIT && r.values.map((v, i) => <circle key={i} cx={x(i)} cy={y(v)} r={2.6} fill="#1f2a44" />)}
      </svg>
    </figure>
  );
}

export function Type1View({ result: r, copyButton }: { result: Type1Result; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ok = (v: number) => (v >= 1.33 ? "" : "signal");
  const o = r.options;
  const pText = formatP(r.p_value, locale);
  return (
    <>
      <table className="result">
        <tbody>
          <tr>
            <th>{t("t1.reference")}</th>
            <td>{formatNumber(o.reference, locale)}</td>
          </tr>
          <tr>
            <th>{t("t1.tolerance")}</th>
            <td>{formatNumber(o.tolerance, locale)}</td>
          </tr>
          <tr>
            <th>N</th>
            <td>{r.n}</td>
          </tr>
          <tr>
            <th>{t("desc.mean")}</th>
            <td>{formatNumber(r.mean, locale, 7)}</td>
          </tr>
          <tr>
            <th>{t("desc.stdev")}</th>
            <td>{formatNumber(r.std_dev, locale, 5)}</td>
          </tr>
          <tr>
            <th>{t("t1.bias")}</th>
            <td>{formatNumber(r.bias, locale, 5)}</td>
          </tr>
          <tr>
            <th>{t("t1.biasTest")}</th>
            <td className={r.p_value < 0.05 ? "signal" : ""}>
              t = {formatNumber(r.t, locale, 4)} · p {pText.startsWith("<") ? pText : `= ${pText}`}
            </td>
          </tr>
          <tr>
            <th>Cg</th>
            <td className={ok(r.cg)}>{formatNumber(r.cg, locale, 3)}</td>
          </tr>
          <tr>
            <th>Cgk</th>
            <td className={ok(r.cgk)}>{formatNumber(r.cgk, locale, 3)}</td>
          </tr>
          {r.percent_resolution !== null && (
            <tr>
              <th>{t("t1.pctResolution")}</th>
              <td className={r.percent_resolution > 5 ? "signal" : ""}>{formatNumber(r.percent_resolution, locale, 3)}</td>
            </tr>
          )}
        </tbody>
      </table>
      <p className="muted hint">{t(r.cg >= 1.33 && r.cgk >= 1.33 ? "t1.capable" : "t1.notCapable")}</p>
      <p className="muted hint">
        {t("t1.note", { k: formatNumber(o.k_percent, locale), l: formatNumber(o.spread, locale) })}
      </p>
      <RunPlot r={r} copyButton={copyButton} />
    </>
  );
}
