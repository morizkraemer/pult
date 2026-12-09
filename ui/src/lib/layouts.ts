// Layout view data (board "9 Layout view"): fixtures placed on a stage plan.
// Layouts are kept in the show's ui map as `layouts` (set_ui), so they are
// saved with the show and shared by every screen. Pure functions, tested.

import type { FixtureId } from './types';

export interface LayoutItem { fixture: FixtureId; x: number; y: number }
export interface Layout { id: number; name: string; items: LayoutItem[] }

/** Snap step in plan units (one fixture is about one unit wide). */
export const SNAP = 0.5;
export const snap = (v: number) => Math.round(v / SNAP) * SNAP;

export function readLayouts(ui: Record<string, unknown> | undefined): Layout[] {
  const raw = ui?.layouts;
  if (!Array.isArray(raw)) return [];
  return raw.flatMap((l): Layout[] => {
    if (!l || typeof l !== 'object' || typeof (l as Layout).id !== 'number') return [];
    const items = Array.isArray((l as Layout).items) ? (l as Layout).items.filter((i) => i && (typeof i.fixture === 'number' || typeof i.fixture === 'string') && Number.isFinite(i.x) && Number.isFinite(i.y)) : [];
    // One spot per fixture (the last one wins).
    const seen = new Map(items.map((i) => [String(i.fixture), i]));
    return [{ id: (l as Layout).id, name: String((l as Layout).name ?? ''), items: [...seen.values()] }];
  }).sort((a, b) => a.id - b.id);
}

/** "Layout 2 Stage"; just "Layout 2" while the name is the default one. */
export const layoutTitle = (l: Layout) => (l.name && l.name !== `Layout ${l.id}` ? `Layout ${l.id} ${l.name}` : `Layout ${l.id}`);

export const firstFreeLayout = (ls: Layout[]) => { let n = 1; while (ls.some((l) => l.id === n)) n++; return n; };

/** Plan area shown: the items' bounds with a margin, at least 8 × 5. */
export function bounds(items: LayoutItem[]): { x: number; y: number; w: number; h: number } {
  if (!items.length) return { x: 0, y: 0, w: 8, h: 5 };
  const xs = items.map((i) => i.x), ys = items.map((i) => i.y);
  const x0 = Math.min(0, Math.min(...xs) - 1), y0 = Math.min(0, Math.min(...ys) - 1);
  const x1 = Math.max(...xs) + 1, y1 = Math.max(...ys) + 1;
  return { x: x0, y: y0, w: Math.max(8, x1 - x0), h: Math.max(5, y1 - y0) };
}

export type Arrangement = 'row' | 'grid' | 'circle';

/** Places fixtures (in the order given) starting at (x, y). */
export function arrange(kind: Arrangement, ids: FixtureId[], x = 1, y = 1): LayoutItem[] {
  const n = ids.length;
  if (kind === 'row') return ids.map((fixture, i) => ({ fixture, x: x + i * 1.5, y }));
  if (kind === 'grid') {
    const cols = Math.max(1, Math.ceil(Math.sqrt(n)));
    return ids.map((fixture, i) => ({ fixture, x: x + (i % cols) * 1.5, y: y + Math.floor(i / cols) * 1.5 }));
  }
  // Circle: clockwise from the top, radius so neighbours are ~1.5 apart.
  const r = Math.max(1.5, (n * 1.5) / (2 * Math.PI));
  return ids.map((fixture, i) => {
    const a = (i / Math.max(1, n)) * 2 * Math.PI - Math.PI / 2;
    // Not snapped to the 0.5 grid: that made the circle lumpy.
    const r2 = (v: number) => Math.round(v * 100) / 100;
    return { fixture, x: r2(x + r + r * Math.cos(a)), y: r2(y + r + r * Math.sin(a)) };
  });
}

/** Puts `placed` into the layout, replacing those fixtures' old spots. */
export function place(l: Layout, placed: LayoutItem[]): Layout {
  const ids = new Set(placed.map((p) => p.fixture));
  return { ...l, items: [...l.items.filter((i) => !ids.has(i.fixture)), ...placed] };
}

/** Where new fixtures go: one row below everything already placed. */
export function freeRow(l: Layout): { x: number; y: number } {
  return { x: 1, y: l.items.length ? Math.max(...l.items.map((i) => i.y)) + 2 : 1 };
}

/**
 * Line index of each value: values closer than `tol` plan units share a line,
 * so slightly uneven hand placement still gives clean rows and columns.
 */
export function lineOf(vals: number[], tol = 0.75): Map<number, number> {
  const sorted = [...new Set(vals)].sort((a, b) => a - b);
  const line = new Map<number, number>();
  let n = -1, prev = -Infinity;
  for (const v of sorted) { if (v - prev > tol) n++; line.set(v, n); prev = v; }
  return line;
}

export interface LassoCell { fixture: FixtureId; x: number; y: number }

