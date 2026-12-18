import { useRef } from "react";
import type { PowerResult } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { isPerGroup, isProportion } from "./PowerDialog";
import { minOf, maxOf } from "../lib/plot";

/** Etki sütununun ve eksenin adı. */
function effectLabel(r: PowerResult, t: (k: MessageKey) => string): string {
  return isProportion(r.test) || r.test === "one_way_anova" ? t(`power.effect.${r.test}` as MessageKey) : t("power.difference");
}

function noteKey(r: PowerResult): MessageKey {
  switch (r.test) {
    case "one_proportion":
      return "power.noteProp1";
    case "two_proportions":
      return "power.noteProp2";
    case "one_way_anova":
      return "power.noteAnova";
    case "two_sample_t":
      return "power.noteTwo";
    default:
      return "power.noteOne";
  }
}

const FONT = "-apple-system, Segoe UI, sans-serif";
const SERIES = ["#1f4e8c", "#b42318", "#2f7d4a", "#a15c00", "#6b3fa0", "#0f766e", "#9d174d", "#4b5563"];

function PowerCurves({ r, copyButton }: { r: PowerResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const W = 620;
  const legendRows = Math.ceil(r.curves.length / 4);
  const H = 300 + legendRows * 16;
  const P = { l: 56, r: 20, t: 14, b: 56 + legendRows * 16 };
  const xs = r.curves.flatMap((c) => c.points.map((p) => p[0]));
  const lo = minOf(xs);
  const hi = maxOf(xs);
  const x = (v: number) => P.l + ((v - lo) / (hi - lo || 1)) * (W - P.l - P.r);
  const y = (v: number) => P.t + (1 - v) * (H - P.t - P.b);
  const ticks = [0, 0.25, 0.5, 0.75, 1].map((q) => lo + q * (hi - lo));
  return (
    <figure className="chart">
      <figcaption>
        {t("power.curve")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("power.curve")}>
        <rect width={W} height={H} fill="#ffffff" />
        <rect x={P.l} y={P.t} width={W - P.l - P.r} height={H - P.t - P.b} fill="none" stroke="#d8d4cc" />
        {[0, 0.2, 0.4, 0.6, 0.8, 1].map((v) => (
          <g key={v}>
            <line x1={P.l} x2={W - P.r} y1={y(v)} y2={y(v)} stroke="#f0eee9" />
            <text x={P.l - 5} y={y(v) + 3} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
              {formatNumber(v, locale)}
            </text>
          </g>
        ))}
        {ticks.map((v, i) => (
          <text key={i} x={x(v)} y={H - P.b + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {formatNumber(v, locale, 3)}
          </text>
        ))}
        <text x={(P.l + W - P.r) / 2} y={H - P.b + 30} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
          {effectLabel(r, t)}
        </text>
        <text x={14} y={(P.t + H - P.b) / 2} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle" transform={`rotate(-90 14 ${(P.t + H - P.b) / 2})`}>
          {t("power.powerAxis")}
        </text>
        {r.curves.map((c, j) => {
          const color = SERIES[j % SERIES.length];
          return (
            <g key={c.sample_size}>
              <polyline points={c.points.map(([d, p]) => `${x(d)},${y(p)}`).join(" ")} fill="none" stroke={color} strokeWidth={1.6} />
              <g transform={`translate(${P.l + (j % 4) * 130}, ${H - P.b + 48 + Math.floor(j / 4) * 16})`}>
                <line x1={0} x2={20} y1={-3} y2={-3} stroke={color} strokeWidth={1.6} />
                <text x={26} y={0} fontSize={9.5} fill="#1f2a44" fontFamily={FONT}>
                  n = {c.sample_size}
                </text>
              </g>
            </g>
          );
        })}
        {r.rows.map((row, i) => {
          const j = r.curves.findIndex((c) => c.sample_size === row.sample_size);
          if (j < 0) return null;
          return (
            <circle key={i} cx={x(row.difference)} cy={y(row.power)} r={3.6} fill={SERIES[j % SERIES.length]} stroke="#fff">
              <title>
                n = {row.sample_size}, {formatNumber(row.difference, locale, 4)} → {formatNumber(row.power, locale, 4)}
              </title>
            </circle>
          );
        })}
      </svg>
    </figure>
  );
}

export function PowerView({ result: r, copyButton }: { result: PowerResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const hasTarget = r.rows.some((x) => x.target_power !== null);
  return (
    <>
      <p className="muted hint">
        {isProportion(r.test)
          ? t("power.summaryProp", {
              test: t(`power.test.${r.test}` as MessageKey),
              base: `${t(`power.baseline.${r.test}` as MessageKey)} = ${formatNumber(r.baseline ?? 0, locale, 5)}`,
              alpha: formatNumber(r.alpha, locale, 4),
              alt: t(`hyp.alt.${r.alternative}` as MessageKey),
            })
          : r.test === "one_way_anova"
            ? t("power.summaryAnova", {
                test: t(`power.test.${r.test}` as MessageKey),
                k: String(r.levels ?? ""),
                sigma: formatNumber(r.sigma, locale, 5),
                alpha: formatNumber(r.alpha, locale, 4),
              })
            : t("power.summary", {
                test: t(`power.test.${r.test}` as MessageKey),
                sigma: formatNumber(r.sigma, locale, 5),
                alpha: formatNumber(r.alpha, locale, 4),
                alt: t(`hyp.alt.${r.alternative}` as MessageKey),
              })}
      </p>
      <table className="result">
        <thead>
          <tr>
            <th>{isPerGroup(r.test) ? t("power.sizesPerGroup") : t("power.sizes")}</th>
            <th>{effectLabel(r, t)}</th>
            {hasTarget && <th>{t("power.target")}</th>}
            <th>{t("power.actual")}</th>
          </tr>
        </thead>
        <tbody>
          {r.rows.map((row, i) => (
            <tr key={i}>
              <td>{row.sample_size}</td>
              <td>{formatNumber(row.difference, locale, 5)}</td>
              {hasTarget && <td>{row.target_power === null ? "" : formatNumber(row.target_power, locale, 4)}</td>}
              <td>{formatNumber(row.power, locale, 4)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="muted hint">{t(noteKey(r))}</p>
      <PowerCurves r={r} copyButton={copyButton} />
    </>
  );
}
