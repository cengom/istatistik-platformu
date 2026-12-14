import { useRef, type ReactNode } from "react";
import type { AttributeChartResult, ChartSeries, ControlChartResult } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";

const W = 720;
const H = 200;
const PAD = { l: 56, r: 92, t: 12, b: 24 };

/** Motorun hesapladığı noktaları ve sınırları çizer; hiçbir hesap yapmaz. */
/** Merkez çizgisinin simgesi, grafiğin türüne göre. */
const CENTER_SYMBOL: Record<ChartSeries["kind"], string> = {
  individuals: "x̄",
  mean: "x̿",
  moving_range: "MR̄",
  range: "R̄",
  std_dev: "s̄",
  proportion: "p̄",
  defectives: "np̄",
  defects: "c̄",
  defects_per_unit: "ū",
};

export type CopyFactory = (svg: () => SVGSVGElement) => ReactNode;

function SeriesPlot({ series, copyButton }: { series: ChartSeries; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const svgRef = useRef<SVGSVGElement>(null);
  const pts = series.points;
  const vals = pts.flatMap((p) => [p.value, p.ucl, p.lcl, p.center]).filter((v): v is number => v !== null);
  let lo = Math.min(...vals);
  let hi = Math.max(...vals);
  const pad = (hi - lo) * 0.08 || 1;
  lo -= pad;
  hi += pad;
  const iw = W - PAD.l - PAD.r;
  const ih = H - PAD.t - PAD.b;
  const x = (i: number) => PAD.l + (pts.length === 1 ? iw / 2 : (i * iw) / (pts.length - 1));
  const y = (v: number) => PAD.t + ((hi - v) / (hi - lo)) * ih;

  // Sınırlar alt grup büyüklüğüne göre değişebilir: basamaklı çizgi.
  const stepLine = (get: (i: number) => number | null) => {
    let d = "";
    let pen = false;
    pts.forEach((_, i) => {
      const v = get(i);
      if (v === null) {
        pen = false;
        return;
      }
      const x0 = i === 0 ? x(0) : (x(i - 1) + x(i)) / 2;
      const x1 = i === pts.length - 1 ? x(i) : (x(i) + x(i + 1)) / 2;
      d += `${pen ? "L" : "M"}${x0},${y(v)} L${x1},${y(v)} `;
      pen = true;
    });
    return d;
  };

  const line = pts
    .map((p, i) => (p.value === null ? null : `${x(i)},${y(p.value)}`))
    .reduce<string>((acc, s, i, arr) => (s === null ? acc : acc + (i > 0 && arr[i - 1] !== null ? " L" : " M") + s), "");

  const last = pts[pts.length - 1];
  const label = (v: number | null, name: string) =>
    v === null ? null : (
      <text x={W - PAD.r + 6} y={y(v) + 4} fontSize={10} fill="#6b7280" fontFamily="-apple-system, Segoe UI, sans-serif">
        {name} = {formatNumber(v, locale, 5)}
      </text>
    );

  return (
    <figure className="chart">
      <figcaption>
        {t(`chart.${series.kind}` as MessageKey)}
        {copyButton && copyButton(() => svgRef.current!)}
      </figcaption>
      <svg ref={svgRef} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t(`chart.${series.kind}` as MessageKey)}>
        <rect width={W} height={H} fill="#ffffff" />
        <line x1={PAD.l} x2={PAD.l} y1={PAD.t} y2={H - PAD.b} stroke="#e2dfd8" />
        {[lo + pad, (lo + hi) / 2, hi - pad].map((v) => (
          <text key={v} x={PAD.l - 6} y={y(v) + 4} fontSize={10} fill="#6b7280" fontFamily="-apple-system, Segoe UI, sans-serif" textAnchor="end">
            {formatNumber(v, locale, 4)}
          </text>
        ))}
        <path d={stepLine((i) => pts[i].ucl)} stroke="#b42318" strokeWidth={1} fill="none" strokeDasharray="4 3" />
        <path d={stepLine((i) => pts[i].lcl)} stroke="#b42318" strokeWidth={1} fill="none" strokeDasharray="4 3" />
        <path d={stepLine((i) => pts[i].center)} stroke="#2f7a4b" strokeWidth={1} fill="none" />
        <path d={line} stroke="#1f2a44" strokeWidth={1.2} fill="none" />
        {pts.map((p, i) =>
          p.value === null ? null : (
            <circle key={i} cx={x(i)} cy={y(p.value)} r={p.failed_tests.length ? 4 : 2.5} fill={p.failed_tests.length ? "#b42318" : "#1f2a44"}>
              <title>
                {i + 1}: {formatNumber(p.value, locale)}
                {p.failed_tests.length ? ` (test ${p.failed_tests.join(", ")})` : ""}
              </title>
            </circle>
          ),
        )}
        {pts.map((p, i) =>
          p.failed_tests.length && p.value !== null ? (
            <text key={`f${i}`} x={x(i)} y={y(p.value) - 7} fontSize={10} fontWeight={600} fill="#b42318" fontFamily="-apple-system, Segoe UI, sans-serif" textAnchor="middle">
              {p.failed_tests[0]}
            </text>
          ) : null,
        )}
        {[0, Math.floor((pts.length - 1) / 2), pts.length - 1].map((i) => (
          <text key={`x${i}`} x={x(i)} y={H - 6} fontSize={10} fill="#6b7280" fontFamily="-apple-system, Segoe UI, sans-serif" textAnchor="middle">
            {i + 1}
          </text>
        ))}
        {label(last.ucl, t("chart.ucl"))}
        {label(last.center, CENTER_SYMBOL[series.kind])}
        {label(last.lcl, t("chart.lcl"))}
      </svg>
    </figure>
  );
}