/**
 * Fixtures inside a lasso from (x0, y0) to (x1, y1), in selection order,
 * with the selection-grid cell each one gets (MA3 Selection Mode "2D Grid":
 * the lasso keeps the layout's rows and columns).
 *
 * Order reads like text in the drag direction: a mostly sideways drag takes
 * row after row (top row first when dragged downwards), each row along the
 * drag; a mostly vertical drag takes column after column. Fixtures within
 * 0.75 units of a row (column) count as on it. Cells are mirrored with the
 * drag, so the first fixture picked is always column 0 / row 0.
 */
export function lassoCells(items: LayoutItem[], x0: number, y0: number, x1: number, y1: number): LassoCell[] {
  const [lx, hx] = [Math.min(x0, x1), Math.max(x0, x1)], [ly, hy] = [Math.min(y0, y1), Math.max(y0, y1)];
  const dx = x1 - x0, dy = y1 - y0;
  const horiz = Math.abs(dx) >= Math.abs(dy);
  const sx = dx < 0 ? -1 : 1, sy = dy < 0 ? -1 : 1;
  const inside = items.filter((i) => i.x >= lx && i.x <= hx && i.y >= ly && i.y <= hy);
  const cx = lineOf(inside.map((i) => i.x)), cy = lineOf(inside.map((i) => i.y));
  const nx = Math.max(-1, ...cx.values()), ny = Math.max(-1, ...cy.values());
  const cells = inside.map((i) => {
    const gx = cx.get(i.x)!, gy = cy.get(i.y)!;
    return { fixture: i.fixture, x: sx < 0 ? nx - gx : gx, y: sy < 0 ? ny - gy : gy, px: i.x * sx, py: i.y * sy };
  });
  cells.sort((a, b) => horiz ? a.y - b.y || a.px - b.px : a.x - b.x || a.py - b.py);
  return cells.map(({ fixture, x, y }) => ({ fixture, x, y }));
}

/** Fixtures inside a lasso, in selection order (see lassoCells). */
export const lasso = (items: LayoutItem[], x0: number, y0: number, x1: number, y1: number): FixtureId[] =>
  lassoCells(items, x0, y0, x1, y1).map((c) => c.fixture);

/**
 * Selection-grid cells after a 2D lasso adds `added` to a selection whose
 * cells are `old` (selection order): the lasso's block goes below the rows
 * already there. Null when the result is the plain one-row grid, so the
 * engine's grid stays empty (phasers then keep their own Blocks / Wings).
 */
export function gridAfterLasso(old: [FixtureId, number, number][], added: LassoCell[]): [FixtureId, number, number][] | null {
  const had = new Set(old.map(([f]) => String(f)));
  const fresh = added.filter((c) => !had.has(String(c.fixture)));
  const top = old.length ? Math.max(...old.map(([, , y]) => y)) + 1 : 0;
  const cells: [FixtureId, number, number][] = [...old, ...fresh.map((c): [FixtureId, number, number] => [c.fixture, c.x, c.y + (old.length ? top : 0)])];
  const plain = cells.every(([, x, y], k) => x === k && y === 0);
  return plain ? null : cells;
}

/** Colour and level a fixture outputs, for the plan: CSS rgb and 0..1. */
export function look(v: Record<string, number> | undefined, hasDimmer: boolean): { rgb: string; level: number } {
  if (!v) return { rgb: 'rgb(255,255,255)', level: 0 };
  let r = 1, g = 1, b = 1;
  if ('ColorR' in v || 'ColorG' in v || 'ColorB' in v) {
    r = v.ColorR ?? 0; g = v.ColorG ?? 0; b = v.ColorB ?? 0;
    const w = v.ColorW ?? 0;
    r = Math.min(1, r + w); g = Math.min(1, g + w); b = Math.min(1, b + w);
  } else if ('ColorSub_C' in v || 'ColorSub_M' in v || 'ColorSub_Y' in v) {
    r = 1 - (v.ColorSub_C ?? 0); g = 1 - (v.ColorSub_M ?? 0); b = 1 - (v.ColorSub_Y ?? 0);
  }
  const level = hasDimmer ? (v.Dimmer ?? 0) : Math.max(r, g, b) > 0 ? 1 : 0;
  const c = (x: number) => Math.round(Math.max(0, Math.min(1, x)) * 255);
  return { rgb: `rgb(${c(r)},${c(g)},${c(b)})`, level };
}

/** Same layouts (ids, names, every fixture's spot), whatever the key order. */
export function sameLayouts(a: Layout[], b: Layout[]): boolean {
  const k = (ls: Layout[]) => JSON.stringify(ls.map((l) => [l.id, l.name, [...l.items].map((i) => [String(i.fixture), i.x, i.y]).sort()]).sort());
  return k(a) === k(b);
}

/** True when `b` lies inside `a` (plan boxes). */
export const containsBox = (a: { x: number; y: number; w: number; h: number }, b: { x: number; y: number; w: number; h: number }) =>
  b.x >= a.x && b.y >= a.y && b.x + b.w <= a.x + a.w && b.y + b.h <= a.y + a.h;
