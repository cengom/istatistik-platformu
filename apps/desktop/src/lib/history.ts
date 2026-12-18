import { useCallback, useState } from "react";

// Geri al / yinele geçmişi. Saf fonksiyonlar test edilir; kanca bunları
// React durumuna bağlar.

/** Saklanan en çok adım. */
export const HISTORY_LIMIT = 100;
/** Aynı etiketli değişiklikler bu süre içinde tek adım sayılır (ör. bir hücreye yazmak). */
export const COALESCE_MS = 1500;

export interface History<T> {
  past: T[];
  present: T;
  future: T[];
  /** Son değişikliğin etiketi ve zamanı (birleştirme için). */
  tag: string | null;
  at: number;
}

export const initHistory = <T,>(present: T): History<T> => ({ past: [], present, future: [], tag: null, at: 0 });

export function pushHistory<T>(h: History<T>, next: T, tag: string | null = null, now = Date.now()): History<T> {
  if (next === h.present) return h;
  if (tag !== null && tag === h.tag && now - h.at < COALESCE_MS) {
    return { ...h, present: next, future: [], at: now };
  }
  return { past: [...h.past, h.present].slice(-HISTORY_LIMIT), present: next, future: [], tag, at: now };
}

export function undoHistory<T>(h: History<T>): History<T> {
  if (h.past.length === 0) return h;
  return {
    past: h.past.slice(0, -1),
    present: h.past[h.past.length - 1],
    future: [h.present, ...h.future],
    tag: null,
    at: 0,
  };
}

export function redoHistory<T>(h: History<T>): History<T> {
  if (h.future.length === 0) return h;
  return { past: [...h.past, h.present], present: h.future[0], future: h.future.slice(1), tag: null, at: 0 };
}

export type Updater<T> = T | ((prev: T) => T);

/** Geçmişli durum: `set` her çağrıda geri alınabilir bir adım ekler. */
export function useUndoable<T>(initial: () => T) {
  const [h, setH] = useState<History<T>>(() => initHistory(initial()));
  const set = useCallback((u: Updater<T>, tag: string | null = null) => {
    setH((prev) => pushHistory(prev, typeof u === "function" ? (u as (p: T) => T)(prev.present) : u, tag));
  }, []);
  const undo = useCallback(() => setH(undoHistory), []);
  const redo = useCallback(() => setH(redoHistory), []);
  /** Geçmişi siler (yeni proje, proje açma). */
  const reset = useCallback((v: T) => setH(initHistory(v)), []);
  return { state: h.present, set, undo, redo, reset, canUndo: h.past.length > 0, canRedo: h.future.length > 0 };
}
