import { useCallback, useState } from "react";

// Diyaloglar kapanınca bileşen kaldırılır ve durumu kaybolur. Bu bellek,
// oturum boyunca son girilen değerleri diyalog türüne göre saklar; diyalog
// yeniden açıldığında aynı seçimlerle gelir. Diske yazılmaz.
const memory = new Map<string, unknown>();

/** `useState` gibi çalışır; değer `scope/key` altında oturum boyunca hatırlanır. */
export function useRemembered<T>(scope: string, key: string, initial: T): [T, (v: T) => void] {
  const id = `${scope}/${key}`;
  const [value, setValue] = useState<T>(() => (memory.has(id) ? (memory.get(id) as T) : initial));
  const set = useCallback(
    (v: T) => {
      memory.set(id, v);
      setValue(v);
    },
    [id],
  );
  return [value, set];
}

/** Hatırlanan sütun kimliklerinden çalışma sayfasında artık olmayanları atar. */
export function existing(ids: string[], columns: { id: string }[]): string[] {
  return ids.filter((id) => columns.some((c) => c.id === id));
}

/** Testler için. */
export function forgetAll() {
  memory.clear();
}
