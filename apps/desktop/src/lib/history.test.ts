import { describe, expect, it } from "vitest";
import { COALESCE_MS, HISTORY_LIMIT, initHistory, pushHistory, redoHistory, undoHistory } from "./history";

describe("geri al / yinele", () => {
  it("adım adım geri alır ve yineler", () => {
    let h = initHistory("a");
    h = pushHistory(h, "b", null, 1);
    h = pushHistory(h, "c", null, 2);
    h = undoHistory(h);
    expect(h.present).toBe("b");
    h = undoHistory(h);
    expect(h.present).toBe("a");
    expect(undoHistory(h)).toBe(h);
    h = redoHistory(h);
    expect(h.present).toBe("b");
    // Yeni değişiklik yinelenecekleri siler.
    h = pushHistory(h, "d", null, 3);
    expect(h.future).toEqual([]);
    expect(redoHistory(h)).toBe(h);
  });

  it("aynı hücreye art arda yazmak tek adımdır", () => {
    let h = initHistory("");
    h = pushHistory(h, "1", "cell:0:0", 1000);
    h = pushHistory(h, "12", "cell:0:0", 1100);
    h = pushHistory(h, "123", "cell:0:0", 1200);
    expect(h.past).toEqual([""]);
    h = pushHistory(h, "123x", "cell:0:1", 1300);
    expect(h.past).toEqual(["", "123"]);
    // Süre aşılınca yeni adım başlar.
    h = pushHistory(h, "123xy", "cell:0:1", 1300 + COALESCE_MS + 1);
    expect(h.past.length).toBe(3);
  });

  it("geçmiş sınırlıdır", () => {
    let h = initHistory(0);
    for (let i = 1; i <= HISTORY_LIMIT + 20; i++) h = pushHistory(h, i, null, i);
    expect(h.past.length).toBe(HISTORY_LIMIT);
    expect(h.past[0]).toBe(20);
  });
});
