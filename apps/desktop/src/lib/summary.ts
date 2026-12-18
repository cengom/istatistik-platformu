import type { AnalysisRecord, ChartSeries, ControlChartResult, CapabilityResult } from "../engine/types";
import type { Translate } from "../i18n";
import { formatNumber, formatP } from "./numbers";

/**
 * Sonuç kartının başındaki özet: tek cümlelik karar ve birkaç ana değer.
 *
 * Burada hesap yapılmaz; motorun döndürdüğü değerler seçilir ve görünümlerdeki
 * aynı eşiklerle (α, AIAG yüzdeleri, Cpk 1,33) yorumlanır. Ayrıntılı tablolar ve
 * grafikler kartın altında aynen kalır.
 */
export type Tone = "good" | "warn" | "bad" | "signal" | "neutral";

export interface Kpi {
  label: string;
  value: string;
  tone?: Tone;
}

export interface ResultSummary {
  tone: Tone;
  verdict: string;
  kpis: Kpi[];
}

/** Görünümlerle aynı sabit anlamlılık düzeyi (α belirtilmeyen analizler). */
const ALPHA = 0.05;
/** Yaygın yeterlilik hedefi: Cpk ≥ 1,33 yeterli, 1,00–1,33 sınırda. */
const CPK_GOOD = 1.33;
const CPK_MIN = 1.0;

const STAT_LABEL = { t: "t", z: "Z", chi_squared: "χ²", f: "F", anderson_darling: "A²" } as const;

function seriesSignals(s: ChartSeries): number {
  let n = 0;
  for (const p of s.points) if (p.failed_tests.length > 0) n++;
  return n;
}

function chartSignals(c: ControlChartResult): number {
  return seriesSignals(c.location) + seriesSignals(c.dispersion);
}

function capabilityTone(cpk: number): Tone {
  return cpk >= CPK_GOOD ? "good" : cpk >= CPK_MIN ? "warn" : "bad";
}

const WORST: Tone[] = ["bad", "warn", "signal", "good", "neutral"];
const worst = (...tones: Tone[]): Tone => WORST.find((w) => tones.includes(w)) ?? "neutral";

function capabilityKpis(c: CapabilityResult, t: Translate, locale: string): Kpi[] {
  const f = (v: number | null) => formatNumber(v, locale, 3);
  const kpis: Kpi[] = [
    { label: "Cpk", value: f(c.cpk), tone: capabilityTone(c.cpk) },
    { label: "Ppk", value: f(c.ppk), tone: capabilityTone(c.ppk) },
  ];
  if (c.cp !== null) kpis.push({ label: "Cp", value: f(c.cp) });
  kpis.push({ label: t("sum.ppm"), value: formatNumber(c.ppm_expected_overall.total, locale, 4) });
  return kpis;
}

function capabilityVerdict(c: CapabilityResult, t: Translate, locale: string): string {
  const cpk = formatNumber(c.cpk, locale, 3);
  return c.cpk >= CPK_GOOD
    ? t("sum.cap.good", { cpk })
    : c.cpk >= CPK_MIN
      ? t("sum.cap.marginal", { cpk })
      : t("sum.cap.bad", { cpk });
}

