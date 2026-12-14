import type { GageComponent, GageResult, OneWayResult, Source, SourceRow } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";

const SOURCE_LABEL: Record<Source, MessageKey> = {
  factor: "anova.source.factor",
  part: "gage.part",
  operator: "gage.operator",
  part_operator: "gage.partOperator",
  error: "reg.error",
  total: "reg.total",
};

export function SourceTable({ rows, factorName }: { rows: SourceRow[]; factorName?: string }) {
  const { t, locale } = useI18n();
  const f = (v: number | null) => (v === null ? "" : formatNumber(v, locale));
  return (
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
        {rows.map((r) => (
          <tr key={r.source}>
            <th>{r.source === "factor" && factorName ? factorName : t(SOURCE_LABEL[r.source])}</th>
            <td>{r.df}</td>
            <td>{f(r.ss)}</td>
            <td>{r.source === "total" ? "" : f(r.ms)}</td>
            <td>{f(r.f)}</td>
            <td className={r.p_value !== null && r.p_value < 0.05 ? "signal" : ""}>
              {r.p_value === null ? "" : formatP(r.p_value, locale)}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export function OneWayView({ result: r, factorName }: { result: OneWayResult; factorName: string }) {
  const { t, locale } = useI18n();
  const f = (v: number | null) => formatNumber(v, locale);
  const p = r.table[0].p_value;
  const level = formatNumber(r.confidence * 100, locale, 3);
  return (
    <>
      <p className="equation">{t("anova.hypotheses")}</p>
      <SourceTable rows={r.table} factorName={factorName} />
      <h4>{t("reg.summary")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("anova.pooledSd")}</th>
            <th>{t("reg.r2")}</th>
            <th>{t("reg.adjR2")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>{f(r.pooled_std_dev)}</td>
            <td>{formatNumber(r.r_squared * 100, locale, 4)}%</td>
            <td>{formatNumber(r.adj_r_squared * 100, locale, 4)}%</td>
          </tr>
        </tbody>
      </table>
      <h4>{t("anova.means")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{factorName}</th>
            <th>N</th>
            <th>{t("desc.mean")}</th>
            <th>{t("desc.stdev")}</th>
            <th>{t("hyp.ci", { level })}</th>
          </tr>
        </thead>
        <tbody>
          {r.groups.map((g) => (
            <tr key={g.level}>
              <th>{g.level}</th>
              <td>{g.n}</td>
              <td>{f(g.mean)}</td>
              <td>{f(g.std_dev)}</td>
              <td>
                ({f(g.ci_lower)}; {f(g.ci_upper)})
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="muted hint">{t("anova.ciNote")}</p>
      {r.tukey && r.tukey.length > 0 && (
        <>
          <h4>{t("anova.tukey", { level })}</h4>
          <table className="result">
            <thead>
              <tr>
                <th>{t("anova.pair")}</th>
                <th>{t("anova.diff")}</th>
                <th>{t("hyp.ci", { level })}</th>
                <th>q</th>
                <th>{t("anova.adjP")}</th>
              </tr>
            </thead>
            <tbody>
              {r.tukey.map((c) => (
                <tr key={`${c.a}|${c.b}`}>
                  <th>
                    {c.a} − {c.b}
                  </th>
                  <td>{f(c.difference)}</td>
                  <td>
                    ({f(c.ci_lower)}; {f(c.ci_upper)})
                  </td>
                  <td>{formatNumber(c.q, locale, 4)}</td>
                  <td className={c.p_value < 1 - r.confidence ? "signal" : ""}>{formatP(c.p_value, locale)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="muted hint">{t("anova.tukeyNote")}</p>
        </>
      )}
      {p !== null && <p className="conclusion">{t(p < 0.05 ? "anova.differ" : "anova.noDiffer")}</p>}
    </>
  );
}

const COMPONENT_LABEL: Record<GageComponent, MessageKey> = {
  total_gage_rr: "gage.c.total_gage_rr",
  repeatability: "gage.c.repeatability",
  reproducibility: "gage.c.reproducibility",
  operator: "gage.c.operator",
  part_operator: "gage.c.part_operator",
  part_to_part: "gage.c.part_to_part",
  total_variation: "gage.c.total_variation",
};

/** Alt bileşenler (tekrarlanabilirlik altındakiler) girintili gösterilir. */
const INDENT: Record<GageComponent, number> = {
  total_gage_rr: 0,
  repeatability: 1,
  reproducibility: 1,
  operator: 2,
  part_operator: 2,
  part_to_part: 0,
  total_variation: 0,
};

export function GageView({ result: r }: { result: GageResult }) {
  const { t, locale } = useI18n();
  const f = (v: number | null) => formatNumber(v, locale);
  const pct = (v: number | null) => (v === null ? "—" : formatNumber(v, locale, 4));
  const hasTol = r.options.tolerance !== null;
  const grr = r.components.find((c) => c.component === "total_gage_rr")!;
  // AIAG MSA ölçütü: %10 altı kabul, %10–30 koşullu, %30 üstü kabul edilemez.
  const basis = hasTol && grr.tolerance_percent !== null ? grr.tolerance_percent : grr.study_var_percent;
  const verdict: MessageKey = basis < 10 ? "gage.ok" : basis <= 30 ? "gage.marginal" : "gage.bad";
  const mult = formatNumber(r.options.study_multiplier, locale, 3);
  return (
    <>
      <p className="muted">
        {t("gage.design", { parts: r.parts, operators: r.operators, replicates: r.replicates })}
      </p>
      <h4>{t("gage.anovaFull")}</h4>
      <SourceTable rows={r.full_table} />
      {r.reduced_table && (
        <>
          <h4>{t("gage.anovaReduced")}</h4>
          <p className="muted hint">{t("gage.interactionRemoved", { alpha: formatNumber(r.options.interaction_alpha, locale, 3) })}</p>
          <SourceTable rows={r.reduced_table} />
        </>
      )}
      <h4>{t("gage.components")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("reg.source")}</th>
            <th>{t("gage.varComp")}</th>
            <th>{t("gage.contribution")}</th>
            <th>{t("desc.stdev")}</th>
            <th>{t("gage.studyVar", { k: mult })}</th>
            <th>{t("gage.studyVarPct")}</th>
            {hasTol && <th>{t("gage.tolerancePct")}</th>}
          </tr>
        </thead>
        <tbody>
          {r.components.map((c) => (
            <tr key={c.component} className={c.component === "total_gage_rr" ? "key" : ""}>
              <th style={{ paddingLeft: 8 + 14 * INDENT[c.component] }}>{t(COMPONENT_LABEL[c.component])}</th>
              <td>{f(c.variance)}</td>
              <td>{pct(c.contribution_percent)}</td>
              <td>{f(c.std_dev)}</td>
              <td>{f(c.study_var)}</td>
              <td>{pct(c.study_var_percent)}</td>
              {hasTol && <td>{pct(c.tolerance_percent)}</td>}
            </tr>
          ))}
        </tbody>
      </table>
      <p>
        {t("gage.ndc")}: <strong>{r.distinct_categories}</strong>
        {r.distinct_categories < 5 ? ` — ${t("gage.ndcLow")}` : ""}
      </p>
      <p className="conclusion">
        {t(verdict, { pct: formatNumber(basis, locale, 3), basis: t(hasTol ? "gage.basisTol" : "gage.basisSv") })}
      </p>
    </>
  );
}
