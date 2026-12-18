import { useRef } from "react";
import type { ParetoResult, ProbabilityPlot } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { circlesPath, MARKER_LIMIT, maxOf, minOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";

/** Pareto: çubuklar (sol eksen, sayı) ve birikimli yüzde çizgisi (sağ eksen). */
export function ParetoView({ result: r, copyButton }: { result: ParetoResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const W = Math.max(640, 100 + r.bars.length * 64);
  const H = 280;
  const P = { l: 48, r: 44, t: 16, b: 64 };
  const iw = W - P.l - P.r;
  const ih = H - P.t - P.b;
  const bw = iw / r.bars.length;
  const yc = (v: number) => P.t + ih - (v / r.total) * ih; // sol eksen 0..toplam
  const yp = (v: number) => P.t + ih - (v / 100) * ih; // sağ eksen 0..100
  const cx = (i: number) => P.l + bw * (i + 0.5);
  const line = r.bars.map((b, i) => `${i ? "L" : "M"}${cx(i)},${yp(b.cumulative_percent)}`).join(" ");
  const pct = (v: number) => formatNumber(v, locale, 3);
  return (
    <>
      <figure className="chart">
        <figcaption>
          {t("pareto.title")}
          {copyButton && copyButton(() => ref.current!)}
        </figcaption>
        <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("pareto.title")}>
          <rect width={W} height={H} fill="#ffffff" />
          <line x1={P.l} x2={P.l} y1={P.t} y2={P.t + ih} stroke="#c9c4ba" />
          <line x1={P.l + iw} x2={P.l + iw} y1={P.t} y2={P.t + ih} stroke="#c9c4ba" />
          <line x1={P.l} x2={P.l + iw} y1={P.t + ih} y2={P.t + ih} stroke="#c9c4ba" />
          {r.bars.map((b, i) => (
            <g key={b.label}>
              <rect x={P.l + bw * i + 3} y={yc(b.count)} width={bw - 6} height={P.t + ih - yc(b.count)} fill="#9fb3c8" stroke="#5b7290" strokeWidth={0.6}>
                <title>
                  {b.label}: {formatNumber(b.count, locale)} ({pct(b.percent)}%)
                </title>
              </rect>
              <text x={cx(i)} y={P.t + ih + 14} fontSize={10} fill="#374151" fontFamily={FONT} textAnchor="end" transform={`rotate(-35 ${cx(i)} ${P.t + ih + 14})`}>
                {b.label.length > 18 ? `${b.label.slice(0, 17)}…` : b.label}
              </text>
            </g>
          ))}
          <path d={line} stroke="#b45309" strokeWidth={1.5} fill="none" />
          {r.bars.map((b, i) => (
            <circle key={i} cx={cx(i)} cy={yp(b.cumulative_percent)} r={2.5} fill="#b45309" />
          ))}
          {[0, r.total / 2, r.total].map((v) => (
            <text key={`l${v}`} x={P.l - 6} y={yc(v) + 4} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="end">
              {formatNumber(v, locale, 4)}
            </text>
          ))}
          {[0, 50, 80, 100].map((v) => (
            <text key={`r${v}`} x={P.l + iw + 6} y={yp(v) + 4} fontSize={10} fill="#b45309" fontFamily={FONT}>
              {v}%
            </text>
          ))}
          <line x1={P.l} x2={P.l + iw} y1={yp(80)} y2={yp(80)} stroke="#e5d3bf" strokeDasharray="3 3" />
        </svg>
      </figure>
      <table className="result">
        <thead>
          <tr>
            <th>{t("pareto.category")}</th>
            <th>{t("pareto.count")}</th>
            <th>%</th>
            <th>{t("pareto.cumulative")}</th>
          </tr>
        </thead>
        <tbody>
          {r.bars.map((b) => (
            <tr key={b.label}>
              <th>{b.label}</th>
              <td>{formatNumber(b.count, locale)}</td>
              <td>{pct(b.percent)}</td>
              <td>{pct(b.cumulative_percent)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {r.other_categories > 0 && <p className="muted hint">{t("pareto.otherNote", { n: r.other_categories })}</p>}
    </>
  );
}

/** Normal olasılık grafiği: x ekseni veri, y ekseni olasılık (normal ölçek). */
export function ProbabilityView({ result: r, title, copyButton }: { result: ProbabilityPlot; title?: string; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const W = 560;
  const H = 320;
  const P = { l: 48, r: 16, t: 14, b: 30 };
  const zLo = Math.min(-2.6, r.z[0] - 0.2);
  const zHi = Math.max(2.6, r.z[r.z.length - 1] + 0.2);
  const lineX = (z: number) => r.mean + r.std_dev * z;
  const xs = [...r.x, lineX(zLo), lineX(zHi)];
  const xLo = minOf(xs);
  const xHi = maxOf(xs);
  const x = (v: number) => P.l + ((v - xLo) / (xHi - xLo || 1)) * (W - P.l - P.r);
  const y = (z: number) => P.t + ((zHi - z) / (zHi - zLo)) * (H - P.t - P.b);
  const ad = r.test;
  return (
    <figure className="chart">
      <figcaption>
        {title ?? t("prob.title")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={title ?? t("prob.title")}>
        <rect width={W} height={H} fill="#ffffff" />
        {r.ticks.map(([pc, z]) => (
          <g key={pc}>
            <line x1={P.l} x2={W - P.r} y1={y(z)} y2={y(z)} stroke="#efede8" />
            <text x={P.l - 6} y={y(z) + 4} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="end">
              {pc}
            </text>
          </g>
        ))}
        <line x1={x(lineX(zLo))} y1={y(zLo)} x2={x(lineX(zHi))} y2={y(zHi)} stroke="#b42318" strokeWidth={1.2} />
        {r.x.length > MARKER_LIMIT && <path d={circlesPath(r.x.map((v, i) => [x(v), y(r.z[i])]), 2.2)} fill="#1f2a44" />}
        {r.x.length <= MARKER_LIMIT && r.x.map((v, i) => (
          <circle key={i} cx={x(v)} cy={y(r.z[i])} r={2.8} fill="#1f2a44">
            <title>
              {formatNumber(v, locale)} · {formatNumber(r.p[i] * 100, locale, 3)}%
            </title>
          </circle>
        ))}
        {[xLo, (xLo + xHi) / 2, xHi].map((v) => (
          <text key={v} x={x(v)} y={H - 10} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {formatNumber(v, locale, 5)}
          </text>
        ))}
        <text x={12} y={P.t + 4} fontSize={10} fill="#6b7280" fontFamily={FONT}>
          %
        </text>
      </svg>
      <p className="muted hint">
        N = {r.x.length} · {t("desc.mean")} = {formatNumber(r.mean, locale)} · {t("desc.stdev")} = {formatNumber(r.std_dev, locale)} · A² ={" "}
        {formatNumber(ad.statistic, locale, 4)} · {t("hyp.p")} = {formatP(ad.p_value, locale)}
      </p>
      <p className="conclusion">{t(ad.p_value < 0.05 ? "hyp.notNormal" : "hyp.normalOk", { alpha: formatNumber(0.05, locale, 3) })}</p>
    </figure>
  );
}
