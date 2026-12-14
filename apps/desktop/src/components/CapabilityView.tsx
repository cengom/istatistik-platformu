import type { CapabilityResult, Ppm } from "../engine/types";
import { useI18n } from "../i18n";
import { formatNumber } from "../lib/numbers";

export function CapabilityView({ result: r }: { result: CapabilityResult }) {
  const { t, locale } = useI18n();
  const f = (v: number | null) => formatNumber(v, locale, 4);
  const ppm = (p: Ppm) => [p.below_lsl, p.above_usl, p.total].map((v) => formatNumber(v, locale, 5));
  const rows: [string, Ppm][] = [
    [t("cap.observed"), r.ppm_observed],
    [t("cap.expWithin"), r.ppm_expected_within],
    [t("cap.expOverall"), r.ppm_expected_overall],
  ];
  return (
    <>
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
      <div className="side-by-side">
        <div>
          <h4>{t("cap.within")}</h4>
          <table className="result">
            <tbody>
              <tr><th>Cp</th><td>{f(r.cp)}</td></tr>
              <tr><th>CPL</th><td>{f(r.cpl)}</td></tr>
              <tr><th>CPU</th><td>{f(r.cpu)}</td></tr>
              <tr className="key"><th>Cpk</th><td>{f(r.cpk)}</td></tr>
            </tbody>
          </table>
        </div>
        <div>
          <h4>{t("cap.overall")}</h4>
          <table className="result">
            <tbody>
              <tr><th>Pp</th><td>{f(r.pp)}</td></tr>
              <tr><th>PPL</th><td>{f(r.ppl)}</td></tr>
              <tr><th>PPU</th><td>{f(r.ppu)}</td></tr>
              <tr className="key"><th>Ppk</th><td>{f(r.ppk)}</td></tr>
              {r.cpm !== null && <tr><th>Cpm</th><td>{f(r.cpm)}</td></tr>}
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
