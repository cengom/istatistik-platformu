import { useRef } from "react";
import type { CapabilitySpread, LastSubgroup, SpecLimits } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";
import { circlesPath, maxOf, minOf } from "../lib/plot";
import type { CopyFactory } from "./ControlChartView";

const FONT = "-apple-system, Segoe UI, sans-serif";
const INK = "#1f2a44";
const MUTED = "#6b7280";
const SPEC = "#b42318";

/** Son alt grupların tek tek değerleri: her alt grup bir sütun nokta. */
export function LastSubgroupsView({ groups, copyButton }: { groups: LastSubgroup[]; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  if (groups.length === 0) return null;
  const W = 560;
  const H = 240;
  const P = { l: 52, r: 16, t: 14, b: 34 };
  const values = groups.flatMap((g) => g.values);
  const lo = minOf(values);
  const hi = maxOf(values);
  const pad = (hi - lo) * 0.08 || 1;
  const yLo = lo - pad;
  const yHi = hi + pad;
  const step = (W - P.l - P.r) / groups.length;
  const x = (i: number) => P.l + step * (i + 0.5);
  const y = (v: number) => P.t + ((yHi - v) / (yHi - yLo)) * (H - P.t - P.b);
  const points: [number, number][] = groups.flatMap((g, i) => g.values.map((v) => [x(i), y(v)] as [number, number]));
  const yTicks = [0, 0.25, 0.5, 0.75, 1].map((f) => lo + (hi - lo) * f);
  const every = Math.ceil(groups.length / 13);
  return (
    <figure className="chart">
      <figcaption>
        {t("capr.lastTitle", { n: groups.length })}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("capr.lastTitle", { n: groups.length })}>
        <rect width={W} height={H} fill="#ffffff" />
        {yTicks.map((v, i) => (
          <g key={i}>
            <line x1={P.l} x2={W - P.r} y1={y(v)} y2={y(v)} stroke="#efede8" />
            <text x={P.l - 6} y={y(v) + 4} fontSize={10} fill={MUTED} fontFamily={FONT} textAnchor="end">
              {formatNumber(v, locale, 4)}
            </text>
          </g>
        ))}
        {groups.map((g, i) => {
          const gl = minOf(g.values);
          const gh = maxOf(g.values);
          return (
            <g key={g.index}>
              {g.values.length > 1 && <line x1={x(i)} x2={x(i)} y1={y(gl)} y2={y(gh)} stroke="#c9c4ba" />}
              {i % every === 0 && (
                <text x={x(i)} y={H - P.b + 14} fontSize={10} fill={MUTED} fontFamily={FONT} textAnchor="middle">
                  {g.index}
                </text>
              )}
            </g>
          );
        })}
        <path d={circlesPath(points, 2.6)} fill={INK} />
        <text x={(P.l + W - P.r) / 2} y={H - 4} fontSize={10.5} fill={MUTED} fontFamily={FONT} textAnchor="middle">
          {t("capr.lastAxis")}
        </text>
      </svg>
    </figure>
  );
}

/** Yeterlilik grafiği: σ_içi ve σ_genel ile ±3σ aralıkları, spesifikasyon sınırlarıyla. */
export function SpreadView({ spread, spec, copyButton }: { spread: CapabilitySpread; spec: SpecLimits; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const W = 560;
  const H = 150;
  const P = { l: 70, r: 24, t: 26, b: 28 };
  const ends = [...spread.within, ...spread.overall];
  for (const v of [spec.lsl, spec.usl, spec.target]) if (v !== null && v !== undefined) ends.push(v);
  const lo = minOf(ends);
  const hi = maxOf(ends);
  const pad = (hi - lo) * 0.05 || 1;
  const x = (v: number) => P.l + ((v - (lo - pad)) / (hi - lo + 2 * pad)) * (W - P.l - P.r);
  const rows: [string, [number, number], number][] = [
    [t("capr.spreadWithin"), spread.within, P.t + 26],
    [t("capr.spreadOverall"), spread.overall, P.t + 62],
  ];
  const marks: [string, number | null | undefined][] = [
    [t("capr.lsl"), spec.lsl],
    [t("capr.target"), spec.target],
    [t("capr.usl"), spec.usl],
  ];
  return (
    <figure className="chart">
      <figcaption>
        {t("capr.spreadTitle")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("capr.spreadTitle")}>
        <rect width={W} height={H} fill="#ffffff" />
        {marks.map(([label, v]) =>
          v === null || v === undefined ? null : (
            <g key={label}>
              <line x1={x(v)} x2={x(v)} y1={P.t} y2={H - P.b} stroke={SPEC} strokeDasharray={label === t("capr.target") ? "4 3" : undefined} />
              <text x={x(v)} y={P.t - 8} fontSize={10} fill={SPEC} fontFamily={FONT} textAnchor="middle">
                {label}
              </text>
              <text x={x(v)} y={H - P.b + 14} fontSize={10} fill={MUTED} fontFamily={FONT} textAnchor="middle">
                {formatNumber(v, locale, 4)}
              </text>
            </g>
          ),
        )}
        {rows.map(([label, [a, b], cy]) => (
          <g key={label}>
            <text x={P.l - 8} y={cy + 4} fontSize={10.5} fill={INK} fontFamily={FONT} textAnchor="end">
              {label}
            </text>
            <line x1={x(a)} x2={x(b)} y1={cy} y2={cy} stroke={INK} strokeWidth={2} />
            <line x1={x(a)} x2={x(a)} y1={cy - 7} y2={cy + 7} stroke={INK} strokeWidth={2} />
            <line x1={x(b)} x2={x(b)} y1={cy - 7} y2={cy + 7} stroke={INK} strokeWidth={2} />
            <circle cx={x(spread.mean)} cy={cy} r={3.2} fill={INK} />
          </g>
        ))}
      </svg>
    </figure>
  );
}
