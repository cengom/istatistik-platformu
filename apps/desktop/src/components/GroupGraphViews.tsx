import { useId, useRef } from "react";
import type { IndividualValuePlot, IntervalPlot, ScatterPlot } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";
import { circlesPath, maxOf, minOf } from "../lib/plot";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";

const FONT = "-apple-system, Segoe UI, sans-serif";
const INK = "#1f2a44";
const MUTED = "#6b7280";
const ACCENT = "#b42318";
/** Gruplu serpme grafiğinde düzey renkleri (renk körlüğüne dayanıklı sıra). */
const SERIES = ["#1f4e8c", "#c2410c", "#15803d", "#7c3aed", "#b42318", "#0e7490", "#a16207", "#be185d"];

const short = (s: string) => (s.length > 14 ? `${s.slice(0, 13)}…` : s);

/** Gruplar yan yana: ortak y ekseni ve etiketli x yuvaları. */
function GroupFrame({
  labels,
  lo,
  hi,
  title,
  copyButton,
  children,
}: {
  labels: string[];
  lo: number;
  hi: number;
  title: string;
  copyButton?: CopyFactory;
  children: (x: (i: number) => number, y: (v: number) => number, slot: number) => React.ReactNode;
}) {
  const { locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const P = { l: 62, r: 16, t: 14, b: 40 };
  const W = Math.max(360, P.l + P.r + Math.max(48, Math.min(110, 560 / labels.length)) * labels.length);
  const H = 320;
  const slot = (W - P.l - P.r) / labels.length;
  const d = (hi - lo) * 0.06 || 1;
  const [yl, yh] = [lo - d, hi + d];
  const y = (v: number) => P.t + (1 - (v - yl) / (yh - yl)) * (H - P.t - P.b);
  const x = (i: number) => P.l + slot * (i + 0.5);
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
            <line x1={P.l} x2={W - P.r} y1={y(v)} y2={y(v)} stroke="#f0eee9" />
            <text x={P.l - 5} y={y(v) + 3} fontSize={9.5} fill={MUTED} fontFamily={FONT} textAnchor="end">
              {formatNumber(v, locale, 4)}
            </text>
          </g>
        ))}
        {labels.map((l, i) => (
          <text key={i} x={x(i)} y={H - P.b + 15} fontSize={10} fill={INK} fontFamily={FONT} textAnchor="middle">
            {short(l)}
          </text>
        ))}
        {children(x, y, slot)}
      </svg>
    </figure>
  );
}

