// Hücre metnini sayıya çevirme ve sayıları biçimlendirme.

/**
 * Kullanıcının yazdığı ya da Excel'den yapıştırdığı metni sayıya çevirir.
 *
 * Kurallar:
 * - Boş hücre ve "*" eksik değerdir (null).
 * - Virgül varsa ondalık ayırıcıdır (Türkçe yazım); noktalar binlik ayırıcı
 *   sayılıp atılır: "1.234,5" → 1234.5, "2,75" → 2.75.
 * - Virgül yoksa nokta ondalık ayırıcıdır: "2.75" → 2.75.
 * - Sayı değilse `undefined` döner (sütun metin olarak kalır).
 */
export function parseCell(raw: string): number | null | undefined {
  const s = raw.trim().replace(/\s/g, "");
  if (s === "" || s === "*") return null;
  let normalized = s;
  if (s.includes(",")) {
    if ((s.match(/,/g) ?? []).length > 1) return undefined;
    normalized = s.replace(/\./g, "").replace(",", ".");
  }
  if (!/^[-+]?(\d+\.?\d*|\.\d+)([eE][-+]?\d+)?$/.test(normalized)) return undefined;
  const v = Number(normalized);
  return Number.isFinite(v) ? v : undefined;
}

/** Sonuç tablolarında sayı gösterimi: en fazla `digits` anlamlı basamak. */
export function formatNumber(v: number | null | undefined, locale: string, digits = 6): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "—";
  if (!Number.isFinite(v)) return v > 0 ? "∞" : "-∞";
  const abs = Math.abs(v);
  if (abs !== 0 && (abs < 1e-4 || abs >= 1e9)) {
    return v.toExponential(digits - 1).replace(".", locale.startsWith("tr") ? "," : ".");
  }
  return new Intl.NumberFormat(locale, {
    maximumSignificantDigits: digits,
    useGrouping: false,
  }).format(v);
}

/** Sekme ve satır sonlarıyla ayrılmış yapıştırma metnini hücre tablosuna çevirir. */
export function parseClipboardTable(text: string): string[][] {
  const rows = text.replace(/\r\n?/g, "\n").split("\n");
  if (rows.length > 0 && rows[rows.length - 1] === "") rows.pop();
  return rows.map((r) => r.split("\t"));
}
