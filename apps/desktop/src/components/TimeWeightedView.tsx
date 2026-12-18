import { useRef } from "react";
import type { TimeWeightedResult } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";
import { circlesPath, linePath, MARKER_LIMIT, maxOf, minOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";
const RED = "#b42318";

/** EWMA ya da CUSUM grafiği: değerler, merkez ve (basamaklı) sınırlar. */
function TwPlot({ r, copyButton }: { r: TimeWeightedResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const cusum = r.chart.type === "cusum";
  const W = 700;
  const H = 320;
  const P = { l: 64, r: 110, t: 16, b: 40 };
  const pts = r.points;
  const n = pts.length;
  const ys = pts.flatMap((p) => [p.value, p.lcl, p.ucl, p.lower_value ?? p.value]);
  const lo = minOf(ys);
  const hi = maxOf(ys);
  const d = (hi - lo) * 0.08 || 1;
  const [yl, yh] = [lo - d, hi + d];
  const x = (i: number) => P.l + (n === 1 ? 0.5 : i / (n - 1)) * (W - P.l - P.r);
  const y = (v: number) => P.t + (1 - (v - yl) / (yh - yl)) * (H - P.t - P.b);
  // Basamaklı sınır çizgisi
  const step = (f: (i: number) => number) =>
    pts
      .map((_, i) => {
        const x0 = i === 0 ? x(0) : (x(i - 1) + x(i)) / 2;
        const x1 = i === n - 1 ? x(n - 1) : (x(i) + x(i + 1)) / 2;
        return `${x0},${y(f(i))} ${x1},${y(f(i))}`;
      })
      .join(" ");
  const last = pts[n - 1];
  const series: { values: number[]; color: string; label: string }[] = cusum
    ? [
        { values: pts.map((p) => p.value), color: "#1f2a44", label: "C⁺" },
        { values: pts.map((p) => p.lower_value ?? 0), color: "#1f4e8c", label: "−C⁻" },
      ]
    : [{ values: pts.map((p) => p.value), color: "#1f2a44", label: "EWMA" }];
  return (
    <figure className="chart">
      <figcaption>
        {cusum ? t("tw.cusum") : t("tw.ewma")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("tw.title")}>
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
          {t("tw.sample")}
        </text>
        <line x1={P.l} x2={W - P.r} y1={y(last.center)} y2={y(last.center)} stroke="#2f7d4a" strokeWidth={1.2} />
        <polyline points={step((i) => pts[i].ucl)} fill="none" stroke={RED} strokeWidth={1.2} strokeDasharray="5 4" />
        <polyline points={step((i) => pts[i].lcl)} fill="none" stroke={RED} strokeWidth={1.2} strokeDasharray="5 4" />
        <text x={W - P.r + 6} y={y(last.ucl) + 3} fontSize={9.5} fill={RED} fontFamily={FONT}>
          {cusum ? "H" : t("tw.ucl")} = {formatNumber(last.ucl, locale, 5)}
        </text>
        <text x={W - P.r + 6} y={y(last.lcl) + 3} fontSize={9.5} fill={RED} fontFamily={FONT}>
          {cusum ? "−H" : t("tw.lcl")} = {formatNumber(last.lcl, locale, 5)}
        </text>
        <text x={W - P.r + 6} y={y(last.center) + 3} fontSize={9.5} fill="#2f7d4a" fontFamily={FONT}>
          {cusum ? "0" : `μ₀ = ${formatNumber(last.center, locale, 5)}`}
        </text>
        {series.map((s) => (
          <g key={s.label}>
            <path d={linePath(s.values.map((_, i) => x(i)), s.values.map(y), W)} fill="none" stroke={s.color} strokeWidth={1.3} />
            {s.values.length <= MARKER_LIMIT ? (
              s.values.map((v, i) => {
                const out = v > pts[i].ucl || v < pts[i].lcl;
                return <circle key={i} cx={x(i)} cy={y(v)} r={out ? 3.8 : 2.5} fill={out ? RED : s.color} />;
              })
            ) : (
              <path
                d={circlesPath(
                  s.values.flatMap((v, i) => (v > pts[i].ucl || v < pts[i].lcl ? [[x(i), y(v)] as [number, number]] : [])),
                  2.5,
                )}
                fill={RED}
              />
            )}
          </g>
        ))}
        {cusum &&
          series.map((s, j) => (
            <g key={s.label} transform={`translate(${P.l + j * 90}, ${P.t + 12})`}>
              <line x1={4} x2={22} y1={-3} y2={-3} stroke={s.color} strokeWidth={1.4} />
              <text x={26} y={0} fontSize={9.5} fill="#1f2a44" fontFamily={FONT}>
                {s.label}
              </text>
            </g>
          ))}
      </svg>
    </figure>
  );
}

interface Episode {
  up: boolean;
  /** Kaymanın başladığı tahmini alt grup (1'den). */
  start: number;
  /** Sinyalli alt grup aralıkları (1'den, [ilk, son]). */
  ranges: [number, number][];
}

/**
 * CUSUM sinyallerini yöne göre ardışık bölümlere ayırır. Her bölüm için kayma
 * başlangıcı, ilk sinyaldeki C'nin sıfırdan beri ardışık pozitif kaldığı
 * nokta sayısından kestirilir (tablolu CUSUM'un bilinen yaklaşımı). C
 * arada sıfıra dönmeden yeniden sinyal verirse aynı kaymadır; aralığı eklenir.
 */
export function cusumEpisodes(r: TimeWeightedResult): Episode[] {
  const out: Episode[] = [];
  const open: Record<"up" | "down", [number, number] | null> = { up: null, down: null };
  r.points.forEach((p, i) => {
    const up = p.value > p.ucl;
    const down = p.lower_value !== null && p.lower_value < p.lcl;
    for (const [dir, hit, run] of [
      ["up", up, p.run_upper],
      ["down", down, p.run_lower],
    ] as const) {
      if (!hit) {
        open[dir] = null;
        continue;
      }
      const cur = open[dir];
      if (cur) {
        cur[1] = i + 1;
        continue;
      }
      const start = i + 1 - Math.max(run, 1) + 1;
      const range: [number, number] = [i + 1, i + 1];
      open[dir] = range;
      const same = out.find((e) => e.up === (dir === "up") && e.start === start);
      if (same) same.ranges.push(range);
      else out.push({ up: dir === "up", start, ranges: [range] });
    }
  });
  return out.sort((a, b) => a.ranges[0][0] - b.ranges[0][0]);
}

export function TimeWeightedView({ result: r, copyButton }: { result: TimeWeightedResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const signals = r.points.map((p, i) => (p.signal ? i + 1 : 0)).filter((i) => i > 0);
  const episodes = r.chart.type === "cusum" ? cusumEpisodes(r) : [];
  const params =
    r.chart.type === "ewma"
      ? `λ = ${formatNumber(r.chart.lambda, locale)} · L = ${formatNumber(r.chart.l, locale)}`
      : `k = ${formatNumber(r.chart.k, locale)} · h = ${formatNumber(r.chart.h, locale)}`;
  return (
    <>
      <p className="muted hint">
        {params} · μ₀ = {formatNumber(r.mean, locale, 6)} {r.mean_given ? t("tw.given") : t("tw.estimated")} · σ ={" "}
        {formatNumber(r.sigma, locale, 5)} {r.sigma_given ? t("tw.given") : t("tw.estimated")}
        {r.standardized && ` · ${t("tw.standardized")}`}
      </p>
      <TwPlot r={r} copyButton={copyButton} />
      <p className="muted hint">
        {signals.length === 0
          ? t("tw.noSignal")
          : t("tw.signals", { points: signals.join(", ") })}
        {episodes.length > 0 && (
          <>
            {" "}
            {t("tw.shiftStarts", {
              list: episodes
                .map((e) =>
                  t("tw.episode", {
                    start: e.start,
                    dir: t(e.up ? "tw.up" : "tw.down"),
                    range: e.ranges.map(([a, b]) => (a === b ? String(a) : `${a}–${b}`)).join(", "),
                  }),
                )
                .join("; "),
            })}
          </>
        )}
      </p>
      <p className="muted hint">{t(r.chart.type === "ewma" ? "tw.noteEwma" : "tw.noteCusum")}</p>
    </>
  );
}
