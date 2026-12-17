import { describe, expect, it } from "vitest";
import { percentToUnit } from "./ToleranceDialog";

describe("tolerans aralığı girdileri", () => {
  it("yüzdeyi orana çevirir", () => {
    expect(percentToUnit("95")).toBe(0.95);
    expect(percentToUnit("99,5")).toBeCloseTo(0.995, 12);
    expect(percentToUnit("100")).toBeNull();
    expect(percentToUnit("0")).toBeNull();
    expect(percentToUnit("abc")).toBeNull();
  });
});
