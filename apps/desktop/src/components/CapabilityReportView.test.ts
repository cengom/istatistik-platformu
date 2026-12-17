import { describe, expect, it } from "vitest";
import type { ChartPoint, ControlChartResult } from "../engine/types";
import { signalCount } from "./CapabilityReportView";

const pt = (failed: number[]): ChartPoint => ({ value: 1, center: 1, lcl: 0, ucl: 2, size: 1, failed_tests: failed });

describe("yeterlilik özet raporu", () => {
  it("iki serideki işaretli noktaları sayar", () => {
    const c = {
      location: { kind: "individuals", points: [pt([]), pt([1]), pt([1, 5])] },
      dispersion: { kind: "moving_range", points: [pt([]), pt([1])] },
    } as unknown as ControlChartResult;
    expect(signalCount(c)).toBe(3);
  });
});