function Failures({ series }: { series: ChartSeries }) {
  const { t } = useI18n();
  const byTest = new Map<number, number[]>();
  series.points.forEach((p, i) => p.failed_tests.forEach((k) => byTest.set(k, [...(byTest.get(k) ?? []), i + 1])));
  if (byTest.size === 0) return null;
  return (
    <ul className="failures">
      <li className="muted">{t(`chart.${series.kind}` as MessageKey)}</li>
      {[...byTest.entries()]
        .sort((a, b) => a[0] - b[0])
        .map(([k, pts]) => (
          <li key={k}>{t("chart.failedAt", { test: k, desc: t(`test.${k}` as MessageKey), points: pts.join(", ") })}</li>
        ))}
    </ul>
  );
}

export function ControlChartView({ result, copyButton }: { result: ControlChartResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const anyFail = [result.location, result.dispersion].some((s) => s.points.some((p) => p.failed_tests.length));
  return (
    <>
      <p className="muted">
        {CENTER_SYMBOL[result.location.kind]} = {formatNumber(result.mean, locale)}
        {result.mean_given ? ` (${t("chart.given")})` : ""} · {t("chart.sigma")} = {formatNumber(result.sigma, locale)}
        {result.sigma_given ? ` (${t("chart.given")})` : ""}
      </p>
      <SeriesPlot series={result.location} copyButton={copyButton} />
      <SeriesPlot series={result.dispersion} copyButton={copyButton} />
      <h4>{t("chart.failures")}</h4>
      {anyFail ? (
        <>
          <Failures series={result.location} />
          <Failures series={result.dispersion} />
        </>
      ) : (
        <p>{t("chart.noFailures")}</p>
      )}
    </>
  );
}

export function AttributeChartView({ result, copyButton }: { result: AttributeChartResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const s = result.series;
  const varying = new Set(s.points.map((p) => p.size)).size > 1;
  const anyFail = s.points.some((p) => p.failed_tests.length);
  const sym = result.chart === "np" ? "p̄" : CENTER_SYMBOL[s.kind];
  return (
    <>
      <p className="muted">
        {sym} = {formatNumber(result.center, locale)} ·{" "}
        {t("attr.totals", { count: formatNumber(result.total_count, locale), size: formatNumber(result.total_size, locale) })}
        {varying ? ` · ${t("attr.varying")}` : ""}
      </p>
      <SeriesPlot series={s} copyButton={copyButton} />
      <h4>{t("chart.failures")}</h4>
      {anyFail ? <Failures series={s} /> : <p>{t("chart.noFailures")}</p>}
    </>
  );
}
