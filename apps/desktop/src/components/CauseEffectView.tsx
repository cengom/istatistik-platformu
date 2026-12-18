import { useRef } from "react";
import type { AnalysisSpec, CauseEffect, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { existing, useRemembered } from "../lib/remember";
import type { CopyFactory } from "./ControlChartView";
import { VariablePicker } from "./VariablePicker";

const FONT = "-apple-system, Segoe UI, sans-serif";
const LINE = 15; // neden satırı yüksekliği

const clip = (s: string, n = 34) => (s.length > n ? `${s.slice(0, n - 1)}…` : s);

/**
 * Balık kılçığı: yatay omurga sağda sonuç kutusuna gider; dallar sırayla
 * üstte ve altta, nedenler dal üzerinde yatay yazılır.
 */
export function CauseEffectView({ result: r, copyButton }: { result: CauseEffect; copyButton?: CopyFactory }) {
  const { t } = useI18n();
  const ref = useRef<SVGSVGElement>(null);
  const top = r.branches.filter((_, i) => i % 2 === 0);
  const bottom = r.branches.filter((_, i) => i % 2 === 1);
  const cols = Math.max(top.length, bottom.length, 1);
  const maxCauses = Math.max(1, ...r.branches.map((b) => b.causes.length));
  const BW = 210; // dal başına genişlik
  const half = 36 + maxCauses * LINE + 20; // omurganın bir yanındaki yükseklik
  const effectW = Math.max(140, Math.min(260, r.effect.length * 8 + 30));
  const W = 30 + cols * BW + effectW + 20;
  const H = half * 2 + 20;
  const spineY = H / 2;
  const spineEnd = W - effectW - 20;

  const branch = (b: CauseEffect["branches"][number], i: number, up: boolean) => {
    const xTip = 30 + (i + 1) * BW - 20; // dalın omurgaya değdiği nokta
    const dy = half - 26;
    const yEnd = up ? spineY - dy : spineY + dy;
    const xEnd = xTip - dy * 0.55;
    const lineY = (k: number) => (up ? spineY - 14 - (b.causes.length - k) * LINE + 4 : spineY + 18 + k * LINE);
    const xAt = (yy: number) => xTip - ((spineY - yy) / (spineY - yEnd)) * (xTip - xEnd);
    return (
      <g key={b.column}>
        <line x1={xEnd} y1={yEnd} x2={xTip} y2={spineY} stroke="#5b7290" strokeWidth={1.4} />
        <text x={xEnd} y={up ? yEnd - 8 : yEnd + 16} fontSize={12} fontWeight={600} fill="#1f2937" fontFamily={FONT} textAnchor="middle">
          {clip(b.name, 28)}
        </text>
        {b.causes.map((c, k) => {
          const yy = lineY(k);
          const xx = xAt(up ? yy + 4 : yy - 4);
          return (
            <g key={k}>
              <line x1={xx - 8} x2={xx} y1={up ? yy + 4 : yy - 4} y2={up ? yy + 4 : yy - 4} stroke="#9fb3c8" />
              <text x={xx - 10} y={yy + (up ? 0 : 0)} fontSize={11} fill="#374151" fontFamily={FONT} textAnchor="end">
                <title>{c}</title>
                {clip(c)}
              </text>
            </g>
          );
        })}
      </g>
    );
  };

  return (
    <figure className="chart">
      <figcaption>
        {t("ce.title")}
        {copyButton && copyButton(() => ref.current!)}
      </figcaption>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label={t("ce.title")}>
        <rect width={W} height={H} fill="#ffffff" />
        <line x1={20} x2={spineEnd} y1={spineY} y2={spineY} stroke="#2f4a66" strokeWidth={2.2} />
        <path d={`M${spineEnd - 10},${spineY - 6} L${spineEnd},${spineY} L${spineEnd - 10},${spineY + 6}`} fill="none" stroke="#2f4a66" strokeWidth={2.2} />
        <rect x={spineEnd + 6} y={spineY - 24} width={effectW} height={48} rx={6} fill="#f3efe8" stroke="#2f4a66" />
        <text x={spineEnd + 6 + effectW / 2} y={spineY + 5} fontSize={13} fontWeight={600} fill="#1f2937" fontFamily={FONT} textAnchor="middle">
          {clip(r.effect || t("ce.effectDefault"), 30)}
        </text>
        {top.map((b, i) => branch(b, i, true))}
        {bottom.map((b, i) => branch(b, i, false))}
      </svg>
    </figure>
  );
}

interface DialogProps {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

export function CauseEffectDialog({ worksheet, onRun, onClose }: DialogProps) {
  const { t } = useI18n();
  const [raw, setBranches] = useRemembered<string[]>("cause_effect", "branches", []);
  const [effect, setEffect] = useRemembered("cause_effect", "effect", "");
  const branches = existing(raw, worksheet.columns);
  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("ce.title")}</h2>
        <label className="field">
          <span>{t("ce.effect")}</span>
          <input value={effect} onChange={(e) => setEffect(e.target.value)} />
        </label>
        <VariablePicker columns={worksheet.columns} selected={branches} onChange={setBranches} label={t("ce.branches")} max={8} />
        <p className="muted hint">{t("ce.hint")}</p>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button
            className="primary"
            disabled={branches.length === 0}
            onClick={() => onRun({ kind: "cause_effect", worksheet: worksheet.id, branches, effect })}
          >
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}
