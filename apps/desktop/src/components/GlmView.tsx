import type { GlmResult } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";

export function GlmView({ result: r }: { result: GlmResult }) {
  const { t, locale } = useI18n();
  const f = (v: number | null) => (v === null ? "" : formatNumber(v, locale));
  const p = (v: number | null) => (v === null ? "" : formatP(v, locale));
  const sig = (v: number | null) => (v !== null && v < 0.05 ? "signal" : "");
  const pct = (v: number | null) => (v === null ? "" : `${formatNumber(v * 100, locale, 4)}%`);
  return (
    <>
      {r.factors.length > 0 && (
        <>
          <h4>{t("glm.levelsTitle")}</h4>
          <table className="result">
            <thead>
              <tr>
                <th>{t("doe.factor")}</th>
                <th>{t("glm.levelCount")}</th>
                <th className="text">{t("glm.levels")}</th>
              </tr>
            </thead>
            <tbody>
              {r.factors.map((x) => (
                <tr key={x.name}>
                  <th>{x.name}</th>
                  <td>{x.levels.length}</td>
                  <td className="text">{x.levels.join(", ")}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
      <h4>{t("reg.anova")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("reg.source")}</th>
            <th>{t("reg.df")}</th>
            <th>{t("glm.adjSs")}</th>
            <th>{t("glm.adjMs")}</th>
            <th>{t("reg.f")}</th>
            <th>{t("hyp.p")}</th>
          </tr>
        </thead>
        <tbody>
          {r.anova.map((a, i) => (
            <tr key={i}>
              <th>{a.kind === "term" ? a.term : a.kind === "error" ? t("doe.src.error") : t("doe.src.total")}</th>
              <td>{a.df}</td>
              <td>{f(a.ss)}</td>
              <td>{a.kind === "total" ? "" : f(a.ms)}</td>
              <td>{f(a.f)}</td>
              <td className={sig(a.p_value)}>{p(a.p_value)}</td>
            </tr>
          ))}
        </tbody>
      </table>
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
            <td>{pct(r.r_squared)}</td>
            <td>{pct(r.adj_r_squared)}</td>
            <td>{pct(r.pred_r_squared)}</td>
          </tr>
        </tbody>
      </table>
      <h4>{t("reg.coefficients")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("reg.term")}</th>
            <th className="text">{t("glm.level")}</th>
            <th>{t("reg.coef")}</th>
            <th>{t("reg.se")}</th>
            <th>t</th>
            <th>{t("hyp.p")}</th>
          </tr>
        </thead>
        <tbody>
          {r.coefficients.map((c, i) => (
            <tr key={i}>
              <th>{c.term === "" ? t("reg.constant") : c.term}</th>
              <td className="text">{c.level}</td>
              <td>{f(c.estimate)}</td>
              <td>{f(c.se)}</td>
              <td>{f(c.t)}</td>
              <td className={sig(c.p_value)}>{p(c.p_value)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {r.means.length > 0 && (
        <>
          <h4>{t("glm.meansTitle")}</h4>
          <table className="result">
            <thead>
              <tr>
                <th>{t("doe.factor")}</th>
                <th className="text">{t("glm.level")}</th>
                <th>{t("glm.mean")}</th>
                <th>{t("reg.se")}</th>
              </tr>
            </thead>
            <tbody>
              {r.means.map((m, i) => (
                <tr key={i}>
                  <th>{r.factors[m.factor].name}</th>
                  <td className="text">{m.level}</td>
                  <td>{f(m.mean)}</td>
                  <td>{f(m.se)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="muted hint">{t("glm.meansNote")}</p>
        </>
      )}
    </>
  );
}