/** Özeti olmayan (yalnız tablo ya da grafik veren) analizler için `null`. */
export function summarize(r: AnalysisRecord, t: Translate, locale: string): ResultSummary | null {
  const f = (v: number | null | undefined, digits = 4) => formatNumber(v, locale, digits);
  const p = (v: number | null | undefined) => formatP(v, locale);
  const o = r.output;
  const s = r.spec;

  switch (o.kind) {
    case "hypothesis_test": {
      if (s.kind !== "hypothesis_test") return null;
      const res = o.result;
      const alpha = 1 - s.confidence;
      const reject = res.p_value < alpha;
      const normality = s.test.type === "normality";
      const a = formatNumber(alpha, locale, 3);
      const kpis: Kpi[] = [{ label: t("sum.p"), value: p(res.p_value), tone: reject ? "signal" : undefined }];
      kpis.push({ label: STAT_LABEL[res.kind], value: f(res.statistic) });
      if (!normality) kpis.push({ label: t("sum.estimate"), value: f(res.estimate) });
      if (res.ci && !normality) {
        const lo = res.ci.lower === null ? "−∞" : f(res.ci.lower);
        const hi = res.ci.upper === null ? "∞" : f(res.ci.upper);
        kpis.push({ label: t("sum.ci", { level: formatNumber(res.ci.level * 100, locale, 3) }), value: `${lo}; ${hi}` });
      }
      return {
        tone: normality ? (reject ? "warn" : "good") : reject ? "signal" : "neutral",
        verdict: normality
          ? t(reject ? "hyp.notNormal" : "hyp.normalOk", { alpha: a })
          : t(reject ? "hyp.reject" : "hyp.noReject", { alpha: a }),
        kpis,
      };
    }
    case "proportion_test": {
      if (s.kind !== "proportion_test") return null;
      const res = o.result;
      const alpha = 1 - s.confidence;
      const reject = res.p_value < alpha;
      return {
        tone: reject ? "signal" : "neutral",
        verdict: t(reject ? "hyp.reject" : "hyp.noReject", { alpha: formatNumber(alpha, locale, 3) }),
        kpis: [
          { label: t("sum.p"), value: p(res.p_value), tone: reject ? "signal" : undefined },
          { label: t("sum.estimate"), value: f(res.estimate) },
          {
            label: t("sum.ci", { level: formatNumber(s.confidence * 100, locale, 3) }),
            value: `${f(res.ci.lower)}; ${f(res.ci.upper)}`,
          },
        ],
      };
    }
    case "nonparametric": {
      const res = o.result;
      const reject = res.p_value < ALPHA;
      const kpis: Kpi[] = [
        { label: t("sum.p"), value: p(res.p_value), tone: reject ? "signal" : undefined },
        { label: t("sum.statistic"), value: f(res.statistic) },
      ];
      if (res.estimate !== null) kpis.push({ label: t("sum.estimate"), value: f(res.estimate) });
      return { tone: reject ? "signal" : "neutral", verdict: t(reject ? "np.reject" : "np.noReject"), kpis };
    }
    case "one_way_anova": {
      const row = o.result.table[0];
      if (!row || row.p_value === null) return null;
      const reject = row.p_value < ALPHA;
      return {
        tone: reject ? "signal" : "neutral",
        verdict: t(reject ? "anova.differ" : "anova.noDiffer"),
        kpis: [
          { label: t("sum.p"), value: p(row.p_value), tone: reject ? "signal" : undefined },
          { label: "F", value: f(row.f) },
          { label: "R²", value: t("sum.percent", { v: formatNumber(o.result.r_squared * 100, locale, 3) }) },
          { label: t("sum.groups"), value: String(o.result.groups.length) },
        ],
      };
    }
    case "equal_variances": {
      const lev = o.result.levene.p_value;
      const differ = lev < ALPHA;
      return {
        tone: differ ? "warn" : "good",
        verdict: t(differ ? "eqvar.differ" : "eqvar.equal"),
        kpis: [
          { label: t("sum.leveneP"), value: p(lev), tone: differ ? "warn" : undefined },
          { label: t("sum.bartlettP"), value: p(o.result.bartlett.p_value) },
        ],
      };
    }
    case "chi_square_independence":
    case "goodness_of_fit": {
      const test = o.kind === "goodness_of_fit" ? o.result.test : o.result.pearson;
      const reject = test.p_value < ALPHA;
      return {
        tone: reject ? "signal" : "neutral",
        verdict: t(reject ? "chi.reject" : "chi.noReject", { alpha: formatNumber(ALPHA, locale, 3) }),
        kpis: [
          { label: t("sum.p"), value: p(test.p_value), tone: reject ? "signal" : undefined },
          { label: "χ²", value: f(test.statistic) },
          { label: t("sum.df"), value: String(test.df) },
        ],
      };
    }
    case "regression": {
      const res = o.result;
      const fp = res.f_p_value;
      const kpis: Kpi[] = [
        { label: "R²", value: t("sum.percent", { v: formatNumber(res.r_squared * 100, locale, 3) }) },
        { label: t("sum.adjR2"), value: t("sum.percent", { v: formatNumber(res.adj_r_squared * 100, locale, 3) }) },
        { label: "S", value: f(res.residual_std_dev) },
      ];
      if (fp === null || fp === undefined) return { tone: "neutral", verdict: t("sum.reg.fit"), kpis };
      const sig = fp < ALPHA;
      kpis.unshift({ label: t("sum.p"), value: p(fp), tone: sig ? "signal" : undefined });
      return { tone: sig ? "signal" : "neutral", verdict: t(sig ? "sum.reg.sig" : "sum.reg.nonsig"), kpis };
    }
    case "control_chart": {
      const n = chartSignals(o.result);
      return {
        tone: n > 0 ? "bad" : "good",
        verdict: n > 0 ? t("sum.chart.unstable", { n }) : t("sum.chart.stable"),
        kpis: [
          { label: t("sum.center"), value: f(o.result.mean, 5) },
          { label: "σ", value: f(o.result.sigma) },
          { label: t("sum.signals"), value: String(n), tone: n > 0 ? "bad" : "good" },
        ],
      };
    }
    case "attribute_chart": {
      const n = seriesSignals(o.result.series);
      return {
        tone: n > 0 ? "bad" : "good",
        verdict: n > 0 ? t("sum.chart.unstable", { n }) : t("sum.chart.stable"),
        kpis: [
          { label: t("sum.center"), value: f(o.result.center, 5) },
          { label: t("sum.signals"), value: String(n), tone: n > 0 ? "bad" : "good" },
        ],
      };
    }
    case "capability":
      return {
        tone: capabilityTone(o.result.cpk),
        verdict: capabilityVerdict(o.result, t, locale),
        kpis: capabilityKpis(o.result, t, locale),
      };
    case "capability_report": {
      const n = chartSignals(o.control);
      const np = o.probability.test.p_value;
      const capTone = capabilityTone(o.capability.cpk);
      // Kararsız süreçte yeterlilik kararı verilmez; önce kararlılık söylenir.
      const verdict = n > 0 ? t("capr.unstable", { n }) : capabilityVerdict(o.capability, t, locale);
      return {
        tone: worst(n > 0 ? "bad" : "good", np < ALPHA ? "warn" : "good", capTone),
        verdict,
        kpis: [
          ...capabilityKpis(o.capability, t, locale),
          { label: t("sum.signals"), value: String(n), tone: n > 0 ? "bad" : "good" },
          { label: t("sum.normalP"), value: p(np), tone: np < ALPHA ? "warn" : undefined },
        ],
      };
    }
    case "gage_rr": {
      const res = o.result;
      const grr = res.components.find((c) => c.component === "total_gage_rr");
      if (!grr) return null;
      const hasTol = res.options.tolerance !== null && grr.tolerance_percent !== null;
      // AIAG MSA ölçütü (GageView ile aynı): %10 altı kabul, %10–30 koşullu, üstü kabul edilemez.
      const basis = hasTol ? grr.tolerance_percent! : grr.study_var_percent;
      const tone: Tone = basis < 10 ? "good" : basis <= 30 ? "warn" : "bad";
      const pct = formatNumber(basis, locale, 3);
      return {
        tone,
        verdict: t(tone === "good" ? "gage.ok" : tone === "warn" ? "gage.marginal" : "gage.bad", {
          pct,
          basis: t(hasTol ? "gage.basisTol" : "gage.basisSv"),
        }),
        kpis: [
          { label: t("sum.grr"), value: t("sum.percent", { v: pct }), tone },
          {
            label: t("gage.ndc"),
            value: String(res.distinct_categories),
            tone: res.distinct_categories < 5 ? "warn" : "good",
          },
        ],
      };
    }
    default:
      return null;
  }
}
