import { describe, expect, it } from "vitest";
import { emptySheet, fromWorksheet, mergeTransformed, parseRowList, pasteBlock, splitHeader, toColumn, toWorksheet, worksheetKey } from "./sheet";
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

describe("mergeTransformed", () => {
  const base = () => ({
    id: "ws1",
    name: "S",
    rows: 4,
    columns: [
      { id: "a", name: "A", cells: ["3", "1", "", ""] },
      { id: "e1", name: "Boş", cells: ["", "", "", ""] },
      { id: "b", name: "B", cells: ["x", "y", "", ""] },
      { id: "e2", name: "D4", cells: ["", "", "", ""] },
      { id: "e3", name: "D5", cells: ["", "", "", ""] },
    ],
  });
  it("yeni sütunu sağdaki boş sütuna yazar, aradaki boş sütunu korur", () => {
    const ws: Worksheet = {
      id: "ws1",
      name: "S",
      columns: [
        { id: "a", name: "A", data: { type: "numeric", values: [1, 3] } },
        { id: "b", name: "B", data: { type: "text", values: ["y", "x"] } },
        { id: "n_1", name: "Sıra", data: { type: "numeric", values: [2, 1] } },
      ],
    };
    const out = mergeTransformed(base(), ws, "tr-TR");
    expect(out.columns.map((c) => c.id)).toEqual(["a", "e1", "b", "n_1", "e3"]);
    expect(out.columns[0].cells.slice(0, 2)).toEqual(["1", "3"]);
    expect(out.columns[3].cells.length).toBe(out.rows);
  });
  it("silinen sütun kalkar", () => {
    const ws: Worksheet = { id: "ws1", name: "S", columns: [{ id: "b", name: "B", data: { type: "text", values: ["x", "y"] } }] };
    expect(mergeTransformed(base(), ws, "tr-TR").columns.map((c) => c.id)).toEqual(["e1", "b", "e2", "e3"]);
  });
});

describe("parseRowList", () => {
  it("tek satır ve aralıkları 0 tabanlı sıraya çevirir", () => {
    expect(parseRowList("3, 5-7; 3")).toEqual([2, 4, 5, 6]);
  });
  it("geçersiz girişte null", () => {
    expect(parseRowList("0")).toBeNull();
    expect(parseRowList("5-3")).toBeNull();
    expect(parseRowList("a")).toBeNull();
    expect(parseRowList("")).toBeNull();
  });
});

describe("worksheetKey", () => {
  it("JSON.stringify(toWorksheet(...)) ile aynı metni verir ve sütun değişince güncellenir", () => {
    const sheet = emptySheet(3, 5, "C");
    sheet.columns[0].cells[0] = "1,5";
    sheet.columns[1].cells[1] = "metin";
    expect(worksheetKey(sheet)).toBe(JSON.stringify(toWorksheet(sheet)));
    const next = { ...sheet, columns: sheet.columns.map((c, j) => (j === 0 ? { ...c, cells: ["2", ...c.cells.slice(1)] } : c)) };
    expect(worksheetKey(next)).toBe(JSON.stringify(toWorksheet(next)));
    expect(worksheetKey(next)).not.toBe(worksheetKey(sheet));
  });
});
