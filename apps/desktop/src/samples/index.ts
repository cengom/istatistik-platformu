// Uygulamayla gelen örnek veri setleri. Hepsi bu dosyada, sabit tohumla
// üretilen sentetik verilerdir; gerçek bir firmanın verisi değildir.

import { type SheetState, newColumnId } from "../sheet";
import { normalGenerator, round } from "./random";

export interface SampleDataset {
  id: string;
  title: { tr: string; en: string };
  /** Hangi analizle denenebileceği ve önerilen ayarlar. */
  note: { tr: string; en: string };
  build: () => { name: string; columns: { name: string; values: (string | number)[] }[] };
}

const fmt = (v: number) => v; // sayılar sayfaya sayı olarak yazılır

export const SAMPLES: SampleDataset[] = [
  {
    id: "injection",
    title: { tr: "Enjeksiyon kalıplama: parça ağırlığı", en: "Injection moulding: part weight" },
    note: {
      tr: "30 deneme. Doğrusal regresyon: Y = Ağırlık (g), X = Sıcaklık, Basınç, Süre. Tanımlayıcı istatistik için tüm sütunlar.",
      en: "30 runs. Linear regression: Y = Weight (g), X = Temperature, Pressure, Time.",
    },
    build: () => {
      const rnd = normalGenerator(1001);
      const rows = 30;
      const temp: number[] = [];
      const press: number[] = [];
      const time: number[] = [];
      const weight: number[] = [];
      for (let i = 0; i < rows; i++) {
        const t = round(rnd(230, 6), 1);
        const p = round(rnd(85, 4), 1);
        const s = round(rnd(12, 0.8), 2);
        temp.push(t);
        press.push(p);
        time.push(s);
        weight.push(round(18.5 + 0.021 * (t - 230) + 0.034 * (p - 85) + 0.15 * (s - 12) + rnd(0, 0.06), 3));
      }
      return {
        name: "Enjeksiyon",
        columns: [
          { name: "Sıcaklık (°C)", values: temp.map(fmt) },
          { name: "Basınç (bar)", values: press.map(fmt) },
          { name: "Süre (s)", values: time.map(fmt) },
          { name: "Ağırlık (g)", values: weight.map(fmt) },
        ],
      };
    },
  },
  {
    id: "shaft",
    title: { tr: "Mil çapı: kontrol grafiği (25 alt grup × 5)", en: "Shaft diameter: control chart (25 subgroups × 5)" },
    note: {
      tr: "Kontrol grafiği: Xbar-R ya da Xbar-S, alt grup büyüklüğü 5 (ya da Alt grup sütunu). Son alt gruplarda ortalama kayıyor; özel neden testleri bunu yakalamalı. Yeterlilik: AŞS 24,95, ÜŞS 25,05, hedef 25.",
      en: "Control chart: Xbar-R or Xbar-S, subgroup size 5. The mean shifts in the last subgroups. Capability: LSL 24.95, USL 25.05, target 25.",
    },
    build: () => {
      const rnd = normalGenerator(2002);
      const sub: number[] = [];
      const dia: number[] = [];
      for (let g = 1; g <= 25; g++) {
        const shift = g > 18 ? 0.012 : 0;
        for (let k = 0; k < 5; k++) {
          sub.push(g);
          dia.push(round(rnd(25.0 + shift, 0.01), 4));
        }
      }
      return {
        name: "Mil çapı",
        columns: [
          { name: "Alt grup", values: sub },
          { name: "Çap (mm)", values: dia },
        ],
      };
    },
  },
  {
    id: "filling",
    title: { tr: "Dolum hacmi: süreç yeterliliği (100 şişe)", en: "Fill volume: process capability (100 bottles)" },
    note: {
      tr: "Süreç yeterliliği: alt grup büyüklüğü 1, AŞS 495, ÜŞS 505, hedef 500 (ml). I-MR kontrol grafiği için de uygundur.",
      en: "Capability: subgroup size 1, LSL 495, USL 505, target 500 (ml). Also suitable for an I-MR chart.",
    },
    build: () => {
      const rnd = normalGenerator(3003);
      const v: number[] = [];
      for (let i = 0; i < 100; i++) v.push(round(rnd(500.8, 1.3), 2));
      return { name: "Dolum", columns: [{ name: "Hacim (ml)", values: v }] };
    },
  },
  {
    id: "gage",
    title: { tr: "Ölçüm sistemi: Gage R&R (10 parça × 3 operatör × 2)", en: "Measurement system: Gage R&R (10 parts × 3 operators × 2)" },
    note: {
      tr: "Çaprazlı Gage R&R: Kalite araçları → Gage R&R; ölçüm Ölçüm, parça Parça, operatör Operatör. Tek yönlü ANOVA için de Operatör faktör olarak kullanılabilir.",
      en: "Crossed Gage R&R: Quality tools → Gage R&R; measurement Ölçüm, part Parça, operator Operatör. Operatör also works as the factor for one-way ANOVA.",
    },
    build: () => {
      const rnd = normalGenerator(4004);
      const partTrue = Array.from({ length: 10 }, () => rnd(10, 0.3));
      const opBias = [0, 0.03, -0.02];
      const ops = ["A", "B", "C"];
      const part: number[] = [];
      const op: string[] = [];
      const meas: number[] = [];
      for (let o = 0; o < 3; o++)
        for (let r = 0; r < 2; r++)
          for (let p = 0; p < 10; p++) {
            part.push(p + 1);
            op.push(ops[o]);
            meas.push(round(partTrue[p] + opBias[o] + rnd(0, 0.04), 3));
          }
      return {
        name: "Gage R&R",
        columns: [
          { name: "Parça", values: part },
          { name: "Operatör", values: op },
          { name: "Ölçüm", values: meas },
        ],
      };
    },
  },
];

/** Örnek veri setini çalışma sayfasına dönüştürür. Sayılar yerel ayara göre yazılır. */
export function sampleSheet(sample: SampleDataset, locale: string): SheetState {
  const data = sample.build();
  const rows = Math.max(40, ...data.columns.map((c) => c.values.length + 5));
  const nf = new Intl.NumberFormat(locale, { useGrouping: false, maximumFractionDigits: 10 });
  return {
    id: "ws1",
    name: data.name,
    rows,
    columns: data.columns.map((c) => {
      const cells = c.values.map((v) => (typeof v === "number" ? nf.format(v) : v));
      while (cells.length < rows) cells.push("");
      return { id: newColumnId(), name: c.name, cells };
    }),
  };
}
