// Çıktıyı panoya kopyalama: tablolar Excel/Word'e yapıştırılabilir HTML ve
// sekmeyle ayrılmış metin olarak, grafikler PNG resim olarak.

/** SVG öğesini PNG'ye çevirir (2x çözünürlük). */
export async function svgToPng(svg: SVGSVGElement, scale = 2): Promise<Blob> {
  const xml = new XMLSerializer().serializeToString(svg);
  const url = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(xml);
  const img = new Image();
  await new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => reject(new Error("svg render"));
    img.src = url;
  });
  const w = svg.width.baseVal.value || svg.viewBox.baseVal.width;
  const h = svg.height.baseVal.value || svg.viewBox.baseVal.height;
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(w * scale);
  canvas.height = Math.round(h * scale);
  const ctx = canvas.getContext("2d")!;
  ctx.scale(scale, scale);
  ctx.drawImage(img, 0, 0, w, h);
  return new Promise((resolve, reject) =>
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("png"))), "image/png"),
  );
}

const blobToDataUrl = (b: Blob) =>
  new Promise<string>((resolve) => {
    const r = new FileReader();
    r.onload = () => resolve(r.result as string);
    r.readAsDataURL(b);
  });

/** Bir tabloyu sekmeyle ayrılmış metne çevirir. */
export function tableToTsv(table: HTMLTableElement): string {
  return [...table.rows].map((r) => [...r.cells].map((c) => c.innerText.trim()).join("\t")).join("\n");
}

/** Bölümün HTML ve düz metin karşılığını hazırlar. */
async function renderSection(section: HTMLElement): Promise<{ html: string; text: string }> {
  const clone = section.cloneNode(true) as HTMLElement;
  clone.querySelectorAll("button, [data-no-copy]").forEach((e) => e.remove());

  const originals = [...section.querySelectorAll("svg")];
  const copies = [...clone.querySelectorAll("svg")];
  for (let i = 0; i < copies.length; i++) {
    const png = await svgToPng(originals[i] as SVGSVGElement);
    const img = document.createElement("img");
    img.src = await blobToDataUrl(png);
    img.width = originals[i].width.baseVal.value;
    copies[i].replaceWith(img);
  }
  clone.querySelectorAll("table").forEach((t) => {
    t.setAttribute("border", "1");
    t.setAttribute("cellpadding", "4");
    t.style.borderCollapse = "collapse";
  });

  const text = [...section.querySelectorAll<HTMLElement>("h3, h4, p, table, li")]
    .filter((e) => !e.closest("[data-no-copy]") && !(e.tagName !== "TABLE" && e.closest("table")))
    .map((e) => (e.tagName === "TABLE" ? tableToTsv(e as HTMLTableElement) : e.innerText.trim()))
    .filter((s) => s !== "")
    .join("\n\n");

  const html = `<meta charset="utf-8"><div style="font-family:-apple-system,Segoe UI,sans-serif">${clone.innerHTML}</div>`;
  return { html, text };
}

/**
 * Bir çıktı bölümünü kopyalar. Düğmeler ve `data-no-copy` öğeleri atlanır;
 * grafikler gömülü PNG'ye çevrilir. Word ve Excel HTML'i, düz metin
 * bekleyen uygulamalar sekmeli metni alır.
 *
 * WebKit (macOS) panoya yazmanın tıklamayla aynı anda başlamasını ister; bu
 * yüzden `ClipboardItem` içeriği hazır blob yerine söz (Promise) olarak alır.
 */
export function copySection(section: HTMLElement): Promise<void> {
  const rendered = renderSection(section);
  return navigator.clipboard.write([
    new ClipboardItem({
      "text/html": rendered.then((r) => new Blob([r.html], { type: "text/html" })),
      "text/plain": rendered.then((r) => new Blob([r.text], { type: "text/plain" })),
    }),
  ]);
}

/** Yalnızca bir grafiği PNG olarak kopyalar. */
export function copySvgImage(svg: SVGSVGElement): Promise<void> {
  return navigator.clipboard.write([new ClipboardItem({ "image/png": svgToPng(svg) })]);
}
