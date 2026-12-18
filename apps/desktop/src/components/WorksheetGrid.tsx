import { type ClipboardEvent, type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useI18n } from "../i18n";
import { parseClipboardTable } from "../lib/numbers";
import { pasteBlock, splitHeader, type SheetState } from "../sheet";

interface Props {
  sheet: SheetState;
  /** `tag`: art arda gelen aynı etiketli değişiklikler tek geri alma adımıdır. */
  onChange: (sheet: SheetState, tag?: string) => void;
}

/** Görünür alanın üstüne ve altına fazladan çizilen satır sayısı. */
const OVERSCAN = 12;
/** İlk ölçümden önce varsayılan satır yüksekliği (px). */
const DEFAULT_ROW_H = 24;

const letter = (i: number): string =>
  i < 26 ? String.fromCharCode(65 + i) : letter(Math.floor(i / 26) - 1) + letter(i % 26);

export function WorksheetGrid({ sheet, onChange }: Props) {
  const { t } = useI18n();

  // Sanallaştırma: yalnız görünen satırlar (ve birkaç fazlası) çizilir.
  // 100.000 satırda da ekrandaki giriş kutusu sayısı birkaç yüzü geçmez.
  const scrollRef = useRef<HTMLDivElement>(null);
  const firstRowRef = useRef<HTMLTableRowElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewport, setViewport] = useState(600);
  const [rowH, setRowH] = useState(DEFAULT_ROW_H);
  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setViewport(el.clientHeight));
    ro.observe(el);
    setViewport(el.clientHeight);
    return () => ro.disconnect();
  }, []);
  useLayoutEffect(() => {
    const h = firstRowRef.current?.getBoundingClientRect().height;
    if (h && Math.abs(h - rowH) > 0.5) setRowH(h);
  });
  const start = Math.max(0, Math.floor(scrollTop / rowH) - OVERSCAN);
  const end = Math.min(sheet.rows, Math.ceil((scrollTop + viewport) / rowH) + OVERSCAN);

  const setCell = (col: number, row: number, value: string) => {
    const columns = sheet.columns.map((c, j) => {
      if (j !== col) return c;
      const cells = c.cells.slice();
      cells[row] = value;
      return { ...c, cells };
    });
    onChange({ ...sheet, columns }, `cell:${col}:${row}`);
  };

  const setName = (col: number, name: string) => {
    onChange({ ...sheet, columns: sheet.columns.map((c, j) => (j === col ? { ...c, name } : c)) }, `name:${col}`);
  };

  const onPaste = (e: ClipboardEvent, col: number, row: number) => {
    const text = e.clipboardData.getData("text/plain");
    if (!text.includes("\t") && !text.includes("\n")) return; // tek hücre: varsayılan davranış
    e.preventDefault();
    const { header, body } = splitHeader(parseClipboardTable(text));
    let next = pasteBlock(sheet, row, col, body, t("sheet.columnDefault"));
    if (header) {
      next = {
        ...next,
        columns: next.columns.map((c, j) =>
          j >= col && j < col + header.length ? { ...c, name: header[j - col].trim() } : c,
        ),
      };
    }
    onChange(next);
  };

  // Excel gibi: hücreye girince içerik seçilir, yazılan eskisinin yerine geçer.
  // Enter / ↓ alt hücreye, Shift+Enter / ↑ üst hücreye geçer.
  // Hedef satır çizilmemişse önce oraya kaydırılır, çizildikten sonra odaklanılır.
  const pendingFocus = useRef<string | null>(null);
  const focusCell = (col: number, row: number) => {
    if (row < 0 || row >= sheet.rows) return;
    const key = `${col}:${row}`;
    const el = scrollRef.current?.querySelector<HTMLInputElement>(`input[data-cell="${key}"]`);
    if (el) {
      el.focus();
      el.scrollIntoView({ block: "nearest" });
      return;
    }
    pendingFocus.current = key;
    const sc = scrollRef.current;
    if (sc) {
      const top = Math.max(0, row * rowH - sc.clientHeight / 2);
      sc.scrollTop = top;
      setScrollTop(top);
    }
  };
  useEffect(() => {
    const key = pendingFocus.current;
    if (!key) return;
    const el = scrollRef.current?.querySelector<HTMLInputElement>(`input[data-cell="${key}"]`);
    if (el) {
      pendingFocus.current = null;
      el.focus();
    }
  });
  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>, col: number, row: number) => {
    if (e.nativeEvent.isComposing) return;
    if (e.key === "Enter" || e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const up = e.key === "ArrowUp" || (e.key === "Enter" && e.shiftKey);
      focusCell(col, up ? row - 1 : row + 1);
    }
  };

  return (
    <div className="grid-scroll" ref={scrollRef} onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}>
      <table className="grid">
        <thead>
          <tr>
            <th className="corner" />
            {sheet.columns.map((c, j) => (
              <th key={c.id} className="col-letter">
                {letter(j)}
              </th>
            ))}
          </tr>
          <tr>
            <th className="corner" />
            {sheet.columns.map((c, j) => (
              <th key={c.id}>
                <input
                  className="col-name"
                  value={c.name}
                  aria-label={`${letter(j)}`}
                  onChange={(e) => setName(j, e.target.value)}
                />
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {start > 0 && (
            <tr className="spacer" aria-hidden="true" style={{ height: start * rowH }}>
              <td colSpan={sheet.columns.length + 1} />
            </tr>
          )}
          {Array.from({ length: end - start }, (_, k) => start + k).map((i) => (
            <tr key={i} ref={i === start ? firstRowRef : undefined}>
              <th className="row-num">{i + 1}</th>
              {sheet.columns.map((c, j) => (
                <td key={c.id}>
                  <input
                    value={c.cells[i] ?? ""}
                    onChange={(e) => setCell(j, i, e.target.value)}
                    onPaste={(e) => onPaste(e, j, i)}
                    onFocus={(e) => e.currentTarget.select()}
                    onKeyDown={(e) => onKeyDown(e, j, i)}
                    data-cell={`${j}:${i}`}
                    aria-label={`${letter(j)}${i + 1}`}
                  />
                </td>
              ))}
            </tr>
          ))}
          {end < sheet.rows && (
            <tr className="spacer" aria-hidden="true" style={{ height: (sheet.rows - end) * rowH }}>
              <td colSpan={sheet.columns.length + 1} />
            </tr>
          )}
        </tbody>
      </table>
    </div>
  );
}
