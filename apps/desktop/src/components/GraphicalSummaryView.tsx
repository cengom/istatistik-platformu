import { useRef } from "react";
import type { AnalysisSpec, GraphicalSummary, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import { existing, useRemembered } from "../lib/remember";
import { maxOf, minOf } from "../lib/plot";
import type { CopyFactory } from "./ControlChartView";
import { HistogramView } from "./HistogramView";
import { VariablePicker } from "./VariablePicker";

const FONT = "-apple-system, Segoe UI, sans-serif";
const INK = "#1f2a44";
const MUTED = "#6b7280";

export function GraphicalSummaryDialog({ worksheet, onRun, onClose }: { worksheet: Worksheet; onRun: (spec: AnalysisSpec) => void; onClose: () => void }) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [raw, setPicked] = useRemembered<string[]>("graphical_summary", "column", []);
  const picked = existing(raw, numeric);
  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("gsum.title")}</h2>
        <p className="muted hint">{t("gsum.about")}</p>
        <VariablePicker columns={numeric} selected={picked} onChange={setPicked} label={t("dialog.column")} single />
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={picked.length === 0}
            onClick={() => onRun({ kind: "graphical_summary", worksheet: worksheet.id, column: picked[0] })}
          >
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Ortalama ve medyan güven aralıkları ile kutu grafiği tek yatay eksende. */
function IntervalStrip({ r, copyButton }: { r: GraphicalSummary; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const W = 560;
  const H = 150;
  const L = 90;
  const b = r.box_plot;
  const mi = r.median_interval;
  const ends = [b.lower_whisker, b.upper_whisker, ...b.outliers, ...r.mean_interval, ...(mi ? [mi.lower, mi.upper] : [])];
  const lo = minOf(ends);
  const hi = maxOf(ends);
  const pad = (hi - lo) * 0.05 || 1;
  const x = (v: number) => L + ((v - (lo - pad)) / (hi - lo + 2 * pad)) * (W - L - 16);
  const level = formatNumber(r.confidence * 100, locale, 3);
  const row = (label: string, y: number, a: number, c: number, mid: number) => (
    <g>
      <text x={L - 8} y={y + 4} fontSize={10.5} fill={INK} fontFamily={FONT} textAnchor="end">
        {label}
      </text>
      <line x1={x(a)} x2={x(c)} y1={y} y2={y} stroke={INK} strokeWidth={1.8} />
      <line x1={x(a)} x2={x(a)} y1={y - 6} y2={y + 6} stroke={INK} strokeWidth={1.8} />
      <line x1={x(c)} x2={x(c)} y1={y - 6} y2={y + 6} stroke={INK} strokeWidth={1.8} />
      <circle cx={x(mid)} cy={y} r={3.5} fill="#b42318" />
    </g>
  );
  return (
    <figure className="chart">
      <figcaption>
        {t("gsum.intervals", { level })}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("gsum.intervals", { level })}>
        <rect width={W} height={H} fill="#ffffff" />
        {/* Kutu grafiği */}
        <text x={L - 8} y={34} fontSize={10.5} fill={INK} fontFamily={FONT} textAnchor="end">
          {t("box.title")}
        </text>
        <line x1={x(b.lower_whisker)} x2={x(b.q1)} y1={30} y2={30} stroke={INK} />
        <line x1={x(b.q3)} x2={x(b.upper_whisker)} y1={30} y2={30} stroke={INK} />
        <rect x={x(b.q1)} y={20} width={Math.max(1, x(b.q3) - x(b.q1))} height={20} fill="#dbe6f4" stroke="#1f4e8c" />
        <line x1={x(b.median)} x2={x(b.median)} y1={20} y2={40} stroke="#1f4e8c" strokeWidth={2} />
        {b.outliers.map((o, i) => (
          <circle key={i} cx={x(o)} cy={30} r={3} fill="none" stroke="#b42318" />
        ))}
        {row(t("desc.mean"), 72, r.mean_interval[0], r.mean_interval[1], r.summary.mean)}
        {mi && row(t("desc.median"), 102, mi.lower, mi.upper, r.summary.median)}
        <text x={x(lo)} y={H - 10} fontSize={9.5} fill={MUTED} fontFamily={FONT} textAnchor="middle">
          {formatNumber(lo, locale, 4)}
        </text>
        <text x={x(hi)} y={H - 10} fontSize={9.5} fill={MUTED} fontFamily={FONT} textAnchor="middle">
          {formatNumber(hi, locale, 4)}
        </text>
      </svg>
    </figure>
  );
}

export function GraphicalSummaryView({ result: r, copyButton }: { result: GraphicalSummary; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const f = (v: number | null) => formatNumber(v, locale, 5);
  const s = r.summary;
  const level = formatNumber(r.confidence * 100, locale, 3);
  const p = r.normality.p_value;
  const mi = r.median_interval;
  const rows: [string, string][] = [
    ["N", String(s.n)],
    [t("desc.mean"), f(s.mean)],
    [t("desc.stdev"), f(s.std_dev)],
    [t("desc.variance"), f(s.variance)],
    [t("desc.skewness"), f(s.skewness)],
    [t("desc.kurtosis"), f(s.kurtosis)],
    [t("desc.min"), f(s.min)],
    [t("desc.q1"), f(s.q1)],
    [t("desc.median"), f(s.median)],
    [t("desc.q3"), f(s.q3)],
    [t("desc.max"), f(s.max)],
  ];
  return (
    <>
      <div className="gsum">
        <div>
          <HistogramView result={r.histogram} copyButton={copyButton} />
          <IntervalStrip r={r} copyButton={copyButton} />
        </div>
        <div>
          <h4>{t("gsum.normality")}</h4>
          <p className={p < 0.05 ? "conclusion" : "muted"}>
            A² = {formatNumber(r.normality.statistic, locale, 4)} · p = {formatP(p, locale)}
          </p>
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
          <h4>{t("gsum.ciHead", { level })}</h4>
          <table className="result">
            <tbody>
              <tr>
                <th>{t("desc.mean")}</th>
                <td>
                  ({f(r.mean_interval[0])}; {f(r.mean_interval[1])})
                </td>
              </tr>
              <tr>
                <th>{t("desc.median")}</th>
                <td>{mi ? `(${f(mi.lower)}; ${f(mi.upper)})` : "—"}</td>
              </tr>
              <tr>
                <th>{t("desc.stdev")}</th>
                <td>
                  ({f(r.std_dev_interval[0])}; {f(r.std_dev_interval[1])})
                </td>
              </tr>
            </tbody>
          </table>
          <p className="muted hint">{mi ? t("gsum.medianNote", { achieved: formatNumber(mi.achieved * 100, locale, 4) }) : t("gsum.medianNone")}</p>
        </div>
      </div>
    </>
  );
}
