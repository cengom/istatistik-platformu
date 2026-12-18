import { useRef } from "react";
import type { DoeSource, FactorialResult } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { minOf, maxOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";
const SIGNAL = "#b42318";
const BAR = "#9fb3c8";

function sourceLabel(s: DoeSource, t: (k: MessageKey, v?: Record<string, string | number>) => string): string {
  switch (s.type) {
    case "model":
      return t("doe.src.model");
    case "order":
      return s.value === 1 ? t("doe.src.linear") : t("doe.src.order", { n: s.value });
    case "term":
      return s.value;
    case "curvature":
      return t("doe.src.curvature");
    case "error":
      return t("doe.src.error");
    case "lack_of_fit":
      return t("doe.src.lackOfFit");
    case "pure_error":
      return t("doe.src.pureError");
    case "total":
      return t("doe.src.total");
  }
}

/** Etki terimini harflerle ve faktör adlarıyla gösterir (ör. "AC  Sıcaklık × Basınç"). */
function termName(r: FactorialResult, factors: number[]): string {
  return factors.map((j) => r.factors[j].name).join(" × ");
}

/** Standartlaştırılmış etkilerin (ya da Lenth'te mutlak etkilerin) Pareto grafiği. */
function EffectsPareto({ r, copyButton }: { r: FactorialResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const lenth = r.lenth !== null;
  const value = (i: number) => Math.abs(lenth ? r.effects[i].effect : (r.effects[i].t_value ?? 0));
  const order = r.effects.map((_, i) => i).sort((a, b) => value(b) - value(a));
  const limit = r.pareto_limit;
  const max = Math.max(maxOf(order.map(value)), limit ?? 0) * 1.08 || 1;
  const rowH = 18;
  const P = { l: 64, r: 24, t: 10, b: 30 };
  const W = 560;
  const H = P.t + P.b + rowH * order.length;
  const iw = W - P.l - P.r;
  const x = (v: number) => P.l + (v / max) * iw;
  const title = lenth ? t("doe.paretoLenth") : t("doe.paretoStd");
  return (
    <figure className="chart">
      <figcaption>
        {title}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={title}>
        <rect width={W} height={H} fill="#ffffff" />
        {order.map((i, row) => {
          const e = r.effects[i];
          const sig = e.p_value !== null && e.p_value < r.alpha;
          const y = P.t + row * rowH;
          return (
            <g key={e.term}>
              <rect x={P.l} y={y + 3} width={Math.max(0.5, x(value(i)) - P.l)} height={rowH - 6} fill={sig ? SIGNAL : BAR} opacity={sig ? 0.85 : 1}>
                <title>
                  {e.term} ({termName(r, e.factors)}): {formatNumber(value(i), locale, 4)}
                </title>
              </rect>
              <text x={P.l - 6} y={y + rowH / 2 + 4} fontSize={11} fill="#374151" fontFamily={FONT} textAnchor="end">
                {e.term}
              </text>
            </g>
          );
        })}
        <line x1={P.l} x2={P.l} y1={P.t} y2={H - P.b} stroke="#c9c4ba" />
        <line x1={P.l} x2={W - P.r} y1={H - P.b} y2={H - P.b} stroke="#c9c4ba" />
        {[0, max / 2, max].map((v) => (
          <text key={v} x={x(v)} y={H - P.b + 14} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {formatNumber(v, locale, 3)}
          </text>
        ))}
        {limit !== null && (
          <>
            <line x1={x(limit)} x2={x(limit)} y1={P.t} y2={H - P.b} stroke={SIGNAL} strokeDasharray="4 3" />
            <text x={x(limit) + 4} y={H - P.b - 4} fontSize={10} fill={SIGNAL} fontFamily={FONT}>
              {formatNumber(limit, locale, 4)}
            </text>
          </>
        )}
      </svg>
    </figure>
  );
}

/** Etkilerin normal olasılık grafiği; anlamlı etkiler adlarıyla işaretlenir. */
function EffectsNormalPlot({ r, copyButton }: { r: FactorialResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const W = 560;
  const H = 300;
  const P = { l: 40, r: 24, t: 14, b: 30 };
  const xs = r.effects.map((e) => e.effect);
  const zs = r.normal_scores;
  const xLo = Math.min(minOf(xs), 0);
  const xHi = Math.max(maxOf(xs), 0);
  const pad = (xHi - xLo) * 0.08 || 1;
  const zLo = minOf(zs) - 0.3;
  const zHi = maxOf(zs) + 0.3;
  const x = (v: number) => P.l + ((v - (xLo - pad)) / (xHi - xLo + 2 * pad)) * (W - P.l - P.r);
  const y = (z: number) => P.t + ((zHi - z) / (zHi - zLo)) * (H - P.t - P.b);
  // Referans doğrusu: anlamlı olmayan etkilerin yayılımıyla (Lenth PSE ya da
  // katsayı SE'si × 2) sıfırdan geçen doğru.
  const scale = r.lenth?.pse ?? (r.effects[0]?.se_coefficient ?? 0) * 2;
  return (
    <figure className="chart">
      <figcaption>
        {t("doe.normalPlot")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("doe.normalPlot")}>
        <rect width={W} height={H} fill="#ffffff" />
        <line x1={P.l} x2={W - P.r} y1={y(0)} y2={y(0)} stroke="#efede8" />
        <line x1={x(0)} x2={x(0)} y1={P.t} y2={H - P.b} stroke="#efede8" />
        {scale > 0 && (
          <line x1={x(scale * zLo)} y1={y(zLo)} x2={x(scale * zHi)} y2={y(zHi)} stroke="#6b7280" strokeWidth={1} />
        )}
        {r.effects.map((e, i) => {
          const sig = e.p_value !== null && e.p_value < r.alpha;
          return (
            <g key={e.term}>
              <circle cx={x(e.effect)} cy={y(zs[i])} r={sig ? 4 : 3} fill={sig ? SIGNAL : "#1f2a44"}>
                <title>
                  {e.term}: {formatNumber(e.effect, locale, 4)}
                </title>
              </circle>
              {sig && (
                <text x={x(e.effect) + 6} y={y(zs[i]) + 4} fontSize={11} fill={SIGNAL} fontFamily={FONT}>
                  {e.term}
                </text>
              )}
            </g>
          );
        })}
        {[xLo, 0, xHi].map((v, i) => (
          <text key={i} x={x(v)} y={H - 10} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {formatNumber(v, locale, 4)}
          </text>
        ))}
        <text x={W - P.r} y={H - 10} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="end">
          {t("doe.effect")}
        </text>
      </svg>
    </figure>
  );
}

/** Ana etkiler: her faktör için düşük ve yüksek düzeydeki yanıt ortalaması. */
function MainEffectsPlot({ r, copyButton }: { r: FactorialResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const k = r.main_effects.length;
  const cell = 150;
  const P = { l: 52, r: 12, t: 26, b: 34 };
  const W = P.l + P.r + cell * k;
  const H = 220;
  const vals = r.main_effects.flatMap((m) => [m.low_mean, m.high_mean]).concat(r.center_mean ?? []);
  const lo = minOf(vals);
  const hi = maxOf(vals);
  const pad = (hi - lo) * 0.1 || 1;
  const y = (v: number) => P.t + ((hi + pad - v) / (hi - lo + 2 * pad)) * (H - P.t - P.b);
  return (
    <figure className="chart">
      <figcaption>
        {t("doe.mainEffects")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("doe.mainEffects")}>
        <rect width={W} height={H} fill="#ffffff" />
        <line x1={P.l} x2={W - P.r} y1={y(r.overall_mean)} y2={y(r.overall_mean)} stroke="#d1cdc4" strokeDasharray="3 3" />
        {[lo, hi].map((v) => (
          <text key={v} x={P.l - 6} y={y(v) + 4} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="end">
            {formatNumber(v, locale, 4)}
          </text>
        ))}
        {r.main_effects.map((m, j) => {
          const f = r.factors[m.factor];
          const x0 = P.l + j * cell + 24;
          const x1 = P.l + (j + 1) * cell - 24;
          const xm = (x0 + x1) / 2;
          return (
            <g key={j}>
              <rect x={P.l + j * cell + 4} y={P.t} width={cell - 8} height={H - P.t - P.b} fill="none" stroke="#ece9e2" />
              <text x={xm} y={P.t - 8} fontSize={11} fill="#1f2a44" fontFamily={FONT} textAnchor="middle">
                {f.name.length > 20 ? `${f.name.slice(0, 19)}…` : f.name}
              </text>
              <line x1={x0} y1={y(m.low_mean)} x2={x1} y2={y(m.high_mean)} stroke="#1f2a44" strokeWidth={1.5} />
              <circle cx={x0} cy={y(m.low_mean)} r={3} fill="#1f2a44" />
              <circle cx={x1} cy={y(m.high_mean)} r={3} fill="#1f2a44" />
              {r.center_mean !== null && f.center !== null && (
                <circle cx={xm} cy={y(r.center_mean)} r={3} fill="none" stroke={SIGNAL}>
                  <title>{t("doe.centerMean")}</title>
                </circle>
              )}
              <text x={x0} y={H - P.b + 14} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
                {f.low}
              </text>
              <text x={x1} y={H - P.b + 14} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
                {f.high}
              </text>
            </g>
          );
        })}
      </svg>
    </figure>
  );
}

const LINE_LOW = "#2563eb";
const LINE_HIGH = "#b45309";

/** Faktör çiftlerinin etkileşim grafiği: x ekseni a faktörü, iki çizgi b'nin düzeyleri. */
function InteractionPlot({ r, copyButton }: { r: FactorialResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const pairs = r.interactions;
  if (pairs.length === 0) return null;
  const cols = Math.min(pairs.length, 3);
  const rowsN = Math.ceil(pairs.length / cols);
  const cell = { w: 180, h: 150 };
  const P = { l: 12, r: 12, t: 10, b: 10 };
  const W = P.l + P.r + cols * cell.w;
  const H = P.t + P.b + rowsN * cell.h;
  const vals = pairs.flatMap((p) => p.means);
  const lo = minOf(vals);
  const hi = maxOf(vals);
  const pad = (hi - lo) * 0.1 || 1;
  return (
    <figure className="chart">
      <figcaption>
        {t("doe.interactionPlot")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("doe.interactionPlot")}>
        <rect width={W} height={H} fill="#ffffff" />
        {pairs.map((p, n) => {
          const cx = P.l + (n % cols) * cell.w;
          const cy = P.t + Math.floor(n / cols) * cell.h;
          const top = cy + 20;
          const bottom = cy + cell.h - 34;
          const y = (v: number) => top + ((hi + pad - v) / (hi - lo + 2 * pad)) * (bottom - top);
          const x0 = cx + 26;
          const x1 = cx + cell.w - 30;
          const fa = r.factors[p.a];
          const fb = r.factors[p.b];
          const [ll, lh, hl, hh] = p.means;
          return (
            <g key={n}>
              <rect x={cx + 4} y={top - 4} width={cell.w - 8} height={bottom - top + 8} fill="none" stroke="#ece9e2" />
              <text x={cx + cell.w / 2} y={cy + 12} fontSize={10.5} fill="#1f2a44" fontFamily={FONT} textAnchor="middle">
                {fa.letter} × {fb.letter}
              </text>
              <line x1={x0} y1={y(ll)} x2={x1} y2={y(hl)} stroke={LINE_LOW} strokeWidth={1.5} />
              <line x1={x0} y1={y(lh)} x2={x1} y2={y(hh)} stroke={LINE_HIGH} strokeWidth={1.5} strokeDasharray="5 3" />
              {[
                [x0, ll, LINE_LOW],
                [x1, hl, LINE_LOW],
                [x0, lh, LINE_HIGH],
                [x1, hh, LINE_HIGH],
              ].map(([x, v, c], i) => (
                <circle key={i} cx={x as number} cy={y(v as number)} r={2.6} fill={c as string}>
                  <title>{formatNumber(v as number, locale, 5)}</title>
                </circle>
              ))}
              <text x={x0} y={bottom + 16} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
                {fa.letter}: {fa.low}
              </text>
              <text x={x1} y={bottom + 16} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
                {fa.high}
              </text>
              <text x={cx + 10} y={bottom + 28} fontSize={9.5} fill={LINE_LOW} fontFamily={FONT}>
                — {fb.letter} {fb.low}
              </text>
              <text x={cx + cell.w / 2 + 4} y={bottom + 28} fontSize={9.5} fill={LINE_HIGH} fontFamily={FONT}>
                - - {fb.letter} {fb.high}
              </text>
            </g>
          );
        })}
      </svg>
    </figure>
  );
}

/** Kodsuz denklemi metin olarak yazar: y = b0 + b1·Ad1 + b2·Ad1·Ad2 ... */
function uncodedEquation(r: FactorialResult, response: string, locale: string): string {
  const parts = r.uncoded.map((u, i) => {
    const v = formatNumber(Math.abs(u.coefficient), locale);
    const sign = u.coefficient < 0 ? "− " : i === 0 ? "" : "+ ";
    const names = u.factors.map((j) => r.factors[j].name).join(" × ");
    return u.factors.length === 0 ? `${sign}${v}` : `${sign}${v} · ${names}`;
  });
  return `${response} = ${parts.join(" ")}`;
}

export function FactorialView({ result: r, responseName, copyButton }: { result: FactorialResult; responseName: string; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const f = (v: number | null | undefined) => (v === null || v === undefined ? "" : formatNumber(v, locale));
  const p = (v: number | null | undefined) => (v === null || v === undefined ? "" : formatP(v, locale));
  const sig = (v: number | null | undefined) => (v !== null && v !== undefined && v < r.alpha ? "signal" : "");
  const alpha = formatNumber(r.alpha, locale, 3);
  const significant = r.effects.filter((e) => e.p_value !== null && e.p_value < r.alpha).map((e) => e.term);
  const hasAliases = r.effects.some((e) => (e.aliases?.length ?? 0) > 0);
  const indent = (s: DoeSource) => (s.type === "term" ? "indent-2" : s.type === "order" ? "indent-1" : s.type === "lack_of_fit" || s.type === "pure_error" ? "indent-1" : "");

  return (
    <>
      <p className="muted">
        {t("doe.summary", {
          response: responseName,
          n: r.n,
          corners: r.corner_points,
          centers: r.center_points,
        })}
      </p>
      <table className="result">
        <thead>
          <tr>
            <th>{t("doe.factor")}</th>
            <th />
            <th>{t("doe.low")} (−1)</th>
            <th>{t("doe.high")} (+1)</th>
          </tr>
        </thead>
        <tbody>
          {r.factors.map((x) => (
            <tr key={x.letter}>
              <th>{x.letter}</th>
              <td className="text">{x.name}</td>
              <td>{x.low}</td>
              <td>{x.high}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <h4>{t("doe.effectsTitle")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("reg.term")}</th>
            <th />
            <th>{t("doe.effect")}</th>
            <th>{t("reg.coef")}</th>
            <th>{t("reg.se")}</th>
            <th>{r.lenth ? t("doe.lenthT") : "t"}</th>
            <th>{t("hyp.p")}</th>
            {hasAliases && <th>{t("doe.aliases")}</th>}
          </tr>
        </thead>
        <tbody>
          <tr>
            <th>{t("reg.constant")}</th>
            <td />
            <td />
            <td>{f(r.constant)}</td>
            <td>{f(r.se_constant)}</td>
            <td />
            <td />
            {hasAliases && <td className="text">{(r.constant_aliases ?? []).join(", ")}</td>}
          </tr>
          {r.effects.map((e) => (
            <tr key={e.term}>
              <th>{e.term}</th>
              <td className="text">{termName(r, e.factors)}</td>
              <td>{f(e.effect)}</td>
              <td>{f(e.coefficient)}</td>
              <td>{f(e.se_coefficient)}</td>
              <td>{f(e.t_value)}</td>
              <td className={sig(e.p_value)}>{p(e.p_value)}</td>
              {hasAliases && <td className="text">{(e.aliases ?? []).join(", ")}</td>}
            </tr>
          ))}
          {r.curvature && (
            <tr>
              <th>{t("doe.src.curvature")}</th>
              <td className="text">{t("doe.centerVsCorner")}</td>
              <td />
              <td>{f(r.curvature.coefficient)}</td>
              <td>{f(r.curvature.se_coefficient)}</td>
              <td>{f(r.curvature.t_value)}</td>
              <td className={sig(r.curvature.p_value)}>{p(r.curvature.p_value)}</td>
              {hasAliases && <td />}
            </tr>
          )}
        </tbody>
      </table>
      {(r.constant_aliases?.length ?? 0) > 0 && (
        <p className="muted">{t("doe.constantAliases", { terms: (r.constant_aliases ?? []).join(", ") })}</p>
      )}
      {r.lenth && (
        <p className="muted">
          {t("doe.lenthNote", {
            pse: formatNumber(r.lenth.pse, locale, 4),
            me: formatNumber(r.lenth.margin, locale, 4),
          })}
        </p>
      )}
      <h4>{t("doe.uncodedTitle")}</h4>
      <p className="equation">{uncodedEquation(r, responseName, locale)}</p>
      {(r.curvature || r.factors.some((x) => x.center === null)) && <p className="muted">{t("doe.uncodedNote")}</p>}
      <h4>{t("reg.summary")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("reg.s")}</th>
            <th>{t("reg.r2")}</th>
            <th>{t("reg.adjR2")}</th>
            <th>{t("doe.predR2")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>{f(r.s)}</td>
            <td>{formatNumber(r.r_squared * 100, locale, 4)}%</td>
            <td>{r.adj_r_squared === null ? "" : `${formatNumber(r.adj_r_squared * 100, locale, 4)}%`}</td>
            <td>{r.pred_r_squared === null ? "" : `${formatNumber(r.pred_r_squared * 100, locale, 4)}%`}</td>
          </tr>
        </tbody>
      </table>
      <h4>{t("reg.anova")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("reg.source")}</th>
            <th>{t("reg.df")}</th>
            <th>{t("reg.ss")}</th>
            <th>{t("reg.ms")}</th>
            <th>{t("reg.f")}</th>
            <th>{t("hyp.p")}</th>
          </tr>
        </thead>
        <tbody>
          {r.anova.map((a, i) => (
            <tr key={i}>
              <th className={indent(a.source)}>{sourceLabel(a.source, t)}</th>
              <td>{a.df}</td>
              <td>{f(a.ss)}</td>
              <td>{f(a.ms)}</td>
              <td>{f(a.f)}</td>
              <td className={sig(a.p_value)}>{p(a.p_value)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <EffectsPareto r={r} copyButton={copyButton} />
      <EffectsNormalPlot r={r} copyButton={copyButton} />
      <MainEffectsPlot r={r} copyButton={copyButton} />
      <InteractionPlot r={r} copyButton={copyButton} />
      <p className="conclusion">
        {significant.length > 0
          ? t("doe.significant", { terms: significant.join(", "), alpha })
          : t("doe.noneSignificant", { alpha })}
      </p>
    </>
  );
}
