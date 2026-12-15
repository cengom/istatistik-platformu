import type { AnalysisSpec, TestResult } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";

type Spec = Extract<AnalysisSpec, { kind: "hypothesis_test" }>;

const STAT_LABEL: Record<TestResult["kind"], string> = {
  t: "t",
  z: "Z",
  chi_squared: "χ²",
  f: "F",
  anderson_darling: "A²",
};

/** Sonucun gösterileceği başlık; test türüne göre. */
export function hypothesisTitle(spec: Spec): MessageKey {
  return `hyp.type.${spec.test.type}` as MessageKey;
}

export function HypothesisView({ spec, result: r, names }: { spec: Spec; result: TestResult; names: Record<string, string> }) {
  const { t, locale } = useI18n();
  const f = (v: number | null | undefined) => formatNumber(v, locale);
  const test = spec.test;
  const cols = "column" in test ? [test.column] : [test.first, test.second];
  const sampleNames = cols.map((c) => names[c] ?? c);
  if (test.type === "paired_t") sampleNames.push(t("hyp.difference"));

  const alpha = 1 - spec.confidence;
  const reject = r.p_value < alpha;
  const normality = test.type === "normality";
  const level = formatNumber(spec.confidence * 100, locale, 4);

  const estimateLabel: MessageKey = (() => {
    switch (test.type) {
      case "two_sample_t":
      case "paired_t":
        return "hyp.est.difference";
      case "one_variance":
        return "hyp.est.sigma";
      case "two_variances":
        return "hyp.est.ratio";
      default:
        return "hyp.est.mean";
    }
  })();
  const sign = r.alternative === "two_sided" ? "≠" : r.alternative === "less" ? "<" : ">";

  return (
    <>
      <table className="result">
        <thead>
          <tr>
            <th>{t("hyp.sample")}</th>
            <th>N</th>
            <th>{t("desc.mean")}</th>
            <th>{t("desc.stdev")}</th>
            <th>{t("desc.seMean")}</th>
          </tr>
        </thead>
        <tbody>
          {r.samples.map((s, i) => (
            <tr key={i}>
              <th>{sampleNames[i]}</th>
              <td>{s.n}</td>
              <td>{f(s.mean)}</td>
              <td>{f(s.std_dev)}</td>
              <td>{f(s.se_mean)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {normality ? (
        <p className="equation">{t("hyp.normalityHyp")}</p>
      ) : (
        <p className="equation">
          {t("hyp.nullHyp", { param: t(estimateLabel), value: f(r.hypothesized) })} &nbsp;·&nbsp;{" "}
          {t("hyp.altHyp", { param: t(estimateLabel), sign, value: f(r.hypothesized) })}
        </p>
      )}
      <table className="result">
        <thead>
          <tr>
            {!normality && <th>{t(estimateLabel)}</th>}
            {r.ci && <th>{t("hyp.ci", { level })}</th>}
            <th>{STAT_LABEL[r.kind]}</th>
            {r.df !== null && <th>{t("reg.df")}</th>}
            <th>{t("hyp.p")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            {!normality && <td>{f(r.estimate)}</td>}
            {r.ci && (
              <td>
                ({r.ci.lower === null ? "−∞" : f(r.ci.lower)}; {r.ci.upper === null ? "∞" : f(r.ci.upper)})
              </td>
            )}
            <td>{f(r.statistic)}</td>
            {r.df !== null && <td>{r.df2 !== null ? `${f(r.df)}; ${f(r.df2)}` : f(r.df)}</td>}
            <td className={reject ? "signal" : ""}>{formatP(r.p_value, locale)}</td>
          </tr>
        </tbody>
      </table>
      <p className="conclusion">
        {normality
          ? t(reject ? "hyp.notNormal" : "hyp.normalOk", { alpha: formatNumber(alpha, locale, 3) })
          : t(reject ? "hyp.reject" : "hyp.noReject", { alpha: formatNumber(alpha, locale, 3) })}
      </p>
    </>
  );
}
