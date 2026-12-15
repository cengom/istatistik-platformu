import { describe, expect, it } from "vitest";
import { existing } from "./remember";

describe("hatırlanan sütunlar", () => {
  it("çalışma sayfasında olmayan kimlikleri atar", () => {
    expect(existing(["a", "x", "b"], [{ id: "a" }, { id: "b" }])).toEqual(["a", "b"]);
    expect(existing([""], [{ id: "a" }])).toEqual([]);
  });
});
