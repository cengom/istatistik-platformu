// Uygulamayla gelen örnek veri setleri. Hepsi bu dosyada, sabit tohumla
// üretilen sentetik verilerdir; gerçek bir firmanın verisi değildir.

import { type SheetState, newColumnId } from "../sheet";
import { mulberry32, normalGenerator, round } from "./random";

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
  {
    id: "inspection",
    title: { tr: "Son kontrol: kusurlu parça ve kusur sayıları (30 gün)", en: "Final inspection: defectives and defects (30 days)" },
    note: {
      tr: "Nitelik kontrol grafiği: P için Kusurlu ve örneklem sütunu Denetlenen; U için Yüzey kusuru ve Denetlenen; C için yalnız Yüzey kusuru. 21. günde süreç bozuluyor. Nitelik yeterliliği: Binom, Kusurlu, Denetlenen (önce kararlılığa bakın).",
      en: "Attribute chart: P with Kusurlu and sample size column Denetlenen; U with Yüzey kusuru and Denetlenen; C with Yüzey kusuru alone. The process goes wrong on day 21. Attribute capability: Binomial, Kusurlu, Denetlenen (check stability first).",
    },
    build: () => {
      const u = mulberry32(5005);
      const rnd = normalGenerator(5006);
      const day: number[] = [];
      const n: number[] = [];
      const bad: number[] = [];
      const defects: number[] = [];
      for (let d = 1; d <= 30; d++) {
        const size = Math.max(60, Math.round(rnd(100, 15)));
        const p = d === 21 ? 0.16 : 0.04;
        let k = 0;
        for (let i = 0; i < size; i++) if (u() < p) k++;
        // Poisson(λ) — Knuth yöntemi; λ birim başına 0,3 kusur (10 parça bir birim)
        const lambda = (d === 21 ? 1.2 : 0.3) * (size / 10);
        let c = 0;
        for (let prod = u(); prod > Math.exp(-lambda); prod *= u()) c++;
        day.push(d);
        n.push(size);
        bad.push(k);
        defects.push(c);
      }
      return {
        name: "Son kontrol",
        columns: [
          { name: "Gün", values: day },
          { name: "Denetlenen", values: n },
          { name: "Kusurlu", values: bad },
          { name: "Yüzey kusuru", values: defects },
        ],
      };
    },
  },
  {
    id: "defects",
    title: { tr: "Kusur türleri: Pareto (bir haftalık kayıt)", en: "Defect types: Pareto (one week of records)" },
    note: {
      tr: "Pareto grafiği: kategori Kusur türü, sayı sütunu Adet. Ham liste olarak denemek için yalnız Kusur türü seçilebilir (her satır bir kayıt sayılır).",
      en: "Pareto chart: category Kusur türü, count column Adet. Choose only Kusur türü to treat each row as one record.",
    },
    build: () => ({
      name: "Kusurlar",
      columns: [
        {
          name: "Kusur türü",
          values: ["Çapak", "Çizik", "Ölçü dışı", "Eksik dolum", "Renk farkı", "Çöküntü", "Kabarcık", "Etiket hatası"],
        },
        { name: "Adet", values: [142, 87, 41, 23, 12, 9, 5, 3] },
      ],
    }),
  },
  {
    id: "shifts",
    title: { tr: "Vardiyaya göre kusur türleri: ki-kare", en: "Defect types by shift: chi-square" },
    note: {
      tr: "Ki-kare bağımsızlık testi, özet tablo: tablo sütunları Çapak, Çizik, Ölçü dışı; satır adları Vardiya. Kusur türü vardiyaya bağlı mı? Gece vardiyasında ölçü dışı belirgin biçimde fazla.",
      en: "Chi-square test of independence, summary table: table columns Çapak, Çizik, Ölçü dışı; row names Vardiya. Does the defect type depend on the shift? The night shift has noticeably more out-of-size parts.",
    },
    build: () => ({
      name: "Vardiyalar",
      columns: [
        { name: "Vardiya", values: ["Sabah", "Akşam", "Gece"] },
        { name: "Çapak", values: [48, 52, 40] },
        { name: "Çizik", values: [30, 33, 22] },
        { name: "Ölçü dışı", values: [9, 11, 26] },
      ],
    }),
  },
  {
    id: "doe",
    title: { tr: "Yapıştırma mukavemeti: 2³ faktöriyel deney", en: "Bond strength: 2³ factorial experiment" },
    note: {
      tr: "Deney tasarımı > Faktöriyel deneyi analiz et: yanıt Mukavemet (MPa), faktörler Sıcaklık (°C), Süre (s), Basınç (bar). 2 tekrar ve 4 merkez noktası var; sıcaklık, süre ve sıcaklık × basınç etkileşimi anlamlı çıkmalı.",
      en: "DOE > Analyze factorial design: response Mukavemet (MPa), factors Sıcaklık (°C), Süre (s), Basınç (bar). Two replicates and four center points; temperature, time and the temperature × pressure interaction should be significant.",
    },
    build: () => {
      const y = [
        50.0, 55.36, 44.67, 48.93, 46.45, 56.81, 42.07, 54.61, 49.41, 54.26, 45.59, 50.43, 47.13, 56.88, 41.96, 53.83,
        50.19, 51.25, 49.52, 50.25,
      ];
      const level = (j: number, lo: number, hi: number) =>
        y.map((_, i) => (i >= 16 ? (lo + hi) / 2 : ((i % 8) >> j) & 1 ? hi : lo));
      return {
        name: "Deney",
        columns: [
          { name: "Sıcaklık (°C)", values: level(0, 180, 220) },
          { name: "Süre (s)", values: level(1, 10, 20) },
          { name: "Basınç (bar)", values: level(2, 2, 4) },
          { name: "Mukavemet (MPa)", values: y },
        ],
      };
    },
  },
  {
    id: "skewed",
    title: { tr: "Yüzey pürüzlülüğü: çarpık veri, Box-Cox", en: "Surface roughness: skewed data, Box-Cox" },
    note: {
      tr: "Yeterlilik analizi: alt grup büyüklüğü 1, ÜŞS 6. Önce dönüşümsüz çalıştırın, sonra Dönüşüm: Box-Cox (λ veriden tahmin) seçip karşılaştırın. Olasılık grafiği verinin sağa çarpık olduğunu gösterir.",
      en: "Capability analysis: subgroup size 1, USL 6. Run it first without a transformation, then with Box-Cox (λ estimated) and compare. The probability plot shows the data are right-skewed.",
    },
    build: () => {
      const z = normalGenerator(31);
      const ra = Array.from({ length: 60 }, () => round(Math.exp(z(0.9, 0.38)), 3));
      return { name: "Pürüzlülük", columns: [{ name: "Ra (µm)", values: ra }] };
    },
  },
  {
    id: "welding",
    title: { tr: "Punta kaynağı dayanımı: elektrot × akım", en: "Spot weld strength: electrode × current" },
    note: {
      tr: "İki yönlü ANOVA: Yanıt = Çekme dayanımı (kN), Faktör A = Elektrot, Faktör B = Akım, etkileşim açık. 3 × 3 hücre, her hücrede 4 tekrar. E3 elektrotta yüksek akımın etkisi ters döner (etkileşim).",
      en: "Two-way ANOVA: Response = Tensile strength (kN), Factor A = Electrode, Factor B = Current, interaction on. 3 × 3 cells with 4 replicates. With electrode E3 the effect of high current reverses (interaction).",
    },
    build: () => {
      const z = normalGenerator(4242);
      const electrodes = ["E1", "E2", "E3"];
      const currents = ["Düşük", "Orta", "Yüksek"];
      // Hücre ortalamaları (kN): E3'te yüksek akım dayanımı düşürür.
      const mu = [
        [7.2, 7.9, 8.6],
        [7.6, 8.3, 9.0],
        [7.9, 8.4, 7.7],
      ];
      const el: string[] = [];
      const cur: string[] = [];
      const y: number[] = [];
      for (let rep = 0; rep < 4; rep++)
        for (let i = 0; i < 3; i++)
          for (let j = 0; j < 3; j++) {
            el.push(electrodes[i]);
            cur.push(currents[j]);
            y.push(round(z(mu[i][j], 0.35), 2));
          }
      return {
        name: "Punta kaynağı",
        columns: [
          { name: "Elektrot", values: el },
          { name: "Akım", values: cur },
          { name: "Çekme dayanımı (kN)", values: y },
        ],
      };
    },
  },
  {
    id: "visual",
    title: { tr: "Görsel muayene: öznitelik uyuşma (Kabul/Ret)", en: "Visual inspection: attribute agreement (Pass/Fail)" },
    note: {
      tr: "Öznitelik uyuşma analizi: Parça = Parça, Değerlendirici = Muayeneci, Karar = Karar, Standart = Standart. 15 parça, 3 muayeneci, 2 deneme. Muayeneci C sınırdaki parçalarda daha tutarsız.",
      en: "Attribute agreement analysis: Part = Part, Appraiser = Inspector, Rating = Decision, Standard = Standard. 15 parts, 3 inspectors, 2 trials. Inspector C is less consistent on borderline parts.",
    },
    build: () => {
      const rnd = mulberry32(5150);
      // Parçanın doğru kararı ve "sınırda" olup olmadığı
      const truth = ["Kabul", "Kabul", "Ret", "Kabul", "Ret", "Kabul", "Ret", "Ret", "Kabul", "Kabul", "Ret", "Kabul", "Ret", "Kabul", "Ret"];
      const borderline = [false, true, false, false, true, false, false, true, false, true, false, false, true, false, false];
      const inspectors: [string, number, number][] = [
        ["A", 0.02, 0.15],
        ["B", 0.03, 0.2],
        ["C", 0.05, 0.45],
      ];
      const part: string[] = [];
      const who: string[] = [];
      const decision: string[] = [];
      const standard: string[] = [];
      for (let trial = 0; trial < 2; trial++)
        for (const [name, base, edge] of inspectors)
          for (let i = 0; i < truth.length; i++) {
            const wrong = rnd() < (borderline[i] ? edge : base);
            part.push(`P${i + 1}`);
            who.push(name);
            decision.push(wrong ? (truth[i] === "Kabul" ? "Ret" : "Kabul") : truth[i]);
            standard.push(truth[i]);
          }
      return {
        name: "Görsel muayene",
        columns: [
          { name: "Parça", values: part },
          { name: "Muayeneci", values: who },
          { name: "Karar", values: decision },
          { name: "Standart", values: standard },
        ],
      };
    },
  },
  {
    id: "runout",
    title: { tr: "Mil salgısı: Weibull dağılımlı veri", en: "Shaft runout: Weibull-distributed data" },
    note: {
      tr: "Süreç yeterliliği: alt grup büyüklüğü 1, ÜŞS 40, Dağılım = Weibull. Salgı sıfırdan küçük olamaz ve sağa çarpıktır; normal varsayımla karşılaştırın.",
      en: "Process capability: subgroup size 1, USL 40, Distribution = Weibull. Runout cannot be negative and is right-skewed; compare with the normal assumption.",
    },
    build: () => {
      const u = mulberry32(8080);
      // Weibull(k = 1,6, λ = 12) ters dağılım fonksiyonuyla
      const runout = Array.from({ length: 80 }, () => Math.max(0.01, round(12 * Math.pow(-Math.log(1 - u()), 1 / 1.6), 2)));
      return { name: "Salgı", columns: [{ name: "Salgı (µm)", values: runout }] };
    },
  },
  {
    id: "caliper",
    title: { tr: "Kumpas doğrusallığı: referans blokları", en: "Caliper linearity: reference blocks" },
    note: {
      tr: "Doğrusallık ve sapma çalışması: Referans = Referans (mm), Ölçüm = Ölçüm (mm), süreç varyasyonu 2. Beş referans bloğu, her biri 10 kez ölçüldü; sapma büyük bloklarda azalıyor.",
      en: "Linearity and bias study: Reference = Reference (mm), Measurement = Measurement (mm), process variation 2. Five reference blocks measured 10 times each; bias decreases on larger blocks.",
    },
    build: () => {
      const rnd = normalGenerator(4242);
      const refs = [5, 10, 15, 20, 25];
      const reference: number[] = [];
      const measured: number[] = [];
      for (const r of refs)
        for (let i = 0; i < 10; i++) {
          reference.push(r);
          measured.push(round(r + 0.06 - 0.004 * r + rnd(0, 0.012), 3));
        }
      return {
        name: "Doğrusallık",
        columns: [
          { name: "Referans (mm)", values: reference },
          { name: "Ölçüm (mm)", values: measured },
        ],
      };
    },
  },
  {
    id: "type1",
    title: { tr: "Mikrometre: tip 1 çalışması", en: "Micrometer: type 1 study" },
    note: {
      tr: "Tip 1 ölçüm cihazı çalışması: Ölçüm = Çap (mm), referans 12, tolerans 0,06, çözünürlük 0,0001. Referans parça 50 kez ölçüldü; küçük bir sapma var.",
      en: "Type 1 gauge study: Measurement = Çap (mm), reference 12, tolerance 0.06, resolution 0.0001. The reference part was measured 50 times; there is a small bias.",
    },
    build: () => {
      const rnd = normalGenerator(7311);
      const values = Array.from({ length: 50 }, () => round(12.0012 + rnd(0, 0.0009), 4));
      return { name: "Tip 1", columns: [{ name: "Çap (mm)", values }] };
    },
  },
  {
    id: "soldering",
    title: { tr: "Lehim bağlantısı: sıcaklık ve süreye göre kusur", en: "Solder joints: defects by temperature and time" },
    note: {
      tr: "İkili lojistik regresyon: Yanıt = Sonuç, olay düzeyi Kusurlu, tahminciler Sıcaklık (°C) ve Süre (s). 120 bağlantı; düşük sıcaklıkta ve kısa sürede kusur olasılığı artıyor. Tek tahminciyle (Sıcaklık) olasılık eğrisi çizilir.",
      en: "Binary logistic regression: Response = Sonuç, event level Kusurlu, predictors Sıcaklık (°C) and Süre (s). 120 joints; the defect probability rises at low temperature and short time. With one predictor (Sıcaklık) the probability curve is drawn.",
    },
    build: () => {
      const rnd = mulberry32(2718);
      const temp: number[] = [];
      const time: number[] = [];
      const result: string[] = [];
      for (let i = 0; i < 120; i++) {
        const tc = round(235 + 30 * rnd(), 1);
        const ts = round(2 + 3 * rnd(), 2);
        // Gerçek model: logit p = 33 − 0,12·T − 0,8·t
        const p = 1 / (1 + Math.exp(-(33 - 0.12 * tc - 0.8 * ts)));
        temp.push(tc);
        time.push(ts);
        result.push(rnd() < p ? "Kusurlu" : "Uygun");
      }
      return {
        name: "Lehim",
        columns: [
          { name: "Sıcaklık (°C)", values: temp },
          { name: "Süre (s)", values: time },
          { name: "Sonuç", values: result },
        ],
      };
    },
  },
  {
    id: "molding",
    title: { tr: "Enjeksiyon kalıplama: çekme dayanımı optimizasyonu", en: "Injection molding: tensile strength optimization" },
    note: {
      tr: "Yanıt yüzeyi: Deney tasarımı > Yanıt yüzeyi tasarımını analiz et; Yanıt = Dayanım (MPa), faktörler Sıcaklık (°C), Basınç (bar), Süre (s). 3 faktörlü döndürülebilir merkezi bileşik tasarım, 6 merkez noktası (20 çalışma). Dayanımın deney bölgesi içinde bir en büyük değeri var. Yanıt optimizasyonu için: Dayanım en büyük, Çekme (%) en küçük.",
      en: "Response surface: DOE > Analyze response surface design; Response = Dayanım (MPa), factors Sıcaklık (°C), Basınç (bar), Süre (s). Three-factor rotatable central composite design with 6 center points (20 runs). Dayanım has a maximum inside the experimental region. For response optimization: maximize Dayanım, minimize Çekme (%).",
    },
    build: () => {
      const noise = normalGenerator(4242);
      const a = Math.pow(8, 0.25);
      const coded: number[][] = [];
      for (let i = 0; i < 8; i++) coded.push([i & 1 ? 1 : -1, i & 2 ? 1 : -1, i & 4 ? 1 : -1]);
      for (let j = 0; j < 3; j++)
        for (const s of [-a, a]) {
          const v = [0, 0, 0];
          v[j] = s;
          coded.push(v);
        }
      for (let i = 0; i < 6; i++) coded.push([0, 0, 0]);
      const temp: number[] = [];
      const press: number[] = [];
      const time: number[] = [];
      const y: number[] = [];
      const shrink: number[] = [];
      for (const [x1, x2, x3] of coded) {
        temp.push(round(220 + 20 * x1, 2));
        press.push(round(70 + 10 * x2, 2));
        time.push(round(15 + 5 * x3, 2));
        // Gerçek model (kodlu): 52 + 1,8A + 1,2B − 0,6C − 2,4A² − 1,7B² − 0,9C² + 0,8AB
        const mu = 52 + 1.8 * x1 + 1.2 * x2 - 0.6 * x3 - 2.4 * x1 * x1 - 1.7 * x2 * x2 - 0.9 * x3 * x3 + 0.8 * x1 * x2;
        y.push(round(noise(mu, 0.5), 2));
        // Çekme (kodlu): 1,8 − 0,25A + 0,15B + 0,3C + 0,2A² + 0,1C²
        const mu2 = 1.8 - 0.25 * x1 + 0.15 * x2 + 0.3 * x3 + 0.2 * x1 * x1 + 0.1 * x3 * x3;
        shrink.push(round(noise(mu2, 0.05), 3));
      }
      return {
        name: "Kalıplama",
        columns: [
          { name: "Sıcaklık (°C)", values: temp },
          { name: "Basınç (bar)", values: press },
          { name: "Süre (s)", values: time },
          { name: "Dayanım (MPa)", values: y },
          { name: "Çekme (%)", values: shrink },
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
