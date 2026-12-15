import { describe, expect, it } from "vitest";
import type { RunChartResult } from "../engine/types";
import { significantPatterns } from "./RunChartView";

const test = (few: number, many: number) => ({ observed: 0, expected: 0, longest: 0, z: 0, p_few: few, p_many: many });

describe("çalışma grafiği desenleri", () => {
  it("yalnızca p < 0,05 olanları listeler", () => {
    const r = { about_median: test(0.27, 0.73), up_down: test(0.016, 0.98) } as unknown as RunChartResult;
    expect(significantPatterns(r)).toEqual(["run.trends"]);
  });
});
