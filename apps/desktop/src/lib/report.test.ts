import { describe, expect, it } from "vitest";
import { type Block, buildDocx, pdfDefinition, pdfText, toBase64 } from "./report";

const meta = { title: "Analiz raporu", subtitle: "Deneme · 17.12.2026" };
// 1×1 saydam PNG.
const png = Uint8Array.from(
  atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=="),
  (c) => c.charCodeAt(0),
);
const blocks: Block[] = [
  { kind: "heading", text: "Süreç yeterliliği", meta: "N = 125" },
  { kind: "subheading", text: "Alt grup içi" },
  { kind: "paragraph", text: "Cpk = 1,135\nıİşŞğĞ" },
  { kind: "table", header: true, rows: [["Ölçü", "Değer"], ["Cp", "1,2"], ["Cpk"]] },
  { kind: "image", png, width: 1030, height: 400 },
];

describe("rapor", () => {
  it("Word dosyası geçerli bir zip (docx) olur", async () => {
    const bytes = await buildDocx(meta, blocks);
    expect(String.fromCharCode(bytes[0], bytes[1])).toBe("PK");
    expect(bytes.length).toBeGreaterThan(1000);
  });

  it("PDF tanımı tabloyu tamamlar ve geniş grafiği sayfaya sığdırır", () => {
    const def = pdfDefinition(meta, blocks) as { content: Record<string, unknown>[] };
    const table = def.content.find((c) => typeof c === "object" && "table" in c) as {
      table: { headerRows: number; body: { text: string }[][] };
    };
    expect(table.table.headerRows).toBe(1);
    expect(table.table.body[2].map((c) => c.text)).toEqual(["Cpk", ""]);
    const image = def.content.find((c) => typeof c === "object" && "image" in c) as { width: number };
    expect(image.width).toBeLessThanOrEqual(515);
  });

  it("PDF metninde üst çizgili harf yazılabilir biçime çevrilir", () => {
    expect(pdfText("x\u033F = 1")).toBe("x-bar-bar = 1");
    expect(pdfText("x\u0304 = 25 · R\u0304 = 0,02 · ışık")).toBe("x-bar = 25 · R-bar = 0,02 · ışık");
  });

  it("base64 dönüşümü büyük diziyi bozmaz", () => {
    const big = new Uint8Array(100_000).map((_, i) => i % 251);
    const back = Uint8Array.from(atob(toBase64(big)), (c) => c.charCodeAt(0));
    expect(back).toEqual(big);
  });
});
