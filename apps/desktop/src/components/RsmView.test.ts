import { describe, expect, it } from "vitest";
import { defaultCenters, designRuns } from "./RsmDialog";
import { rsmTermName } from "./RsmView";

describe("yanıt yüzeyi yardımcıları", () => {
  it("terim adları", () => {
    const names = ["A", "B"];
    expect(rsmTermName([], names, "Sabit")).toBe("Sabit");
    expect(rsmTermName([1], names, "")).toBe("B");
    expect(rsmTermName([0, 0], names, "")).toBe("A²");
    expect(rsmTermName([0, 1], names, "")).toBe("A × B");
  });
  it("çalışma sayıları motordaki tasarımla aynı", () => {
    // Motor testi: CCD k=3 → 20 çalışma, BB k=4 (3 merkez) → 27 çalışma.
    expect(designRuns("ccd_rotatable", 3) + defaultCenters("ccd_rotatable", 3)).toBe(20);
    expect(designRuns("box_behnken", 4) + defaultCenters("box_behnken", 4)).toBe(27);
    expect(designRuns("ccd_face", 2) + defaultCenters("ccd_face", 2)).toBe(13);
  });
});
