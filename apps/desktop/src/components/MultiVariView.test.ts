import { describe, expect, it } from "vitest";
import type { MultiVariResult } from "../engine/types";
import { meanRanges } from "./MultiVariView";

describe("çok değişkenli grafik", () => {
  it("her düzeyde kardeş ortalamaların en büyük aralığı", () => {
    // Motor testindeki veri: Lot ortalamaları 3,5 / 6,75; parça ortalamaları 3, 4 | 5,5, 8.
    const r: MultiVariResult = {
      n: 8,
      factors: [
        { name: "Lot", levels: ["L1", "L2"] },
        { name: "Parça", levels: ["P1", "P2"] },
      ],
      means: [
        [
          { key: [0], n: 4, mean: 3.5 },
          { key: [1], n: 4, mean: 6.75 },
        ],
        [
          { key: [0, 0], n: 2, mean: 3 },
          { key: [0, 1], n: 2, mean: 4 },
          { key: [1, 0], n: 2, mean: 5.5 },
          { key: [1, 1], n: 2, mean: 8 },
        ],
      ],
      grand_mean: 5.125,
      points: [],
    };
    expect(meanRanges(r)).toEqual([3.25, 2.5]);
  });
});
