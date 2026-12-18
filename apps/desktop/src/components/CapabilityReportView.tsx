import type { CapabilityResult, CapabilitySpread, ControlChartResult, LastSubgroup, ProbabilityPlot } from "../engine/types";
import { useI18n } from "../i18n";
import { formatP } from "../lib/numbers";
import { CapabilityView } from "./CapabilityView";
import { ControlChartView, type CopyFactory } from "./ControlChartView";
import { ProbabilityView } from "./GraphViews";
import { LastSubgroupsView, SpreadView } from "./ReportPlots";

/** Kontrol grafiğinde en az bir testi başarısız olan nokta sayısı (iki seri). */
export function signalCount(c: ControlChartResult): number {
  return [...c.location.points, ...c.dispersion.points].filter((p) => p.failed_tests.length > 0).length;
}

/** Kararlılık → normallik → yeterlilik sırasıyla tek çıktıda üç analiz. */
export function CapabilityReportView({
  control,
  capability,
  probability,
  lastSubgroups,
  spread,
  title,
  copyButton,
}: {
  control: ControlChartResult;
  capability: CapabilityResult;
  probability: ProbabilityPlot;
  lastSubgroups?: LastSubgroup[];
  spread?: CapabilitySpread | null;
  title: string;
  copyButton?: CopyFactory;
}) {
  const { t, locale } = useI18n();
  const signals = signalCount(control);
  const p = probability.test.p_value;
  return (
    <>
      <h4>{t("capr.section.chart")}</h4>
      <p className={signals > 0 ? "conclusion" : "muted"}>
        {signals > 0 ? t("capr.unstable", { n: signals }) : t("capr.stable")}
      </p>
      <ControlChartView result={control} copyButton={copyButton} />
      {lastSubgroups && <LastSubgroupsView groups={lastSubgroups} copyButton={copyButton} />}
      <h4>{t("capr.section.normal")}</h4>
      <p className={p < 0.05 ? "conclusion" : "muted"}>
        {t(p < 0.05 ? "capr.normalBad" : "capr.normalOk", { p: formatP(p, locale) })}
      </p>
      <ProbabilityView result={probability} title={title} copyButton={copyButton} />
      <h4>{t("capr.section.capability")}</h4>
      {spread && <SpreadView spread={spread} spec={capability.spec} copyButton={copyButton} />}
      <CapabilityView result={capability} copyButton={copyButton} />
    </>
  );
}
