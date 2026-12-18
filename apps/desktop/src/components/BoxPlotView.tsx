import { useRef } from "react";
import type { BoxStats } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";
import { minOf, maxOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";

export function BoxPlotView({ boxes, title, copyButton }: { boxes: BoxStats[]; title: string; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const P = { l: 62, r: 16, t: 14, b: 56 };
  const W = Math.max(360, P.l + P.r + Math.max(48, Math.min(110, 560 / boxes.length)) * boxes.length);
  // Kutular çizim alanını eşit paylaşır (tek kutu ortada durur).
  const slot = (W - P.l - P.r) / boxes.length;
  const H = 340;
  const lo = minOf(boxes.map((b) => b.min));
  const hi = maxOf(boxes.map((b) => b.max));
  const d = (hi - lo) * 0.06 || 1;
  const [yl, yh] = [lo - d, hi + d];
  const y = (v: number) => P.t + (1 - (v - yl) / (yh - yl)) * (H - P.t - P.b);
  const cx = (i: number) => P.l + slot * (i + 0.5);
  const bw = Math.min(slot * 0.5, 60);
  const f = (v: number) => formatNumber(v, locale, 5);
  return (
    <>
      <figure className="chart">
        <figcaption>
          {title}
          {copyButton && copyButton(() => ref.current!)}
        </figcaption>
        <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={title}>
          <rect width={W} height={H} fill="#ffffff" />
          <rect x={P.l} y={P.t} width={W - P.l - P.r} height={H - P.t - P.b} fill="none" stroke="#d8d4cc" />
          {niceTicks(yl, yh, 6).map((v) => (
            <g key={`y${v}`}>
              <line x1={P.l} x2={W - P.r} y1={y(v)} y2={y(v)} stroke="#f0eee9" />
              <text x={P.l - 5} y={y(v) + 3} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
                {formatNumber(v, locale, 4)}
              </text>
            </g>
          ))}
          {boxes.map((b, i) => (
            <g key={i}>
              <title>
                {`${b.label} · N = ${b.n} · Q1 = ${f(b.q1)} · ${t("desc.median")} = ${f(b.median)} · Q3 = ${f(b.q3)}`}
              </title>
              <line x1={cx(i)} x2={cx(i)} y1={y(b.upper_whisker)} y2={y(b.q3)} stroke="#1f2a44" />
              <line x1={cx(i)} x2={cx(i)} y1={y(b.q1)} y2={y(b.lower_whisker)} stroke="#1f2a44" />
              <line x1={cx(i) - bw / 4} x2={cx(i) + bw / 4} y1={y(b.upper_whisker)} y2={y(b.upper_whisker)} stroke="#1f2a44" />
              <line x1={cx(i) - bw / 4} x2={cx(i) + bw / 4} y1={y(b.lower_whisker)} y2={y(b.lower_whisker)} stroke="#1f2a44" />
              <rect x={cx(i) - bw / 2} y={y(b.q3)} width={bw} height={Math.max(1, y(b.q1) - y(b.q3))} fill="#dbe6f4" stroke="#1f4e8c" />
              <line x1={cx(i) - bw / 2} x2={cx(i) + bw / 2} y1={y(b.median)} y2={y(b.median)} stroke="#1f4e8c" strokeWidth={2} />
              <path d={`M${cx(i)},${y(b.mean) - 4} l4,4 l-4,4 l-4,-4 z`} fill="#b42318" />
              {b.outliers.map((o, k) => (
                <circle key={k} cx={cx(i)} cy={y(o)} r={3} fill="none" stroke="#b42318" strokeWidth={1.3}>
                  <title>{f(o)}</title>
                </circle>
              ))}
              <text x={cx(i)} y={H - P.b + 15} fontSize={10} fill="#1f2a44" fontFamily={FONT} textAnchor="middle">
                {b.label.length > 14 ? `${b.label.slice(0, 13)}…` : b.label}
              </text>
            </g>
          ))}
          <g transform={`translate(${P.l}, ${H - 12})`}>
            <path d="M6,-7 l4,4 l-4,4 l-4,-4 z" fill="#b42318" />
            <text x={16} y={0} fontSize={9.5} fill="#1f2a44" fontFamily={FONT}>
              {t("box.mean")}
            </text>
            <circle cx={96} cy={-3} r={3} fill="none" stroke="#b42318" strokeWidth={1.3} />
            <text x={104} y={0} fontSize={9.5} fill="#1f2a44" fontFamily={FONT}>
              {t("box.outlier")}
            </text>
          </g>
        </svg>
      </figure>
      <table className="result">
        <thead>
          <tr>
            <th />
            <th>N</th>
            <th>{t("box.mean")}</th>
            <th>{t("desc.min")}</th>
            <th>{t("desc.q1")}</th>
            <th>{t("desc.median")}</th>
            <th>{t("desc.q3")}</th>
            <th>{t("desc.max")}</th>
            <th>{t("box.whiskers")}</th>
            <th>{t("box.outliers")}</th>
          </tr>
        </thead>
        <tbody>
          {boxes.map((b, i) => (
            <tr key={i}>
              <th>{b.label}</th>
              <td>{b.n}</td>
              <td>{f(b.mean)}</td>
              <td>{f(b.min)}</td>
              <td>{f(b.q1)}</td>
              <td>{f(b.median)}</td>
              <td>{f(b.q3)}</td>
              <td>{f(b.max)}</td>
              <td>
                {f(b.lower_whisker)} / {f(b.upper_whisker)}
              </td>
              <td>{b.outliers.length === 0 ? "—" : b.outliers.map(f).join("; ")}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="muted hint">{t("box.note")}</p>
    </>
  );
}
