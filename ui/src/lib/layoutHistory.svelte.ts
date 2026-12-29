// Undo / Redo of the layout editor (Moriz 29 Dec). The engine's Oops leaves
// layouts alone, so every edit of a layout made on this screen is a step here,
// one history per layout. Kept until the page reloads.
import { itemKey, type Layout, type LayoutItem } from './layouts';

const STEPS = 100;
/** Edits of the same fields of the same elements this close together (an encoder turn) are one step. */
const RUN = 800;

interface Step { before: Layout; after: Layout; sig: string; at: number }

/** Text that is equal for equal values, whatever the order of their keys (the engine sorts them). */
const canon = (v: unknown): string => JSON.stringify(v, (_k, x) => (x && typeof x === 'object' && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).sort(([a], [b]) => (a < b ? -1 : 1))) : x)) ?? '';
const same = (a: unknown, b: unknown) => canon(a) === canon(b);
const byKey = (l: Layout) => new Map(l.items.map((i) => [itemKey(i), i]));
const fields = (a: object, b: object) => [...new Set([...Object.keys(a), ...Object.keys(b)])].filter((k) => !same(a[k as never], b[k as never]));

/** What an edit changed; empty when elements came or went (such edits never run together). */
function signature(a: Layout, b: Layout): string {
  const x = byKey(a), y = byKey(b);
  if (x.size !== y.size || [...x.keys()].some((k) => !y.has(k))) return '';
  return [...fields({ ...a, items: 0 }, { ...b, items: 0 }), ...[...x].flatMap(([k, i]) => fields(i, y.get(k)!).map((f) => `${k}.${f}`))].join();
}

/** `cur` with the change `from` → `to` made. Changes made by others since (a fixture renumbering,
 * another screen) stay: only what the step changed is touched. */
export function applyStep(cur: Layout, from: Layout, to: Layout): Layout {
  if (same(cur, from)) return to;
  const a = byKey(from), b = byKey(to), now = byKey(cur);
  const items = cur.items.flatMap((i): LayoutItem[] => {
    const k = itemKey(i), x = a.get(k), y = b.get(k);
    if (!x || same(x, y)) return [i];
    return y ? [y] : [];
  });
  const back = to.items.filter((i) => !a.has(itemKey(i)) && !now.has(itemKey(i)));
  const out = { ...cur, items: [...items, ...back] } as Record<string, unknown>;
  for (const f of fields({ ...from, items: 0 }, { ...to, items: 0 })) { if (f in to) out[f] = to[f as never]; else delete out[f]; }
  return out as unknown as Layout;
}

export class LayoutHistory {
  #by = $state.raw<Record<number, { undo: Step[]; redo: Step[] }>>({});

  /** Every changed layout becomes a step. A new or deleted layout starts afresh. */
  track(before: Layout[], after: Layout[], now = performance.now()) {
    const by = { ...this.#by };
    for (const id of new Set([...before, ...after].map((l) => l.id))) {
      const a = before.find((l) => l.id === id), b = after.find((l) => l.id === id);
      if (!a || !b) { delete by[id]; continue; }
      if (a === b || same(a, b)) continue;
      const undo = [...(by[id]?.undo ?? [])], last = undo.at(-1), sig = signature(a, b);
      if (last && sig && last.sig === sig && now - last.at < RUN && !by[id].redo.length) undo[undo.length - 1] = { ...last, after: b, at: now };
      else undo.push({ before: a, after: b, sig, at: now });
      by[id] = { undo: undo.slice(-STEPS), redo: [] };
    }
    this.#by = by;
  }
  canUndo = (id: number) => !!this.#by[id]?.undo.length;
  canRedo = (id: number) => !!this.#by[id]?.redo.length;

  /** The layout one step back; undefined when there is none. */
  undo(cur: Layout): Layout | undefined {
    const h = this.#by[cur.id], s = h?.undo.at(-1);
    if (!s) return undefined;
    this.#by = { ...this.#by, [cur.id]: { undo: h.undo.slice(0, -1), redo: [...h.redo, s] } };
    return applyStep(cur, s.after, s.before);
  }
  redo(cur: Layout): Layout | undefined {
    const h = this.#by[cur.id], s = h?.redo.at(-1);
    if (!s) return undefined;
    // Out of time: the next edit starts a step of its own.
    this.#by = { ...this.#by, [cur.id]: { undo: [...h.undo, { ...s, at: -Infinity }], redo: h.redo.slice(0, -1) } };
    return applyStep(cur, s.before, s.after);
  }
}
export const layoutHistory = new LayoutHistory();
