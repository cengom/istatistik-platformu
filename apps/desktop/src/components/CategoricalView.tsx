import type {
  AnalysisSpec,
  ChiSquareStatistic,
  ContingencyResult,
  GoodnessOfFitResult,
  ProportionTestResult,
} from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";

type ProportionSpecEntry = Extract<AnalysisSpec, { kind: "proportion_test" }>;

/** Sonuç başlığı: tek ya da iki oran. */
export function proportionTitle(spec: ProportionSpecEntry): MessageKey {
  return spec.test.type === "one" ? "cat.type.proportion_one" : "cat.type.proportion_two";
}

const ALPHA = 0.05;

export function ProportionView({ spec, result: r }: { spec: ProportionSpecEntry; result: ProportionTestResult }) {
  const { t, locale } = useI18n();
  const f = (v: number | null | undefined) => formatNumber(v, locale);
  const two = r.samples.length === 2;
  const alpha = 1 - spec.confidence;
  const reject = r.p_value < alpha;
  const level = formatNumber(spec.confidence * 100, locale, 4);
  const param = two ? "p₁ − p₂" : "p";
  const sign = r.alternative === "two_sided" ? "≠" : r.alternative === "less" ? "<" : ">";
  const methodNote: MessageKey = two
    ? r.pooled
      ? "prop.note.pooled"
      : "prop.note.unpooled"
    : r.method === "exact"
      ? "prop.note.exact"
      : "prop.note.normal";

  return (
    <>
      <table className="result">
        <thead>
          <tr>
            <th>{t("hyp.sample")}</th>
            <th>{t("prop.events")}</th>
            <th>{t("prop.trials")}</th>
            <th>{t("prop.proportion")}</th>
          </tr>
        </thead>
        <tbody>
          {r.samples.map((s, i) => (
            <tr key={i}>
              <th>{two ? i + 1 : 1}</th>
              <td>{s.events}</td>
              <td>{s.trials}</td>
              <td>{f(s.proportion)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="equation">
        {t("hyp.nullHyp", { param, value: f(r.hypothesized) })} &nbsp;·&nbsp;{" "}
        {t("hyp.altHyp", { param, sign, value: f(r.hypothesized) })}
      </p>
      <table className="result">
        <thead>
          <tr>
            <th>{two ? "p̂₁ − p̂₂" : "p̂"}</th>
            <th>{t("hyp.ci", { level })}</th>
            {r.statistic !== null && <th>Z</th>}
            <th>{t("hyp.p")}</th>
            {r.fisher_p_value != null && <th>{t("prop.fisherP")}</th>}
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>{f(r.estimate)}</td>
            <td>
              ({r.ci.lower === null ? "−∞" : f(r.ci.lower)}; {r.ci.upper === null ? "∞" : f(r.ci.upper)})
            </td>
            {r.statistic !== null && <td>{f(r.statistic)}</td>}
            <td className={reject ? "signal" : ""}>{formatP(r.p_value, locale)}</td>
            {r.fisher_p_value != null && (
              <td className={r.fisher_p_value < alpha ? "signal" : ""}>{formatP(r.fisher_p_value, locale)}</td>
            )}
          </tr>
        </tbody>
      </table>
      <p className="muted">{t(methodNote)}</p>
      <p className="conclusion">
        {t(reject ? "hyp.reject" : "hyp.noReject", { alpha: formatNumber(alpha, locale, 3) })}
      </p>
    </>
  );
}

function StatTable({ rows }: { rows: [string, ChiSquareStatistic][] }) {
  const { t, locale } = useI18n();
  return (
    <table className="result">
      <thead>
        <tr>
          <th />
          <th>χ²</th>
          <th>{t("reg.df")}</th>
          <th>{t("hyp.p")}</th>
        </tr>
      </thead>
      <tbody>
        {rows.map(([label, s]) => (
          <tr key={label}>
            <th>{label}</th>
            <td>{formatNumber(s.statistic, locale)}</td>
            <td>{s.df}</td>
            <td className={s.p_value < ALPHA ? "signal" : ""}>{formatP(s.p_value, locale)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Conclusion({ p, low, cells }: { p: number; low: number; cells: number }) {
  const { t, locale } = useI18n();
  return (
    <>
      {low > 0 && <p className="muted">{t("chi.lowExpected", { n: low, cells })}</p>}
      <p className="conclusion">
        {t(p < ALPHA ? "chi.reject" : "chi.noReject", { alpha: formatNumber(ALPHA, locale, 3) })}
      </p>
    </>
  );
}

export function ContingencyView({ result: r }: { result: ContingencyResult }) {
  const { t, locale } = useI18n();
  const f = (v: number) => formatNumber(v, locale, 4);
  return (
    <>
      <p className="muted">{t("chi.cellLegend")}</p>
      <table className="result">
        <thead>
          <tr>
            <th />
            {r.column_labels.map((c) => (
              <th key={c}>{c}</th>
            ))}
            <th>{t("reg.total")}</th>
          </tr>
        </thead>
        <tbody>
          {r.row_labels.map((row, i) => (
            <tr key={row + i}>
              <th>{row}</th>
              {r.observed[i].map((o, j) => (
                <td key={j} className="cell-stack">
                  {formatNumber(o, locale)}
                  <br />
                  <span className="muted">{f(r.expected[i][j])}</span>
                  <br />
                  <span className="muted">{f(r.contributions[i][j])}</span>
                </td>
              ))}
              <td>{formatNumber(r.row_totals[i], locale)}</td>
            </tr>
          ))}
          <tr>
            <th>{t("reg.total")}</th>
            {r.column_totals.map((c, j) => (
              <td key={j}>{formatNumber(c, locale)}</td>
            ))}
            <td>{formatNumber(r.total, locale)}</td>
          </tr>
        </tbody>
      </table>
      <StatTable
        rows={[
          [t("chi.pearson"), r.pearson],
          [t("chi.likelihood"), r.likelihood_ratio],
        ]}
      />
      <p className="equation">{t("chi.indepHyp")}</p>
      <Conclusion p={r.pearson.p_value} low={r.low_expected} cells={r.observed.length * r.column_labels.length} />
    </>
  );
}

export function GoodnessOfFitView({ result: r }: { result: GoodnessOfFitResult }) {
  const { t, locale } = useI18n();
  const f = (v: number) => formatNumber(v, locale, 4);
  return (
    <>
      <table className="result">
        <thead>
          <tr>
            <th>{t("gof.category")}</th>
            <th>{t("gof.observedShort")}</th>
            <th>{t("gof.proportion")}</th>
            <th>{t("gof.expected")}</th>
            <th>{t("gof.contribution")}</th>
          </tr>
        </thead>
        <tbody>
          {r.categories.map((c, i) => (
            <tr key={c + i}>
              <th>{c}</th>
              <td>{formatNumber(r.observed[i], locale)}</td>
              <td>{f(r.proportions[i])}</td>
              <td>{f(r.expected[i])}</td>
              <td>{f(r.contributions[i])}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <StatTable rows={[[t("chi.pearson"), r.test]]} />
      <p className="equation">{t("gof.hyp")}</p>
      <Conclusion p={r.test.p_value} low={r.low_expected} cells={r.categories.length} />
    </>
  );
}
