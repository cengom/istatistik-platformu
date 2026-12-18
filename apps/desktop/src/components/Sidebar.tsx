import { forwardRef, useState, type ReactNode } from "react";
import { useI18n } from "../i18n";
import type { MenuItem } from "./MenuButton";

export interface AnalysisGroup {
  id: string;
  label: string;
  icon: ReactNode;
  items: MenuItem[];
}

export interface ResultItem {
  key: string;
  title: string;
  time: string;
  state: "ok" | "stale" | "error";
}

interface Props {
  groups: AnalysisGroup[];
  results: ResultItem[];
  onShowResult: (key: string) => void;
}

/** Türkçe büyük/küçük harf ve aksan farkı gözetmeden arama için. */
const fold = (s: string) =>
  s
    .toLocaleLowerCase("tr-TR")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/ı/g, "i")
    .replace(/…/g, "");

/**
 * Sol kenar çubuğu: analiz grupları (açılır listeler), analiz arama kutusu ve
 * bu projedeki sonuçların listesi. Bir sonuca tıklanınca çıktıda ona gidilir.
 */
export const Sidebar = forwardRef<HTMLInputElement, Props>(function Sidebar({ groups, results, onShowResult }, searchRef) {
  const { t } = useI18n();
  const [open, setOpen] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const q = fold(query.trim());
  const matches = q ? groups.flatMap((g) => g.items.filter((it) => fold(it.label).includes(q)).map((it) => ({ g, it }))) : [];

  const run = (it: MenuItem) => {
    setQuery("");
    it.onSelect();
  };

  return (
    <aside className="sidebar">
      <input
        ref={searchRef}
        className="side-search"
        type="search"
        placeholder={t("side.search")}
        aria-label={t("side.search")}
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && matches.length > 0) run(matches[0].it);
          if (e.key === "Escape") setQuery("");
        }}
      />
      {q ? (
        <ul className="side-list" aria-label={t("side.searchResults")}>
          {matches.length === 0 && <li className="side-empty">{t("side.noMatch")}</li>}
          {matches.map(({ g, it }, i) => (
            <li key={`${g.id}:${it.label}`}>
              <button className={`side-item${i === 0 ? " first" : ""}`} onClick={() => run(it)}>
                {it.label}
                <small>{g.label}</small>
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <>
          <h6>{t("side.analyses")}</h6>
          {groups.map((g) => (
            <div key={g.id} className="side-group">
              <button
                className={`side-head${open === g.id ? " open" : ""}`}
                aria-expanded={open === g.id}
                onClick={() => setOpen(open === g.id ? null : g.id)}
              >
                <span className="side-icon" aria-hidden="true">
                  {g.icon}
                </span>
                {g.label}
                <span className="chev" aria-hidden="true">
                  ›
                </span>
              </button>
              {open === g.id && (
                <ul className="side-list">
                  {g.items.map((it) => (
                    <li key={it.label}>
                      <button className="side-item" onClick={() => run(it)}>
                        {it.label}
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          ))}
        </>
      )}
      <h6>{t("side.results")}</h6>
      {results.length === 0 ? (
        <p className="side-empty">{t("side.noResults")}</p>
      ) : (
        <ul className="side-results">
          {results.map((r) => (
            <li key={r.key}>
              <button className={`side-result ${r.state}`} onClick={() => onShowResult(r.key)} title={r.state === "stale" ? t("side.stale") : undefined}>
                <span className="dot" aria-hidden="true" />
                <span className="name">{r.title}</span>
                <small>{r.state === "stale" ? t("side.staleShort") : r.time}</small>
              </button>
            </li>
          ))}
        </ul>
      )}
    </aside>
  );
});

const stroke = { fill: "none", stroke: "currentColor", strokeWidth: 1.6, strokeLinecap: "round", strokeLinejoin: "round" } as const;

/** Kenar çubuğu simgeleri (kendi çizimimiz). */
export const ICONS = {
  stats: (
    <svg viewBox="0 0 16 16" {...stroke}>
      <path d="M2 13V3M2 13h12M5 10V7M8 10V5M11 10V8" />
    </svg>
  ),
  tests: (
    <svg viewBox="0 0 16 16" {...stroke}>
      <circle cx="8" cy="8" r="6" />
      <path d="M5.5 8h5M8 5.5v5" />
    </svg>
  ),
  quality: (
    <svg viewBox="0 0 16 16" {...stroke}>
      <path d="M1 4h14M1 12h14" strokeDasharray="2 2" />
      <path d="M1 8l3-2 3 3 3-4 3 2 2-1" />
    </svg>
  ),
  doe: (
    <svg viewBox="0 0 16 16" {...stroke}>
      <rect x="2.5" y="2.5" width="11" height="11" rx="1" />
      <path d="M2.5 8h11M8 2.5v11" />
    </svg>
  ),
};
