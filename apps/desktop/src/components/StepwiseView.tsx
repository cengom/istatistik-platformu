import type { SelectionMethod, SelectionResult } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";

const METHOD_KEYS: Record<SelectionMethod, MessageKey> = {
  stepwise: "step.stepwise",
  forward: "step.forward",
  backward: "step.backward",
};

/** Seçim adımları tablosu; son modelin regresyon çıktısı ayrıca gösterilir. */
export function StepwiseSteps({ result: r, names }: { result: SelectionResult; names: string[] }) {
  const { t, locale } = useI18n();
  const f = (v: number) => formatNumber(v, locale);
  const pct = (v: number) => `${formatNumber(v * 100, locale, 4)}%`;
  return (
    <>
      <p className="muted">
        {t("step.summary", {
          method: t(METHOD_KEYS[r.method]),
          ain: formatNumber(r.alpha_enter, locale, 3),
          aout: formatNumber(r.alpha_remove, locale, 3),
        })}
      </p>
      <h4>{t("step.stepsTitle")}</h4>
      {r.steps.length === 0 ? (
        <p className="muted">{r.selected.length === 0 ? t("step.none") : "—"}</p>
      ) : (
        <table className="result">
          <thead>
            <tr>
              <th>{t("step.step")}</th>
              <th>{t("step.action")}</th>
              <th>{t("reg.term")}</th>
              <th>{t("hyp.p")}</th>
              <th className="text">{t("step.model")}</th>
              <th>{t("reg.s")}</th>
              <th>{t("reg.r2")}</th>
              <th>{t("reg.adjR2")}</th>
              <th>{t("step.cp")}</th>
            </tr>
          </thead>
          <tbody>
            {r.steps.map((s, i) => (
              <tr key={i}>
                <td>{i + 1}</td>
                <td className="text">{t(s.action === "enter" ? "step.enter" : "step.remove")}</td>
                <th>{names[s.predictor]}</th>
                <td>{formatP(s.p_value, locale)}</td>
                <td className="text">{s.model.map((m) => names[m]).join(", ") || "—"}</td>
                <td>{f(s.s)}</td>
                <td>{pct(s.r_squared)}</td>
                <td>{pct(s.adj_r_squared)}</td>
                <td>{s.mallows_cp === null ? "" : f(s.mallows_cp)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {r.selected.length === 0 && r.steps.length > 0 && <p className="muted">{t("step.none")}</p>}
      <h4>{t("step.finalTitle")}</h4>
    </>
  );
}
