import { useRef } from "react";
import type { Histogram, SpecLimits } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { minOf, maxOf } from "../lib/plot";

const W = 640;
const H = 240;
const PAD = { l: 44, r: 16, t: 22, b: 28 };
const FONT = "-apple-system, Segoe UI, sans-serif";

/** Motorun hesapladığı sınıfları ve normal eğriyi çizer; hesap yapmaz. */
export function HistogramView({
  result: h,
  spec,
  copyButton,
  title,
}: {
  result: Histogram;
  spec?: SpecLimits;
  copyButton?: CopyFactory;
  title?: string;
}) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const marks = spec
    ? ([
        [spec.lsl, t("chart.lslShort")],
        [spec.target, t("chart.targetShort")],
        [spec.usl, t("chart.uslShort")],
      ].filter(([v]) => v !== null) as [number, string][])
    : [];
  const xs = [h.edges[0], h.edges[h.edges.length - 1], ...marks.map(([v]) => v)];
  if (h.normal_curve.length) xs.push(h.normal_curve[0][0], h.normal_curve[h.normal_curve.length - 1][0]);
  const lo = minOf(xs);
  const hi = maxOf(xs);
  const top = Math.max(maxOf(h.counts), maxOf(h.normal_curve.map((p) => p[1]))) * 1.1 || 1;
  const x = (v: number) => PAD.l + ((v - lo) / (hi - lo || 1)) * (W - PAD.l - PAD.r);
  const y = (v: number) => H - PAD.b - (v / top) * (H - PAD.t - PAD.b);
  const curve = h.normal_curve.map(([a, b], i) => `${i ? "L" : "M"}${x(a)},${y(b)}`).join(" ");
  const ticks = [lo, (lo + hi) / 2, hi];
  return (
    <figure className="chart">
      <figcaption>
        {title ?? t("hist.title")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={title ?? t("hist.title")}>
        <rect width={W} height={H} fill="#ffffff" />
        <line x1={PAD.l} x2={W - PAD.r} y1={H - PAD.b} y2={H - PAD.b} stroke="#c9c4ba" />
        {h.counts.map((c, i) => (
          <rect key={i} x={x(h.edges[i]) + 0.5} y={y(c)} width={Math.max(0, x(h.edges[i + 1]) - x(h.edges[i]) - 1)} height={H - PAD.b - y(c)} fill="#9fb3c8" stroke="#5b7290" strokeWidth={0.6}>
            <title>
              [{formatNumber(h.edges[i], locale)}; {formatNumber(h.edges[i + 1], locale)}): {c}
            </title>
          </rect>
        ))}
        {curve && <path d={curve} stroke="#1f2a44" strokeWidth={1.4} fill="none" />}
        {marks.map(([v, name]) => (
          <g key={name}>
            <line x1={x(v)} x2={x(v)} y1={PAD.t - 6} y2={H - PAD.b} stroke={name === t("chart.targetShort") ? "#2f7a4b" : "#b42318"} strokeDasharray="4 3" />
            <text x={x(v)} y={PAD.t - 9} fontSize={10} fill="#374151" fontFamily={FONT} textAnchor="middle">
              {name}
            </text>
          </g>
        ))}
        {[...new Set([0, Math.round(maxOf(h.counts) / 2), maxOf(h.counts)])].map((v) => (
          <text key={v} x={PAD.l - 6} y={y(v) + 4} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="end">
            {v}
          </text>
        ))}
        {ticks.map((v) => (
          <text key={v} x={x(v)} y={H - 8} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {formatNumber(v, locale, 5)}
          </text>
        ))}
      </svg>
      <p className="muted hint">
        N = {h.n} · {t("desc.mean")} = {formatNumber(h.mean, locale)} · {t("desc.stdev")} = {formatNumber(h.std_dev, locale)}
      </p>
    </figure>
  );
}
