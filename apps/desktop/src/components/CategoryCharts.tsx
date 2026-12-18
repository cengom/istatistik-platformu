import { useRef } from "react";
import type { AnalysisSpec, CategoryChart, CategoryStatistic, Worksheet } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";
import { existing, useRemembered } from "../lib/remember";
import { maxOf, minOf } from "../lib/plot";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";

const FONT = "-apple-system, Segoe UI, sans-serif";
const INK = "#1f2a44";
const MUTED = "#6b7280";
const BAR = "#4f7cb8";
const SERIES = ["#1f4e8c", "#c2410c", "#15803d", "#7c3aed", "#b42318", "#0e7490", "#a16207", "#be185d", "#4b5563", "#65a30d"];

export type CategoryKind = "bar_chart" | "pie_chart";

interface DialogProps {
  kind: CategoryKind;
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Çubuk / pasta grafiği: kategori sütunu, isteğe bağlı değer sütunu ve özet. */
export function CategoryChartDialog({ kind, worksheet, onRun, onClose }: DialogProps) {
  const { t } = useI18n();
  const categorical = worksheet.columns.filter((c) => c.data.type !== "date");
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [catRaw, setCat] = useRemembered(kind, "category", "");
  const [valRaw, setVal] = useRemembered(kind, "value", "");
  const [stat, setStat] = useRemembered<CategoryStatistic>(kind, "statistic", "count");
  const category = existing([catRaw], categorical)[0] ?? "";
  const value = existing([valRaw], numeric).filter((v) => v !== category)[0] ?? "";
  const statistic: CategoryStatistic = value === "" ? "count" : kind === "pie_chart" ? "sum" : stat === "count" ? "sum" : stat;
  const run = () => {
    const v = value || null;
    onRun(
      kind === "bar_chart"
        ? { kind, worksheet: worksheet.id, category, value: v, statistic }
        : { kind, worksheet: worksheet.id, category, value: v },
    );
  };
  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t(kind === "bar_chart" ? "bar.title" : "pie.title")}</h2>
        <div className="field-row">
          <label className="field">
            <span>{t("bar.category")}</span>
            <select value={category} onChange={(e) => setCat(e.target.value)}>
              <option value="">—</option>
              {categorical.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>{t("bar.value")}</span>
            <select value={value} onChange={(e) => setVal(e.target.value)}>
              <option value="">{t("bar.noValue")}</option>
              {numeric
                .filter((c) => c.id !== category)
                .map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
            </select>
          </label>
          {kind === "bar_chart" && value !== "" && (
            <label className="field">
              <span>{t("bar.statistic")}</span>
              <select value={statistic} onChange={(e) => setStat(e.target.value as CategoryStatistic)}>
                <option value="sum">{t("bar.stat.sum")}</option>
                <option value="mean">{t("bar.stat.mean")}</option>
              </select>
            </label>
          )}
        </div>
        <p className="muted hint">{t(kind === "bar_chart" ? "bar.hint" : "pie.hint")}</p>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button className="primary" disabled={category === ""} onClick={run}>
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}

const short = (s: string, n = 14) => (s.length > n ? `${s.slice(0, n - 1)}…` : s);

function SummaryTable({ r }: { r: CategoryChart }) {
  const { t, locale } = useI18n();
  return (
    <table className="result">
      <thead>
        <tr>
          <th>{t("bar.categoryHead")}</th>
          <th>N</th>
          <th>{t(`bar.stat.${r.statistic}` as MessageKey)}</th>
          {r.statistic !== "mean" && <th>%</th>}
        </tr>
      </thead>
      <tbody>
        {r.categories.map((c) => (
          <tr key={c.label}>
            <th>{c.label}</th>
            <td>{c.n}</td>
            <td>{formatNumber(c.value, locale, 6)}</td>
            {r.statistic !== "mean" && <td>{formatNumber(c.percent ?? null, locale, 4)}</td>}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export function BarChartView({ result: r, title, copyButton }: { result: CategoryChart; title: string; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const k = r.categories.length;
  const P = { l: 62, r: 16, t: 14, b: 48 };
  const W = Math.max(360, P.l + P.r + Math.max(28, Math.min(90, 600 / k)) * k);
  const H = 320;
  const vals = r.categories.map((c) => c.value);
  const lo = Math.min(0, minOf(vals));
  const hi = Math.max(0, maxOf(vals));
  const pad = (hi - lo) * 0.06 || 1;
  const [yl, yh] = [lo < 0 ? lo - pad : 0, hi + pad];
  const y = (v: number) => P.t + (1 - (v - yl) / (yh - yl)) * (H - P.t - P.b);
  const slot = (W - P.l - P.r) / k;
  const bw = Math.min(slot * 0.7, 64);
  const x = (i: number) => P.l + slot * (i + 0.5);
  return (
    <>
      <figure className="chart">
        <figcaption>
          {title}
          {copyButton && copyButton(() => ref.current!)}
        </figcaption>
        <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={title}>
          <rect width={W} height={H} fill="#ffffff" />
          {niceTicks(yl, yh, 6).map((v) => (
            <g key={`y${v}`}>
              <line x1={P.l} x2={W - P.r} y1={y(v)} y2={y(v)} stroke="#f0eee9" />
              <text x={P.l - 5} y={y(v) + 3} fontSize={9.5} fill={MUTED} fontFamily={FONT} textAnchor="end">
                {formatNumber(v, locale, 4)}
              </text>
            </g>
          ))}
          <line x1={P.l} x2={W - P.r} y1={y(0)} y2={y(0)} stroke="#9ca3af" />
          {r.categories.map((c, i) => (
            <g key={c.label}>
              <rect x={x(i) - bw / 2} y={Math.min(y(c.value), y(0))} width={bw} height={Math.max(1, Math.abs(y(0) - y(c.value)))} fill={BAR}>
                <title>{`${c.label}: ${formatNumber(c.value, locale, 6)}`}</title>
              </rect>
              <text x={x(i)} y={H - P.b + 15} fontSize={10} fill={INK} fontFamily={FONT} textAnchor="middle">
                {short(c.label, Math.max(4, Math.floor(slot / 6)))}
              </text>
            </g>
          ))}
          <text x={12} y={(P.t + H - P.b) / 2} fontSize={10.5} fill={INK} fontFamily={FONT} textAnchor="middle" transform={`rotate(-90 12 ${(P.t + H - P.b) / 2})`}>
            {t(`bar.stat.${r.statistic}` as MessageKey)}
          </text>
        </svg>
      </figure>
      <SummaryTable r={r} />
    </>
  );
}

export function PieChartView({ result: r, title, copyButton }: { result: CategoryChart; title: string; copyButton?: CopyFactory }) {
  const { locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const W = 560;
  const H = 300;
  const cx = 150;
  const cy = 150;
  const R = 120;
  const total = r.categories.reduce((a, c) => a + c.value, 0);
  let angle = -Math.PI / 2;
  const slices = r.categories.map((c, i) => {
    const frac = total > 0 ? c.value / total : 0;
    const a0 = angle;
    const a1 = angle + frac * 2 * Math.PI;
    angle = a1;
    const large = a1 - a0 > Math.PI ? 1 : 0;
    const p0 = [cx + R * Math.cos(a0), cy + R * Math.sin(a0)];
    const p1 = [cx + R * Math.cos(a1), cy + R * Math.sin(a1)];
    const d =
      frac >= 0.999999
        ? `M${cx - R},${cy}a${R},${R} 0 1,0 ${2 * R},0a${R},${R} 0 1,0 ${-2 * R},0`
        : `M${cx},${cy}L${p0[0]},${p0[1]}A${R},${R} 0 ${large},1 ${p1[0]},${p1[1]}Z`;
    return { c, d, color: SERIES[i % SERIES.length] };
  });
  return (
    <>
      <figure className="chart">
        <figcaption>
          {title}
          {copyButton && copyButton(() => ref.current!)}
        </figcaption>
        <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={title}>
          <rect width={W} height={H} fill="#ffffff" />
          {slices.map((s) => (
            <path key={s.c.label} d={s.d} fill={s.color} stroke="#ffffff" strokeWidth={1.5}>
              <title>{`${s.c.label}: ${formatNumber(s.c.percent ?? null, locale, 4)}%`}</title>
            </path>
          ))}
          {slices.slice(0, 16).map((s, i) => (
            <g key={s.c.label} transform={`translate(300, ${30 + i * 16})`}>
              <rect x={0} y={-9} width={10} height={10} fill={s.color} />
              <text x={16} y={0} fontSize={10.5} fill={INK} fontFamily={FONT}>
                {`${short(s.c.label, 22)} (${formatNumber(s.c.percent ?? null, locale, 3)}%)`}
              </text>
            </g>
          ))}
        </svg>
      </figure>
      <SummaryTable r={r} />
    </>
  );
}
