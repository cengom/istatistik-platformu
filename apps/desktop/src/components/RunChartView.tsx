import { useRef } from "react";
import type { RunChartResult } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";
import { linePath, MARKER_LIMIT, maxOf, minOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";

/** p < 0,05 olan desenlerin anahtarları. */
export function significantPatterns(r: RunChartResult): MessageKey[] {
  const out: MessageKey[] = [];
  if (r.about_median.p_few < 0.05) out.push("run.clustering");
  if (r.about_median.p_many < 0.05) out.push("run.mixtures");
  if (r.up_down.p_few < 0.05) out.push("run.trends");
  if (r.up_down.p_many < 0.05) out.push("run.oscillation");
  return out;
}

export function RunChartView({ result: r, title, copyButton }: { result: RunChartResult; title: string; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const W = 640;
  const H = 300;
  const P = { l: 64, r: 96, t: 14, b: 40 };
  const n = r.values.length;
  const lo = minOf(r.values);
  const hi = maxOf(r.values);
  const d = (hi - lo) * 0.08 || 1;
  const [yl, yh] = [lo - d, hi + d];
  const x = (i: number) => P.l + (n === 1 ? 0.5 : i / (n - 1)) * (W - P.l - P.r);
  const y = (v: number) => P.t + (1 - (v - yl) / (yh - yl)) * (H - P.t - P.b);
  const xticks = niceTicks(1, n, 8).filter((v) => Number.isInteger(v) && v >= 1 && v <= n);
  const signal = significantPatterns(r);
  const row = (name: MessageKey, test: RunChartResult["about_median"], few: MessageKey, many: MessageKey) => (
    <tr>
      <th>{t(name)}</th>
      <td>{test.observed}</td>
      <td>{formatNumber(test.expected, locale, 4)}</td>
      <td>{test.longest}</td>
      <td>{formatNumber(test.z, locale, 4)}</td>
      <td className={test.p_few < 0.05 ? "signal" : ""}>
        {t(few)}: {formatP(test.p_few, locale)}
      </td>
      <td className={test.p_many < 0.05 ? "signal" : ""}>
        {t(many)}: {formatP(test.p_many, locale)}
      </td>
    </tr>
  );
  return (
    <>
      <figure className="chart">
        <figcaption>
          {title}
          {copyButton && copyButton(() => ref.current!)}
        </figcaption>
        <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={title}>
          <rect width={W} height={H} fill="#ffffff" />
          <rect x={P.l} y={P.t} width={W - P.l - P.r} height={H - P.t - P.b} fill="none" stroke="#d8d4cc" />
          {niceTicks(yl, yh, 5).map((v) => (
            <g key={`y${v}`}>
              <line x1={P.l} x2={W - P.r} y1={y(v)} y2={y(v)} stroke="#f0eee9" />
              <text x={P.l - 5} y={y(v) + 3} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
                {formatNumber(v, locale, 6)}
              </text>
            </g>
          ))}
          {xticks.map((v) => (
            <text key={`x${v}`} x={x(v - 1)} y={H - P.b + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
              {v}
            </text>
          ))}
          <text x={(P.l + W - P.r) / 2} y={H - P.b + 30} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {t(r.subgroup_size > 1 ? "run.subgroupAxis" : "run.observation")}
          </text>
          <line x1={P.l} x2={W - P.r} y1={y(r.median)} y2={y(r.median)} stroke="#1f7a4c" strokeWidth={1.4} />
          <text x={W - P.r + 4} y={y(r.median) + 3} fontSize={9.5} fill="#1f7a4c" fontFamily={FONT}>
            {t("run.median")} = {formatNumber(r.median, locale, 6)}
          </text>
          <path d={linePath(r.values.map((_, i) => x(i)), r.values.map(y), W)} fill="none" stroke="#1f4e8c" strokeWidth={1.2} />
          {r.values.length <= MARKER_LIMIT &&
            r.values.map((v, i) => (
              <circle key={i} cx={x(i)} cy={y(v)} r={2.6} fill="#1f4e8c">
                <title>
                  {i + 1}: {formatNumber(v, locale)}
                </title>
              </circle>
            ))}
        </svg>
      </figure>
      <h4>{t("run.tests")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th />
            <th>{t("run.observed")}</th>
            <th>{t("run.expected")}</th>
            <th>{t("run.longest")}</th>
            <th>z</th>
            <th>{t("lin.p")}</th>
            <th>{t("lin.p")}</th>
          </tr>
        </thead>
        <tbody>
          {row("run.aboutMedian", r.about_median, "run.clustering", "run.mixtures")}
          {row("run.upDown", r.up_down, "run.trends", "run.oscillation")}
        </tbody>
      </table>
      <p className="muted hint">
        {signal.length === 0 ? t("run.noSignal") : t("run.signal", { list: signal.map((k) => t(k)).join(", ") })} {t("run.note")}
      </p>
    </>
  );
}
