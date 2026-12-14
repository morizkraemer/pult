// Grid of elements (Layout ▾ › Grid of elements…, board I): a grid is rows,
// each row = an optional label, a What (objects of one pool) and a Tap (the
// element action). Nothing is pre-built: a bump panel is just rows the user
// points at their own targets. The layout keeps the recipe so the grid can be
// edited (Edit grid) or refilled with objects stored since (Update grid).
// Pure functions, tested.

import { nextElem, sizeOf, type ElemAction, type ElemObjKind, type Layout, type LayoutItem } from './layouts';

/** A row's objects: one pool (presets: one preset pool, cues: one sequence).
 * `all` = every object of it, read again on Update grid; else `ids` in tick order. */
export interface GridWhat { kind: ElemObjKind; pool?: number; seq?: number; all?: boolean; ids: (number | string)[] }
export type GridShape = 'rect' | 'square' | 'round';
export interface GridRow {
  label?: string;
  what: GridWhat;
  /** Missing = Default. */
  action?: ElemAction;
  /** Action 'into': the target ("20", "21.20"). */
  into?: string;
  /** Action 'into': Overwrite instead of Merge. */
  intoMode?: 'overwrite';
  /** Presets with Default: call on this group (Group g At Preset p). */
  onGroup?: number;
  /** Look for this row (⋮); missing = the grid's. */
  shape?: GridShape; tile?: 's' | 'm' | 'l'; appearance?: number; litAppearance?: number;
}
export interface GridRecipe {
  id: number; rows: GridRow[];
  shape: GridShape; tile: 's' | 'm' | 'l';
  /** Show: row labels, the function label, the colour edge. */
  labels: boolean; action: boolean; edge: boolean;
  /** Top-left corner in plan units. */
  x: number; y: number;
}

export const emptyRecipe = (id: number, x = 0, y = 0): GridRecipe =>
  ({ id, rows: [], shape: 'square', tile: 'm', labels: true, action: false, edge: true, x, y });
export const nextGrid = (l: Layout) => Math.max(0, ...(l.grids ?? []).map((g) => g.id)) + 1;
/** The grid an element was made by. */
export const gridOf = (l: Layout, it: LayoutItem | undefined) => (it?.grid ? l.grids?.find((g) => g.id === it.grid!.id) : undefined);

/** The pool objects a row can be made of (what the What list offers). */
export type PoolLists = (w: Pick<GridWhat, 'kind' | 'pool' | 'seq'>) => { id: number | string; name: string }[];

/** The row's objects now: every one of the pool when `all`, else the ticked ones still stored. */
export function rowIds(w: GridWhat, lists: PoolLists): (number | string)[] {
  const have = lists(w).map((o) => o.id);
  if (w.all) return have;
  const s = new Set(have.map(String));
  return w.ids.filter((i) => s.has(String(i)));
}

/** "Colour presets · 4.1 – 4.8": what a What field shows. */
export function whatText(w: GridWhat, poolName: string, ids: (number | string)[]): string {
  if (w.all) return `${poolName} · all (${ids.length})`;
  if (!ids.length) return `${poolName} · none ticked`;
  const sh = ids.map(String);
  const nums = sh.map((s) => Number(s.split('.').pop()));
  const run = nums.every((n, i) => i === 0 || n === nums[i - 1] + 1) && sh.length > 2;
  return `${poolName} · ${run ? `${sh[0]} – ${sh[sh.length - 1]}` : sh.join(', ')}`;
}

/** "4.1 Thru 4.8" / "3 Thru 6" / "2 + 5": ids the typed filter ticks, from those offered (in their order). */
export function thruIds(text: string, offered: (number | string)[]): (number | string)[] | null {
  const parts = text.trim().split(/\s*\+\s*/);
  if (!parts[0]) return null;
  const out: (number | string)[] = [];
  for (const p of parts) {
    const m = /^(\d+(?:\.\d+)?)(?:\s+(?:thru|t)\s+(\d+(?:\.\d+)?))?$/i.exec(p);
    if (!m) return null;
    const key = (s: string) => s.split('.').map(Number);
    const [a, b] = [key(m[1]), key(m[2] ?? m[1])];
    const cmp = (x: number[], y: number[]) => (x[0] - y[0]) || ((x[1] ?? 0) - (y[1] ?? 0));
    for (const o of offered) {
      const k = key(String(o));
      // "3 Thru 6" against 4.3-style ids means numbers 3-6 inside the pool.
      const kk = a.length === 1 && k.length === 2 ? [k[1]] : k;
      if (cmp(kk, a) >= 0 && cmp(kk, b) <= 0 && !out.includes(o)) out.push(o);
    }
  }
  return out;
}

