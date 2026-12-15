import { useRef } from "react";
import type { Assessment, AttributeAgreementResult } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";

const FONT = "-apple-system, Segoe UI, sans-serif";
const WITHIN = "#1f4e8c";
const VS_STD = "#b42318";

/** Değerlendirme tablosu: her satır bir değerlendirici (ya da tek satır). */
function AssessmentTable({ rows, first, level }: { rows: [string, Assessment][]; first: string; level: string }) {
  const { t, locale } = useI18n();
  const f = (v: number) => formatNumber(v, locale, 4);
  return (
    <table className="result">
      <thead>
        <tr>
          <th>{first}</th>
          <th>{t("agree.inspected")}</th>
          <th>{t("agree.matched")}</th>
          <th>{t("agree.percent")}</th>
          <th>{t("hyp.ci", { level })}</th>
          <th>Kappa</th>
          <th>{t("agree.seKappa")}</th>
          <th>z</th>
          <th>{t("hyp.p")}</th>
        </tr>
      </thead>
      <tbody>
        {rows.map(([name, a]) => {
          const k = a.kappa?.overall;
          return (
            <tr key={name}>
              <th>{name}</th>
              <td>{a.matches.inspected}</td>
              <td>{a.matches.matched}</td>
              <td>{f(a.matches.percent)}%</td>
              <td>
                ({f(a.matches.ci_lower)}; {f(a.matches.ci_upper)})
              </td>
              <td className={k && k.kappa < 0.4 ? "signal" : ""}>{k ? f(k.kappa) : "—"}</td>
              <td>{k ? f(k.std_error) : ""}</td>
              <td>{k ? f(k.z) : ""}</td>
              <td>{k ? formatP(k.p_value, locale) : ""}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

/** Kategori başına kappa tablosu. */
function CategoryKappa({ a }: { a: Assessment }) {
  const { t, locale } = useI18n();
  // İki kategoride kategori kappaları genel kappaya eşittir; tablo üç ve üzeri kategoride gösterilir.
  if (!a.kappa || a.kappa.categories.length < 3) return null;
  return (
    <table className="result">
      <thead>
        <tr>
          <th>{t("agree.category")}</th>
          <th>Kappa</th>
          <th>{t("agree.seKappa")}</th>
          <th>z</th>
          <th>{t("hyp.p")}</th>
        </tr>
      </thead>
      <tbody>
        {a.kappa.categories.map((c) => (
          <tr key={c.category ?? ""}>
            <th>{c.category}</th>
            <td>{formatNumber(c.kappa, locale, 4)}</td>
            <td>{formatNumber(c.std_error, locale, 4)}</td>
            <td>{formatNumber(c.z, locale, 4)}</td>
            <td>{formatP(c.p_value, locale)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** Değerlendirici başına uyuşma yüzdesi ve güven aralığı (kendi içinde ve standarda karşı). */
function AgreementChart({ r, copyButton }: { r: AttributeAgreementResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const panels: { title: string; color: string; pick: (i: number) => Assessment | null }[] = [];
  if (r.appraisers.some((a) => a.within)) panels.push({ title: t("agree.within"), color: WITHIN, pick: (i) => r.appraisers[i].within });
  if (r.appraisers.some((a) => a.vs_standard))
    panels.push({ title: t("agree.vsStandard"), color: VS_STD, pick: (i) => r.appraisers[i].vs_standard });
  if (panels.length === 0) return null;
  const pw = 300;
  const ph = 200;
  const P = { l: 50, t: 28, gap: 60, b: 50 };
  const W = P.l + panels.length * pw + (panels.length - 1) * P.gap + 20;
  const H = P.t + ph + P.b;
  const n = r.appraisers.length;
  const y = (v: number) => P.t + ph - (v / 100) * ph;
  return (
    <figure className="chart">
      <figcaption>
        {t("agree.chart")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("agree.chart")}>
        <rect width={W} height={H} fill="#ffffff" />
        {panels.map((panel, k) => {
          const x0 = P.l + k * (pw + P.gap);
          const x = (i: number) => x0 + ((i + 0.5) / n) * pw;
          return (
            <g key={panel.title}>
              <text x={x0 + pw / 2} y={P.t - 10} fontSize={11.5} fill="#1f2a44" fontFamily={FONT} textAnchor="middle">
                {panel.title}
              </text>
              <rect x={x0} y={P.t} width={pw} height={ph} fill="none" stroke="#d8d4cc" />
              {[0, 25, 50, 75, 100].map((v) => (
                <g key={v}>
                  <line x1={x0} x2={x0 + pw} y1={y(v)} y2={y(v)} stroke="#f0eee9" />
                  <text x={x0 - 5} y={y(v) + 3} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
                    {v}%
                  </text>
                </g>
              ))}
              {r.appraisers.map((a, i) => {
                const s = panel.pick(i);
                return (
                  <g key={a.appraiser}>
                    <text x={x(i)} y={P.t + ph + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
                      {a.appraiser}
                    </text>
                    {s && (
                      <>
                        <line x1={x(i)} x2={x(i)} y1={y(s.matches.ci_lower)} y2={y(s.matches.ci_upper)} stroke={panel.color} strokeWidth={1.5} />
                        {[s.matches.ci_lower, s.matches.ci_upper].map((v, j) => (
                          <line key={j} x1={x(i) - 6} x2={x(i) + 6} y1={y(v)} y2={y(v)} stroke={panel.color} strokeWidth={1.5} />
                        ))}
                        <circle cx={x(i)} cy={y(s.matches.percent)} r={4} fill={panel.color}>
                          <title>
                            {a.appraiser}: {formatNumber(s.matches.percent, locale, 4)}%
                          </title>
                        </circle>
                      </>
                    )}
                  </g>
                );
              })}
              <text x={x0 + pw / 2} y={P.t + ph + 32} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
                {t("agree.appraiser")}
              </text>
            </g>
          );
        })}
      </svg>
    </figure>
  );
}

export function AgreementView({ result: r, copyButton }: { result: AttributeAgreementResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const level = formatNumber(r.confidence * 100, locale, 3);
  const within = r.appraisers.filter((a) => a.within).map((a) => [a.appraiser, a.within!] as [string, Assessment]);
  const vsStd = r.appraisers.filter((a) => a.vs_standard).map((a) => [a.appraiser, a.vs_standard!] as [string, Assessment]);
  const overall = r.all_vs_standard ?? r.between;
  const k = overall.kappa?.overall.kappa;
  return (
    <>
      <p className="muted hint">
        {t("agree.summary", { parts: r.parts, appraisers: r.appraisers.length, trials: r.trials, categories: r.categories.join(", ") })}
      </p>
      {within.length > 0 && (
        <>
          <h4>{t("agree.within")}</h4>
          <TableNote text={t("agree.withinNote")} />
          <AssessmentTable rows={within} first={t("agree.appraiser")} level={level} />
        </>
      )}
      {vsStd.length > 0 && (
        <>
          <h4>{t("agree.vsStandard")}</h4>
          <TableNote text={t("agree.vsStandardNote")} />
          <AssessmentTable rows={vsStd} first={t("agree.appraiser")} level={level} />
        </>
      )}
      <h4>{t("agree.between")}</h4>
      <TableNote text={t("agree.betweenNote")} />
      <AssessmentTable rows={[[t("agree.allAppraisers"), r.between]]} first="" level={level} />
      <CategoryKappa a={r.between} />
      {r.all_vs_standard && (
        <>
          <h4>{t("agree.allVsStandard")}</h4>
          <TableNote text={t("agree.allVsStandardNote")} />
          <AssessmentTable rows={[[t("agree.allAppraisers"), r.all_vs_standard]]} first="" level={level} />
          <CategoryKappa a={r.all_vs_standard} />
        </>
      )}
      <AgreementChart r={r} copyButton={copyButton} />
      <p className="muted hint">{t("agree.kappaGuide")}</p>
      {k !== undefined && (
        <p className="conclusion">
          {k >= 0.75 ? t("agree.good", { k: formatNumber(k, locale, 3) }) : k >= 0.4 ? t("agree.fair", { k: formatNumber(k, locale, 3) }) : t("agree.poor", { k: formatNumber(k, locale, 3) })}
        </p>
      )}
    </>
  );
}

function TableNote({ text }: { text: string }) {
  return <p className="muted hint">{text}</p>;
}
