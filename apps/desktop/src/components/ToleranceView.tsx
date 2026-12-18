import { useRef } from "react";
import type { ToleranceResult } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";
import { minOf, maxOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";

export function ToleranceView({
  result: r,
  title,
  copyButton,
}: {
  result: ToleranceResult;
  title: string;
  copyButton?: CopyFactory;
}) {
  const { t, locale, lang } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const f = (v: number) => formatNumber(v, locale);
  const pct = (v: number) => formatNumber(v * 100, locale, 4);
  const pctLabel = (v: number) => (lang === "tr" ? `%${pct(v)}` : `${pct(v)}%`);
  const np = r.nonparametric;
  const data = r.data;
  const W = 620;
  const H = 170;
  const P = { l: 130, r: 20, t: 14, b: 28 };
  const all = [...data, r.normal.lower, r.normal.upper, np.lower, np.upper];
  const lo = minOf(all);
  const hi = maxOf(all);
  const pad = (hi - lo) * 0.05 || 1;
  const x = (v: number) => P.l + ((v - (lo - pad)) / (hi - lo + 2 * pad)) * (W - P.l - P.r);
  const rows: [string, number, number, string][] = [
    [t("tol.normal"), r.normal.lower, r.normal.upper, "#1f4e8c"],
    [t("tol.nonparametric"), np.lower, np.upper, "#7a5c00"],
  ];
  const rowY = (i: number) => P.t + 22 + i * 38;
  const dataY = rowY(2) + 6;
  return (
    <>
      <p className="muted">
        {t("tol.summary", {
          p: formatNumber(r.proportion * 100, locale, 4),
          g: formatNumber(r.confidence * 100, locale, 4),
          n: r.n,
          mean: f(r.mean),
          sd: f(r.std_dev),
        })}
      </p>
      <table className="result">
        <thead>
          <tr>
            <th>{t("tol.method")}</th>
            <th>{t("tol.twoSided")}</th>
            <th>{t("tol.lowerOne")}</th>
            <th>{t("tol.upperOne")}</th>
            <th>{t("tol.k")}</th>
            <th>{t("tol.achieved")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <th>{t("tol.normal")}</th>
            <td>{`${f(r.normal.lower)} – ${f(r.normal.upper)}`}</td>
            <td>{f(r.normal.lower_one_sided)}</td>
            <td>{f(r.normal.upper_one_sided)}</td>
            <td>{`${formatNumber(r.normal.k_two_sided, locale, 5)} / ${formatNumber(r.normal.k_one_sided, locale, 5)}`}</td>
            <td />
          </tr>
          <tr>
            <th>{t("tol.nonparametric")}</th>
            <td>{`${f(np.lower)} – ${f(np.upper)}`}</td>
            <td>{f(np.lower_one_sided)}</td>
            <td>{f(np.upper_one_sided)}</td>
            <td />
            <td>{`${pctLabel(np.achieved)} / ${pctLabel(np.achieved_one_sided)}`}</td>
          </tr>
        </tbody>
      </table>
      {r.normality_p !== null && (
        <p className={r.normality_p < 0.05 ? "conclusion" : "muted"}>
          {t("tol.normality", { p: formatP(r.normality_p, locale) })} {r.normality_p < 0.05 ? t("tol.nonNormal") : ""}
        </p>
      )}
      {np.achieved < r.confidence && <p className="conclusion">{t("tol.lowConfidence", { a: pct(np.achieved) })}</p>}
      <figure className="chart">
        <figcaption>
          {title}
          {copyButton && copyButton(() => ref.current!)}
        </figcaption>
        <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={title}>
          <rect width={W} height={H} fill="#ffffff" />
          {niceTicks(lo - pad, hi + pad, 7).map((v) => (
            <g key={v}>
              <line x1={x(v)} x2={x(v)} y1={P.t} y2={H - P.b} stroke="#f0eee9" />
              <text x={x(v)} y={H - P.b + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
                {formatNumber(v, locale, 4)}
              </text>
            </g>
          ))}
          {rows.map(([label, a, b, color], i) => (
            <g key={label}>
              <text x={P.l - 10} y={rowY(i) + 4} fontSize={10.5} fill="#1f2a44" fontFamily={FONT} textAnchor="end">
                {label}
              </text>
              <line x1={x(a)} x2={x(b)} y1={rowY(i)} y2={rowY(i)} stroke={color} strokeWidth={3} />
              <line x1={x(a)} x2={x(a)} y1={rowY(i) - 7} y2={rowY(i) + 7} stroke={color} strokeWidth={2} />
              <line x1={x(b)} x2={x(b)} y1={rowY(i) - 7} y2={rowY(i) + 7} stroke={color} strokeWidth={2} />
            </g>
          ))}
          <text x={P.l - 10} y={dataY + 4} fontSize={10.5} fill="#1f2a44" fontFamily={FONT} textAnchor="end">
            {t("tol.data")}
          </text>
          {data.map((v, i) => (
            <circle key={i} cx={x(v)} cy={dataY + ((i * 7) % 11) - 5} r={2.4} fill="#6b7280" fillOpacity={0.6} />
          ))}
        </svg>
      </figure>
    </>
  );
}