/** The pool object words a pool tile tap sends ("Preset 4.2"), as a row's object; null if it is not one. */
export function wordsObj(words: string): { kind: ElemObjKind; id: number | string; pool?: number; seq?: number } | null {
  let m = /^Sequence (\d+) Cue (\d+(?:\.\d+)?)$/.exec(words);
  if (m) return { kind: 'cue', id: `${m[1]}.${m[2]}`, seq: +m[1] };
  m = /^Preset (\d+)\.(\d+)$/.exec(words);
  if (m) return { kind: 'preset', id: `${m[1]}.${m[2]}`, pool: +m[1] };
  m = /^(Group|Sequence|Macro|View|MAtricks) (\d+)$/.exec(words);
  if (m) return { kind: (m[1] === 'MAtricks' ? 'matricks' : m[1].toLowerCase()) as ElemObjKind, id: +m[2] };
  return null;
}

const GAP = 0.25;

/**
 * The grid's elements. Rows go down from (r.x, r.y); a label (a text drawing)
 * starts each row when labels are on. `old` = the grid's elements so far:
 * the same object in the same row keeps its element number (macros address
 * Layout l.e) and, unless `restyle`, its own look; only its spot changes.
 */
export function buildGrid(l: Layout, r: GridRecipe, lists: PoolLists, old: LayoutItem[] = [], restyle = true, step = 0.5): LayoutItem[] {
  // Every element's left / top edge lands on the layout's snap grid (Moriz 13 Dec),
  // so a grid lines up with dragged elements; the gap rounds up to the next snap point.
  const up = (v: number) => (step > 0 ? Math.ceil(v / step - 1e-6) * step : v);
  const near = (v: number) => (step > 0 ? Math.round(v / step) * step : v);
  const others = { ...l, items: l.items.filter((i) => !old.includes(i)) };
  let e = Math.max(nextElem(others), nextElem({ ...l, items: old }));
  const used = new Set<number>();
  const take = (key: string) => {
    const it = old.find((i) => i.grid && `${i.grid.row}|${i.obj ? `${i.obj.kind}:${i.obj.id}` : 'label'}` === key && !used.has(i.e!));
    if (it) used.add(it.e!);
    return it;
  };
  const out: LayoutItem[] = [];
  const hasLabels = r.labels && r.rows.some((w) => w.label?.trim());
  let y = near(r.y);
  r.rows.forEach((row, ri) => {
    const shape = row.shape ?? r.shape, tile = row.tile ?? r.tile;
    const lb = hasLabels ? take(`${ri}|label`) : undefined;
    const lbE = hasLabels && row.label?.trim() ? lb?.e ?? e++ : 0;
    const els: LayoutItem[] = rowIds(row.what, lists).map((id) => {
      const obj: LayoutItem['obj'] = { kind: row.what.kind, id, ...(row.what.kind === 'preset' && row.onGroup !== undefined && (row.action ?? 'default') === 'default' ? { group: row.onGroup } : {}) };
      const fresh: LayoutItem = {
        e: 0, x: 0, y: 0, obj,
        ...(shape !== 'rect' ? { shape } : {}), ...(tile !== 'm' ? { tile } : {}),
        ...(row.action && row.action !== 'default' ? { action: row.action } : {}),
        ...(row.action === 'into' && row.into ? { into: row.into } : {}),
        ...(row.action === 'into' && row.intoMode ? { intoMode: row.intoMode } : {}),
        ...(row.appearance != null ? { appearance: row.appearance } : {}),
        ...(row.litAppearance != null ? { litAppearance: row.litAppearance } : {}),
        show: { action: r.action, edge: r.edge },
        grid: { id: r.id, row: ri },
      };
      const was = take(`${ri}|${row.what.kind}:${id}`);
      return was ? { ...(restyle ? fresh : { ...was, obj }), e: was.e, grid: { id: r.id, row: ri } } : { ...fresh, e: e++ };
    });
    const h = Math.max(1, ...els.map((i) => sizeOf(i).h));
    let x = near(r.x);
    if (hasLabels) {
      if (lbE) out.push({ ...(lb && !restyle ? lb : {}), e: lbE, text: row.label!.trim(), show: { border: false }, w: 2, h, x: x + 1, y: y + h / 2, grid: { id: r.id, row: ri } });
      x = up(x + 2 + GAP);
    }
    for (const it of els) {
      const s = sizeOf(it);
      out.push({ ...it, x: x + s.w / 2, y: y + h / 2 });
      x = up(x + s.w + GAP);
    }
    y = up(y + h + GAP);
  });
  return out;
}

/** The layout with grid `r` (re)made: its old elements out, the new ones and the recipe in. */
export function putGrid(l: Layout, r: GridRecipe, lists: PoolLists, restyle = true, step = 0.5): { layout: Layout; made: LayoutItem[] } {
  const old = l.items.filter((i) => i.grid?.id === r.id);
  const made = buildGrid(l, r, lists, old, restyle, step);
  return {
    layout: { ...l, items: [...l.items.filter((i) => i.grid?.id !== r.id), ...made], grids: [...(l.grids ?? []).filter((g) => g.id !== r.id), r].sort((a, b) => a.id - b.id) },
    made,
  };
}
