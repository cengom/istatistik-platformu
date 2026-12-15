import { describe, expect, it } from "vitest";
import type { TimeWeightedResult } from "../engine/types";
import { cusumEpisodes } from "./TimeWeightedView";

// C⁺, C⁻ ve ardışık sayılarla elle kurulmuş küçük bir CUSUM sonucu (H = 4).
const point = (cp: number, cm: number, ru: number, rl: number) => ({
  raw: 0,
  size: 1,
  value: cp,
  lower_value: -cm,
  center: 0,
  lcl: -4,
  ucl: 4,
  signal: cp > 4 || cm > 4,
  run_upper: ru,
  run_lower: rl,
});

describe("CUSUM kayma bölümleri", () => {
  it("her yön ve ardışık sinyal grubu için ayrı başlangıç kestirir", () => {
    const r = {
      chart: { type: "cusum", k: 0.5, h: 4 },
      points: [
        point(0, 1, 0, 1),
        point(0, 3, 0, 2),
        point(0, 5, 0, 3), // aşağı sinyal, C⁻ 1. noktada başladı
        point(0, 2, 0, 4),
        point(1, 0, 1, 0),
        point(3, 0, 2, 0),
        point(5, 0, 3, 0), // yukarı sinyal, C⁺ 5. noktada başladı
        point(7, 0, 4, 0),
      ],
    } as unknown as TimeWeightedResult;
    expect(cusumEpisodes(r)).toEqual([
      { up: false, start: 1, ranges: [[3, 3]] },
      { up: true, start: 5, ranges: [[7, 8]] },
    ]);
  });
  it("C sıfıra dönmeden gelen ikinci sinyal aynı kaymaya eklenir", () => {
    const r = {
      chart: { type: "cusum", k: 0.5, h: 4 },
      points: [point(1, 0, 1, 0), point(5, 0, 2, 0), point(3, 0, 3, 0), point(6, 0, 4, 0)],
    } as unknown as TimeWeightedResult;
    expect(cusumEpisodes(r)).toEqual([{ up: true, start: 1, ranges: [[2, 2], [4, 4]] }]);
  });
});
