import { useRef } from "react";
import type { FittedLineResult } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";
import { circlesPath, MARKER_LIMIT, maxOf, minOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";

/** "Y = b₀ + b₁ X − b₂ X²" biçiminde denklem. */
export function equation(coefficients: number[], yName: string, xName: string, fmt: (v: number) => string): string {
  const pow = ["", "", "²", "³"];
  let out = `${yName} = ${fmt(coefficients[0])}`;
  coefficients.slice(1).forEach((c, k) => {
    const j = k + 1;
    out += ` ${c < 0 ? "−" : "+"} ${fmt(Math.abs(c))} ${xName}${pow[j]}`;
  });
  return out;
}

export function FittedLineView({
  result: r,
  yName,
  xName,
  copyButton,
}: {
  result: FittedLineResult;
  yName: string;
  xName: string;
  copyButton?: CopyFactory;
}) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const pct = formatNumber(100 * r.confidence, locale, 3);
  const W = 620;
  const H = 360;
  const P = { l: 62, r: 16, t: 14, b: 66 };
  const pad = (v: number[]) => {
    const lo = minOf(v);
    const hi = maxOf(v);
    const d = (hi - lo) * 0.05 || 1;
    return [lo - d, hi + d];
  };
  const [xl, xh] = pad(r.points.map((p) => p[0]));
  const [yl, yh] = pad([...r.points.map((p) => p[1]), ...r.band.flatMap((b) => [b.pi_lower, b.pi_upper])]);
  const x = (v: number) => P.l + ((v - xl) / (xh - xl)) * (W - P.l - P.r);
  const y = (v: number) => P.t + (1 - (v - yl) / (yh - yl)) * (H - P.t - P.b);
  const line = (k: "fit" | "ci_lower" | "ci_upper" | "pi_lower" | "pi_upper") => r.band.map((b) => `${x(b.x)},${y(b[k])}`).join(" ");
  const legend: [string, string, string | undefined][] = [
    ["#1f4e8c", t("fit.line"), undefined],
    ["#b42318", t("fit.ci", { pct }), "5 4"],
    ["#7a5c00", t("fit.pi", { pct }), "2 3"],
  ];
  const title = `${t("fit.title")}: ${yName} – ${xName}`;
  return (
    <>
      <p className="result-line">
        <strong>{t("fit.equation")}:</strong> {equation(r.coefficients, yName, xName, (v) => formatNumber(v, locale, 5))}
      </p>
      <p className="muted hint">
        {t("fit.summary", {
          s: formatNumber(r.s, locale, 5),
          r2: formatNumber(100 * r.r_squared, locale, 4),
          adj: formatNumber(100 * r.adj_r_squared, locale, 4),
        })}
        {" · "}
        {t("fit.anova", {
          df1: r.df_regression,
          df2: r.df_error,
          f: formatNumber(r.f, locale, 5),
          p: formatP(r.p_value, locale),
        })}
      </p>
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
          {niceTicks(xl, xh, 7).map((v) => (
            <text key={`x${v}`} x={x(v)} y={H - P.b + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
              {formatNumber(v, locale, 4)}
            </text>
          ))}
          <text x={(P.l + W - P.r) / 2} y={H - P.b + 31} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {xName}
          </text>
          <text x={14} y={(P.t + H - P.b) / 2} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle" transform={`rotate(-90 14 ${(P.t + H - P.b) / 2})`}>
            {yName}
          </text>
          <polyline points={line("pi_lower")} fill="none" stroke="#7a5c00" strokeDasharray="2 3" strokeWidth={1.2} />
          <polyline points={line("pi_upper")} fill="none" stroke="#7a5c00" strokeDasharray="2 3" strokeWidth={1.2} />
          <polyline points={line("ci_lower")} fill="none" stroke="#b42318" strokeDasharray="5 4" strokeWidth={1.2} />
          <polyline points={line("ci_upper")} fill="none" stroke="#b42318" strokeDasharray="5 4" strokeWidth={1.2} />
          {r.points.length > MARKER_LIMIT ? (
            <path d={circlesPath(r.points.map(([px, py]) => [x(px), y(py)]), 2.2)} fill="#6b7280" fillOpacity={0.75} />
          ) : (
            r.points.map(([px, py], i) => <circle key={i} cx={x(px)} cy={y(py)} r={3} fill="#6b7280" fillOpacity={0.75} />)
          )}
          <polyline points={line("fit")} fill="none" stroke="#1f4e8c" strokeWidth={2} />
          {legend.map(([color, label, dash], i) => (
            <g key={label} transform={`translate(${P.l + i * 185}, ${H - 12})`}>
              <line x1={0} x2={20} y1={-3} y2={-3} stroke={color} strokeWidth={1.6} strokeDasharray={dash} />
              <text x={26} y={0} fontSize={9.5} fill="#1f2a44" fontFamily={FONT}>
                {label}
              </text>
            </g>
          ))}
        </svg>
      </figure>
      <p className="muted hint">{t("fit.note")}</p>
    </>
  );
}
