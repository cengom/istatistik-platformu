import { useMemo, useRef, useState } from "react";
import type { ContourGrid, RsmResult, RsmSource } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, formatP } from "../lib/numbers";
import type { CopyFactory } from "./ControlChartView";
import { niceTicks } from "./ResidualPlots";
import { minOf, maxOf } from "../lib/plot";

const FONT = "-apple-system, Segoe UI, sans-serif";
/** Açıktan koyuya sıralı renk bantları (düşük yanıt açık). */
const BANDS = ["#f2f6fa", "#dbe7f1", "#c1d6e8", "#a3c1dc", "#82a9cd", "#6290bb", "#4676a6", "#2f5d8e", "#1f4672"];

/** Terim adı: [] sabit, [i] A, [i, i] A², [i, j] A × B. */
export function rsmTermName(term: number[], names: string[], constant: string): string {
  if (term.length === 0) return constant;
  if (term.length === 1) return names[term[0]];
  if (term[0] === term[1]) return `${names[term[0]]}²`;
  return `${names[term[0]]} × ${names[term[1]]}`;
}

/** Gerçek birimlerde denklem: Y = b0 + b1·A − b2·A² ... */
export function rsmEquation(r: RsmResult, response: string, fmt: (v: number) => string): string {
  const parts = r.coefficients.map((c, i) => {
    const sign = c.uncoded < 0 ? "− " : i === 0 ? "" : "+ ";
    const v = fmt(Math.abs(c.uncoded));
    return c.term.length === 0 ? `${sign}${v}` : `${sign}${v} · ${rsmTermName(c.term, r.factor_names, "")}`;
  });
  return `${response} = ${parts.join(" ")}`;
}

const SOURCE_KEYS: Record<RsmSource, MessageKey> = {
  model: "doe.src.model",
  linear: "rsm.src.linear",
  square: "rsm.src.square",
  interaction: "rsm.src.interaction",
  error: "doe.src.error",
  lack_of_fit: "doe.src.lackOfFit",
  pure_error: "doe.src.pureError",
  total: "doe.src.total",
};

const INDENT: Partial<Record<RsmSource, string>> = {
  linear: "indent-1",
  square: "indent-1",
  interaction: "indent-1",
  lack_of_fit: "indent-1",
  pure_error: "indent-1",
};

/** Izgarayı `w`×`h` piksele çift doğrusal aradeğerleyip renk bantlarıyla PNG veri adresine çevirir. */
function bandImage(z: number[][], w: number, h: number, color: (v: number) => string): string | null {
  if (typeof document === "undefined") return null;
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(w);
  canvas.height = Math.round(h);
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;
  const rows = z.length;
  const cols = z[0].length;
  const img = ctx.createImageData(canvas.width, canvas.height);
  const rgb = new Map<string, [number, number, number]>();
  const parse = (c: string) => {
    let v = rgb.get(c);
    if (!v) {
      v = [parseInt(c.slice(1, 3), 16), parseInt(c.slice(3, 5), 16), parseInt(c.slice(5, 7), 16)];
      rgb.set(c, v);
    }
    return v;
  };
  for (let py = 0; py < canvas.height; py++) {
    // z[0] en alttaki satır (y küçükten büyüğe), görüntüde en alta gelir.
    const fy = (1 - (py + 0.5) / canvas.height) * (rows - 1);
    const r0 = Math.min(rows - 2, Math.floor(fy));
    const ty = fy - r0;
    for (let px = 0; px < canvas.width; px++) {
      const fx = ((px + 0.5) / canvas.width) * (cols - 1);
      const c0 = Math.min(cols - 2, Math.floor(fx));
      const tx = fx - c0;
      const v =
        (1 - ty) * ((1 - tx) * z[r0][c0] + tx * z[r0][c0 + 1]) + ty * ((1 - tx) * z[r0 + 1][c0] + tx * z[r0 + 1][c0 + 1]);
      const [R, G, B] = parse(color(v));
      const k = 4 * (py * canvas.width + px);
      img.data[k] = R;
      img.data[k + 1] = G;
      img.data[k + 2] = B;
      img.data[k + 3] = 255;
    }
  }
  ctx.putImageData(img, 0, 0);
  try {
    return canvas.toDataURL("image/png");
  } catch {
    return null;
  }
}

