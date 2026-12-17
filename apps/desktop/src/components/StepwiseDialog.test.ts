import { describe, expect, it } from "vitest";
import { alphasValid } from "./StepwiseDialog";

describe("adımsal regresyon eşikleri", () => {
  it("motordaki denetimle aynı", () => {
    expect(alphasValid("stepwise", 0.15, 0.15)).toBe(true);
    expect(alphasValid("stepwise", 0.15, 0.1)).toBe(false);
    expect(alphasValid("forward", 0.15, 0.1)).toBe(true);
    expect(alphasValid("backward", 0, 0.1)).toBe(false);
    expect(alphasValid("backward", 0.1, null)).toBe(false);
  });
});
