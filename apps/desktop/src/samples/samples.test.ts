import { describe, expect, it } from "vitest";
import { toWorksheet } from "../sheet";
import { SAMPLES, sampleSheet } from "./index";

describe("örnek veri setleri", () => {
  it("tekrarlanabilir", () => {
    for (const s of SAMPLES) expect(s.build()).toEqual(s.build());
  });
  it("Türkçe yerel ayarda virgülle yazılıp sayısal olarak okunur", () => {
    for (const s of SAMPLES) {
      const ws = toWorksheet(sampleSheet(s, "tr-TR"));
      const expected = s.build().columns.filter((c) => typeof c.values[0] === "number").length;
      expect(ws.columns.filter((c) => c.data.type === "numeric").length).toBe(expected);
    }
  });
  it("beklenen boyutlar", () => {
    const shaft = SAMPLES.find((s) => s.id === "shaft")!.build();
    expect(shaft.columns[1].values.length).toBe(125);
    const gage = SAMPLES.find((s) => s.id === "gage")!.build();
    expect(gage.columns[2].values.length).toBe(60);
  });
});