function ContourPlot({
  grid,
  r,
  response,
  copyButton,
}: {
  grid: ContourGrid;
  r: RsmResult;
  response: string;
  copyButton?: CopyFactory;
}) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const W = 560;
  const H = 400;
  const P = { l: 62, r: 130, t: 14, b: 48 };
  const xs = grid.x;
  const ys = grid.y;
  const [xl, xh] = [xs[0], xs[xs.length - 1]];
  const [yl, yh] = [ys[0], ys[ys.length - 1]];
  const x = (v: number) => P.l + ((v - xl) / (xh - xl)) * (W - P.l - P.r);
  const y = (v: number) => P.t + (1 - (v - yl) / (yh - yl)) * (H - P.t - P.b);
  const all = grid.z.flat();
  const zl = minOf(all);
  const zh = maxOf(all);
  const nb = BANDS.length;
  const band = (v: number) => (zh > zl ? Math.min(nb - 1, Math.floor(((v - zl) / (zh - zl)) * nb)) : 0);
  const cw = (W - P.l - P.r) / (xs.length - 1);
  const ch = (H - P.t - P.b) / (ys.length - 1);
  // Izgara çift doğrusal aradeğerlemeyle piksel piksel boyanır; bant sınırları
  // basamaksız görünür. Tuval yoksa (test ortamı) hücre dikdörtgenleri çizilir.
  const image = useMemo(
    () => bandImage(grid.z, W - P.l - P.r, H - P.t - P.b, (v) => BANDS[band(v)]),
    [grid],
  );
  const a = r.factor_names[grid.i];
  const b = r.factor_names[grid.j];
  const title = t("rsm.contourTitle", { y: response, a, b });
  const st = r.stationary;
  const sx = st?.uncoded[grid.i];
  const sy = st?.uncoded[grid.j];
  const showStationary = st && sx !== undefined && sy !== undefined && sx >= xl && sx <= xh && sy >= yl && sy <= yh;
  return (
    <figure className="chart">
      <figcaption>
        {title}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={title}>
        <rect width={W} height={H} fill="#ffffff" />
        <clipPath id={`clip-${grid.i}-${grid.j}`}>
          <rect x={P.l} y={P.t} width={W - P.l - P.r} height={H - P.t - P.b} />
        </clipPath>
        {image ? (
          <image href={image} x={P.l} y={P.t} width={W - P.l - P.r} height={H - P.t - P.b} preserveAspectRatio="none" />
        ) : (
          <g clipPath={`url(#clip-${grid.i}-${grid.j})`}>
            {grid.z.map((row, ri) =>
              row.map((v, ci) => (
                <rect
                  key={`${ri}-${ci}`}
                  x={x(xs[ci]) - cw / 2}
                  y={y(ys[ri]) - ch / 2}
                  width={cw + 0.6}
                  height={ch + 0.6}
                  fill={BANDS[band(v)]}
                />
              )),
            )}
          </g>
        )}
        <rect x={P.l} y={P.t} width={W - P.l - P.r} height={H - P.t - P.b} fill="none" stroke="#8a8578" />
        {niceTicks(xl, xh, 6)
          .filter((v) => v >= xl && v <= xh)
          .map((v) => (
            <text key={`x${v}`} x={x(v)} y={H - P.b + 14} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
              {formatNumber(v, locale, 4)}
            </text>
          ))}
        {niceTicks(yl, yh, 6)
          .filter((v) => v >= yl && v <= yh)
          .map((v) => (
            <text key={`y${v}`} x={P.l - 5} y={y(v) + 3} fontSize={9.5} fill="#6b7280" fontFamily={FONT} textAnchor="end">
              {formatNumber(v, locale, 4)}
            </text>
          ))}
        <text x={(P.l + W - P.r) / 2} y={H - P.b + 32} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
          {a}
        </text>
        <text
          x={14}
          y={(P.t + H - P.b) / 2}
          fontSize={10}
          fill="#6b7280"
          fontFamily={FONT}
          textAnchor="middle"
          transform={`rotate(-90 14 ${(P.t + H - P.b) / 2})`}
        >
          {b}
        </text>
        {showStationary && (
          <g>
            <circle cx={x(sx!)} cy={y(sy!)} r={5} fill="none" stroke="#b42318" strokeWidth={2} />
            <line x1={x(sx!) - 8} x2={x(sx!) + 8} y1={y(sy!)} y2={y(sy!)} stroke="#b42318" />
            <line x1={x(sx!)} x2={x(sx!)} y1={y(sy!) - 8} y2={y(sy!) + 8} stroke="#b42318" />
          </g>
        )}
        <text x={W - P.r + 14} y={P.t + 8} fontSize={10} fill="#1f2a44" fontFamily={FONT}>
          {response}
        </text>
        {BANDS.map((c, k) => {
          const lo = zl + ((zh - zl) * k) / nb;
          const hi = zl + ((zh - zl) * (k + 1)) / nb;
          const yy = P.t + 18 + (nb - 1 - k) * 20;
          return (
            <g key={c}>
              <rect x={W - P.r + 14} y={yy} width={16} height={16} fill={c} stroke="#d8d4cc" />
              <text x={W - P.r + 36} y={yy + 12} fontSize={9.5} fill="#1f2a44" fontFamily={FONT}>
                {`${formatNumber(lo, locale, 4)} – ${formatNumber(hi, locale, 4)}`}
              </text>
            </g>
          );
        })}
      </svg>
    </figure>
  );
}

