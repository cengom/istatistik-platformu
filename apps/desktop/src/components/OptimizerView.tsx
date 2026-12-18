import { useRef } from "react";
import type { OptimizerResult, ResponseGoal } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { minOf, maxOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";
const LINE = "#1f4e8c";
const D_LINE = "#7a5c00";
const MARK = "#b42318";

const GOAL_KEYS: Record<ResponseGoal["goal"], MessageKey> = {
  maximize: "opt.maximize",
  minimize: "opt.minimize",
  target: "opt.target",
};

/** Satırlar yanıtlar ve D, sütunlar faktörler: her hücrede bir faktör boyunca kesit. */
function Profiles({ r, copyButton }: { r: OptimizerResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const k = r.factor_names.length;
  const rows = r.responses.length + 1;
  const CW = 170;
  const CH = 96;
  const L = 120;
  const T = 30;
  const B = 34;
  const W = L + k * CW + 10;
  const H = T + rows * CH + B;
  const title = t("opt.profiles");
  // Her satırın (yanıtın) ölçeği tüm faktörlerde ortaktır.
  const range = (vals: number[]) => {
    const lo = minOf(vals);
    const hi = maxOf(vals);
    const pad = (hi - lo) * 0.08 || Math.abs(hi) * 0.05 || 1;
    return [lo - pad, hi + pad];
  };
  const rowRanges = [
    ...r.responses.map((_, ri) => range(r.profiles.flatMap((p) => p.fits[ri]))),
    [0, 1] as number[],
  ];
  const f4 = (v: number) => formatNumber(v, locale, 4);
  return (
    <figure className="chart">
      <figcaption>
        {title}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={title}>
        <rect width={W} height={H} fill="#ffffff" />
        {r.factor_names.map((n, j) => (
          <g key={n}>
            <text x={L + j * CW + CW / 2} y={12} fontSize={10.5} fill="#1f2a44" fontFamily={FONT} textAnchor="middle" fontWeight={600}>
              {n}
            </text>
            <text x={L + j * CW + CW / 2} y={24} fontSize={9.5} fill={MARK} fontFamily={FONT} textAnchor="middle">
              {f4(r.settings[j])}
            </text>
            <text x={L + j * CW + 8} y={H - B + 14} fontSize={9} fill="#6b7280" fontFamily={FONT} textAnchor="start">
              {f4(r.lower[j])}
            </text>
            <text x={L + (j + 1) * CW - 8} y={H - B + 14} fontSize={9} fill="#6b7280" fontFamily={FONT} textAnchor="end">
              {f4(r.upper[j])}
            </text>
          </g>
        ))}
        {Array.from({ length: rows }, (_, ri) => {
          const isD = ri === r.responses.length;
          const [lo, hi] = rowRanges[ri];
          const y0 = T + ri * CH;
          const label = isD ? "D" : r.responses[ri].name;
          const value = isD ? r.composite : r.responses[ri].fit;
          return (
            <g key={ri}>
              <text x={L - 8} y={y0 + CH / 2 - 4} fontSize={10.5} fill="#1f2a44" fontFamily={FONT} textAnchor="end" fontWeight={600}>
                {label}
              </text>
              <text x={L - 8} y={y0 + CH / 2 + 10} fontSize={9.5} fill={MARK} fontFamily={FONT} textAnchor="end">
                {isD ? f4(value) : `ŷ = ${f4(value)}`}
              </text>
              {r.profiles.map((p, j) => {
                const x0 = L + j * CW + 8;
                const w = CW - 16;
                const h = CH - 14;
                const yy0 = y0 + 6;
                const sx = (v: number) => x0 + ((v - p.x[0]) / (p.x[p.x.length - 1] - p.x[0])) * w;
                const sy = (v: number) => yy0 + (1 - (v - lo) / (hi - lo)) * h;
                const series = isD ? p.composite : p.fits[ri];
                const pts = p.x.map((x, i) => `${sx(x)},${sy(series[i])}`).join(" ");
                return (
                  <g key={j}>
                    <rect x={x0} y={yy0} width={w} height={h} fill="none" stroke="#d8d4cc" />
                    <line x1={sx(r.settings[j])} x2={sx(r.settings[j])} y1={yy0} y2={yy0 + h} stroke={MARK} strokeDasharray="3 3" />
                    <line x1={x0} x2={x0 + w} y1={sy(value)} y2={sy(value)} stroke="#c9c4ba" strokeDasharray="2 3" />
                    <polyline points={pts} fill="none" stroke={isD ? D_LINE : LINE} strokeWidth={1.6} />
                  </g>
                );
              })}
            </g>
          );
        })}
      </svg>
    </figure>
  );
}

export function OptimizerView({
  result: r,
  goals,
  copyButton,
}: {
  result: OptimizerResult;
  goals: ResponseGoal[];
  copyButton?: CopyFactory;
}) {
  const { t, locale } = useI18n();
  const f = (v: number | undefined) => (v === undefined ? "" : formatNumber(v, locale));
  return (
    <>
      <p className="result-line">
        <strong>{t("opt.composite", { d: formatNumber(r.composite, locale, 4) })}</strong>
      </p>
      {r.composite === 0 && <p className="conclusion">{t("opt.zero")}</p>}
      <h4>{t("opt.settings")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("doe.factor")}</th>
            <th>{t("opt.settings")}</th>
            <th>{t("rsm.coded")}</th>
            <th>{t("opt.range")}</th>
          </tr>
        </thead>
        <tbody>
          {r.factor_names.map((n, j) => (
            <tr key={n}>
              <th>{n}</th>
              <td>{f(r.settings[j])}</td>
              <td>{f(r.coded[j])}</td>
              <td>{`${f(r.lower[j])} – ${f(r.upper[j])}`}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <table className="result">
        <thead>
          <tr>
            <th>{t("doe.response")}</th>
            <th>{t("opt.goal")}</th>
            <th>{t("opt.lower")}</th>
            <th>{t("opt.targetValue")}</th>
            <th>{t("opt.upper")}</th>
            <th>{t("opt.weight")}</th>
            <th>{t("opt.importance")}</th>
            <th>{t("opt.fit")}</th>
            <th>{t("opt.d")}</th>
            <th>{t("opt.modelR2")}</th>
          </tr>
        </thead>
        <tbody>
          {r.responses.map((o, i) => {
            const g = goals[i];
            return (
              <tr key={o.name}>
                <th>{o.name}</th>
                <td className="text">{g ? t(GOAL_KEYS[g.goal]) : ""}</td>
                <td>{f(g?.lower)}</td>
                <td>{f(g?.target)}</td>
                <td>{f(g?.upper)}</td>
                <td>{f(g?.weight)}</td>
                <td>{f(g?.importance)}</td>
                <td>{f(o.fit)}</td>
                <td>{formatNumber(o.desirability, locale, 4)}</td>
                <td>{`${formatNumber(r.r_squared[i] * 100, locale, 4)}%`}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <Profiles r={r} copyButton={copyButton} />
    </>
  );
}
