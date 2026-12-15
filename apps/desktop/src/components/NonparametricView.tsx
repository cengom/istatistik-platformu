import type { AnalysisSpec, NonparametricResult } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";

const SIGN = { two_sided: "≠", less: "<", greater: ">" } as const;

/** Çıktı başlığı için test türü anahtarı. */
export function nonparametricTitle(spec: AnalysisSpec): MessageKey {
  return spec.kind === "nonparametric" ? (`np.type.${spec.test.type}` as MessageKey) : "np.title";
}

export function NonparametricView({ result: r }: { result: NonparametricResult }) {
  const { t, locale } = useI18n();
  const f = (v: number | null) => formatNumber(v, locale, 5);
  const kw = r.test === "kruskal_wallis";
  const wil = r.test === "wilcoxon";
  const param = wil ? t("np.medianSym") : t("np.medianDiff");
  const hyp = kw
    ? t("np.kwHyp")
    : `H₀: ${param} = ${f(r.hypothesized)} · H₁: ${param} ${SIGN[r.alternative]} ${f(r.hypothesized)}`;
  const statName = r.test === "mann_whitney" ? "U" : wil ? "W⁺" : "H";
  return (
    <>
      <p className="equation">{hyp}</p>
      <table className="result">
        <thead>
          <tr>
            <th>{t("np.group")}</th>
            <th>N</th>
            <th>{t("cap.dist.median")}</th>
            {!wil && <th>{t("np.meanRank")}</th>}
            {kw && <th>z</th>}
          </tr>
        </thead>
        <tbody>
          {r.groups.map((g) => (
            <tr key={g.label}>
              <th>{g.label}</th>
              <td>{g.n}</td>
              <td>{f(g.median)}</td>
              {!wil && <td>{f(g.mean_rank)}</td>}
              {kw && <td>{g.z === null ? "" : formatNumber(g.z, locale, 3)}</td>}
            </tr>
          ))}
        </tbody>
      </table>
      <table className="result">
        <thead>
          <tr>
            {r.estimate !== null && <th>{t("np.estimate")}</th>}
            <th>{statName}</th>
            {r.z !== null && <th>z</th>}
            {r.df !== null && <th>{t("reg.df")}</th>}
            <th>{t("hyp.p")}</th>
            <th>{t("np.method")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            {r.estimate !== null && <td>{f(r.estimate)}</td>}
            <td>{f(r.statistic)}</td>
            {r.z !== null && <td>{formatNumber(r.z, locale, 4)}</td>}
            {r.df !== null && <td>{r.df}</td>}
            <td className={r.p_value < 0.05 ? "signal" : ""}>{formatP(r.p_value, locale)}</td>
            <td className="text">{t(`np.method.${r.method}` as MessageKey)}</td>
          </tr>
        </tbody>
      </table>
      <p className="muted hint">
        {t(`np.note.${r.test}` as MessageKey)}
        {r.zeros_dropped > 0 ? ` ${t("np.zeros", { n: r.zeros_dropped })}` : ""}
      </p>
      <p className="conclusion">{r.p_value < 0.05 ? t("np.reject") : t("np.noReject")}</p>
    </>
  );
}
