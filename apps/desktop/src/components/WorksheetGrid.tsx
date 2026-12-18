import type { ClipboardEvent, KeyboardEvent } from "react";
import { useI18n } from "../i18n";
import { parseClipboardTable } from "../lib/numbers";
import { pasteBlock, splitHeader, type SheetState } from "../sheet";

interface Props {
  sheet: SheetState;
  /** `tag`: art arda gelen aynı etiketli değişiklikler tek geri alma adımıdır. */
  onChange: (sheet: SheetState, tag?: string) => void;
}

const letter = (i: number): string =>
  i < 26 ? String.fromCharCode(65 + i) : letter(Math.floor(i / 26) - 1) + letter(i % 26);

export function WorksheetGrid({ sheet, onChange }: Props) {
  const { t } = useI18n();

  const setCell = (col: number, row: number, value: string) => {
    const columns = sheet.columns.map((c, j) =>
      j === col ? { ...c, cells: c.cells.map((v, i) => (i === row ? value : v)) } : c,
    );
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
  const focusCell = (col: number, row: number) => {
    if (row < 0 || row >= sheet.rows) return;
    const el = document.querySelector<HTMLInputElement>(`input[data-cell="${col}:${row}"]`);
    el?.focus();
  };
  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>, col: number, row: number) => {
    if (e.nativeEvent.isComposing) return;
    if (e.key === "Enter" || e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const up = e.key === "ArrowUp" || (e.key === "Enter" && e.shiftKey);
      focusCell(col, up ? row - 1 : row + 1);
    }
  };

  return (
    <div className="grid-scroll">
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
          {Array.from({ length: sheet.rows }, (_, i) => (
            <tr key={i}>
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
        </tbody>
      </table>
    </div>
  );
}
