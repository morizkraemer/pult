// Layout view data (board "9 Layout view"): fixtures placed on a stage plan.
// Layouts are kept in the show's ui map as `layouts` (set_ui), so they are
// saved with the show and shared by every screen. Pure functions, tested.

import type { FixtureId } from './types';
import type { GridRecipe } from './grids';

/** Pool objects a layout element can show (MA3: any pool object). Preset id "4.11". */
/** Cue id = "5.3" (Sequence 5 Cue 3, MA3 Sequence.Cue), split by cueRef. */
export type ElemObjKind = 'group' | 'preset' | 'sequence' | 'cue' | 'macro' | 'view' | 'matricks';
export const cueRef = (id: number | string) => { const [a, ...b] = String(id).split('.'); return { seq: Number(a), cue: Number(b.join('.')) }; };
/** What a tap on an element does (MA3 element Action). */
export type ElemAction = 'default' | 'select' | 'add' | 'go' | 'toggle' | 'flash' | 'off' | 'release' | 'none' | 'load'
  /** Copy into the pool object `into` of the same kind: a group toggles its fixtures in / out of it,
   * a preset replaces its values (name kept), a MAtricks merges what it sets. Lit while the target holds it. */
  | 'into'
  /** Sequence: a tap opens its cue list; a pick runs Goto (MA3 executor key Goto pop-up). */
  | 'goto';
/**
 * One layout element (MA3 layout element). A fixture element has `fixture`;
 * every other element has its own number `e` and maybe a pool object; one
 * with neither is a drawing (MA3 empty element: a box with colour and text).
 * x / y are the element's centre in plan units; a fixture is 1 x 1 by default.
 */
export interface LayoutItem {
  fixture?: FixtureId; e?: number;
  /** Pool object. A preset with `group` is a busking element: a tap runs
   * `Group g At Preset p` (MA3 layout busking grids do this with macros). */
  obj?: { kind: ElemObjKind; id: number | string; group?: number };
  x: number; y: number;
  /** Round element (MA3 appearance circle; busking elements are round) or square tile. Missing = rectangle. */
  shape?: 'round' | 'square';
  /** Tile size S / M / L (missing = M); an own width / height wins. */
  tile?: 's' | 'm' | 'l';
  /** MA3 element Appearance; missing = the pool object's own appearance. */
  appearance?: number;
  /** Pult addition: the appearance while the element is lit (selected, running, current cue, held). */
  litAppearance?: number;
  /** Release element (action 'release' on a group): which preset pool's
   * attributes go back to default, e.g. 'color' (✕ at a busking row's end). */
  release?: string;
  w?: number; h?: number; rot?: number;
  text?: string; textPos?: 'center' | 'above' | 'below' | 'left' | 'right'; textSize?: number;
  /** Text › Inside / Outside (Moriz 15 Dec): inside, Above / Below mean top / bottom of the element.
   * Missing = old rule (tiles: unset or Center inside, else outside; drawings: Above / Below outside). */
  textIn?: boolean;
  color?: string;
  /** Border colour and thickness in plan units (MA3 Border Color / Border Size); missing = thin grey. */
  border?: string; borderW?: number;
  /** MA3 Arrangement toggles (Name, ID, Value, Bar, Border); missing = element default. */
  show?: { name?: boolean; id?: boolean; value?: boolean; bar?: boolean; border?: boolean; edge?: boolean; action?: boolean };
  action?: ElemAction;
  /** Action 'into': the target ("20" group / MAtricks, "4.20" preset). */
  into?: string;
  /** Action 'into': Merge (missing) replaces only what the source sets, by
   * feature; Overwrite makes the target an exact copy (MA3 Copy /Overwrite). */
  intoMode?: 'overwrite';
  /** Menu element (Pult addition): every object of `obj.kind` it offers, `obj.id` first.
   * A tap opens the list; a pick runs the element's action on that object. The face shows the lit one. */
  menu?: (number | string)[];
  /** How a menu element's list opens (Goto lists too): rows (default) or tiles like a pool. */
  menuShow?: 'tiles';
  /** Order of the menu's list: as `menu` has it (missing) or sorted by category (Dimmer, Color, Fade ...). */
  menuSort?: 'category';
  /** A touch on the menu element: opens the list (missing) or runs the entry after the lit one
   * (two fingers or a right-click then open the list). */
  menuTouch?: 'next';
  /** Made by Grid of elements: grid number and row (Edit grid / Update grid find it by this). */
  grid?: { id: number; row: number };
}
export interface Layout { id: number; name: string; items: LayoutItem[];
  /** MA3 Appearance (pool number). */
  appearance?: number;
  /** MA3 DimensionW / H: the drawn stage area (Fit Type Canvas). */
  canvas?: { w: number; h: number };
  /** Grid of elements recipes (lib/grids). */
  grids?: GridRecipe[] }

