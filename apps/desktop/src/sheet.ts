// Arayüzdeki çalışma sayfası durumu ve motorun veri modeline dönüşümü.

import type { Column, Worksheet } from "./engine/types";
import { parseCell } from "./lib/numbers";

export interface SheetColumn {
  id: string;
  name: string;
  /** Kullanıcının yazdığı ham metin; dönüşüm motora gönderilirken yapılır. */
  cells: string[];
}

export interface SheetState {
  id: string;
  name: string;
  rows: number;
  columns: SheetColumn[];
}

let counter = 0;
export const newColumnId = () => `c${Date.now().toString(36)}${(counter++).toString(36)}`;

export function emptySheet(columnCount: number, rows: number, defaultName: string): SheetState {
  return {
    id: "ws1",
    name: "Sayfa 1",
    rows,
    columns: Array.from({ length: columnCount }, (_, i) => ({
      id: newColumnId(),
      name: `${defaultName} ${i + 1}`,
      cells: Array(rows).fill(""),
    })),
  };
}

/** Sütunun türünü belirler: dolu hücrelerin tamamı sayıysa sayısal. */
export function toColumn(col: SheetColumn): Column | null {
  let last = col.cells.length - 1;
  while (last >= 0 && col.cells[last].trim() === "") last--;
  if (last < 0) return null; // boş sütun motora gönderilmez
  const raw = col.cells.slice(0, last + 1);
  const parsed = raw.map(parseCell);
  if (parsed.every((v) => v !== undefined)) {
    return { id: col.id, name: col.name, data: { type: "numeric", values: parsed as (number | null)[] } };
  }
  return {
    id: col.id,
    name: col.name,
    data: { type: "text", values: raw.map((s) => (s.trim() === "" ? null : s)) },
  };
}

export function toWorksheet(sheet: SheetState): Worksheet {
  return {
    id: sheet.id,
    name: sheet.name,
    columns: sheet.columns.map(toColumn).filter((c): c is Column => c !== null),
  };
}

/** `block` tablosunu (row, col) hücresinden başlayarak yazar; gerekirse büyütür. */
export function pasteBlock(
  sheet: SheetState,
  row: number,
  col: number,
  block: string[][],
  defaultName: string,
): SheetState {
  const width = Math.max(...block.map((r) => r.length));
  const columns = sheet.columns.map((c) => ({ ...c, cells: [...c.cells] }));
  while (columns.length < col + width) {
    columns.push({
      id: newColumnId(),
      name: `${defaultName} ${columns.length + 1}`,
      cells: Array(sheet.rows).fill(""),
    });
  }
  const rows = Math.max(sheet.rows, row + block.length);
  for (const c of columns) while (c.cells.length < rows) c.cells.push("");
  block.forEach((r, i) =>
    r.forEach((v, j) => {
      columns[col + j].cells[row + i] = v;
    }),
  );
  return { ...sheet, rows, columns };
}

/**
 * Yapıştırılan bloğun ilk satırı başlık mı? İlk satır tamamen sayı dışı,
 * altındaki satırlarda en az bir sayı varsa başlık kabul edilir.
 */
export function splitHeader(block: string[][]): { header: string[] | null; body: string[][] } {
  if (block.length < 2) return { header: null, body: block };
  const first = block[0];
  const firstIsText = first.every((v) => v.trim() !== "" && parseCell(v) === undefined);
  const restHasNumber = block.slice(1).some((r) => r.some((v) => typeof parseCell(v) === "number"));
  return firstIsText && restHasNumber ? { header: first, body: block.slice(1) } : { header: null, body: block };
}

/**
 * Motorun çalışma sayfasını (ör. açılan proje dosyasından) arayüz durumuna
 * çevirir. Sütun kimlikleri korunur, çünkü kayıtlı analizler onlara başvurur.
 * Sayılar en kısa tam gösterimle yazılır (`String`), böylece tekrar
 * okunduğunda aynı değer elde edilir; Türkçede ondalık ayırıcı virgüldür.
 */
export function fromWorksheet(ws: Worksheet, locale: string, minRows = 40): SheetState {
  const comma = locale.startsWith("tr");
  const num = (v: number) => (comma ? String(v).replace(".", ",") : String(v));
  const rows = Math.max(minRows, ...ws.columns.map((c) => c.data.values.length + 5));
  return {
    id: ws.id,
    name: ws.name,
    rows,
    columns: ws.columns.map((c) => {
      const cells = (c.data.values as (number | string | null)[]).map((v) =>
        v === null ? "" : typeof v === "number" ? num(v) : v,
      );
      while (cells.length < rows) cells.push("");
      return { id: c.id, name: c.name, cells };
    }),
  };
}
