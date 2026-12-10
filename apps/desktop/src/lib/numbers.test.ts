import { describe, expect, it } from "vitest";
import { formatNumber, parseCell, parseClipboardTable } from "./numbers";

describe("parseCell", () => {
  it("Türkçe ondalık virgülü", () => {
    expect(parseCell("2,75")).toBe(2.75);
    expect(parseCell("1.234,5")).toBe(1234.5);
    expect(parseCell("-0,001")).toBe(-0.001);
  });
  it("nokta ondalık", () => {
    expect(parseCell("2.75")).toBe(2.75);
    expect(parseCell("1e-3")).toBe(0.001);
  });
  it("eksik değer", () => {
    expect(parseCell("")).toBeNull();
    expect(parseCell("  ")).toBeNull();
    expect(parseCell("*")).toBeNull();
  });
  it("sayı olmayan", () => {
    expect(parseCell("A hattı")).toBeUndefined();
    expect(parseCell("1,2,3")).toBeUndefined();
  });
});

describe("formatNumber", () => {
  it("yerel ayara göre", () => {
    expect(formatNumber(3.14159265, "tr-TR")).toBe("3,14159");
    expect(formatNumber(3.14159265, "en-US")).toBe("3.14159");
    expect(formatNumber(null, "tr-TR")).toBe("—");
  });
});

describe("parseClipboardTable", () => {
  it("Excel yapıştırması", () => {
    expect(parseClipboardTable("a\tb\r\n1\t2\r\n")).toEqual([
      ["a", "b"],
      ["1", "2"],
    ]);
  });
});
