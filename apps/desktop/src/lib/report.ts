// Çıktı penceresindeki analizleri rapor dosyasına (Word .docx, PDF) çevirir.
//
// Önce ekrandaki çıktılar ortak bir blok listesine dönüştürülür (başlık,
// paragraf, tablo, resim); Word ve PDF üreticileri yalnızca bu listeyi okur.
// Grafikler ekrandakiyle aynı görünsün diye PNG'ye çevrilir. Hiçbir
// istatistik burada hesaplanmaz.

import { svgToPng } from "./clipboard";
import { maxOf } from "./plot";

export type Block =
  | { kind: "title"; text: string }
  | { kind: "heading"; text: string; meta?: string }
  | { kind: "subheading"; text: string }
  | { kind: "paragraph"; text: string }
  | { kind: "table"; header: boolean; rows: string[][] }
  | { kind: "image"; png: Uint8Array; width: number; height: number };

export interface ReportMeta {
  title: string;
  /** Kapak satırı: ürün adı, dosya adı, tarih. */
  subtitle: string;
}

const SKIP = new Set(["BUTTON", "INPUT", "SELECT", "TEXTAREA", "SCRIPT", "STYLE", "TIME"]);
const BLOCKISH = "p, table, svg, h3, h4, h5, ul, ol, div, section, figure, header, dl";

const clean = (s: string) => s.replace(/\s+\n/g, "\n").replace(/[ \t]+/g, " ").trim();

/** Öğenin görünen metni; düğme ve `data-no-copy` metinleri çıkarılır. */
function textOf(el: Element): string {
  let s = el instanceof HTMLElement ? el.innerText : (el.textContent ?? "");
  for (const skip of el.querySelectorAll("button, [data-no-copy]")) {
    const t = skip instanceof HTMLElement ? skip.innerText : (skip.textContent ?? "");
    if (t) s = s.replace(t, "");
  }
  return clean(s);
}

async function svgBlock(svg: SVGSVGElement): Promise<Block> {
  const w = svg.width.baseVal.value || svg.viewBox.baseVal.width;
  const h = svg.height.baseVal.value || svg.viewBox.baseVal.height;
  const png = new Uint8Array(await (await svgToPng(svg, 2)).arrayBuffer());
  return { kind: "image", png, width: w, height: h };
}

function tableBlock(t: HTMLTableElement): Block {
  const rows = [...t.rows].map((r) => [...r.cells].map((c) => clean(c.innerText)));
  const header = t.rows.length > 0 && [...t.rows[0].cells].every((c) => c.tagName === "TH");
  return { kind: "table", header, rows };
}

async function walk(el: Element, out: Block[]): Promise<void> {
  if (SKIP.has(el.tagName) || el.hasAttribute("data-no-copy")) return;
  // Görünmeyen öğe (ör. kapalı ayrıntı) rapora girmez.
  if (el.getClientRects().length === 0) return;
  const tag = el.tagName.toLowerCase();
  if (tag === "svg") {
    out.push(await svgBlock(el as SVGSVGElement));
    return;
  }
  if (tag === "table") {
    out.push(tableBlock(el as HTMLTableElement));
    return;
  }
  if (tag === "h4" || tag === "h5") {
    const text = clean((el as HTMLElement).innerText);
    if (text) out.push({ kind: "subheading", text });
    return;
  }
  if (tag === "li") {
    const text = textOf(el);
    if (text) out.push({ kind: "paragraph", text: `• ${text}` });
    return;
  }
  const hasBlockChild = [...el.children].some((c) => c.matches(BLOCKISH) || c.tagName === "LI");
  if (!hasBlockChild) {
    const text = textOf(el);
    if (text) out.push({ kind: "paragraph", text });
    return;
  }
  // Karışık içerik: doğrudan metin düğümleri ve satır içi öğeler paragraf olur.
  let inline = "";
  const flush = () => {
    const text = clean(inline);
    if (text) out.push({ kind: "paragraph", text });
    inline = "";
  };
  for (const node of el.childNodes) {
    if (node.nodeType === Node.TEXT_NODE) {
      inline += node.textContent ?? "";
    } else if (node instanceof Element) {
      if (node.matches(BLOCKISH) || node.tagName === "LI") {
        flush();
        await walk(node, out);
      } else if (!SKIP.has(node.tagName) && !node.hasAttribute("data-no-copy")) {
        inline += " " + textOf(node);
      }
    }
  }
  flush();
}

