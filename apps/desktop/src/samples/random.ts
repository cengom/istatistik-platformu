// Örnek veri üretimi için tohumlu (tekrarlanabilir) rastgele sayı üreteci.
// Yalnızca örnek veri setleri içindir; istatistik hesabında kullanılmaz.

export function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Box-Muller ile normal dağılımlı sayı. */
export function normalGenerator(seed: number): (mean: number, sd: number) => number {
  const u = mulberry32(seed);
  return (mean, sd) => {
    const u1 = Math.max(u(), 1e-12);
    const u2 = u();
    return mean + sd * Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);
  };
}

export const round = (v: number, digits: number) => Number(v.toFixed(digits));
