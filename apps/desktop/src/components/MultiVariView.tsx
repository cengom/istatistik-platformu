import { useRef } from "react";
import type { MultiVariResult } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";
import { minOf, maxOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";
/** Derinlik başına ortalama çizgisi rengi: dıştan içe. */
const DEPTH_COLORS = ["#b42318", "#b45309", "#1f4e8c"];

const same = (a: number[], b: number[]) => a.length === b.length && a.every((v, i) => v === b[i]);

/** Her derinlikte, aynı üst gruptaki ortalamaların en büyük aralığı. */
export function meanRanges(r: MultiVariResult): number[] {
  return r.means.map((level, d) => {
    let best = 0;
    const parents = d === 0 ? [[]] : r.means[d - 1].map((g) => g.key);
    for (const pk of parents) {
      const kids = level.filter((g) => same(g.key.slice(0, d), pk)).map((g) => g.mean);
      if (kids.length > 1) best = Math.max(best, maxOf(kids) - minOf(kids));
    }
    return best;
  });
}

export function MultiVariView({
  result: r,
  response,
  copyButton,
}: {
  result: MultiVariResult;
  response: string;
  copyButton?: CopyFactory;
}) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const k = r.factors.length;
  const nPanels = k >= 2 ? r.factors[0].levels.length : 1;
  const slotFactor = k >= 2 ? 1 : 0;
  const nSlots = r.factors[slotFactor].levels.length;
  const nSub = k === 3 ? r.factors[2].levels.length : 1;
  const W = Math.max(520, Math.min(1100, 90 + nPanels * nSlots * Math.max(36, nSub * 16)));
  const H = 380;
  const P = { l: 62, r: 12, t: 14, b: 92 };
  const panelW = (W - P.l - P.r) / nPanels;
  const slotW = panelW / nSlots;
  /** Bir anahtarın (tam ya da önek) yatay konumu: panelin, yuvanın ya da alt yuvanın ortası. */
  const xOf = (key: number[]) => {
    const panel = k >= 2 ? key[0] : 0;
    let x = P.l + panel * panelW;
    if (key.length < (k >= 2 ? 2 : 1)) return x + panelW / 2;
    const slot = key[slotFactor];
    x += slot * slotW;
    if (k === 3 && key.length === 3) return x + ((key[2] + 0.5) / nSub) * slotW * 0.8 + slotW * 0.1;
    return x + slotW / 2;
  };
  const ys = r.points.map((p) => p[1]);
  const lo = minOf(ys);
  const hi = maxOf(ys);
  const pad = (hi - lo) * 0.06 || 1;
  const y = (v: number) => P.t + (1 - (v - (lo - pad)) / (hi - lo + 2 * pad)) * (H - P.t - P.b);
  const title = `${t("mv.title")}: ${response}`;
  const ranges = meanRanges(r);
  // Ortalama çizgileri: her derinlikte, aynı üst gruptaki kardeşler birleştirilir.
  const lines = r.means.map((level, d) => {
    const parents = d === 0 ? [[]] : r.means[d - 1].map((g) => g.key);
    return parents.map((pk) => level.filter((g) => same(g.key.slice(0, d), pk)));
  });
  const legend = [
    [t("mv.points"), "#9ca3af"],
    ...r.factors.map((f, d) => [t("mv.meansOf", { name: f.name }), DEPTH_COLORS[d + (3 - k)]]),
  ];
  return (
    <>
      <p className="muted">
        {t("mv.ranges", {
          list: r.factors.map((f, d) => `${f.name} ${formatNumber(ranges[d], locale, 4)}`).join("; "),
        })}
      </p>
      <figure className="chart">
        <figcaption>
          {title}
          {copyButton && copyButton(() => ref.current!)}
        </figcaption>
        <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={title}>
          <rect width={W} height={H} fill="#ffffff" />
          {niceTicks(lo - pad, hi + pad, 6).map((v) => (
            <g key={v}>
              <line x1={P.l} x2={W - P.r} y1={y(v)} y2={y(v)} stroke="#f0eee9" />
              <text x={P.l - 5} y={y(v) + 3} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
                {formatNumber(v, locale, 4)}
              </text>
            </g>
          ))}
          <text
            x={14}
            y={(P.t + H - P.b) / 2}
            fontSize={10}
            fill="#6b7280"
            fontFamily={FONT}
            textAnchor="middle"
            transform={`rotate(-90 14 ${(P.t + H - P.b) / 2})`}
          >
            {response}
          </text>
          {Array.from({ length: nPanels }, (_, pi) => (
            <g key={pi}>
              <rect x={P.l + pi * panelW} y={P.t} width={panelW} height={H - P.t - P.b} fill="none" stroke="#d8d4cc" />
              {k >= 2 && (
                <text x={P.l + (pi + 0.5) * panelW} y={H - P.b + 34} fontSize={10.5} fill="#1f2a44" fontFamily={FONT} textAnchor="middle" fontWeight={600}>
                  {r.factors[0].levels[pi]}
                </text>
              )}
              {r.factors[slotFactor].levels.map((lev, si) => (
                <text
                  key={si}
                  x={P.l + pi * panelW + (si + 0.5) * slotW}
                  y={H - P.b + 14}
                  fontSize={9.5}
                  fill="#6b7280"
                  fontFamily={FONT}
                  textAnchor="middle"
                >
                  {lev}
                </text>
              ))}
            </g>
          ))}
          <line x1={P.l} x2={W - P.r} y1={y(r.grand_mean)} y2={y(r.grand_mean)} stroke="#6b7280" strokeDasharray="4 4" />
          {r.points.map(([key, v], i) => (
            <circle key={i} cx={xOf(key)} cy={y(v)} r={2.6} fill="#9ca3af" fillOpacity={0.7} />
          ))}
          {lines.map((groups, d) =>
            groups.map((g, gi) => (
              <g key={`${d}-${gi}`}>
                {g.length > 1 && (
                  <polyline
                    points={g.map((m) => `${xOf(m.key)},${y(m.mean)}`).join(" ")}
                    fill="none"
                    stroke={DEPTH_COLORS[d + (3 - k)]}
                    strokeWidth={1.6}
                  />
                )}
                {g.map((m) => (
                  <rect
                    key={m.key.join("-")}
                    x={xOf(m.key) - 3.5}
                    y={y(m.mean) - 3.5}
                    width={7}
                    height={7}
                    fill={DEPTH_COLORS[d + (3 - k)]}
                    transform={d === 0 && k > 1 ? `rotate(45 ${xOf(m.key)} ${y(m.mean)})` : undefined}
                  />
                ))}
              </g>
            )),
          )}
          {legend.map(([label, color], i) => (
            <g key={label} transform={`translate(${P.l + i * 170}, ${H - 14})`}>
              <rect x={0} y={-8} width={8} height={8} fill={color} />
              <text x={13} y={0} fontSize={9.5} fill="#1f2a44" fontFamily={FONT}>
                {label}
              </text>
            </g>
          ))}
          <text x={W - P.r} y={H - 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
            {`--- ${t("mv.grand")} ${formatNumber(r.grand_mean, locale, 4)}`}
          </text>
        </svg>
      </figure>
      {k === 3 && (
        <p className="muted hint">
          {r.factors[2].name}: {r.factors[2].levels.join(", ")}
        </p>
      )}
    </>
  );
}
