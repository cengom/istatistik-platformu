import type { AnalysisRecord, RegressionResult, Summary } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";

export interface OutputEntry {
  record?: AnalysisRecord;
  error?: string;
  /** Sütun kimliğinden ada; regresyon terim adları için. */
  names: Record<string, string>;
}

const SUMMARY_ROWS: [MessageKey, keyof Summary][] = [
  ["desc.n", "n"],
  ["desc.missing", "n_missing"],
  ["desc.mean", "mean"],
  ["desc.seMean", "se_mean"],
  ["desc.stdev", "std_dev"],
  ["desc.variance", "variance"],
  ["desc.cv", "cv_percent"],
  ["desc.min", "min"],
  ["desc.q1", "q1"],
  ["desc.median", "median"],
  ["desc.q3", "q3"],
  ["desc.max", "max"],
  ["desc.range", "range"],
  ["desc.iqr", "iqr"],
  ["desc.skewness", "skewness"],
  ["desc.kurtosis", "kurtosis"],
];

function DescriptiveTable({ columns }: { columns: { name: string; summary: Summary }[] }) {
  const { t, locale } = useI18n();
  return (
    <table className="result">
      <thead>
        <tr>
          <th>{t("desc.variable")}</th>
          {SUMMARY_ROWS.map(([label]) => (
            <th key={label}>{t(label)}</th>
          ))}
        </tr>
      </thead>
      <tbody>
        {columns.map((c) => (
          <tr key={c.name}>
            <th>{c.name}</th>
            {SUMMARY_ROWS.map(([label, key]) => (
              <td key={label}>{formatNumber(c.summary[key], locale)}</td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function RegressionView({ result, terms, response }: { result: RegressionResult; terms: string[]; response: string }) {
  const { t, locale } = useI18n();
  const f = (v: number) => formatNumber(v, locale);
  const termName = (p: number | null) => (p === null ? t("reg.constant") : terms[p]);
  const equation =
    `${response} = ` +
    result.coefficients
      .map((c, i) => {
        const v = f(Math.abs(c.estimate));
        const sign = c.estimate < 0 ? "- " : i === 0 ? "" : "+ ";
        return c.predictor === null ? `${sign}${v}` : `${sign}${v} ${termName(c.predictor)}`;
      })
      .join(" ");
  const total = { df: result.regression.df + result.residual.df, ss: result.regression.ss + result.residual.ss };
  return (
    <>
      <h4>{t("reg.equation")}</h4>
      <p className="equation">{equation}</p>
      <h4>{t("reg.coefficients")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("reg.term")}</th>
            <th>{t("reg.coef")}</th>
            <th>{t("reg.se")}</th>
            <th>{t("reg.t")}</th>
          </tr>
        </thead>
        <tbody>
          {result.coefficients.map((c) => (
            <tr key={String(c.predictor)}>
              <th>{termName(c.predictor)}</th>
              <td>{f(c.estimate)}</td>
              <td>{f(c.std_error)}</td>
              <td>{f(c.t_value)}</td>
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
            <th>{t("reg.n")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>{f(result.residual_std_dev)}</td>
            <td>{formatNumber(result.r_squared * 100, locale, 4)}%</td>
            <td>{formatNumber(result.adj_r_squared * 100, locale, 4)}%</td>
            <td>{result.n}</td>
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
          </tr>
        </thead>
        <tbody>
          <tr>
            <th>{t("reg.regression")}</th>
            <td>{result.regression.df}</td>
            <td>{f(result.regression.ss)}</td>
            <td>{f(result.regression.ms)}</td>
            <td>{f(result.f_value)}</td>
          </tr>
          <tr>
            <th>{t("reg.error")}</th>
            <td>{result.residual.df}</td>
            <td>{f(result.residual.ss)}</td>
            <td>{f(result.residual.ms)}</td>
            <td />
          </tr>
          <tr>
            <th>{t("reg.total")}</th>
            <td>{total.df}</td>
            <td>{f(total.ss)}</td>
            <td />
            <td />
          </tr>
        </tbody>
      </table>
    </>
  );
}

export function OutputPane({ entries }: { entries: OutputEntry[] }) {
  const { t, locale } = useI18n();
  if (entries.length === 0) return <p className="muted">{t("output.empty")}</p>;
  return (
    <div className="output-list">
      {entries.map((e, i) => {
        if (e.error) {
          return (
            <section key={i} className="output-entry error">
              {e.error}
            </section>
          );
        }
        const r = e.record!;
        const when = new Date(r.created_at).toLocaleString(locale);
        return (
          <section key={r.id} className="output-entry">
            <header>
              <h3>{r.output.kind === "descriptive" ? t("desc.title") : t("reg.title")}</h3>
              <time>{when}</time>
            </header>
            {r.output.kind === "descriptive" && <DescriptiveTable columns={r.output.columns} />}
            {r.output.kind === "regression" && r.spec.kind === "regression" && (
              <RegressionView
                result={r.output.result}
                response={e.names[r.spec.response] ?? r.spec.response}
                terms={r.spec.predictors.map((p) => e.names[p] ?? p)}
              />
            )}
          </section>
        );
      })}
    </div>
  );
}
