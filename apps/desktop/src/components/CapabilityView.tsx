import type { Bounds, CapabilityResult, DistributionCapability, FittedDistribution, Ppm, DistParams } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { HistogramView } from "./HistogramView";

export function CapabilityView({ result: r, copyButton }: { result: CapabilityResult; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const f = (v: number | null) => formatNumber(v, locale, 4);
  const ppm = (p: Ppm) => [p.below_lsl, p.above_usl, p.total].map((v) => formatNumber(v, locale, 5));
  const iv = r.intervals ?? null;
  const b = (x: Bounds | null | undefined) => (x ? `(${f(x.lower)}; ${f(x.upper)})` : "");
  const ciHead = iv ? <th>{t("cap.ci", { level: formatNumber(iv.level * 100, locale, 3) })}</th> : null;
  const rows: [string, Ppm][] = [
    [t("cap.observed"), r.ppm_observed],
    [t("cap.expWithin"), r.ppm_expected_within],
    [t("cap.expOverall"), r.ppm_expected_overall],
  ];
  const tr = r.transform ?? null;
  const pv = (v: number | null | undefined) => (v === null || v === undefined ? "—" : formatP(v, locale));
  return (
    <>
      {tr && (
        <div className="transform-box">
          {tr.johnson ? (
            <p>
              <strong>{t("cap.johnsonTitle", { family: tr.johnson.family.toUpperCase() })}</strong>{" "}
              {t(tr.johnson.family === "sl" ? "cap.johnsonFormulaSl" : tr.johnson.family === "sb" ? "cap.johnsonFormulaSb" : "cap.johnsonFormulaSu", {
                gamma: formatNumber(tr.johnson.gamma, locale, 4),
                eta: formatNumber(tr.johnson.eta, locale, 4),
                epsilon: formatNumber(tr.johnson.epsilon, locale, 4),
                lambda: formatNumber(tr.johnson.lambda, locale, 4),
              })}{" "}
              {t("cap.johnsonZ", { z: formatNumber(tr.johnson.z, locale, 3) })}
            </p>
          ) : (
          <p>
            <strong>{t("cap.boxCoxTitle", { lambda: formatNumber(tr.lambda, locale, 4) })}</strong>{" "}
            {tr.estimate
              ? t("cap.boxCoxEstimate", {
                  mle: formatNumber(tr.estimate.lambda_mle, locale, 4),
                  lo: formatNumber(tr.estimate.ci_lower, locale, 3),
                  hi: formatNumber(tr.estimate.ci_upper, locale, 3),
                })
              : t("cap.boxCoxFixed")}
          </p>
          )}
          <p className="muted">
            {t("cap.boxCoxNormality", { before: pv(tr.normality_p_before), after: pv(tr.normality_p_after) })}{" "}
            {t("cap.boxCoxSpec", {
              lsl: f(tr.original_spec.lsl),
              usl: f(tr.original_spec.usl),
              target: f(tr.original_spec.target),
            })}
          </p>
        </div>
      )}
      {r.histogram && (
        <HistogramView
          result={r.histogram}
          spec={r.spec}
          copyButton={copyButton}
          title={tr ? t("cap.histogramTransformed") : t("cap.histogram")}
        />
      )}
      <table className="result">
        <thead>
          <tr>
            <th>{t("dialog.lsl")}</th>
            <th>{t("dialog.target")}</th>
            <th>{t("dialog.usl")}</th>
            <th>N</th>
            <th>{t("cap.subgroups")}</th>
            <th>{t("cap.mean")}</th>
            <th>{t("cap.sigmaWithin")}</th>
            <th>{t("cap.sigmaOverall")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>{f(r.spec.lsl)}</td>
            <td>{f(r.spec.target)}</td>
            <td>{f(r.spec.usl)}</td>
            <td>{r.n}</td>
            <td>{r.subgroup_count}</td>
            <td>{formatNumber(r.mean, locale)}</td>
            <td>{formatNumber(r.sigma_within, locale)}</td>
            <td>{formatNumber(r.sigma_overall, locale)}</td>
          </tr>
        </tbody>
      </table>
      {r.between_within && (
        <p className="muted hint">
          {t("cap.bwNote", {
            within: formatNumber(r.between_within.within, locale),
            between: formatNumber(r.between_within.between, locale),
            total: formatNumber(r.between_within.total, locale),
          })}
        </p>
      )}
      <div className="side-by-side">
        <div>
          <h4>{t("cap.within")}</h4>
          <table className="result">
            {iv && (
              <thead>
                <tr><th /><th>{t("cap.estimate")}</th>{ciHead}</tr>
              </thead>
            )}
            <tbody>
              <tr><th>Cp</th><td>{f(r.cp)}</td>{iv && <td>{b(iv.cp)}</td>}</tr>
              <tr><th>CPL</th><td>{f(r.cpl)}</td>{iv && <td />}</tr>
              <tr><th>CPU</th><td>{f(r.cpu)}</td>{iv && <td />}</tr>
              <tr className="key"><th>Cpk</th><td>{f(r.cpk)}</td>{iv && <td>{b(iv.cpk)}</td>}</tr>
            </tbody>
          </table>
        </div>
        <div>
          <h4>{t("cap.overall")}</h4>
          <table className="result">
            {iv && (
              <thead>
                <tr><th /><th>{t("cap.estimate")}</th>{ciHead}</tr>
              </thead>
            )}
            <tbody>
              <tr><th>Pp</th><td>{f(r.pp)}</td>{iv && <td>{b(iv.pp)}</td>}</tr>
              <tr><th>PPL</th><td>{f(r.ppl)}</td>{iv && <td />}</tr>
              <tr><th>PPU</th><td>{f(r.ppu)}</td>{iv && <td />}</tr>
              <tr className="key"><th>Ppk</th><td>{f(r.ppk)}</td>{iv && <td>{b(iv.ppk)}</td>}</tr>
              {r.cpm !== null && <tr><th>Cpm</th><td>{f(r.cpm)}</td>{iv && <td />}</tr>}
            </tbody>
          </table>
        </div>
        <div>
          <h4>{t("cap.ppm")}</h4>
          <table className="result">
            <thead>
              <tr>
                <th />
                <th>{t("cap.below")}</th>
                <th>{t("cap.above")}</th>
                <th>{t("cap.total")}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map(([name, p]) => (
                <tr key={name}>
                  <th>{name}</th>
                  {ppm(p).map((v, i) => (
                    <td key={i}>{v}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </>
  );
}

/** Dağılım parametreleri, kısa metin. */
export function distParamsText(p: DistParams, t: ReturnType<typeof useI18n>["t"], f: (v: number) => string): string {
  switch (p.type) {
    case "weibull":
      return t("cap.dist.weibullParams", { shape: f(p.shape), scale: f(p.scale) });
    case "lognormal":
      return t("cap.dist.lognormalParams", { location: f(p.location), scale: f(p.scale) });
    case "exponential":
      return t("cap.dist.exponentialParams", { scale: f(p.scale) });
    case "smallest_extreme_value":
    case "largest_extreme_value":
      return t("cap.dist.evParams", { location: f(p.location), scale: f(p.scale) });
    case "normal":
      return t("cap.dist.normalParams", { mean: f(p.mean), sd: f(p.std_dev) });
  }
}

/** Uydurulan dağılımın parametreleri ve uyum testi, tek satır metin. */
export function fitSummary(fit: FittedDistribution, t: ReturnType<typeof useI18n>["t"], locale: string): string {
  const f = (v: number) => formatNumber(v, locale, 5);
  const p = fit.params;
  const params = distParamsText(p, t, f);
  const pv =
    fit.p_bound === "at_least"
      ? `≥ ${formatNumber(fit.p_value, locale, 2)}`
      : fit.p_bound === "at_most"
        ? `≤ ${formatNumber(fit.p_value, locale, 2)}`
        : formatP(fit.p_value, locale).replace(/^(?![<>≤≥])/, "= ");
  return `${params} · ${t("cap.dist.adTest", { a2: formatNumber(fit.ad_statistic, locale, 4), p: pv })}`;
}

export function DistributionCapabilityView({ result: r, copyButton }: { result: DistributionCapability; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const f = (v: number | null) => formatNumber(v, locale, 4);
  const ppm = (p: Ppm) => [p.below_lsl, p.above_usl, p.total].map((v) => formatNumber(v, locale, 5));
  const poorFit = r.fit.p_value < 0.05;
  return (
    <>
      <div className="transform-box">
        <p>
          <strong>{t(`cap.dist.${r.fit.distribution}` as MessageKey)}</strong> — {fitSummary(r.fit, t, locale)}
        </p>
        <p className="muted">{poorFit ? t("cap.dist.poorFit") : t("cap.dist.method")}</p>
      </div>
      {r.histogram && <HistogramView result={r.histogram} spec={r.spec} copyButton={copyButton} title={t("cap.dist.histogram")} />}
      <table className="result">
        <thead>
          <tr>
            <th>{t("dialog.lsl")}</th>
            <th>{t("dialog.target")}</th>
            <th>{t("dialog.usl")}</th>
            <th>N</th>
            <th>{t("cap.mean")}</th>
            <th>{t("desc.stdev")}</th>
            <th>{t("cap.dist.pLow")}</th>
            <th>{t("cap.dist.median")}</th>
            <th>{t("cap.dist.pHigh")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>{f(r.spec.lsl)}</td>
            <td>{f(r.spec.target)}</td>
            <td>{f(r.spec.usl)}</td>
            <td>{r.n}</td>
            <td>{formatNumber(r.mean, locale)}</td>
            <td>{formatNumber(r.std_dev, locale)}</td>
            <td>{formatNumber(r.lower_percentile, locale)}</td>
            <td>{formatNumber(r.median, locale)}</td>
            <td>{formatNumber(r.upper_percentile, locale)}</td>
          </tr>
        </tbody>
      </table>
      <div className="side-by-side">
        <div>
          <h4>{t("cap.overall")}</h4>
          <table className="result">
            <tbody>
              <tr><th>Pp</th><td>{f(r.pp)}</td></tr>
              <tr><th>PPL</th><td>{f(r.ppl)}</td></tr>
              <tr><th>PPU</th><td>{f(r.ppu)}</td></tr>
              <tr className="key"><th>Ppk</th><td>{f(r.ppk)}</td></tr>
            </tbody>
          </table>
        </div>
        <div>
          <h4>{t("cap.ppm")}</h4>
          <table className="result">
            <thead>
              <tr>
                <th />
                <th>{t("cap.below")}</th>
                <th>{t("cap.above")}</th>
                <th>{t("cap.total")}</th>
              </tr>
            </thead>
            <tbody>
              {(
                [
                  [t("cap.observed"), r.ppm_observed],
                  [t("cap.expOverall"), r.ppm_expected],
                ] as [string, Ppm][]
              ).map(([name, p]) => (
                <tr key={name}>
                  <th>{name}</th>
                  {ppm(p).map((v, i) => (
                    <td key={i}>{v}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
      <p className="muted hint">{t("cap.dist.formula")}</p>
    </>
  );
}