export function RsmView({ result: r, response, copyButton }: { result: RsmResult; response: string; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const [pair, setPair] = useState(0);
  const f = (v: number | null | undefined) => (v === null || v === undefined ? "" : formatNumber(v, locale));
  const p = (v: number | null | undefined) => (v === null || v === undefined ? "" : formatP(v, locale));
  const sig = (v: number | null | undefined) => (v !== null && v !== undefined && v < 0.05 ? "signal" : "");
  const pct = (v: number | null) => (v === null ? "" : `${formatNumber(v * 100, locale, 4)}%`);
  const lof = r.anova.find((a) => a.source === "lack_of_fit");
  const st = r.stationary;
  const grid = r.contours[Math.min(pair, r.contours.length - 1)];
  return (
    <>
      <p className="muted">{t("rsm.summary", { response, n: r.n })}</p>
      <h4>{t("rsm.coding")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("doe.factor")}</th>
            <th>{t("rsm.center")}</th>
            <th>{t("rsm.halfRange")}</th>
            <th>−1</th>
            <th>+1</th>
          </tr>
        </thead>
        <tbody>
          {r.factor_names.map((n, j) => (
            <tr key={n}>
              <th>{n}</th>
              <td>{f(r.centers[j])}</td>
              <td>{f(r.half_ranges[j])}</td>
              <td>{f(r.centers[j] - r.half_ranges[j])}</td>
              <td>{f(r.centers[j] + r.half_ranges[j])}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <h4>{t("rsm.coefTitle")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("reg.term")}</th>
            <th>{t("reg.coef")}</th>
            <th>{t("reg.se")}</th>
            <th>t</th>
            <th>{t("hyp.p")}</th>
          </tr>
        </thead>
        <tbody>
          {r.coefficients.map((c) => (
            <tr key={c.term.join("-")}>
              <th>{rsmTermName(c.term, r.factor_names, t("reg.constant"))}</th>
              <td>{f(c.coded)}</td>
              <td>{f(c.se)}</td>
              <td>{f(c.t)}</td>
              <td className={sig(c.p_value)}>{p(c.p_value)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <h4>{t("rsm.uncodedTitle")}</h4>
      <p className="equation">{rsmEquation(r, response, (v) => formatNumber(v, locale))}</p>
      <h4>{t("reg.summary")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("reg.s")}</th>
            <th>{t("reg.r2")}</th>
            <th>{t("reg.adjR2")}</th>
            <th>{t("doe.predR2")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>{f(r.s)}</td>
            <td>{pct(r.r_squared)}</td>
            <td>{pct(r.adj_r_squared)}</td>
            <td>{pct(r.pred_r_squared)}</td>
          </tr>
        </tbody>
      </table>
      <h4>{t("reg.anova")}</h4>
      <table className="result">
        <thead>
          <tr>
            <th>{t("reg.source")}</th>
            <th>{t("reg.df")}</th>
            <th>{t("reg.ss")}</th>
            <th>{t("reg.ms")}</th>
            <th>{t("reg.f")}</th>
            <th>{t("hyp.p")}</th>
          </tr>
        </thead>
        <tbody>
          {r.anova.map((a) => (
            <tr key={a.source}>
              <th className={INDENT[a.source] ?? ""}>{t(SOURCE_KEYS[a.source])}</th>
              <td>{a.df}</td>
              <td>{f(a.ss)}</td>
              <td>{a.source === "total" ? "" : f(a.ms)}</td>
              <td>{f(a.f)}</td>
              <td className={sig(a.p_value)}>{p(a.p_value)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {lof && lof.p_value !== null && lof.p_value < 0.05 && (
        <p className="conclusion">{t("rsm.lofSignificant", { p: p(lof.p_value) })}</p>
      )}
      <h4>{t("rsm.stationaryTitle")}</h4>
      {st ? (
        <>
          <table className="result">
            <thead>
              <tr>
                <th />
                {r.factor_names.map((n) => (
                  <th key={n}>{n}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              <tr>
                <th>{t("rsm.coded")}</th>
                {st.coded.map((v, j) => (
                  <td key={j}>{f(v)}</td>
                ))}
              </tr>
              <tr>
                <th>{t("rsm.uncoded")}</th>
                {st.uncoded.map((v, j) => (
                  <td key={j}>{f(v)}</td>
                ))}
              </tr>
            </tbody>
          </table>
          <p className="result-line">
            <strong>{t("rsm.kind")}:</strong> {t(`rsm.stationary.${st.kind}` as MessageKey)} · <strong>{t("rsm.predicted")}:</strong>{" "}
            {f(st.predicted)} · <strong>{t("rsm.eigen")}:</strong> {st.eigenvalues.map((v) => f(v)).join("; ")}
          </p>
          {!st.inside && <p className="conclusion">{t("rsm.outside")}</p>}
        </>
      ) : (
        <p className="muted">{t("rsm.noStationary")}</p>
      )}
      {r.contours.length > 1 && (
        <label className="field" data-no-copy>
          <span>{t("rsm.pair")}</span>
          <select value={pair} onChange={(e) => setPair(Number(e.target.value))}>
            {r.contours.map((g, k) => (
              <option key={k} value={k}>
                {`${r.factor_names[g.i]} – ${r.factor_names[g.j]}`}
              </option>
            ))}
          </select>
        </label>
      )}
      {grid && <ContourPlot grid={grid} r={r} response={response} copyButton={copyButton} />}
      {r.factor_names.length > 2 && <p className="muted hint">{t("rsm.holdNote")}</p>}
    </>
  );
}
