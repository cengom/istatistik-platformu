import { useRef } from "react";
import type { LogisticResult } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";
import { minOf, maxOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";

/** Tek tahmincide olay olasılığı eğrisi; gözlemler 0 ve 1 hizasında, üst üste binmesin diye hafifçe kaydırılmış. */
function ProbabilityCurve({
  r,
  xName,
  event,
  copyButton,
}: {
  r: LogisticResult;
  xName: string;
  event: string;
  copyButton?: CopyFactory;
}) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const curve = r.curve ?? [];
  const points = r.points ?? [];
  const W = 620;
  const H = 320;
  const P = { l: 56, r: 20, t: 14, b: 46 };
  const xs = [...curve.map((c) => c[0]), ...points.map((p) => p[0])];
  const lo = minOf(xs);
  const hi = maxOf(xs);
  const d = (hi - lo) * 0.04 || 1;
  const [xl, xh] = [lo - d, hi + d];
  const x = (v: number) => P.l + ((v - xl) / (xh - xl)) * (W - P.l - P.r);
  const y = (v: number) => P.t + (1 - (v + 0.06) / 1.12) * (H - P.t - P.b);
  // Belirlenimci kaydırma: aynı x'teki noktalar sırayla yukarı/aşağı dağılır.
  const seen = new Map<string, number>();
  const jitter = points.map(([px, py]) => {
    const key = `${px}|${py}`;
    const k = seen.get(key) ?? 0;
    seen.set(key, k + 1);
    const step = (((k + 1) >> 1) * (k % 2 === 0 ? 1 : -1)) * 0.012;
    return py + (py > 0.5 ? -Math.abs(step) : Math.abs(step));
  });
  const label = t("logit.curve", { event });
  return (
    <figure className="chart">
      <figcaption>
        {label}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={label}>
        <rect width={W} height={H} fill="#ffffff" />
        <rect x={P.l} y={P.t} width={W - P.l - P.r} height={H - P.t - P.b} fill="none" stroke="#d8d4cc" />
        {[0, 0.25, 0.5, 0.75, 1].map((v) => (
          <g key={`y${v}`}>
            <line x1={P.l} x2={W - P.r} y1={y(v)} y2={y(v)} stroke="#f0eee9" strokeDasharray={v === 0.5 ? "3 3" : undefined} />
            <text x={P.l - 5} y={y(v) + 3} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
              {formatNumber(v, locale, 2)}
            </text>
          </g>
        ))}
        {niceTicks(xl, xh, 6).map((v) => (
          <text key={`x${v}`} x={x(v)} y={H - P.b + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {formatNumber(v, locale, 4)}
          </text>
        ))}
        <text x={(P.l + W - P.r) / 2} y={H - P.b + 32} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
          {xName}
        </text>
        <text x={14} y={(P.t + H - P.b) / 2} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle" transform={`rotate(-90 14 ${(P.t + H - P.b) / 2})`}>
          {t("logit.probAxis")}
        </text>
        {points.map(([px], i) => (
          <circle key={i} cx={x(px)} cy={y(jitter[i])} r={2.6} fill="#9ca3af" fillOpacity={0.7} />
        ))}
        <polyline points={curve.map(([cx, cp]) => `${x(cx)},${y(cp)}`).join(" ")} fill="none" stroke="#1f4e8c" strokeWidth={2} />
      </svg>
    </figure>
  );
}

export function LogisticView({
  result: r,
  response,
  terms,
  event,
  reference,
  copyButton,
}: {
  result: LogisticResult;
  response: string;
  terms: string[];
  event: string;
  reference: string;
  copyButton?: CopyFactory;
}) {
  const { t, locale } = useI18n();
  const pct = formatNumber(100 * r.confidence, locale, 3);
  const sig = (p: number) => (p < 1 - r.confidence ? "signal" : "");
  const [[tn, fp], [fn, tp]] = r.classification;
  const accuracy = r.n > 0 ? (tn + tp) / r.n : 0;
  return (
    <>
      <p className="muted hint">
        {t("logit.summaryLine", { response, event, reference, n: r.n, events: r.events })}
      </p>
      <h4>{t("logit.coefficients")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("lin.term")}</th>
            <th>{t("lin.coef")}</th>
            <th>{t("lin.se")}</th>
            <th>z</th>
            <th>{t("lin.p")}</th>
            <th>{t("logit.oddsRatio")}</th>
            <th>{t("logit.orInterval", { pct })}</th>
          </tr>
        </thead>
        <tbody>
          {r.coefficients.map((c, i) => (
            <tr key={i}>
              <td>{c.predictor === null ? t("lin.intercept") : (terms[c.predictor] ?? `x${c.predictor + 1}`)}</td>
              <td>{formatNumber(c.estimate, locale, 5)}</td>
              <td>{formatNumber(c.se, locale, 4)}</td>
              <td>{formatNumber(c.z, locale, 4)}</td>
              <td className={sig(c.p_value)}>{formatP(c.p_value, locale)}</td>
              <td>{c.odds_ratio === null ? "" : formatNumber(c.odds_ratio, locale, 4)}</td>
              <td>
                {c.or_lower === null || c.or_upper === null
                  ? ""
                  : `${formatNumber(c.or_lower, locale, 4)}; ${formatNumber(c.or_upper, locale, 4)}`}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <h4>{t("logit.modelTest")}</h4>
      <table className="result">
        <tbody>
          <tr>
            <th>{t("logit.g")}</th>
            <td>{formatNumber(r.g, locale, 5)}</td>
            <th>{t("logit.df")}</th>
            <td>{r.g_df}</td>
            <th>{t("lin.p")}</th>
            <td className={sig(r.g_p_value)}>{formatP(r.g_p_value, locale)}</td>
          </tr>
          <tr>
            <th>{t("logit.logLik")}</th>
            <td>{formatNumber(r.log_likelihood, locale, 6)}</td>
            <th>{t("logit.nullLogLik")}</th>
            <td>{formatNumber(r.null_log_likelihood, locale, 6)}</td>
            <th>{t("logit.deviance")}</th>
            <td>{formatNumber(r.deviance, locale, 6)}</td>
          </tr>
          <tr>
            <th>{t("logit.r2")}</th>
            <td>{formatNumber(100 * r.mcfadden_r2, locale, 4)}</td>
            <th>AIC</th>
            <td>{formatNumber(r.aic, locale, 6)}</td>
            <th>{t("logit.iterations")}</th>
            <td>{r.iterations}</td>
          </tr>
        </tbody>
      </table>
      <h4>{t("logit.classification")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("logit.actual")}</th>
            <th>{t("logit.predicted", { level: reference })}</th>
            <th>{t("logit.predicted", { level: event })}</th>
            <th>{t("logit.correct")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <th>{reference}</th>
            <td>{tn}</td>
            <td>{fp}</td>
            <td>{formatNumber(tn + fp > 0 ? (100 * tn) / (tn + fp) : null, locale, 4)}</td>
          </tr>
          <tr>
            <th>{event}</th>
            <td>{fn}</td>
            <td>{tp}</td>
            <td>{formatNumber(fn + tp > 0 ? (100 * tp) / (fn + tp) : null, locale, 4)}</td>
          </tr>
        </tbody>
      </table>
      <p className="muted hint">
        {t("logit.accuracy", { pct: formatNumber(100 * accuracy, locale, 4) })} {t("logit.note")}
      </p>
      {r.curve && r.curve.length > 0 && terms.length === 1 && (
        <ProbabilityCurve r={r} xName={terms[0]} event={event} copyButton={copyButton} />
      )}
    </>
  );
}
