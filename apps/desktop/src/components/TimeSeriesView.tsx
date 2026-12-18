import { useRef } from "react";
import type { AnalysisSpec, TimeSeriesPlot, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";
import { circlesPath, linePath, maxOf, minOf } from "../lib/plot";
import { existing, useRemembered } from "../lib/remember";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";
import { VariablePicker } from "./VariablePicker";

const FONT = "-apple-system, Segoe UI, sans-serif";
const INK = "#1f2a44";
const MUTED = "#6b7280";
/** Seri renkleri (serpme grafiğiyle aynı sıra). */
const SERIES = ["#1f4e8c", "#c2410c", "#15803d", "#7c3aed", "#b42318", "#0e7490", "#a16207", "#be185d"];

const short = (s: string) => (s.length > 14 ? `${s.slice(0, 13)}…` : s);

/** Zaman serisi grafiği iletişim kutusu: bir ya da daha çok sütun, isteğe bağlı zaman etiketi. */
export function TimeSeriesDialog({ worksheet, onRun, onClose }: { worksheet: Worksheet; onRun: (spec: AnalysisSpec) => void; onClose: () => void }) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [raw, setPicked] = useRemembered<string[]>("time_series_plot", "columns", []);
  const [timeRaw, setTime] = useRemembered("time_series_plot", "time", "");
  const picked = existing(raw, numeric);
  const time = existing([timeRaw], worksheet.columns)[0] ?? "";
  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("ts.title")}</h2>
        <VariablePicker columns={numeric} selected={picked} onChange={setPicked} label={t("ts.series")} max={SERIES.length} />
        <label className="field">
          <span>{t("ts.time")}</span>
          <select value={time} onChange={(e) => setTime(e.target.value)}>
            <option value="">{t("ts.index")}</option>
            {worksheet.columns
              .filter((c) => !picked.includes(c.id))
              .map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
          </select>
        </label>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={picked.length === 0}
            onClick={() => onRun({ kind: "time_series_plot", worksheet: worksheet.id, columns: picked, time: time || null })}
          >
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Seriler satır sırasıyla; eksik gözlemde çizgi kesilir. */
export function TimeSeriesView({ result: r, title, copyButton }: { result: TimeSeriesPlot; title: string; copyButton?: CopyFactory }) {
  const { locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const n = Math.max(...r.series.map((s) => s.values.length));
  const multi = r.series.length > 1;
  const W = multi ? 700 : 600;
  const H = 340;
  const P = { l: 62, r: multi ? 120 : 16, t: 14, b: r.labels ? 54 : 40 };
  const all = r.series.flatMap((s) => s.values.filter((v): v is number => v !== null));
  const lo = minOf(all);
  const hi = maxOf(all);
  const d = (hi - lo) * 0.06 || 1;
  const [yl, yh] = [lo - d, hi + d];
  const X = (i: number) => P.l + (n <= 1 ? (W - P.l - P.r) / 2 : (i / (n - 1)) * (W - P.l - P.r));
  const Y = (v: number) => P.t + (1 - (v - yl) / (yh - yl)) * (H - P.t - P.b);
  // x ekseni: sıra numaraları ya da etiketlerden en çok ~10 tane.
  const step = Math.max(1, Math.ceil(n / 10));
  const ticks = Array.from({ length: Math.ceil(n / step) }, (_, k) => k * step);
  const xs = Array.from({ length: n }, (_, i) => X(i));
  const dots = n <= 150;
  return (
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
            <line x1={P.l} x2={W - P.r} y1={Y(v)} y2={Y(v)} stroke="#f0eee9" />
            <text x={P.l - 5} y={Y(v) + 3} fontSize={9.5} fill={MUTED} fontFamily={FONT} textAnchor="end">
              {formatNumber(v, locale, 4)}
            </text>
          </g>
        ))}
        {ticks.map((i) => (
          <g key={`x${i}`}>
            <line x1={X(i)} x2={X(i)} y1={H - P.b} y2={H - P.b + 3} stroke="#9ca3af" />
            {r.labels ? (
              <text
                x={X(i)}
                y={H - P.b + 12}
                fontSize={9.5}
                fill={MUTED}
                fontFamily={FONT}
                textAnchor="end"
                transform={`rotate(-30 ${X(i)} ${H - P.b + 12})`}
              >
                {short(r.labels[i] ?? "")}
              </text>
            ) : (
              <text x={X(i)} y={H - P.b + 14} fontSize={9.5} fill={MUTED} fontFamily={FONT} textAnchor="middle">
                {i + 1}
              </text>
            )}
          </g>
        ))}
        {r.series.map((s, k) => {
          const color = SERIES[k % SERIES.length];
          const ys = s.values.map((v) => (v === null ? null : Y(v)));
          const pts = s.values.flatMap((v, i) => (v === null ? [] : [[X(i), Y(v)] as [number, number]]));
          return (
            <g key={k}>
              <path d={linePath(xs.slice(0, ys.length), ys, W - P.l - P.r)} fill="none" stroke={color} strokeWidth={1.4} />
              {dots && <path d={circlesPath(pts, 2.4)} fill={color} />}
            </g>
          );
        })}
        {multi &&
          r.series.map((s, k) => (
            <g key={s.name + k} transform={`translate(${W - P.r + 14}, ${P.t + 10 + k * 15})`}>
              <line x1={-4} x2={6} y1={-3} y2={-3} stroke={SERIES[k % SERIES.length]} strokeWidth={2} />
              <text x={11} y={0} fontSize={10} fill={INK} fontFamily={FONT}>
                {short(s.name)}
              </text>
            </g>
          ))}
        {!multi && (
          <text x={12} y={(P.t + H - P.b) / 2} fontSize={10.5} fill={INK} fontFamily={FONT} textAnchor="middle" transform={`rotate(-90 12 ${(P.t + H - P.b) / 2})`}>
            {r.series[0]?.name}
          </text>
        )}
      </svg>
    </figure>
  );
}
