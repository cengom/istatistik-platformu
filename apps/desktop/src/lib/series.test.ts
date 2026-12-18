import { describe, expect, it } from "vitest";
import { expandAllSeries, expandSeries } from "./series";

describe("expandSeries", () => {
  it("sabit ve nokta başına izleri, işaretleri açar", () => {
    const s = expandSeries({
      kind: "proportion",
      values: [0.1, null, 0.3],
      center: 0.2,
      lcl: [null, 0.01, 0.02],
      ucl: [0.5, 0.45, 0.4],
      size: [10, 12, 14],
      failed: [[2, [1, 5]]],
    });
    expect(s.kind).toBe("proportion");
    expect(s.points).toEqual([
      { value: 0.1, center: 0.2, lcl: null, ucl: 0.5, size: 10, failed_tests: [] },
      { value: null, center: 0.2, lcl: 0.01, ucl: 0.45, size: 12, failed_tests: [] },
      { value: 0.3, center: 0.2, lcl: 0.02, ucl: 0.4, size: 14, failed_tests: [1, 5] },
    ]);
  });

  it("kaydın içindeki serileri bulur, diğer alanlara dokunmaz", () => {
    const series = { kind: "individuals", values: [1, 2], center: 1.5, lcl: 0, ucl: 3, size: 1 };
    const rec = expandAllSeries({
      id: "a1",
      output: { kind: "control_chart", result: { mean: 1.5, location: series, dispersion: { ...series, kind: "moving_range" } } },
      worksheet: { columns: [{ data: { type: "numeric", values: [1, 2] } }] },
    });
    const loc = rec.output.result.location as unknown as { points: { ucl: number }[] };
    expect(loc.points).toHaveLength(2);
    expect(loc.points[1].ucl).toBe(3);
    expect(rec.worksheet.columns[0].data.values).toEqual([1, 2]);
  });
});
