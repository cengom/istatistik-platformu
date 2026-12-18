import { describe, expect, it } from "vitest";
import type { AnalysisRecord, CapabilityResult } from "../engine/types";
import { makeTranslator } from "../i18n";
import { summarize } from "./summary";

const t = makeTranslator("tr");
const rec = (spec: unknown, output: unknown) =>
  ({ id: "a", created_at: "2026-01-01T00:00:00Z", spec, output }) as AnalysisRecord;

const cap = (cpk: number, ppk: number) =>
  ({
    cpk,
    ppk,
    cp: 1.5,
    ppm_expected_overall: { below_lsl: null, above_usl: null, total: 12 },
  }) as unknown as CapabilityResult;

describe("summarize", () => {
  it("yeterlilik: Cpk eşiklerine göre ton", () => {
    expect(summarize(rec({ kind: "capability" }, { kind: "capability", result: cap(1.6, 1.5) }), t, "tr-TR")!.tone).toBe("good");
    expect(summarize(rec({ kind: "capability" }, { kind: "capability", result: cap(1.1, 1.0) }), t, "tr-TR")!.tone).toBe("warn");
    const bad = summarize(rec({ kind: "capability" }, { kind: "capability", result: cap(0.7, 0.6) }), t, "tr-TR")!;
    expect(bad.tone).toBe("bad");
    expect(bad.verdict).toContain("0,7");
    expect(bad.kpis.map((k) => k.label)).toEqual(["Cpk", "Ppk", "Cp", "Beklenen PPM"]);
  });

  it("hipotez testi: α güven düzeyinden gelir", () => {
    const spec = { kind: "hypothesis_test", test: { type: "one_sample_t" }, alternative: "two_sided", confidence: 0.9 };
    const result = { kind: "t", p_value: 0.07, statistic: 1.9, estimate: 2, ci: { level: 0.9, lower: 1, upper: 3 }, df: 9, df2: null };
    const s = summarize(rec(spec, { kind: "hypothesis_test", result }), t, "tr-TR")!;
    // 0,07 < α = 0,1: reddedilir.
    expect(s.tone).toBe("signal");
    expect(s.kpis[0]).toMatchObject({ value: "0,0700", tone: "signal" });
    expect(s.kpis[3].value).toBe("1; 3");
  });

  it("kontrol grafiği: işaret sayısı", () => {
    const pt = (failed: number[]) => ({ value: 1, center: 1, lcl: 0, ucl: 2, size: 1, failed_tests: failed });
    const result = {
      mean: 1,
      sigma: 0.1,
      location: { kind: "individuals", points: [pt([]), pt([1]), pt([1, 2])] },
      dispersion: { kind: "moving_range", points: [pt([])] },
    };
    const s = summarize(rec({ kind: "control_chart" }, { kind: "control_chart", result }), t, "tr-TR")!;
    expect(s.tone).toBe("bad");
    expect(s.verdict).toContain("2 noktada");
  });

  it("özeti olmayan analizler için null", () => {
    expect(summarize(rec({ kind: "histogram" }, { kind: "histogram", result: {} }), t, "tr-TR")).toBeNull();
  });
});
