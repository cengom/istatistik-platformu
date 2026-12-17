import { describe, expect, it } from "vitest";
import { defaultGoal, parseGoal } from "./OptimizerDialog";

const fmt = (v: number) => String(v);

describe("optimizasyon hedefleri", () => {
  it("varsayılan sınırlar gözlenen aralıktan", () => {
    expect(defaultGoal([3, null, 9], "maximize", fmt)).toMatchObject({ lower: "3", target: "9", upper: "" });
    expect(defaultGoal([3, 9], "minimize", fmt)).toMatchObject({ lower: "", target: "3", upper: "9" });
    expect(defaultGoal([3, 9], "target", fmt)).toMatchObject({ lower: "3", target: "6", upper: "9" });
  });
  it("geçersiz sınırları reddeder", () => {
    const base = { weight: "1", importance: "1" };
    expect(parseGoal({ ...base, goal: "maximize", lower: "5", target: "4", upper: "" })).toBeNull();
    expect(parseGoal({ ...base, goal: "target", lower: "1", target: "4", upper: "" })).toBeNull();
    expect(parseGoal({ ...base, goal: "minimize", lower: "", target: "1", upper: "3", weight: "20" })).toBeNull();
    expect(parseGoal({ ...base, goal: "minimize", lower: "99", target: "1", upper: "3" })).toEqual({
      goal: "minimize",
      target: 1,
      upper: 3,
      weight: 1,
      importance: 1,
    });
  });
});