/** Stable key of an element: "f3" for fixture 3, "e2" for element 2. */
export const itemKey = (i: LayoutItem) => (i.fixture !== undefined ? `f${i.fixture}` : `e${i.e}`);
export const isFixture = (i: LayoutItem): i is LayoutItem & { fixture: FixtureId } => i.fixture !== undefined;
export const nextElem = (l: Layout) => Math.max(0, ...l.items.map((i) => i.e ?? 0)) + 1;
/** Size in plan units (fixtures default 1 x 1, pool objects 2 x 1, drawings 3 x 1). */
export function sizeOf(i: LayoutItem): { w: number; h: number } {
  const k = TILE_SCALE[i.tile ?? 'm'];
  if (i.shape === 'round') return { w: i.w ?? k, h: i.h ?? k };
  // A square keeps one side: its width.
  if (i.shape === 'square' && i.fixture === undefined) { const s = i.w ?? SQUARE[i.tile ?? 'm']; return { w: s, h: s }; }
  if (i.obj?.kind === 'cue') return { w: i.w ?? 2 * k, h: i.h ?? 1.25 * k };
  const d = i.fixture !== undefined ? 1 : i.obj ? (i.obj.kind === 'sequence' ? 3 : 2) : 3;
  return { w: i.w ?? d * k, h: i.h ?? (i.fixture !== undefined ? 1 : i.obj?.kind === 'sequence' ? 1.5 : 1) * k };
}

/** Tile sizes S / M / L as a factor of the element's default size. */
export const TILE_SCALE = { s: 0.75, m: 1, l: 1.5 } as const;

/** Sides of S / M / L squares: whole half-units, so both edges sit on the default snap grid. */
const SQUARE = { s: 1, m: 1.5, l: 2 } as const;

/** Snap step in plan units (one fixture is about one unit wide). */
export const SNAP = 0.5;
export const snap = (v: number) => Math.round(v / SNAP) * SNAP;

export function readLayouts(ui: Record<string, unknown> | undefined): Layout[] {
  const raw = ui?.layouts;
  if (!Array.isArray(raw)) return [];
  return raw.flatMap((l): Layout[] => {
    if (!l || typeof l !== 'object' || typeof (l as Layout).id !== 'number') return [];
    const items = Array.isArray((l as Layout).items) ? (l as Layout).items.filter((i) => i && (typeof i.fixture === 'number' || typeof i.fixture === 'string' || typeof i.e === 'number') && Number.isFinite(i.x) && Number.isFinite(i.y)) : [];
    // One spot per fixture (the last one wins).
    const seen = new Map(items.map((i) => [itemKey(i), i]));
    const c = (l as Layout).canvas;
    return [{ id: (l as Layout).id, name: String((l as Layout).name ?? ''), items: [...seen.values()], ...(c && c.w > 0 && c.h > 0 ? { canvas: { w: c.w, h: c.h } } : {}), ...(typeof (l as Layout).appearance === 'number' ? { appearance: (l as Layout).appearance } : {}), ...(Array.isArray((l as Layout).grids) && (l as Layout).grids!.length ? { grids: (l as Layout).grids } : {}) }];
  }).sort((a, b) => a.id - b.id);
}

/** "Layout 2 Stage"; just "Layout 2" while the name is the default one. */
export const layoutTitle = (l: Layout) => (l.name && l.name !== `Layout ${l.id}` ? `Layout ${l.id} ${l.name}` : `Layout ${l.id}`);

export const firstFreeLayout = (ls: Layout[]) => { let n = 1; while (ls.some((l) => l.id === n)) n++; return n; };