/** Bireysel değer grafiği: her gözlem bir nokta (aynı değerler yana kaydırılır), ortalama çizgisi. */
export function IndividualValueView({ result: r, title, copyButton }: { result: IndividualValuePlot; title: string; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const all = r.groups.flatMap((g) => g.values);
  return (
    <>
      <GroupFrame labels={r.groups.map((g) => g.label)} lo={minOf(all)} hi={maxOf(all)} title={title} copyButton={copyButton}>
        {(x, y, slot) =>
          r.groups.map((g, i) => {
            // Aynı piksel satırına düşen noktalar yatayda sırayla açılır.
            const seen = new Map<number, number>();
            const pts: [number, number][] = g.values.map((v) => {
              const row = Math.round(y(v) / 4);
              const k = seen.get(row) ?? 0;
              seen.set(row, k + 1);
              const off = k === 0 ? 0 : (k % 2 === 1 ? 1 : -1) * Math.ceil(k / 2) * 5;
              return [x(i) + Math.max(-slot * 0.4, Math.min(slot * 0.4, off)), y(v)];
            });
            return (
              <g key={i}>
                <path d={circlesPath(pts, 2.8)} fill={INK} fillOpacity={0.6} />
                <line x1={x(i) - slot * 0.3} x2={x(i) + slot * 0.3} y1={y(g.mean)} y2={y(g.mean)} stroke={ACCENT} strokeWidth={1.6}>
                  <title>{`${g.label} · ${t("desc.mean")} = ${formatNumber(g.mean, locale, 5)}`}</title>
                </line>
              </g>
            );
          })
        }
      </GroupFrame>
      <p className="muted hint">{t("ivp.note")}</p>
    </>
  );
}

/** Aralık grafiği: ortalama noktası ve t güven aralığı çubuğu. */
export function IntervalPlotView({ result: r, title, copyButton }: { result: IntervalPlot; title: string; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const f = (v: number | null) => formatNumber(v, locale, 5);
  const ends = r.groups.flatMap((g) => [g.lower ?? g.mean, g.upper ?? g.mean]);
  const level = formatNumber(r.confidence * 100, locale, 3);
  return (
    <>
      <GroupFrame labels={r.groups.map((g) => g.label)} lo={minOf(ends)} hi={maxOf(ends)} title={title} copyButton={copyButton}>
        {(x, y) =>
          r.groups.map((g, i) => (
            <g key={i}>
              {g.lower !== null && g.upper !== null && (
                <>
                  <line x1={x(i)} x2={x(i)} y1={y(g.lower)} y2={y(g.upper)} stroke={INK} strokeWidth={1.6} />
                  <line x1={x(i) - 8} x2={x(i) + 8} y1={y(g.lower)} y2={y(g.lower)} stroke={INK} strokeWidth={1.6} />
                  <line x1={x(i) - 8} x2={x(i) + 8} y1={y(g.upper)} y2={y(g.upper)} stroke={INK} strokeWidth={1.6} />
                </>
              )}
              <circle cx={x(i)} cy={y(g.mean)} r={4} fill={ACCENT} />
            </g>
          ))
        }
      </GroupFrame>
      <table className="result">
        <thead>
          <tr>
            <th>{t("np.group")}</th>
            <th>N</th>
            <th>{t("desc.mean")}</th>
            <th>{t("desc.stdev")}</th>
            <th>{t("hyp.ci", { level })}</th>
          </tr>
        </thead>
        <tbody>
          {r.groups.map((g) => (
            <tr key={g.label}>
              <th>{g.label}</th>
              <td>{g.n}</td>
              <td>{f(g.mean)}</td>
              <td>{f(g.std_dev)}</td>
              <td>{g.lower === null ? "—" : `(${f(g.lower)}; ${f(g.upper)})`}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="muted hint">{t("ivl.note")}</p>
    </>
  );
}

/** Serpme grafiği: gruplu ise renkli, isteğe bağlı en küçük kareler doğrusu. */
export function ScatterView({ result: r, title, copyButton }: { result: ScatterPlot; title: string; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  // Gruplu grafikte açıklama sağ kenar boşluğunda durur (noktaların üstüne binmez).
  const W = r.groups ? 660 : 560;
  const H = 360;
  const P = { l: 62, r: r.groups ? 116 : 16, t: 14, b: 44 };
  const pad = (lo: number, hi: number) => {
    const d = (hi - lo) * 0.05 || 1;
    return [lo - d, hi + d];
  };
  const [xl, xh] = pad(minOf(r.x), maxOf(r.x));
  const [yl, yh] = pad(minOf(r.y), maxOf(r.y));
  const X = (v: number) => P.l + ((v - xl) / (xh - xl)) * (W - P.l - P.r);
  const Y = (v: number) => P.t + (1 - (v - yl) / (yh - yl)) * (H - P.t - P.b);
  const levels = r.groups ? [...new Set(r.groups)] : [""];
  const byLevel = levels.map((lv) => {
    const pts: [number, number][] = [];
    r.x.forEach((xv, i) => {
      if (!r.groups || r.groups[i] === lv) pts.push([X(xv), Y(r.y[i])]);
    });
    return pts;
  });
  const fit = r.fit ?? null;
  const clip = `sc${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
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
        {niceTicks(xl, xh, 7).map((v) => (
          <g key={`x${v}`}>
            <line x1={X(v)} x2={X(v)} y1={H - P.b} y2={H - P.b + 3} stroke="#9ca3af" />
            <text x={X(v)} y={H - P.b + 14} fontSize={9.5} fill={MUTED} fontFamily={FONT} textAnchor="middle">
              {formatNumber(v, locale, 4)}
            </text>
          </g>
        ))}
        <text x={(P.l + W - P.r) / 2} y={H - 6} fontSize={10.5} fill={INK} fontFamily={FONT} textAnchor="middle">
          {r.x_name}
        </text>
        <text x={12} y={(P.t + H - P.b) / 2} fontSize={10.5} fill={INK} fontFamily={FONT} textAnchor="middle" transform={`rotate(-90 12 ${(P.t + H - P.b) / 2})`}>
          {r.y_name}
        </text>
        <defs>
          <clipPath id={clip}>
            <rect x={P.l} y={P.t} width={W - P.l - P.r} height={H - P.t - P.b} />
          </clipPath>
        </defs>
        {fit && (
          <line x1={X(xl)} x2={X(xh)} y1={Y(fit[0] + fit[1] * xl)} y2={Y(fit[0] + fit[1] * xh)} stroke={ACCENT} strokeWidth={1.3} clipPath={`url(#${clip})`} />
        )}
        {byLevel.map((pts, k) => (
          <path key={k} d={circlesPath(pts, 3)} fill={r.groups ? SERIES[k % SERIES.length] : INK} fillOpacity={0.75} />
        ))}
        {r.groups &&
          levels.map((lv, k) => (
            <g key={lv} transform={`translate(${W - P.r + 14}, ${P.t + 10 + k * 15})`}>
              <circle cx={0} cy={-3} r={3.5} fill={SERIES[k % SERIES.length]} />
              <text x={8} y={0} fontSize={10} fill={INK} fontFamily={FONT}>
                {short(lv)}
              </text>
            </g>
          ))}
      </svg>
      {fit && (
        <p className="muted hint">
          {t("scatter.fit", { a: formatNumber(fit[0], locale, 5), b: formatNumber(fit[1], locale, 5) })}
        </p>
      )}
    </figure>
  );
}
