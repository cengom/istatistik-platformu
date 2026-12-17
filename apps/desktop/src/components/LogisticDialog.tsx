import { useMemo, useState } from "react";
import type { AnalysisSpec, Column, Worksheet } from "../engine/types";
import { useI18n } from "../i18n";
import { parseCell } from "../lib/numbers";
import { VariablePicker } from "./VariablePicker";

interface Props {
  worksheet: Worksheet;
  onRun: (spec: AnalysisSpec) => void;
  onClose: () => void;
}

/**
 * Yanıt sütununun farklı düzeyleri, motorun sıralamasıyla (sayısal düzeyler
 * sayı olarak, diğerleri metin olarak). Sayısal değerler motordaki gibi
 * metne çevrilir: 1 → "1", 0,5 → "0.5".
 */
export function responseLevels(column: Column): string[] {
  const raw = column.data.values.filter((v): v is string | number => v !== null).map((v) => String(v));
  const levels = [...new Set(raw)];
  levels.sort((a, b) => {
    const x = Number(a);
    const y = Number(b);
    return a.trim() !== "" && b.trim() !== "" && Number.isFinite(x) && Number.isFinite(y) ? x - y : a < b ? -1 : a > b ? 1 : 0;
  });
  return levels;
}

/** İkili lojistik regresyon: iki düzeyli yanıt, olay düzeyi, sayısal tahminciler. */
export function LogisticDialog({ worksheet, onRun, onClose }: Props) {
  const { t } = useI18n();
  const numeric = worksheet.columns.filter((c) => c.data.type === "numeric");
  const candidates = worksheet.columns.filter((c) => c.data.type !== "date");
  const [response, setResponse] = useState<string[]>([]);
  const [predictors, setPredictors] = useState<string[]>([]);
  const [event, setEvent] = useState("");
  const [confidence, setConfidence] = useState("95");

  const responseColumn = candidates.find((c) => c.id === response[0]);
  const levels = useMemo(() => (responseColumn ? responseLevels(responseColumn) : []), [responseColumn]);
  const twoLevels = levels.length === 2;
  // Sayısal yanıtta (ör. 0/1) varsayılan olay büyük olan düzeydir. Metin
  // yanıtta (ör. Uygun/Kusurlu) alfabetik sıra anlamsızdır; yanlış olay
  // katsayıların işaretini ters çevireceği için kullanıcı seçmelidir.
  const numericResponse = responseColumn?.data.type === "numeric";
  const eventLevel = levels.includes(event) ? event : numericResponse ? (levels[levels.length - 1] ?? "") : "";
  const conf = parseCell(confidence);
  const confOk = typeof conf === "number" && conf > 0 && conf < 100;
  const canRun = response.length === 1 && predictors.length > 0 && twoLevels && eventLevel !== "" && confOk;

  const run = () =>
    onRun({
      kind: "logistic_regression",
      worksheet: worksheet.id,
      response: response[0],
      event: eventLevel,
      predictors,
      confidence: (conf as number) / 100,
    });

  return (
    <div className="dialog-backdrop" role="dialog" aria-modal="true">
      <div className="dialog">
        <h2>{t("logit.title")}</h2>
        <p className="muted hint">{t("logit.layout")}</p>
        <VariablePicker
          columns={candidates.filter((c) => !predictors.includes(c.id))}
          selected={response}
          onChange={setResponse}
          label={t("logit.response")}
          single
        />
        {responseColumn && !twoLevels && (
          <p className="muted hint">{t("logit.notBinary", { n: levels.length })}</p>
        )}
        {numeric.length === 0 ? (
          <p>{t("dialog.noNumeric")}</p>
        ) : (
          <VariablePicker
            columns={numeric.filter((c) => !response.includes(c.id))}
            selected={predictors}
            onChange={setPredictors}
            label={t("dialog.predictors")}
          />
        )}
        <div className="field-row">
          <label className="field">
            <span>{t("logit.event")}</span>
            <select value={eventLevel} disabled={!twoLevels} onChange={(e) => setEvent(e.target.value)}>
              {eventLevel === "" && <option value="">{t("logit.chooseEvent")}</option>}
              {levels.map((l) => (
                <option key={l} value={l}>
                  {l}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>{t("hyp.confidence")}</span>
            <input value={confidence} onChange={(e) => setConfidence(e.target.value)} />
          </label>
        </div>
        <p className="muted hint">{t("picker.hint")}</p>
        <div className="dialog-actions">
          <button onClick={onClose}>{t("dialog.cancel")}</button>
          <button className="primary" disabled={!canRun} onClick={run}>
            {t("dialog.run")}
          </button>
        </div>
      </div>
    </div>
  );
}
