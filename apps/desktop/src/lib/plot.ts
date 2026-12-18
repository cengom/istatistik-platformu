// Grafik çizim yardımcıları: çok noktalı serileri ekran çözünürlüğüne indirger.
// Hiçbir istatistik hesabı yapmaz; yalnızca ekrandaki koordinatlarla çalışır.

/** Bu sayıdan fazla noktada her nokta ayrı işaretle çizilmez (yalnız özel durumlar). */
export const MARKER_LIMIT = 400;

/**
 * Bir çizgiyi SVG yol metnine çevirir. Nokta sayısı piksel sütunlarından çoksa
 * her sütun için ilk, en küçük, en büyük ve son değer tutulur (M4 indirgeme):
 * ekranda görünen çizgi aynı kalır, öğe sayısı genişlikle sınırlı olur.
 * `null` değerler çizgiyi böler.
 */
export function linePath(xs: number[], ys: (number | null)[], width: number): string {
  const n = xs.length;
  const columns = Math.max(1, Math.ceil(width));
  if (n <= columns * 4) {
    let d = "";
    let pen = false;
    for (let i = 0; i < n; i++) {
      const y = ys[i];
      if (y === null) {
        pen = false;
        continue;
      }
      d += `${pen ? "L" : "M"}${round(xs[i])},${round(y)}`;
      pen = true;
    }
    return d;
  }
  let d = "";
  let pen = false;
  let col = NaN;
  let bucket: [number, number][] = [];
  const flush = () => {
    if (bucket.length === 0) return;
    const first = bucket[0];
    const last = bucket[bucket.length - 1];
    let min = first;
    let max = first;
    for (const p of bucket) {
      if (p[1] < min[1]) min = p;
      if (p[1] > max[1]) max = p;
    }
    const keep = [first, min, max, last].sort((a, b) => a[0] - b[0]);
    let prev: [number, number] | null = null;
    for (const p of keep) {
      if (p === prev) continue;
      d += `${pen ? "L" : "M"}${round(p[0])},${round(p[1])}`;
      pen = true;
      prev = p;
    }
    bucket = [];
  };
  for (let i = 0; i < n; i++) {
    const y = ys[i];
    if (y === null) {
      flush();
      pen = false;
      continue;
    }
    const c = Math.floor(xs[i]);
    if (c !== col) {
      flush();
      col = c;
    }
    bucket.push([xs[i], y]);
  }
  flush();
  return d;
}

/**
 * Basamaklı sınır çizgisi (ÜKS, AKS, merkez): ardışık eşit değerler tek bir
 * yatay parçada birleştirilir; sabit sınır tek bir çizgi olur.
 * `x0(i)` ve `x1(i)` i. noktanın basamağının sol ve sağ ucudur.
 */
export function stepPath(
  values: (number | null)[],
  x0: (i: number) => number,
  x1: (i: number) => number,
  y: (v: number) => number,
): string {
  let d = "";
  let i = 0;
  const n = values.length;
  let pen = false;
  while (i < n) {
    const v = values[i];
    if (v === null) {
      pen = false;
      i++;
      continue;
    }
    let j = i;
    while (j + 1 < n && values[j + 1] === v) j++;
    const yy = round(y(v));
    d += `${pen ? "L" : "M"}${round(x0(i))},${yy}L${round(x1(j))},${yy}`;
    pen = true;
    i = j + 1;
  }
  return d;
}

/** Birçok küçük daireyi tek bir yol olarak çizer (her daire ayrı öğe olmaz). */
// Aynı yarım piksele düşen daireler bir kez çizilir: çok sayıda örtüşen
// noktada yol kısalır, görüntü değişmez.
export function circlesPath(points: [number, number][], r: number): string {
  const seen = new Set<number>();
  let d = "";
  for (const [cx, cy] of points) {
    const key = Math.round(cx * 2) * 100_000 + Math.round(cy * 2);
    if (seen.has(key)) continue;
    seen.add(key);
    d += `M${round(cx - r)},${round(cy)}a${r},${r} 0 1,0 ${2 * r},0a${r},${r} 0 1,0 ${-2 * r},0`;
  }
  return d;
}

const round = (v: number) => Math.round(v * 100) / 100;

// `Math.min(...dizi)` büyük dizilerde (WebKit'te 65.536, V8'de ~125.000
// öğenin üstünde) yığın taşırır. Bunlar döngüyle çalışır; boş dizide
// `Math.min()`/`Math.max()` gibi Infinity / -Infinity döner.
export function minOf(values: readonly number[]): number {
  let m = Infinity;
  for (const v of values) if (v < m) m = v;
  return m;
}

export function maxOf(values: readonly number[]): number {
  let m = -Infinity;
  for (const v of values) if (v > m) m = v;
  return m;
}
