import { describe, expect, it } from "vitest";
import { emptySheet, fromWorksheet, pasteBlock, splitHeader, toColumn, toWorksheet } from "./sheet";
import type { Worksheet } from "./engine/types";

describe("toColumn", () => {
  it("sayısal sütun, sondaki boşlar atılır, aradaki boş eksik değer", () => {
    const c = toColumn({ id: "a", name: "X", cells: ["1,5", "", "3", "", ""] });
    expect(c?.data).toEqual({ type: "numeric", values: [1.5, null, 3] });
  });
  it("karışık içerik metin olur", () => {
    const c = toColumn({ id: "a", name: "X", cells: ["1", "A hattı"] });
    expect(c?.data.type).toBe("text");
  });
  it("boş sütun gönderilmez", () => {
    expect(toColumn({ id: "a", name: "X", cells: ["", " "] })).toBeNull();
  });
});

describe("pasteBlock", () => {
  it("sayfayı gerekirse büyütür", () => {
    const s = emptySheet(1, 2, "D");
    const out = pasteBlock(s, 1, 0, [["1", "2"], ["3", "4"]], "D");
    expect(out.rows).toBe(3);
    expect(out.columns.length).toBe(2);
    expect(out.columns[1].cells).toEqual(["", "2", "4"]);
  });
});

describe("splitHeader", () => {
  it("başlık satırını ayırır", () => {
    const r = splitHeader([["Çap", "Boy"], ["1", "2"]]);
    expect(r.header).toEqual(["Çap", "Boy"]);
    expect(r.body).toEqual([["1", "2"]]);
  });
  it("sayısal ilk satır başlık değildir", () => {
    expect(splitHeader([["1", "2"], ["3", "4"]]).header).toBeNull();
  });
});

describe("fromWorksheet", () => {
  it("dosyadan açılan sayfa aynı değerlerle geri okunur", () => {
    const ws: Worksheet = {
      id: "ws1",
      name: "Sayfa 1",
      columns: [
        { id: "a", name: "X", data: { type: "numeric", values: [0.1 + 0.2, null, -1.25e-7, 1234567.5] } },
        { id: "b", name: "Op", data: { type: "text", values: ["A", null, "B", "C"] } },
      ],
    };
    for (const locale of ["tr-TR", "en-US"]) {
      const back = toWorksheet(fromWorksheet(ws, locale));
      expect(back).toEqual(ws);
    }
  });
});