/** Bir çıktı bölümünü (`.output-entry`) bloklara çevirir. */
export async function entryBlocks(entry: HTMLElement): Promise<Block[]> {
  const out: Block[] = [];
  const header = entry.querySelector(":scope > header");
  const title = clean(header?.querySelector("h3")?.textContent ?? "");
  const meta = [header?.querySelector(".badge")?.textContent, header?.querySelector("time")?.textContent]
    .filter(Boolean)
    .join(" · ");
  out.push({ kind: "heading", text: title, meta: meta || undefined });
  for (const child of entry.children) {
    if (child === header) continue;
    await walk(child, out);
  }
  return out;
}

// ---------------------------------------------------------------- Word (.docx)

/** Blok listesinden .docx baytları üretir. */
export async function buildDocx(meta: ReportMeta, blocks: Block[]): Promise<Uint8Array> {
  const d = await import("docx");
  // Sayfa içi kullanılabilir genişlik ≈ 6,3 in = 605 px (96 dpi); daha geniş grafikler küçültülür.
  const maxWidth = 605;
  const children: (InstanceType<typeof d.Paragraph> | InstanceType<typeof d.Table>)[] = [
    new d.Paragraph({ heading: d.HeadingLevel.TITLE, children: [new d.TextRun(meta.title)] }),
    new d.Paragraph({ children: [new d.TextRun({ text: meta.subtitle, color: "666666" })] }),
  ];
  for (const b of blocks) {
    switch (b.kind) {
      case "title":
        children.push(new d.Paragraph({ heading: d.HeadingLevel.TITLE, children: [new d.TextRun(b.text)] }));
        break;
      case "heading":
        children.push(
          new d.Paragraph({ heading: d.HeadingLevel.HEADING_1, pageBreakBefore: false, children: [new d.TextRun(b.text)] }),
        );
        if (b.meta) children.push(new d.Paragraph({ children: [new d.TextRun({ text: b.meta, color: "666666", size: 18 })] }));
        break;
      case "subheading":
        children.push(new d.Paragraph({ heading: d.HeadingLevel.HEADING_2, children: [new d.TextRun(b.text)] }));
        break;
      case "paragraph":
        children.push(
          new d.Paragraph({
            children: b.text.split("\n").map((line, i) => new d.TextRun({ text: line, break: i > 0 ? 1 : 0 })),
          }),
        );
        break;
      case "table": {
        const width = maxOf(b.rows.map((r) => r.length));
        if (width === 0) break;
        children.push(
          new d.Table({
            width: { size: 100, type: d.WidthType.PERCENTAGE },
            rows: b.rows.map(
              (r, i) =>
                new d.TableRow({
                  tableHeader: b.header && i === 0,
                  children: Array.from(
                    { length: width },
                    (_, j) =>
                      new d.TableCell({
                        children: [
                          new d.Paragraph({
                            children: [new d.TextRun({ text: r[j] ?? "", bold: b.header && i === 0, size: 18 })],
                          }),
                        ],
                      }),
                  ),
                }),
            ),
          }),
        );
        children.push(new d.Paragraph(""));
        break;
      }
      case "image": {
        const k = Math.min(1, maxWidth / b.width);
        children.push(
          new d.Paragraph({
            children: [
              new d.ImageRun({
                type: "png",
                data: b.png,
                transformation: { width: Math.round(b.width * k), height: Math.round(b.height * k) },
              }),
            ],
          }),
        );
        break;
      }
    }
  }
  const doc = new d.Document({
    creator: meta.subtitle,
    title: meta.title,
    styles: { default: { document: { run: { font: "Calibri", size: 21 } } } },
    sections: [{ children }],
  });
  return new Uint8Array(await d.Packer.toArrayBuffer(doc));
}

