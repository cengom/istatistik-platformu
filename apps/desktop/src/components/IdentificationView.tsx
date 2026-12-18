import { distParamsText } from "./CapabilityView";
import { useRef } from "react";
import type { Identification, IdentificationRow } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { minOf, maxOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";
const DOT = "#1f2a44";
const LINE = "#b42318";

/** Bir dağılımın olasılık grafiği (motorun doğrusallaştırdığı eksenlerde). */
function Panel({ row, x0, y0, w, h, title }: { row: IdentificationRow; x0: number; y0: number; w: number; h: number; title: string }) {
  const { locale } = useI18n();
  const pl = row.plot;
  const us = [...pl.points.map((p) => p[0]), pl.line[0][0], pl.line[1][0]];
  const vs = [...pl.points.map((p) => p[1]), ...pl.p_ticks.map((p) => p[1])];
  const pad = (lo: number, hi: number) => [lo - (hi - lo) * 0.04, hi + (hi - lo) * 0.04];
  const [ul, uh] = pad(minOf(us), maxOf(us));
  const [vl, vh] = pad(minOf(vs), maxOf(vs));
  const X = (u: number) => x0 + ((u - ul) / (uh - ul)) * w;
  const Y = (v: number) => y0 + h - ((v - vl) / (vh - vl)) * h;
  // Üstel eksende düşük yüzdeler üst üste biner: yukarıdan inerek
  // önceki etiketten 9 pikselden yakın olanların yazısı atlanır.
  const labelled = new Set<number>();
  let lastY = -Infinity;
  for (const [pct, v] of [...pl.p_ticks].sort((a, b) => b[1] - a[1])) {
    if (Y(v) - lastY >= 9) {
      labelled.add(pct);
      lastY = Y(v);
    }
  }
  return (
    <g>
      <defs>
        <clipPath id={`clip-${title}`}>
          <rect x={x0} y={y0} width={w} height={h} />
        </clipPath>
      </defs>
      <text x={x0 + w / 2} y={y0 - 10} fontSize={11.5} fill="#1f2a44" fontFamily={FONT} textAnchor="middle">
        {title}
      </text>
      <rect x={x0} y={y0} width={w} height={h} fill="none" stroke="#d8d4cc" />
      {pl.p_ticks.map(([pct, v]) => (
        <g key={pct}>
          <line x1={x0} x2={x0 + w} y1={Y(v)} y2={Y(v)} stroke="#f0eee9" />
          {labelled.has(pct) && (
            <text x={x0 - 4} y={Y(v) + 3} fontSize={9} fill="#6b7280" fontFamily={FONT} textAnchor="end">
              {formatNumber(pct, locale)}
            </text>
          )}
        </g>
      ))}
      {pl.x_ticks
        .filter(([, u]) => u >= ul && u <= uh)
        .map(([val, u]) => (
          <g key={val}>
            <line x1={X(u)} x2={X(u)} y1={y0 + h} y2={y0 + h + 3} stroke="#9ca3af" />
            <text x={X(u)} y={y0 + h + 13} fontSize={9} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
              {formatNumber(val, locale, 4)}
            </text>
          </g>
        ))}
      <g clipPath={`url(#clip-${title})`}>
        <line x1={X(pl.line[0][0])} y1={Y(pl.line[0][1])} x2={X(pl.line[1][0])} y2={Y(pl.line[1][1])} stroke={LINE} strokeWidth={1.2} />
      </g>
      {pl.points.map(([u, v], i) => (
        <circle key={i} cx={X(u)} cy={Y(v)} r={2.4} fill={DOT} />
      ))}
    </g>
  );
}

export function IdentificationView({ result: r, copyButton }: { result: Identification; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const pw = 230;
  const ph = 200;
  const gap = 56;
  // En çok üç panel yan yana; fazlası alt satıra.
  const cols = Math.min(3, r.rows.length);
  const panelRows = Math.ceil(r.rows.length / cols);
  const W = 50 + cols * pw + (cols - 1) * gap + 16;
  const H = 30 + panelRows * ph + (panelRows - 1) * gap + 46;
  const name = (d: string) => t(`cap.dist.${d}` as MessageKey);
  const pText = (row: IdentificationRow) =>
    row.fit.p_bound === "at_least"
      ? `≥ ${formatNumber(row.fit.p_value, locale, 2)}`
      : row.fit.p_bound === "at_most"
        ? `≤ ${formatNumber(row.fit.p_value, locale, 2)}`
        : formatP(row.fit.p_value, locale);
  const pSentence = (row: IdentificationRow) => (row.fit.p_bound ? pText(row) : pText(row).replace(/^(?![<>])/, "= "));
  const params = (row: IdentificationRow) => {
    const p = row.fit.params;
    const f = (v: number) => formatNumber(v, locale, 5);
    return distParamsText(p, t, f);
  };
  const best = r.rows.find((x) => x.fit.distribution === r.best);
  return (
    <>
      <table className="result">
        <thead>
          <tr>
            <th>{t("cap.distribution")}</th>
            <th>{t("distid.params")}</th>
            <th>AD (A²)</th>
            <th>{t("hyp.p")}</th>
          </tr>
        </thead>
        <tbody>
          {r.rows.map((row) => (
            <tr key={row.fit.distribution} className={row.fit.distribution === r.best ? "key" : ""}>
              <th>{name(row.fit.distribution)}</th>
              <td className="text">{params(row)}</td>
              <td>{formatNumber(row.fit.ad_statistic, locale, 4)}</td>
              <td className={row.fit.p_value < 0.05 ? "signal" : ""}>{pText(row)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="muted hint">{r.rows.some((x) => x.fit.distribution === "lognormal") ? t("distid.note") : t("distid.onlyNormal")}</p>
      <figure className="chart">
        <figcaption>
          {t("distid.plots")}
          {copyButton && copyButton(() => ref.current!)}
        </figcaption>
        <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("distid.plots")}>
          <rect width={W} height={H} fill="#ffffff" />
          {r.rows.map((row, i) => (
            <Panel
              key={row.fit.distribution}
              row={row}
              x0={50 + (i % cols) * (pw + gap)}
              y0={30 + Math.floor(i / cols) * (ph + gap)}
              w={pw}
              h={ph}
              title={name(row.fit.distribution)}
            />
          ))}
          <text x={14} y={(H - 16) / 2} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle" transform={`rotate(-90 14 ${(H - 16) / 2})`}>
            {t("distid.percent")}
          </text>
          <text x={W / 2} y={H - 8} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {t("distid.data")}
          </text>
        </svg>
      </figure>
      {best && (
        <p className="conclusion">
          {best.fit.p_value < 0.05 ? t("distid.none") : t("distid.best", { name: name(r.best), p: pSentence(best) })}
        </p>
      )}
    </>
  );
}
