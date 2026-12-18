import { describe, expect, it } from "vitest";
import { circlesPath, linePath, maxOf, minOf, stepPath } from "./plot";

describe("linePath", () => {
  it("az noktada her noktayı yazar ve boş değerde çizgiyi böler", () => {
    expect(linePath([0, 1, 2, 3], [5, null, 7, 8], 100)).toBe("M0,5M2,7L3,8");
  });

  it("çok noktada piksel sütunu başına en çok dört nokta tutar, uç değerleri korur", () => {
    const n = 10_000;
    const xs = Array.from({ length: n }, (_, i) => (i * 100) / n);
    const ys = xs.map((_, i) => (i === 5_000 ? -50 : i === 7_000 ? 150 : Math.sin(i)));
    const d = linePath(xs, ys, 100);
    const count = d.split(/[ML]/).filter(Boolean).length;
    expect(count).toBeLessThanOrEqual(100 * 4);
    expect(d).toContain(",-50");
    expect(d).toContain(",150");
  });
});

describe("stepPath", () => {
  const x0 = (i: number) => i;
  const x1 = (i: number) => i + 1;
  const y = (v: number) => v;
  it("sabit sınırı tek parça çizer", () => {
    expect(stepPath([3, 3, 3, 3], x0, x1, y)).toBe("M0,3L4,3");
  });
  it("değişen sınırda basamak yapar, boş değerde böler", () => {
    expect(stepPath([3, 3, 4, null, 4], x0, x1, y)).toBe("M0,3L2,3L2,4L3,4M4,4L5,4");
  });
});

describe("circlesPath", () => {
  it("her daire için iki yay yazar", () => {
    expect(circlesPath([[10, 20]], 2)).toBe("M8,20a2,2 0 1,0 4,0a2,2 0 1,0 -4,0");
  });
});

describe("minOf / maxOf", () => {
  it("yığın taşırmadan çok büyük dizide çalışır", () => {
    const big = Array.from({ length: 300_000 }, (_, i) => i - 1000);
    expect(minOf(big)).toBe(-1000);
    expect(maxOf(big)).toBe(298_999);
    expect(minOf([])).toBe(Infinity);
  });
});

describe("circlesPath örtüşme", () => {
  it("aynı yarım piksele düşen noktaları bir kez çizer", () => {
    expect(circlesPath([[10, 20], [10.1, 20.1], [30, 20]], 2).match(/M/g)?.length).toBe(2);
  });
});
