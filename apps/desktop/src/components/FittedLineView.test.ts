import { describe, expect, it } from "vitest";
import { equation } from "./FittedLineView";

describe("uydurulmuş doğru denklemi", () => {
  it("işaretleri ve kuvvetleri yazar", () => {
    expect(equation([1, 2, -0.5], "Y", "X", String)).toBe("Y = 1 + 2 X − 0.5 X²");
  });
});