/** Plan area shown: the items' bounds with a margin, at least 8 × 5. */
export function bounds(items: LayoutItem[]): { x: number; y: number; w: number; h: number } {
  if (!items.length) return { x: 0, y: 0, w: 8, h: 5 };
  const xs = items.map((i) => i.x), ys = items.map((i) => i.y);
  const hw = items.map((i) => Math.max(1, sizeOf(i).w / 2 + 0.5)), hh = items.map((i) => Math.max(1, sizeOf(i).h / 2 + 0.5));
  const x0 = Math.min(0, Math.min(...xs.map((x, k) => x - hw[k]))), y0 = Math.min(0, Math.min(...ys.map((y, k) => y - hh[k])));
  const x1 = Math.max(...xs.map((x, k) => x + hw[k])), y1 = Math.max(...ys.map((y, k) => y + hh[k]));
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

/** Moves elements (in the order given) into a row, grid or circle from (x, y). */
export function arrangeItems(kind: Arrangement, items: LayoutItem[], x = 1, y = 1, grid = SNAP): LayoutItem[] {
  if (kind === 'circle') { const spots = arrange(kind, items.map((_, k) => k), x, y); return items.map((i, k) => ({ ...i, x: spots[k].x, y: spots[k].y })); }
  // Rows and grids: spaced by the widest / tallest element plus a gap, rounded
  // up to the snap grid, first element's corner on the grid (Moriz 13 Dec).
  const up = (v: number) => (grid > 0 ? Math.ceil(v / grid - 1e-6) * grid : v);
  const near = (v: number) => (grid > 0 ? Math.round(v / grid) * grid : v);
  const w = Math.max(...items.map((i) => sizeOf(i).w)), h = Math.max(...items.map((i) => sizeOf(i).h));
  const px = up(Math.max(1.5, w + 0.5)), py = up(Math.max(1.5, h + 0.5));
  const cols = kind === 'row' ? items.length : Math.max(1, Math.ceil(Math.sqrt(items.length)));
  const l0 = near(x - w / 2), t0 = near(y - h / 2);
  return items.map((i, k) => {
    const s = sizeOf(i);
    return { ...i, x: l0 + (k % cols) * px + s.w / 2, y: t0 + Math.floor(k / cols) * py + s.h / 2 };
  });
}

/** The element with its left and top edge on the nearest grid point. */
export function onGrid(i: LayoutItem, step = SNAP): LayoutItem {
  const { w, h } = sizeOf(i), at = (v: number, d: number) => Math.round((Math.round((v - d / 2) / step + 1e-6) * step + d / 2) * 10000) / 10000;
  return { ...i, x: at(i.x, w), y: at(i.y, h) };
}

/** Fixtures as they hang in the 3D window, seen from above (upstage on top), around the middle of where they are now.
 * Scaled so neighbours don't cover each other. Fixtures without a position stay out. */
export function fromStage(items: LayoutItem[], at: (fixture: NonNullable<LayoutItem['fixture']>) => [number, number, number] | undefined): LayoutItem[] {
  const on = items.flatMap((i) => { const p = isFixture(i) ? at(i.fixture) : undefined; return p ? [{ i, x: p[0], y: -p[1] }] : []; });
  if (!on.length) return [];
  let gap = Infinity;
  for (const a of on) for (const b of on) { const d = Math.max(Math.abs(a.x - b.x), Math.abs(a.y - b.y)); if (d > 0.05) gap = Math.min(gap, d); }
  const k = gap < Infinity ? Math.min(6, Math.max(1, 1.5 / gap)) : 1;
  const mid = (v: number[]) => (Math.min(...v) + Math.max(...v)) / 2;
  const cx = mid(on.map((o) => o.i.x)), cy = mid(on.map((o) => o.i.y)), sx = mid(on.map((o) => o.x)), sy = mid(on.map((o) => o.y));
  return on.map((o) => ({ ...o.i, x: Math.round((cx + (o.x - sx) * k) * 100) / 100, y: Math.round((cy + (o.y - sy) * k) * 100) / 100 }));
}

/** Pool words for an element's object: "Group 3", "Preset 4.11". */
export const objWords = (o: { kind: ElemObjKind; id: number | string; group?: number }): string =>
  o.kind === 'matricks' ? `MAtricks ${o.id}` : o.kind === 'cue' ? `Sequence ${cueRef(o.id).seq} Cue ${cueRef(o.id).cue}` : `${o.group !== undefined ? `Group ${o.group} At ` : ''}${o.kind[0].toUpperCase()}${o.kind.slice(1)} ${o.id}`;

/**
 * Copies of elements (not fixtures: a fixture has one spot per layout), new
 * numbers, placed as a block just right of the originals. Copies leave the
 * grid they came from (Edit / Update grid would not know them).
 */
export function duplicate(l: Layout, its: LayoutItem[]): LayoutItem[] {
  const src = its.filter((i) => !isFixture(i));
  if (!src.length) return [];
  const b = (i: LayoutItem) => i.x + sizeOf(i).w / 2, a = (i: LayoutItem) => i.x - sizeOf(i).w / 2;
  const dx = snap(Math.max(...src.map(b)) - Math.min(...src.map(a)) + 0.5);
  let e = nextElem(l);
  return src.map(({ grid: _g, ...i }) => ({ ...i, e: e++, x: i.x + dx }));
}

/**
 * Copy (or move) elements into another layout (`Copy Layout 1.3 Thru 1.8 At
 * Layout 2`). Pool-object and drawing elements get new numbers after the
 * target's last one and keep everything else (action, look, Copy-into
 * target), except their place in a generated grid. A fixture already in the
 * target stays where it is (one spot per fixture). The copies keep their
 * spots; if any would cover an element already there, the whole block goes
 * below everything, in the same arrangement. Returns the new target and the
 * keys of the copies.
 */
export function copyElements(to: Layout, its: LayoutItem[]): { layout: Layout; keys: string[] } {
  const have = new Set(to.items.filter(isFixture).map((i) => i.fixture));
  const src = its.filter((i) => !isFixture(i) || !have.has(i.fixture));
  if (!src.length) return { layout: to, keys: [] };
  let e = nextElem(to);
  let made: LayoutItem[] = src.map(({ grid: _g, ...i }) => (isFixture(i) ? { ...i } : { ...i, e: e++ }));
  const box = (i: LayoutItem) => { const s = sizeOf(i); return { x0: i.x - s.w / 2, x1: i.x + s.w / 2, y0: i.y - s.h / 2, y1: i.y + s.h / 2 }; };
  const hit = (a: LayoutItem, b: LayoutItem) => { const p = box(a), q = box(b); return p.x0 < q.x1 && q.x0 < p.x1 && p.y0 < q.y1 && q.y0 < p.y1; };
  if (made.some((m) => to.items.some((o) => hit(m, o)))) {
    const top = Math.min(...made.map((m) => box(m).y0));
    const bottom = Math.max(...to.items.map((o) => box(o).y1));
    const dy = snap(bottom + 1 - top);
    made = made.map((m) => ({ ...m, y: m.y + dy }));
  }
  return { layout: { ...to, items: [...to.items, ...made] }, keys: made.map(itemKey) };
}

/** Puts `placed` into the layout, replacing those fixtures' old spots. */
export function place(l: Layout, placed: LayoutItem[]): Layout {
  const ids = new Set(placed.map(itemKey));
  return { ...l, items: [...l.items.filter((i) => !ids.has(itemKey(i))), ...placed] };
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
export function lassoCells(all: LayoutItem[], x0: number, y0: number, x1: number, y1: number): LassoCell[] {
  const items = all.filter(isFixture);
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
  const k = (ls: Layout[]) => JSON.stringify(ls.map((l) => [l.id, l.name, l.canvas ?? null, [...l.items].map((i) => JSON.stringify(Object.entries(i).sort())).sort()]).sort());
  return k(a) === k(b);
}

/** True when `b` lies inside `a` (plan boxes). */
export const containsBox = (a: { x: number; y: number; w: number; h: number }, b: { x: number; y: number; w: number; h: number }) =>
  b.x >= a.x && b.y >= a.y && b.x + b.w <= a.x + a.w && b.y + b.h <= a.y + a.h;

/**
 * A name on an element of width `w` at font `size` (plan units): one line if it
 * fits, else a slightly smaller font, else two lines (word wrap), else both
 * smaller still, and only then
 * cut with "…". Width estimate: 0.56 em per character.
 */
export function fitName(s: string, w: number, size: number): { lines: string[]; size: number } {
  const per = (sz: number) => Math.max(3, Math.floor(w / (sz * 0.56)));
  if (s.length <= per(size)) return { lines: [s], size };
  const small = size * 0.85;
  if (s.length <= per(small)) return { lines: [s], size: small };
  // Before a word is broken or cut, a font down to 0.65 may still fit it (small tiles).
  for (const k of [0.85, 0.75, 0.65]) {
    const m = per(size * k), at = s.trim().lastIndexOf(' ', m);
    if (s.length <= m) return { lines: [s], size: size * k };
    if (at > 0 && s.trim().length - at - 1 <= m) return { lines: [s.trim().slice(0, at).trim(), s.trim().slice(at + 1)], size: size * k };
  }
  const n = per(small), lines: string[] = [];
  let rest = s.trim();
  while (rest && lines.length < 2) {
    if (rest.length <= n) { lines.push(rest); rest = ''; break; }
    const cut = rest.lastIndexOf(' ', n);
    const at = cut > n / 3 ? cut : n;
    lines.push(rest.slice(0, at).trim());
    rest = rest.slice(at).trim();
  }
  if (rest) lines[1] = (lines[1] + ' ' + rest).slice(0, n - 1).trimEnd() + '…';
  return { lines, size: small };
}

/** A guide line drawn while dragging: x = vertical line at x, y = horizontal line at y, from a to b. */
export interface Guide { axis: 'x' | 'y'; at: number; a: number; b: number }

/** Edges and middle of elements' boxes on one axis. */
function spans(its: LayoutItem[], axis: 'x' | 'y'): [number, number] {
  const lo = Math.min(...its.map((i) => i[axis] - sizeOf(i)[axis === 'x' ? 'w' : 'h'] / 2));
  const hi = Math.max(...its.map((i) => i[axis] + sizeOf(i)[axis === 'x' ? 'w' : 'h'] / 2));
  return [lo, hi];
}

/**
 * Where a drag of `moving` (their spots at drag start) by (dx, dy) lands.
 * Per axis, the moved block's left or right edge (top, bottom) lines up with
 * another element's edge, or its centre with another centre, when one is within
 * `tol` plan units (a guide is drawn), else the nearest of the three lands on
 * the grid. So elements of different sizes can share an edge or a centre line,
 * which centre-only grid snapping never allowed. `step` 0 = no grid snap.
 */
export function snapMove(moving: LayoutItem[], others: LayoutItem[], dx: number, dy: number, step: number, tol: number): { dx: number; dy: number; guides: Guide[] } {
  const r = (v: number) => Math.round(v * 10000) / 10000;
  if (!moving.length) return { dx, dy, guides: [] };
  const out = { dx, dy };
  const hits: { axis: 'x' | 'y'; at: number }[] = [];
  for (const axis of ['x', 'y'] as const) {
    const d = axis === 'x' ? dx : dy;
    const [lo, hi] = spans(moving, axis);
    const mine = [lo + d, (lo + hi) / 2 + d, hi + d];
    // Another element's edges and centre.
    let best: { off: number; at: number } | null = null;
    for (const o of others) {
      const [olo, ohi] = spans([o], axis);
      // Edge to edge, centre to centre (an edge to a centre caught too often).
      const theirs = [olo, (olo + ohi) / 2, ohi];
      for (let a = 0; a < 3; a++) for (let b = 0; b < 3; b++) {
        if ((a === 1) !== (b === 1)) continue;
        const t = theirs[a], off = t - mine[b];
        if (Math.abs(off) <= tol && (!best || Math.abs(off) < Math.abs(best.off) - 1e-9)) best = { off, at: t };
      }
    }
    let nd = d;
    if (best) { nd = d + best.off; hits.push({ axis, at: r(best.at) }); }
    else if (step > 0) {
      let off = Infinity;
      for (const m of mine) { const g = Math.round(m / step) * step - m; if (Math.abs(g) < Math.abs(off) - 1e-9) off = g; }
      nd = d + off;
    }
    out[axis === 'x' ? 'dx' : 'dy'] = r(nd);
  }
  // Guides span the moved block and every element that touches the line.
  const moved = moving.map((i) => ({ ...i, x: i.x + out.dx, y: i.y + out.dy }));
  const guides = hits.map(({ axis, at }): Guide => {
    const cross = axis === 'x' ? 'y' : 'x';
    const on = [...moved, ...others.filter((o) => { const [a, b] = spans([o], axis); return [a, (a + b) / 2, b].some((v) => Math.abs(v - at) < 1e-6); })];
    const [a, b] = spans(on, cross);
    return { axis, at, a: a - 0.25, b: b + 0.25 };
  });
  return { ...out, guides };
}

/** Border thickness in plan units; `usual` = what the element has without its own. */
export const borderWidth = (i: LayoutItem, usual = 0.03) => i.borderW ?? usual;
/** An element without an object: box, frame or text. */
export const isDrawing = (i: LayoutItem) => !isFixture(i) && !i.obj;
/** See-through box (a frame): only its border can be pressed, what is inside stays free. */
export const hollow = (i: LayoutItem) => isDrawing(i) && !i.color && i.appearance === undefined && i.show?.border !== false;

/**
 * Drawing order: a drawing that has a whole other element on it goes behind
 * everything (the biggest first), so a box never covers what it holds. The
 * rest keeps its order: a small label on a tile stays in front.
 */
export function behindFirst(items: LayoutItem[]): LayoutItem[] {
  const holds = (b: LayoutItem) => {
    const { w, h } = sizeOf(b);
    return items.some((i) => { if (i === b) return false; const s = sizeOf(i); return s.w * s.h < w * h && Math.abs(i.x - b.x) <= (w - s.w) / 2 && Math.abs(i.y - b.y) <= (h - s.h) / 2; });
  };
  const back = items.filter((i) => isDrawing(i) && holds(i));
  if (!back.length) return items;
  const area = (i: LayoutItem) => { const s = sizeOf(i); return s.w * s.h; };
  const set = new Set(back);
  return [...back.sort((a, b) => area(b) - area(a)), ...items.filter((i) => !set.has(i))];
}

/** Turns (x, y) by `deg` degrees. */
const turn = (x: number, y: number, deg: number) => { const a = (deg * Math.PI) / 180, c = Math.cos(a), s = Math.sin(a); return { x: x * c - y * s, y: x * s + y * c }; };

/** Index of the element nearest to p within `reach` of its box (a see-through box: of its border), or -1. */
export function nearest(items: LayoutItem[], p: { x: number; y: number }, reach: number, noDrawings = false): number {
  let at = -1, best = Infinity;
  items.forEach((it, i) => {
    if (noDrawings && isDrawing(it)) return;
    const { w, h } = sizeOf(it), q = turn(p.x - it.x, p.y - it.y, -(it.rot ?? 0));
    const ox = Math.abs(q.x) - w / 2, oy = Math.abs(q.y) - h / 2;
    const d = ox < 0 && oy < 0 ? (hollow(it) ? Math.min(-ox, -oy) : 0) : Math.hypot(Math.max(0, ox), Math.max(0, oy));
    if (d <= reach && d < best) { best = d; at = i; }
  });
  return at;
}

/**
 * Resize by a handle: hx / hy say which side it moves (-1 left / top, 1 right
 * / bottom, 0 neither), dx / dy how far it was dragged on the plan. The
 * opposite side stays. The moved side lands on another element's edge within
 * `tol` (a guide is drawn), else on the grid; `step` 0 = free. A turned element
 * grows along its own axes, in whole steps. Square and round ones stay so.
 */
export function resize(it: LayoutItem, hx: number, hy: number, dx: number, dy: number, others: LayoutItem[], step: number, tol: number): { item: LayoutItem; guides: Guide[] } {
  const r = (v: number) => Math.round(v * 10000) / 10000;
  const { w, h } = sizeOf(it), rot = it.rot ?? 0, even = it.shape === 'round' || it.shape === 'square';
  const d = turn(dx, dy, -rot), MIN = 0.25;
  const guides: Guide[] = [];
  const side = (axis: 'x' | 'y', dir: number, size: number, by: number) => {
    if (!dir) return size;
    let out = size + dir * by;
    if (rot || even) { if (step > 0) out = Math.round(out / step) * step; }
    else {
      const edge = it[axis] + (dir * size) / 2 + by;
      let hit: number | null = null;
      for (const o of others) for (const e of spans([o], axis)) if (Math.abs(e - edge) <= tol && (hit === null || Math.abs(e - edge) < Math.abs(hit - edge))) hit = e;
      const to = hit ?? (step > 0 ? Math.round(edge / step) * step : edge);
      out = dir * (to - (it[axis] - (dir * size) / 2));
      if (hit !== null && out >= MIN) {
        const cross = axis === 'x' ? 'y' : 'x', at = hit;
        const [a, b] = spans([it, ...others.filter((o) => spans([o], axis).some((e) => Math.abs(e - at) < 1e-6))], cross);
        guides.push({ axis, at: r(at), a: a - 0.25, b: b + 0.25 });
      }
    }
    return Math.max(MIN, out);
  };
  let nw = side('x', hx, w, d.x), nh = side('y', hy, h, d.y);
  if (even) nw = nh = Math.abs(nw - w) > Math.abs(nh - h) ? nw : nh;
  const c = turn((hx * (nw - w)) / 2, (hy * (nh - h)) / 2, rot);
  return { item: { ...it, x: r(it.x + c.x), y: r(it.y + c.y), w: r(nw), h: r(nh) }, guides };
}
