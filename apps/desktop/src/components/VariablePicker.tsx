import { useState } from "react";
import type { Column } from "../engine/types";
import { useI18n } from "../i18n";

interface Props {
  columns: Column[];
  selected: string[];
  onChange: (ids: string[]) => void;
  /** Sağ listenin başlığı (ör. "Değişkenler", "Tahminciler (X)"). */
  label: string;
  /** Yalnızca bir sütun seçilebilir. */
  single?: boolean;
  /** En çok bu kadar sütun seçilebilir (seçim sırası korunur). */
  max?: number;
}

/**
 * İki listeli değişken seçici: solda kullanılabilir sütunlar, sağda seçilenler.
 * Çift tıklama ya da ortadaki düğmelerle sütun taşınır.
 */
export function VariablePicker({ columns, selected, onChange, label, single, max }: Props) {
  const { t } = useI18n();
  const [focusLeft, setFocusLeft] = useState<string[]>([]);
  const [focusRight, setFocusRight] = useState<string[]>([]);
  const available = columns.filter((c) => !selected.includes(c.id));
  const chosen = selected.map((id) => columns.find((c) => c.id === id)).filter((c): c is Column => !!c);

  const add = (ids: string[]) => {
    if (ids.length === 0) return;
    const merged = [...selected, ...ids.filter((id) => !selected.includes(id))];
    onChange(single ? [ids[0]] : max ? merged.slice(0, max) : merged);
    setFocusLeft([]);
  };
  const remove = (ids: string[]) => {
    onChange(selected.filter((id) => !ids.includes(id)));
    setFocusRight([]);
  };
  const toggle = (list: string[], id: string, multi: boolean) =>
    multi ? (list.includes(id) ? list.filter((x) => x !== id) : [...list, id]) : [id];

  return (
    <div className="picker">
      <div className="picker-col">
        <span className="picker-title">{t("picker.available")}</span>
        <ul className="picker-list" role="listbox" aria-multiselectable={!single}>
          {available.map((c) => (
            <li
              key={c.id}
              role="option"
              aria-selected={focusLeft.includes(c.id)}
              className={focusLeft.includes(c.id) ? "focused" : ""}
              onClick={(e) => setFocusLeft(toggle(focusLeft, c.id, !single && (e.metaKey || e.ctrlKey || e.shiftKey)))}
              onDoubleClick={() => add([c.id])}
            >
              {c.name}
            </li>
          ))}
        </ul>
      </div>
      <div className="picker-buttons">
        <button onClick={() => add(focusLeft)} disabled={focusLeft.length === 0} aria-label={t("picker.add")}>
          {t("picker.add")} ›
        </button>
        <button onClick={() => remove(focusRight)} disabled={focusRight.length === 0} aria-label={t("picker.remove")}>
          ‹ {t("picker.remove")}
        </button>
        {!single && !max && (
          <button onClick={() => add(available.map((c) => c.id))} disabled={available.length === 0}>
            {t("picker.addAll")} »
          </button>
        )}
      </div>
      <div className="picker-col">
        <span className="picker-title">{label}</span>
        <ul className={single ? "picker-list single" : "picker-list"} role="listbox">
          {chosen.map((c) => (
            <li
              key={c.id}
              role="option"
              aria-selected={focusRight.includes(c.id)}
              className={focusRight.includes(c.id) ? "focused" : ""}
              onClick={(e) => setFocusRight(toggle(focusRight, c.id, e.metaKey || e.ctrlKey || e.shiftKey))}
              onDoubleClick={() => remove([c.id])}
            >
              {c.name}
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
