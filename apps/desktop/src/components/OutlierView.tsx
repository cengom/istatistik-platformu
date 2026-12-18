import { useRef } from "react";
import type { AnalysisSpec, GrubbsResult, OutlierSide, Worksheet } from "../engine/types";
import { type MessageKey, useI18n } from "../i18n";
import { formatNumber, formatP, parseCell } from "../lib/numbers";
import { existing, useRemembered } from "../lib/remember";
import type { CopyFactory } from "./ControlChartView";
import { VariablePicker } from "./VariablePicker";

interface DialogProps {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/** Grubbs aykırı değer testi: sütun, sınanan uç ve anlamlılık düzeyi. */
export function OutlierDialog({ worksheet, onRun, onClose }: DialogProps) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const [raw, setPicked] = useRemembered<string[]>("outlier", "column", []);
  const picked = existing(raw, numeric);
  const [side, setSide] = useRemembered<OutlierSide>("outlier", "side", "either");
  const [alphaText, setAlphaText] = useRemembered("outlier", "alpha", "0.05");
  const alpha = parseCell(alphaText);
  const alphaOk = typeof alpha === "number" && alpha > 0 && alpha < 1;
  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("outlier.title")}</h2>
        <p className="muted hint">{t("outlier.about")}</p>
        <VariablePicker columns={numeric} selected={picked} onChange={setPicked} label={t("dialog.column")} single />
        <div className="field-row">
          <label className="field">
            <span>{t("outlier.side")}</span>
            <select value={side} onChange={(e) => setSide(e.target.value as OutlierSide)}>
              {(["either", "smallest", "largest"] as const).map((s) => (
                <option key={s} value={s}>
                  {t(`outlier.side.${s}` as MessageKey)}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>{t("outlier.alpha")}</span>
            <input value={alphaText} onChange={(e) => setAlphaText(e.target.value)} aria-invalid={!alphaOk} />
          </label>
        </div>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={picked.length === 0 || !alphaOk}
            onClick={() => onRun({ kind: "outlier_test", worksheet: worksheet.id, column: picked[0], side, alpha: alpha as number })}
          >
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}

const FONT = "-apple-system, Segoe UI, sans-serif";

/** Sonuç: özet tablo, sınanan değeri vurgulayan tek eksenli nokta grafiği, karar. */
export function OutlierView({ result: r, row, values, copyButton }: { result: GrubbsResult; row: number; values?: number[]; copyButton?: CopyFactory }) {
  const { t, locale } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const f = (v: number) => formatNumber(v, locale, 5);
  const reject = r.p_value < r.alpha;
  const W = 560;
  const H = 70;
  const pad = (r.max - r.min) * 0.05 || 1;
  const x = (v: number) => 20 + ((v - (r.min - pad)) / (r.max - r.min + 2 * pad)) * (W - 40);
  return (
    <>
      <p className="equation">{t(`outlier.hyp.${r.side}` as MessageKey)}</p>
      <table className="result">
        <thead>
          <tr>
            <th>N</th>
            <th>{t("desc.mean")}</th>
            <th>{t("desc.stdev")}</th>
            <th>{t("desc.min")}</th>
            <th>{t("desc.max")}</th>
            <th>G</th>
            <th>{t("outlier.critical", { alpha: formatNumber(r.alpha, locale, 3) })}</th>
            <th>{t("hyp.p")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>{r.n}</td>
            <td>{f(r.mean)}</td>
            <td>{f(r.std_dev)}</td>
            <td>{f(r.min)}</td>
            <td>{f(r.max)}</td>
            <td>{formatNumber(r.statistic, locale, 5)}</td>
            <td>{formatNumber(r.critical, locale, 5)}</td>
            <td className={reject ? "signal" : ""}>{formatP(r.p_value, locale)}</td>
          </tr>
        </tbody>
      </table>
      {values && values.length > 0 && (
        <figure className="chart">
          <figcaption>
            {t("outlier.plot")}
            {copyButton && copyButton(() => ref.current!)}
          </figcaption>
          <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("outlier.plot")}>
            <rect width={W} height={H} fill="#ffffff" />
            <line x1={20} x2={W - 20} y1={34} y2={34} stroke="#d8d4cc" />
            {values.map((v, i) => (
              <circle key={i} cx={x(v)} cy={34} r={3.2} fill="#1f2a44" fillOpacity={0.55} />
            ))}
            <circle cx={x(r.value)} cy={34} r={6} fill="none" stroke={reject ? "#b42318" : "#6b7280"} strokeWidth={1.6} />
            <text x={x(r.min)} y={60} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
              {f(r.min)}
            </text>
            <text x={x(r.max)} y={60} fontSize={10} fill="#6b7280" fontFamily={FONT} textAnchor="middle">
              {f(r.max)}
            </text>
          </svg>
        </figure>
      )}
      <p className="conclusion">
        {t(reject ? "outlier.reject" : "outlier.noReject", {
          value: f(r.value),
          row: row + 1,
          which: t(r.is_smallest ? "outlier.smallest" : "outlier.largest"),
        })}
      </p>
      <p className="muted hint">{t("outlier.note")}</p>
    </>
  );
}
