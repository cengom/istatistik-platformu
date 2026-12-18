import type { ChartPoint, ChartSeries } from "../engine/types";

/**
 * Motor kontrol grafiği serilerini sütun biçiminde gönderir (dosya biçimi 2):
 * sabit sınırlar tek değer, değişenler nokta başına liste, başarısız testler
 * yalnız işaretli noktalar için. Arayüz bileşenleri nokta listesiyle çalıştığı
 * için seriler motordan gelir gelmez burada açılır.
 */
export interface CompactSeries {
  kind: ChartSeries["kind"];
  values: (number | null)[];
  center: number | number[];
  lcl: number | null | (number | null)[];
  ucl: number | number[];
  size: number | number[];
  failed?: [number, number[]][];
}

const at = <T>(track: T | T[], i: number): T => (Array.isArray(track) ? track[i] : track);

export function isCompactSeries(v: unknown): v is CompactSeries {
  return typeof v === "object" && v !== null && "values" in v && "ucl" in v && "kind" in v && !("points" in v);
}

export function expandSeries(c: CompactSeries): ChartSeries {
  const points: ChartPoint[] = c.values.map((value, i) => ({
    value,
    center: at(c.center, i),
    lcl: at(c.lcl, i),
    ucl: at(c.ucl, i),
    size: at(c.size, i),
    failed_tests: [],
  }));
  for (const [i, tests] of c.failed ?? []) if (points[i]) points[i].failed_tests = tests;
  return { kind: c.kind, points };
}

/**
 * Motordan gelen değerin içindeki bütün sütun biçimli serileri yerinde açar.
 * Sayı dizilerine inilmez; büyük çıktılarda bile yürüyüş kısadır.
 */
export function expandAllSeries<T>(value: T): T {
  const walk = (v: unknown): unknown => {
    if (Array.isArray(v)) {
      if (v.length > 0 && typeof v[0] === "object" && v[0] !== null) {
        for (let i = 0; i < v.length; i++) v[i] = walk(v[i]);
      }
      return v;
    }
    if (typeof v !== "object" || v === null) return v;
    if (isCompactSeries(v)) return expandSeries(v);
    const o = v as Record<string, unknown>;
    for (const k of Object.keys(o)) o[k] = walk(o[k]);
    return o;
  };
  return walk(value) as T;
}
