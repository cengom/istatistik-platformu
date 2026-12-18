import { useRef, useState } from "react";
import type {
  EqualVariancesResult,
  GageComponent,
  GageResult,
  LevelMean,
  OneWayResult,
  PairComparison,
  Source,
  SourceRow,
  TwoWayResult,
} from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { ResidualPlots } from "./ResidualPlots";
import { minOf, maxOf } from "../lib/plot";

const SOURCE_LABEL: Record<Source, MessageKey> = {
  factor: "anova.source.factor",
  part: "gage.part",
  operator: "gage.operator",
  part_operator: "gage.partOperator",
  part_within_operator: "gage.partWithinOperator",
  factor_a: "anova.source.factor",
  factor_b: "anova.source.factor",
  interaction: "anova2.interaction",
  error: "reg.error",
  total: "reg.total",
};

export function SourceTable({ rows, factorName, names }: { rows: SourceRow[]; factorName?: string; names?: [string, string] }) {
  const { t, locale } = useI18n();
  const f = (v: number | null) => (v === null ? "" : formatNumber(v, locale));
  const sourceLabel = (src: Source) => {
    if (src === "factor" && factorName) return factorName;
    if (names && src === "factor_a") return names[0];
    if (names && src === "factor_b") return names[1];
    if (names && src === "interaction") return `${names[0]} × ${names[1]}`;
    return t(SOURCE_LABEL[src]);
  };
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
            <th>{sourceLabel(r.source)}</th>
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

/** Tukey çoklu karşılaştırma tablosu. */
export function TukeyTable({
  pairs,
  confidence,
  stat = "q",
  pLabel,
}: {
  pairs: PairComparison[];
  confidence: number;
  stat?: string;
  pLabel?: string;
}) {
  const { t, locale } = useI18n();
  const f = (v: number) => formatNumber(v, locale);
  const level = formatNumber(confidence * 100, locale, 3);
  return (
    <table className="result">
      <thead>
        <tr>
          <th>{t("anova.pair")}</th>
          <th>{t("anova.diff")}</th>
          <th>{t("hyp.ci", { level })}</th>
          <th>{stat}</th>
          <th>{pLabel ?? t("anova.adjP")}</th>
        </tr>
      </thead>
      <tbody>
        {pairs.map((c) => (
          <tr key={`${c.a}|${c.b}`}>
            <th>
              {c.a} − {c.b}
            </th>
            <td>{f(c.difference)}</td>
            <td>
              ({f(c.ci_lower)}; {f(c.ci_upper)})
            </td>
            <td>{formatNumber(c.q, locale, 4)}</td>
            <td className={c.p_value < 1 - confidence ? "signal" : ""}>{formatP(c.p_value, locale)}</td>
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
      <Comparisons r={r} level={level} />
      {p !== null && <p className="conclusion">{t(p < 0.05 ? "anova.differ" : "anova.noDiffer")}</p>}
    </>
  );
}

type CompMethod = "tukey" | "fisher" | "games_howell" | "dunnett";

/** Çoklu karşılaştırma: motor üç yöntemi de hesaplar, burada biri seçilip gösterilir. */
function Comparisons({ r, level }: { r: OneWayResult; level: string }) {
  const { t } = useI18n();
  const list = (x: CompMethod) => (x === "dunnett" ? (r.dunnett?.comparisons ?? []) : (r[x] ?? []));
  // Kontrol seçildiyse Dunnett önce gelir.
  const order: CompMethod[] = r.dunnett ? ["dunnett", "tukey", "fisher", "games_howell"] : ["tukey", "fisher", "games_howell"];
  const available = order.filter((x) => list(x).length > 0);
  const [method, setMethod] = useState<CompMethod>(available[0] ?? "tukey");
  if (available.length === 0) return null;
  const m = available.includes(method) ? method : available[0];
  const pairs = list(m);
  return (
    <>
      <div className="comp-head">
        <h4>{t(`anova.comp.${m}` as MessageKey, { level, control: r.dunnett?.control ?? "" })}</h4>
        {available.length > 1 && (
          <label className="inline-field">
            <span>{t("anova.comp.method")}</span>
            <select value={m} onChange={(e) => setMethod(e.target.value as CompMethod)}>
              {available.map((x) => (
                <option key={x} value={x}>
                  {t(`anova.comp.name.${x}` as MessageKey)}
                </option>
              ))}
            </select>
          </label>
        )}
      </div>
      <TukeyTable
        pairs={pairs}
        confidence={r.confidence}
        stat={m === "fisher" || m === "dunnett" ? "|t|" : "q"}
        pLabel={m === "fisher" ? t("anova.comp.individualP") : undefined}
      />
      <p className="muted hint">{t(`anova.comp.note.${m}` as MessageKey)}</p>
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
        {t(r.options.nested ? "gage.designNested" : "gage.design", { parts: r.parts, operators: r.operators, replicates: r.replicates })}
      </p>
      <h4>{t(r.options.nested ? "gage.anovaNested" : "gage.anovaFull")}</h4>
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

const FONT = "-apple-system, Segoe UI, sans-serif";
const SERIES = ["#1f4e8c", "#b42318", "#2f7d4a", "#a15c00", "#6b3fa0", "#0f766e", "#9d174d", "#4b5563"];
const DASH = ["", "6 3", "2 3", "8 3 2 3"];

/** Etkileşim grafiği: x ekseninde A düzeyleri, her B düzeyi için bir çizgi (hücre ortalamaları). */
function TwoWayInteractionPlot({
  r,
  nameA,
  nameB,
  copyButton,
}: {
  r: TwoWayResult;
  nameA: string;
  nameB: string;
  copyButton?: CopyFactory;
}) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const la = r.levels_a.map((l) => l.level);
  const lb = r.levels_b.map((l) => l.level);
  const means = r.cells.map((c) => c.mean).filter((m): m is number => m !== null);
  if (means.length === 0) return null;
  const lo = minOf(means);
  const hi = maxOf(means);
  const pad = (hi - lo) * 0.1 || 1;
  const W = 620;
  const legendRows = Math.ceil(lb.length / 4);
  const H = 300 + legendRows * 16;
  const P = { l: 70, r: 20, t: 16, b: 60 + legendRows * 16 };
  const x = (i: number) => (la.length === 1 ? P.l + (W - P.l - P.r) / 2 : P.l + 20 + (i / (la.length - 1)) * (W - P.l - P.r - 40));
  const y = (v: number) => P.t + ((hi + pad - v) / (hi - lo + 2 * pad)) * (H - P.t - P.b);
  const mean = (a: string, b: string) => r.cells.find((c) => c.a === a && c.b === b)?.mean ?? null;
  const ticks = [lo, (lo + hi) / 2, hi];
  return (
    <figure className="chart">
      <figcaption>
        {t("anova2.interactionPlot")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("anova2.interactionPlot")}>
        <rect width={W} height={H} fill="#ffffff" />
        <rect x={P.l} y={P.t} width={W - P.l - P.r} height={H - P.t - P.b} fill="none" stroke="#d8d4cc" />
        {ticks.map((v, i) => (
          <text key={i} x={P.l - 5} y={y(v) + 3} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
            {formatNumber(v, locale, 4)}
          </text>
        ))}
        <text
          x={16}
          y={(P.t + H - P.b) / 2}
          fontSize={10}
          fill="#6b7280"
          fontFamily={FONT}
          textAnchor="middle"
          transform={`rotate(-90 16 ${(P.t + H - P.b) / 2})`}
        >
          {t("anova2.meanAxis")}
        </text>
        {la.map((a, i) => (
          <text key={a} x={x(i)} y={H - P.b + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {a}
          </text>
        ))}
        <text x={(P.l + W - P.r) / 2} y={H - P.b + 30} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
          {nameA}
        </text>
        {lb.map((b, j) => {
          const color = SERIES[j % SERIES.length];
          const pts = la.map((a, i) => [x(i), mean(a, b)] as const).filter((p): p is readonly [number, number] => p[1] !== null);
          return (
            <g key={b}>
              <polyline
                points={pts.map(([px, v]) => `${px},${y(v)}`).join(" ")}
                fill="none"
                stroke={color}
                strokeWidth={1.6}
                strokeDasharray={DASH[j % DASH.length]}
              />
              {pts.map(([px, v], i) => (
                <circle key={i} cx={px} cy={y(v)} r={3} fill={color}>
                  <title>
                    {b}: {formatNumber(v, locale, 5)}
                  </title>
                </circle>
              ))}
              <g transform={`translate(${P.l + (j % 4) * 130}, ${H - P.b + 46 + Math.floor(j / 4) * 16})`}>
                <line x1={0} x2={22} y1={-3} y2={-3} stroke={color} strokeWidth={1.6} strokeDasharray={DASH[j % DASH.length]} />
                <text x={28} y={0} fontSize={9.5} fill="#1f2a44" fontFamily={FONT}>
                  {nameB}: {b}
                </text>
              </g>
            </g>
          );
        })}
      </svg>
    </figure>
  );
}

/** Ana etkiler grafiği: her faktör için uydurulan düzey ortalamaları, genel ortalama kesikli çizgi. */
function MainEffects({ panels, copyButton }: { panels: [string, LevelMean[]][]; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const all = panels.flatMap(([, l]) => l.map((x) => x.fitted_mean));
  const lo = minOf(all);
  const hi = maxOf(all);
  const pad = (hi - lo) * 0.12 || 1;
  const pw = 260;
  const ph = 180;
  const P = { l: 62, t: 26, gap: 30, b: 44 };
  const W = P.l + panels.length * pw + (panels.length - 1) * P.gap + 16;
  const H = P.t + ph + P.b;
  const y = (v: number) => P.t + ((hi + pad - v) / (hi - lo + 2 * pad)) * ph;
  const grand = panels[0][1].reduce((a, x) => a + x.fitted_mean, 0) / panels[0][1].length;
  return (
    <figure className="chart">
      <figcaption>
        {t("anova2.mainEffects")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("anova2.mainEffects")}>
        <rect width={W} height={H} fill="#ffffff" />
        {[lo, hi].map((v, i) => (
          <text key={i} x={P.l - 5} y={y(v) + 3} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
            {formatNumber(v, locale, 4)}
          </text>
        ))}
        {panels.map(([name, levels], k) => {
          const x0 = P.l + k * (pw + P.gap);
          const x = (i: number) => x0 + 20 + (levels.length === 1 ? 0 : (i / (levels.length - 1)) * (pw - 40));
          return (
            <g key={name}>
              <rect x={x0} y={P.t} width={pw} height={ph} fill="none" stroke="#d8d4cc" />
              <text x={x0 + pw / 2} y={P.t - 8} fontSize={11} fill="#1f2a44" fontFamily={FONT} textAnchor="middle">
                {name}
              </text>
              <line x1={x0} x2={x0 + pw} y1={y(grand)} y2={y(grand)} stroke="#9ca3af" strokeDasharray="3 3" />
              <polyline points={levels.map((l, i) => `${x(i)},${y(l.fitted_mean)}`).join(" ")} fill="none" stroke={SERIES[0]} strokeWidth={1.6} />
              {levels.map((l, i) => (
                <g key={l.level}>
                  <circle cx={x(i)} cy={y(l.fitted_mean)} r={3.2} fill={SERIES[0]}>
                    <title>
                      {l.level}: {formatNumber(l.fitted_mean, locale, 5)}
                    </title>
                  </circle>
                  <text x={x(i)} y={P.t + ph + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
                    {l.level}
                  </text>
                </g>
              ))}
            </g>
          );
        })}
      </svg>
    </figure>
  );
}

export function TwoWayView({
  result: r,
  nameA,
  nameB,
  copyButton,
}: {
  result: TwoWayResult;
  nameA: string;
  nameB: string;
  copyButton?: CopyFactory;
}) {
  const { t, locale } = useI18n();
  const f = (v: number | null) => formatNumber(v, locale);
  const lb = r.levels_b;
  const significant = r.table
    .filter((row) => row.p_value !== null && row.p_value < 0.05)
    .map((row) =>
      row.source === "factor_a" ? nameA : row.source === "factor_b" ? nameB : `${nameA} × ${nameB}`,
    );
  const interactionRow = r.table.find((row) => row.source === "interaction");
  return (
    <>
      <SourceTable rows={r.table} names={[nameA, nameB]} />
      <p className="muted hint">{r.balanced ? t("anova2.balanced") : t("anova2.adjusted")}</p>
      <h4>{t("reg.summary")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>S</th>
            <th>{t("reg.r2")}</th>
            <th>{t("reg.adjR2")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>{f(r.std_dev)}</td>
            <td>{formatNumber(r.r_squared * 100, locale, 4)}%</td>
            <td>{formatNumber(r.adj_r_squared * 100, locale, 4)}%</td>
          </tr>
        </tbody>
      </table>
      <h4>{t("anova2.cellMeans")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>
              {nameA} \ {nameB}
            </th>
            {lb.map((b) => (
              <th key={b.level}>{b.level}</th>
            ))}
            <th>{t("anova2.rowMean")}</th>
          </tr>
        </thead>
        <tbody>
          {r.levels_a.map((a) => (
            <tr key={a.level}>
              <th>{a.level}</th>
              {lb.map((b) => {
                const c = r.cells.find((x) => x.a === a.level && x.b === b.level);
                return (
                  <td key={b.level} title={`N = ${c?.n ?? 0}`}>
                    {c?.mean == null ? "—" : f(c.mean)}
                  </td>
                );
              })}
              <td>{f(a.mean)}</td>
            </tr>
          ))}
          <tr>
            <th>{t("anova2.colMean")}</th>
            {lb.map((b) => (
              <td key={b.level}>{f(b.mean)}</td>
            ))}
            <td />
          </tr>
        </tbody>
      </table>
      <MainEffects
        panels={[
          [nameA, r.levels_a],
          [nameB, r.levels_b],
        ]}
        copyButton={copyButton}
      />
      {!r.balanced && <p className="muted hint">{t("anova2.fittedNote")}</p>}
      <TwoWayInteractionPlot r={r} nameA={nameA} nameB={nameB} copyButton={copyButton} />
      {interactionRow && interactionRow.p_value !== null && interactionRow.p_value < 0.05 && (
        <p className="muted hint">{t("anova2.interactionNote")}</p>
      )}
      {(
        [
          [nameA, r.tukey_a],
          [nameB, r.tukey_b],
        ] as [string, PairComparison[]][]
      ).map(([name, pairs]) => (
        <div key={name}>
          <h4>{t("anova2.tukey", { factor: name, level: formatNumber(r.confidence * 100, locale, 3) })}</h4>
          <TukeyTable pairs={pairs} confidence={r.confidence} />
        </div>
      ))}
      <p className="muted hint">{t("anova2.tukeyNote")}</p>
      <ResidualPlots fitted={r.fitted} diagnostics={r.diagnostics} copyButton={copyButton} />
      <p className="conclusion">
        {significant.length > 0 ? t("anova2.significant", { terms: significant.join(", ") }) : t("anova2.noneSignificant")}
      </p>
    </>
  );
}

/** Eşit varyans testi: grup σ aralıkları (Bonferroni), Bartlett ve Levene. */
export function EqualVariancesView({
  result: r,
  factorName,
  copyButton,
}: {
  result: EqualVariancesResult;
  factorName: string;
  copyButton?: CopyFactory;
}) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const f = (v: number) => formatNumber(v, locale, 4);
  const level = formatNumber(r.confidence * 100, locale, 3);
  const k = r.groups.length;
  const W = 620;
  const rowH = 26;
  const P = { l: 110, r: 30, t: 14, b: 34 };
  const H = P.t + k * rowH + P.b;
  const hi = maxOf(r.groups.map((g) => g.ci_upper));
  const x = (v: number) => P.l + (v / (hi * 1.05)) * (W - P.l - P.r);
  const lev = r.levene.p_value;
  return (
    <>
      <p className="equation">{t("eqvar.hypotheses")}</p>
      <table className="result">
        <thead>
          <tr>
            <th>{t("eqvar.test")}</th>
            <th>{t("eqvar.statistic")}</th>
            <th>{t("reg.df")}</th>
            <th>{t("hyp.p")}</th>
          </tr>
        </thead>
        <tbody>
          {(
            [
              [t("eqvar.levene"), r.levene],
              [t("eqvar.bartlett"), r.bartlett],
            ] as const
          ).map(([name, v]) => (
            <tr key={name}>
              <th>{name}</th>
              <td>{f(v.statistic)}</td>
              <td>{v.df2 === null ? v.df1 : `${v.df1}; ${v.df2}`}</td>
              <td className={v.p_value < 0.05 ? "signal" : ""}>{formatP(v.p_value, locale)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="muted hint">{t("eqvar.note")}</p>
      <h4>{t("eqvar.intervals", { level })}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{factorName}</th>
            <th>N</th>
            <th>{t("desc.stdev")}</th>
            <th>{t("hyp.ci", { level })}</th>
          </tr>
        </thead>
        <tbody>
          {r.groups.map((g) => (
            <tr key={g.level}>
              <th>{g.level}</th>
              <td>{g.n}</td>
              <td>{f(g.std_dev)}</td>
              <td>
                ({f(g.ci_lower)}; {f(g.ci_upper)})
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <figure className="chart">
        <figcaption>
          {t("eqvar.chart")}
          {copyButton && copyButton(() => ref.current!)}
        </figcaption>
        <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("eqvar.chart")}>
          <rect width={W} height={H} fill="#ffffff" />
          <line x1={P.l} x2={W - P.r} y1={H - P.b} y2={H - P.b} stroke="#d8d4cc" />
          {[0, 0.25, 0.5, 0.75, 1].map((q) => (
            <text key={q} x={x(q * hi)} y={H - P.b + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
              {formatNumber(q * hi, locale, 3)}
            </text>
          ))}
          {r.groups.map((g, i) => {
            const y = P.t + i * rowH + rowH / 2;
            return (
              <g key={g.level}>
                <text x={P.l - 8} y={y + 4} fontSize={10.5} fill="#1f2a44" fontFamily={FONT} textAnchor="end">
                  {g.level}
                </text>
                <line x1={x(g.ci_lower)} x2={x(g.ci_upper)} y1={y} y2={y} stroke={SERIES[0]} strokeWidth={1.6} />
                {[g.ci_lower, g.ci_upper].map((v, j) => (
                  <line key={j} x1={x(v)} x2={x(v)} y1={y - 5} y2={y + 5} stroke={SERIES[0]} strokeWidth={1.6} />
                ))}
                <circle cx={x(g.std_dev)} cy={y} r={3.6} fill={SERIES[0]}>
                  <title>
                    {g.level}: {f(g.std_dev)}
                  </title>
                </circle>
              </g>
            );
          })}
          <text x={(P.l + W - P.r) / 2} y={H - 6} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
            {t("eqvar.axis")}
          </text>
        </svg>
      </figure>
      <p className="conclusion">{lev < 0.05 ? t("eqvar.differ") : t("eqvar.equal")}</p>
    </>
  );
}
