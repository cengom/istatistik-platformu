import { useRef } from "react";
import type { AttributeCapabilityResult } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";
import { AttributeChartView, type CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";
import { minOf, maxOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";
const BLUE = "#1f4e8c";
const RED = "#b42318";
const GREEN = "#2f7d4a";

interface PanelProps {
  title: string;
  xLabel: string;
  yLabel: string;
  points: [number, number][];
  /** Noktaları çizgiyle birleştir. */
  connect: boolean;
  /** Yatay çizgiler: değer, renk, kesikli mi. */
  lines: [number, string, boolean][];
  scale: number;
  W: number;
  H: number;
}

/** Tek panelli küçük grafik (birikimli oran ya da oran – örneklem büyüklüğü). */
function Panel({ title, xLabel, yLabel, points, connect, lines, scale, W, H }: PanelProps) {
  const { locale } = useI18n();
  const P = { l: 54, r: 12, t: 24, b: 40 };
  const xs = points.map((p) => p[0]);
  const ys = [...points.map((p) => p[1] * scale), ...lines.map((l) => l[0] * scale)];
  const pad = (lo: number, hi: number) => {
    const d = (hi - lo) * 0.08 || Math.abs(hi) * 0.1 || 1;
    return [lo - d, hi + d];
  };
  const [xl, xh] = pad(minOf(xs), maxOf(xs));
  const [yl, yh] = pad(minOf(ys), maxOf(ys));
  const x = (v: number) => P.l + ((v - xl) / (xh - xl)) * (W - P.l - P.r);
  const y = (v: number) => P.t + (1 - (v * scale - yl) / (yh - yl)) * (H - P.t - P.b);
  const yt = (v: number) => P.t + (1 - (v - yl) / (yh - yl)) * (H - P.t - P.b);
  return (
    <g>
      <text x={P.l} y={14} fontSize={11} fill="#1f2a44" fontFamily={FONT} fontWeight={600}>
        {title}
      </text>
      <rect x={P.l} y={P.t} width={W - P.l - P.r} height={H - P.t - P.b} fill="none" stroke="#d8d4cc" />
      {niceTicks(yl, yh, 4).map((v) => (
        <g key={`y${v}`}>
          <line x1={P.l} x2={W - P.r} y1={yt(v)} y2={yt(v)} stroke="#f0eee9" />
          <text x={P.l - 5} y={yt(v) + 3} fontSize={9} fill="#6b7280" fontFamily={FONT} textAnchor="end">
            {formatNumber(v, locale, 3)}
          </text>
        </g>
      ))}
      {niceTicks(xl, xh, 5).map((v) => (
        <text key={`x${v}`} x={x(v)} y={H - P.b + 13} fontSize={9} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
          {formatNumber(v, locale, 4)}
        </text>
      ))}
      <text x={(P.l + W - P.r) / 2} y={H - 8} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
        {xLabel}
      </text>
      <text x={12} y={(P.t + H - P.b) / 2} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle" transform={`rotate(-90 12 ${(P.t + H - P.b) / 2})`}>
        {yLabel}
      </text>
      {lines.map(([v, color, dashed], i) => (
        <line key={i} x1={P.l} x2={W - P.r} y1={y(v)} y2={y(v)} stroke={color} strokeWidth={1.2} strokeDasharray={dashed ? "5 4" : undefined} />
      ))}
      {connect && <polyline points={points.map(([a, b]) => `${x(a)},${y(b)}`).join(" ")} fill="none" stroke={BLUE} strokeWidth={1.4} />}
      {points.map(([a, b], i) => (
        <circle key={i} cx={x(a)} cy={y(b)} r={2.6} fill={BLUE} />
      ))}
    </g>
  );
}

export function AttributeCapabilityView({ result: r, copyButton }: { result: AttributeCapabilityResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const binomial = r.distribution === "binomial";
  // Binom oranları yüzde olarak gösterilir.
  const scale = binomial ? 100 : 1;
  const f = (v: number | null, d = 4) => formatNumber(v === null ? null : v * scale, locale, d);
  const pct = Math.round(r.ci.level * 100);
  const rows: [string, string][] = binomial
    ? [
        [t("acap.defectives"), formatNumber(r.total_count, locale)],
        [t("acap.inspected"), formatNumber(r.total_size, locale)],
        [t("acap.pctDefective"), f(r.mean)],
        [t("acap.ci", { pct: String(pct) }), `${f(r.ci.lower)} – ${f(r.ci.upper)}`],
        [t("acap.ppm"), formatNumber(r.ppm, locale, 6)],
        [t("acap.z"), formatNumber(r.process_z, locale, 4)],
        [t("acap.zci", { pct: String(pct) }), `${formatNumber(r.z_lower, locale, 4)} – ${formatNumber(r.z_upper, locale, 4)}`],
        [t("acap.range"), `${f(r.min_rate)} – ${f(r.max_rate)}`],
      ]
    : [
        [t("acap.defects"), formatNumber(r.total_count, locale)],
        [t("acap.units"), formatNumber(r.total_size, locale)],
        [t("acap.dpu"), f(r.mean)],
        [t("acap.ci", { pct: String(pct) }), `${f(r.ci.lower)} – ${f(r.ci.upper)}`],
        [t("acap.rangeDpu"), `${f(r.min_rate)} – ${f(r.max_rate)}`],
      ];
  if (r.target !== null) rows.push([binomial ? t("acap.targetPct") : t("acap.targetDpu"), f(r.target)]);
  const verdict =
    r.target === null || r.ci.lower === null || r.ci.upper === null
      ? null
      : r.ci.upper <= r.target
        ? "acap.meets"
        : r.ci.lower > r.target
          ? "acap.fails"
          : "acap.unclear";
  const W = 310;
  const H = 230;
  const yLabel = binomial ? t("acap.pctDefective") : t("acap.dpu");
  const lines: [number, string, boolean][] = [
    [r.mean, GREEN, false],
    ...(r.target !== null ? ([[r.target, RED, true]] as [number, string, boolean][]) : []),
  ];
  return (
    <>
      <table className="result">
        <tbody>
          {rows.map(([k, v]) => (
            <tr key={k}>
              <th>{k}</th>
              <td>{v}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {verdict && <p className="muted hint">{t(verdict)}</p>}
      <p className="muted hint">{t(binomial ? "acap.noteBinomial" : "acap.notePoisson")}</p>
      <AttributeChartView result={r.chart} copyButton={copyButton} />
      <figure className="chart">
        <figcaption>
          {t("acap.diagnostics")}
          {copyButton && copyButton(() => ref.current!)}
        </figcaption>
        <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={2 * W} height={H} viewBox={`0 0 ${2 * W} ${H}`} role="img" aria-label={t("acap.diagnostics")}>
          <rect width={2 * W} height={H} fill="#ffffff" />
          <Panel
            title={t("acap.cumulative")}
            xLabel={t("acap.sample")}
            yLabel={yLabel}
            points={r.cumulative.map((v, i) => [i + 1, v])}
            connect
            lines={lines}
            scale={scale}
            W={W}
            H={H}
          />
          <g transform={`translate(${W}, 0)`}>
            <Panel title={t("acap.rateVsSize")} xLabel={t("acap.sampleSize")} yLabel={yLabel} points={r.rates} connect={false} lines={lines} scale={scale} W={W} H={H} />
          </g>
        </svg>
      </figure>
      <p className="muted hint">{t("acap.diagNote")}</p>
    </>
  );
}