// ------------------------------------------------------------------------ PDF

type PdfNode = Record<string, unknown> | string;

const toBase64 = (bytes: Uint8Array) => {
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
};

/**
 * PDF yazı tipi (Roboto) birleşik üst çizgi işaretini (x̄, x̿, R̄) çizemez;
 * PDF'te bunlar "x-bar" biçiminde yazılır. Word bu dönüşüme gerek duymaz.
 */
export const pdfText = (s: string) =>
  s.replace(/(\p{L})\u033F/gu, "$1-bar-bar").replace(/(\p{L})[\u0304\u0305]/gu, "$1-bar");

/** pdfmake belge tanımı (saf; test edilebilir). */
export function pdfDefinition(meta: ReportMeta, blocks: Block[]): Record<string, unknown> {
  // A4 genişliği 595 pt, kenar boşlukları 40 pt → 515 pt kullanılabilir.
  const maxWidth = 515;
  const content: PdfNode[] = [
    { text: meta.title, style: "title" },
    { text: meta.subtitle, style: "meta", margin: [0, 0, 0, 16] },
  ];
  for (const b of blocks) {
    switch (b.kind) {
      case "title":
        content.push({ text: pdfText(b.text), style: "title" });
        break;
      case "heading":
        content.push({ text: pdfText(b.text), style: "h1" });
        if (b.meta) content.push({ text: pdfText(b.meta), style: "meta" });
        break;
      case "subheading":
        content.push({ text: pdfText(b.text), style: "h2" });
        break;
      case "paragraph":
        content.push({ text: pdfText(b.text), margin: [0, 2, 0, 4] });
        break;
      case "table": {
        const width = maxOf(b.rows.map((r) => r.length));
        if (width === 0) break;
        content.push({
          table: {
            headerRows: b.header ? 1 : 0,
            body: b.rows.map((r, i) =>
              Array.from({ length: width }, (_, j) => ({ text: pdfText(r[j] ?? ""), bold: b.header && i === 0 })),
            ),
          },
          layout: "lightHorizontalLines",
          fontSize: 8.5,
          margin: [0, 4, 0, 8],
        });
        break;
      }
      case "image": {
        const k = Math.min(1, maxWidth / (b.width * 0.75));
        content.push({
          image: `data:image/png;base64,${toBase64(b.png)}`,
          width: Math.round(b.width * 0.75 * k),
          margin: [0, 4, 0, 8],
        });
        break;
      }
    }
  }
  return {
    pageSize: "A4",
    pageMargins: [40, 40, 40, 48],
    info: { title: meta.title, creator: meta.subtitle },
    content,
    defaultStyle: { font: "Roboto", fontSize: 9.5 },
    styles: {
      title: { fontSize: 18, bold: true, margin: [0, 0, 0, 4] },
      h1: { fontSize: 13, bold: true, margin: [0, 14, 0, 2] },
      h2: { fontSize: 10.5, bold: true, margin: [0, 8, 0, 2] },
      meta: { fontSize: 8, color: "#666666" },
    },
    footer: (page: number, count: number) => ({ text: `${page} / ${count}`, alignment: "center", fontSize: 8, color: "#888888" }),
  };
}

interface PdfMake {
  addVirtualFileSystem(vfs: unknown): void;
  createPdf(def: Record<string, unknown>): { getBuffer(): Promise<Uint8Array> };
}

/** Blok listesinden PDF baytları üretir (Roboto yazı tipi Türkçe harfleri içerir). */
export async function buildPdf(meta: ReportMeta, blocks: Block[]): Promise<Uint8Array> {
  const pdfMake = (await import("pdfmake/build/pdfmake")).default as unknown as PdfMake;
  const vfs = (await import("pdfmake/build/vfs_fonts")).default;
  pdfMake.addVirtualFileSystem(vfs);
  return new Uint8Array(await pdfMake.createPdf(pdfDefinition(meta, blocks)).getBuffer());
}

export { toBase64 };
