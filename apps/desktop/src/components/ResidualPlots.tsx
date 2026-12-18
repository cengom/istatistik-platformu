import { useRef } from "react";
import type { Diagnostics } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { circlesPath, linePath, MARKER_LIMIT, maxOf, minOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";
const DOT = "#1f2a44";
const SIGNAL = "#b42318";

interface Panel {
  x0: number;
  y0: number;
  w: number;
  h: number;
}

/** [lo, hi] aralığında yaklaşık `count` adet "yuvarlak" eksen değeri (1, 2, 5 × 10^k adımlı). */
export function niceTicks(lo: number, hi: number, count = 5): number[] {
  if (!(hi > lo)) return [lo];
  const raw = (hi - lo) / count;
  const mag = Math.pow(10, Math.floor(Math.log10(raw)));
  const f = raw / mag;
  const step = (f < 1.5 ? 1 : f < 3 ? 2 : f < 7 ? 5 : 10) * mag;
  const out: number[] = [];
  for (let v = Math.ceil(lo / step) * step; v <= hi + step * 1e-9; v += step) out.push(Math.abs(v) < step * 1e-9 ? 0 : v);
  return out;
}

/** Bir panelin eksen ölçekleri: veri aralığına %8 pay eklenir. */
function scales(p: Panel, xs: number[], ys: number[]) {
  const pad = (lo: number, hi: number) => {
    const d = (hi - lo) * 0.08 || 1;
    return [lo - d, hi + d];
  };
  const [xl, xh] = pad(minOf(xs), maxOf(xs));
  const [yl, yh] = pad(minOf(ys), maxOf(ys));
  return {
    x: (v: number) => p.x0 + ((v - xl) / (xh - xl)) * p.w,
    y: (v: number) => p.y0 + p.h - ((v - yl) / (yh - yl)) * p.h,
    xl,
    xh,
    yl,
    yh,
  };
}

/**
 * Dörtlü artık grafiği: normal olasılık, uydurulan değere karşı, histogram,
 * gözlem sırasına karşı. Tüm panellerde standartlaştırılmış artık kullanılır.
 */
export function ResidualPlots({
  fitted,
  diagnostics: d,
  copyButton,
}: {
  fitted: number[];
  diagnostics: Diagnostics | null | undefined;
  copyButton?: CopyFactory;
}) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  if (!d) return null;
  const W = 760;
  const H = 520;
  const pw = 300;
  const ph = 170;
  const panels: Panel[] = [
    { x0: 60, y0: 34, w: pw, h: ph },
    { x0: 440, y0: 34, w: pw, h: ph },
    { x0: 60, y0: 300, w: pw, h: ph },
    { x0: 440, y0: 300, w: pw, h: ph },
  ];
  const sr = d.standardized;
  const big = (i: number) => Math.abs(sr[i]) > 2;
  const order = sr.map((_, i) => i + 1);

  const frame = (p: Panel, title: string, xLabel: string, yLabel: string, s: ReturnType<typeof scales>) => (
    <g>
      <rect x={p.x0} y={p.y0} width={p.w} height={p.h} fill="none" stroke="#d8d4cc" />
      <text x={p.x0 + p.w / 2} y={p.y0 - 10} fontSize={11.5} fill="#1f2a44" fontFamily={FONT} textAnchor="middle">
        {title}
      </text>
      <text x={p.x0 + p.w / 2} y={p.y0 + p.h + 30} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
        {xLabel}
      </text>
      <text
        x={p.x0 - 40}
        y={p.y0 + p.h / 2}
        fontSize={10}
        fill="#6b7280"
        fontFamily={FONT}
        textAnchor="middle"
        transform={`rotate(-90 ${p.x0 - 40} ${p.y0 + p.h / 2})`}
      >
        {yLabel}
      </text>
      {niceTicks(s.xl, s.xh).map((v) => (
        <g key={`x${v}`}>
          <line x1={s.x(v)} x2={s.x(v)} y1={p.y0 + p.h} y2={p.y0 + p.h + 3} stroke="#9ca3af" />
          <text x={s.x(v)} y={p.y0 + p.h + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {formatNumber(v, locale, 4)}
          </text>
        </g>
      ))}
      {niceTicks(s.yl, s.yh, 4).map((v) => (
        <g key={`y${v}`}>
          <line x1={p.x0 - 3} x2={p.x0} y1={s.y(v)} y2={s.y(v)} stroke="#9ca3af" />
          <text x={p.x0 - 5} y={s.y(v) + 3} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
            {formatNumber(v, locale, 4)}
          </text>
        </g>
      ))}
    </g>
  );

  const scatter = (xs: number[], ys: number[], s: ReturnType<typeof scales>) =>
    xs.length > MARKER_LIMIT ? (
      <>
        <path d={circlesPath(xs.flatMap((x, i) => (big(i) ? [] : [[s.x(x), s.y(ys[i])] as [number, number]])), 2)} fill={DOT} />
        <path d={circlesPath(xs.flatMap((x, i) => (big(i) ? [[s.x(x), s.y(ys[i])] as [number, number]] : [])), 3)} fill={SIGNAL} />
      </>
    ) : xs.map((x, i) => (
      <circle key={i} cx={s.x(x)} cy={s.y(ys[i])} r={big(i) ? 3.4 : 2.6} fill={big(i) ? SIGNAL : DOT}>
        <title>
          {t("reg.obs")} {i + 1}: {formatNumber(ys[i], locale, 4)}
        </title>
      </circle>
    ));

  // 1) Normal olasılık: x = standart artık, y = normal skor
  const s1 = scales(panels[0], sr, d.normal_scores);
  const zl = Math.max(s1.yl, s1.xl, -3);
  const zh = Math.min(s1.yh, s1.xh, 3);
  // 2) Uydurulana karşı
  const s2 = scales(panels[1], fitted, sr);
  // 4) Sıraya karşı
  const s4 = scales(panels[3], order, sr);
  // 3) Histogram
  const hist = d.histogram;
  const p3 = panels[2];
  const maxCount = hist ? Math.max(maxOf(hist.counts), 1) : 1;
  const e0 = hist ? hist.edges[0] : 0;
  const e1 = hist ? hist.edges[hist.edges.length - 1] : 1;
  const hx = (v: number) => p3.x0 + ((v - e0) / (e1 - e0 || 1)) * p3.w;
  const hy = (c: number) => p3.y0 + p3.h - (c / (maxCount * 1.1)) * p3.h;

  return (
    <figure className="chart">
      <figcaption>
        {t("reg.residualPlots")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("reg.residualPlots")}>
        <rect width={W} height={H} fill="#ffffff" />
        {frame(panels[0], t("reg.plot.normal"), t("reg.stdResidual"), t("reg.normalScore"), s1)}
        <line x1={s1.x(zl)} y1={s1.y(zl)} x2={s1.x(zh)} y2={s1.y(zh)} stroke={SIGNAL} strokeWidth={1} />
        {scatter(sr, d.normal_scores, s1)}

        {frame(panels[1], t("reg.plot.fitted"), t("reg.fitted"), t("reg.stdResidual"), s2)}
        <line x1={panels[1].x0} x2={panels[1].x0 + pw} y1={s2.y(0)} y2={s2.y(0)} stroke="#9ca3af" strokeDasharray="3 3" />
        {scatter(fitted, sr, s2)}

        <g>
          <rect x={p3.x0} y={p3.y0} width={p3.w} height={p3.h} fill="none" stroke="#d8d4cc" />
          <text x={p3.x0 + p3.w / 2} y={p3.y0 - 10} fontSize={11.5} fill="#1f2a44" fontFamily={FONT} textAnchor="middle">
            {t("reg.plot.histogram")}
          </text>
          <text x={p3.x0 + p3.w / 2} y={p3.y0 + p3.h + 30} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {t("reg.stdResidual")}
          </text>
          {hist &&
            hist.counts.map((c, i) => (
              <rect
                key={i}
                x={hx(hist.edges[i]) + 1}
                y={hy(c)}
                width={Math.max(0, hx(hist.edges[i + 1]) - hx(hist.edges[i]) - 2)}
                height={p3.y0 + p3.h - hy(c)}
                fill="#9fb3c8"
                stroke="#5b7290"
                strokeWidth={0.5}
              />
            ))}
          {hist &&
            niceTicks(e0, e1).map((v) => (
              <g key={v}>
                <line x1={hx(v)} x2={hx(v)} y1={p3.y0 + p3.h} y2={p3.y0 + p3.h + 3} stroke="#9ca3af" />
                <text x={hx(v)} y={p3.y0 + p3.h + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
                  {formatNumber(v, locale, 4)}
                </text>
              </g>
            ))}
          <text x={p3.x0 - 4} y={hy(maxCount) + 4} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
            {maxCount}
          </text>
        </g>

        {frame(panels[3], t("reg.plot.order"), t("reg.obsOrder"), t("reg.stdResidual"), s4)}
        <line x1={panels[3].x0} x2={panels[3].x0 + pw} y1={s4.y(0)} y2={s4.y(0)} stroke="#9ca3af" strokeDasharray="3 3" />
        <path
          d={linePath(order.map((o) => s4.x(o)), sr.map((v) => s4.y(v)), pw)}
          fill="none"
          stroke="#9ca3af"
          strokeWidth={0.8}
        />
        {scatter(order, sr, s4)}
      </svg>
    </figure>
  );
}
