// Screens, windows and views, MA3-style. Pure data and geometry, no Svelte,
// so it can be tested without a browser.
//
// A screen is one browser window with a number. It has a grid of near-square cells
// (a number of cells across; the rows follow from the height), the windows placed on it, its view buttons and its bars.
// A view is a stored copy of one screen's windows, kept in the View pool.
// Both live in the show's `ui` map through the engine's set_ui:
//   ui.views       -> View[]
//   ui["screen.N"] -> ScreenState

import type { PoolAction } from './poolAction';

export interface Rect { x: number; y: number; w: number; h: number }
export interface Grid { cols: number; rows: number }

export type WindowType =
  | 'fixture-sheet' | 'sequence-sheet' | 'groups' | 'presets' | 'phasers' | 'sequences' | 'views'
  | 'phaser-editor' | 'shapes' | 'shape-editor' | 'playbacks' | 'executor-config' | 'encoder-bar' | 'command-keys' | 'history' | 'clock' | 'masters' | 'decks'
  | 'layout' | 'layouts' | 'matricks' | 'matricks-pool' | 'macros' | 'selection-grid' | 'track-sheet' | 'pages' | 'running-playbacks' | 'color-picker' | 'button-executors' | 'help' | 'appearances' | 'stage-3d' | 'features' | 'align-bar';

export type WindowSettings = Record<string, string | number | boolean>;

/**
 * The Sequence sheet (MA3 name) replaced two windows on 13 Dec 2026: the
 * old Cue sheet (editing: cue list, lines, cue settings) and the old
 * playback-only Sequence sheet. Old views and screens still name both:
 * a 'cue-sheet' becomes a Sequence sheet with every panel, an old
 * 'sequence-sheet' (no `panels` setting yet) a cue list only where a tap on
 * the selected cue goes there.
 */
export function migrateWindow(w: WindowSpec): WindowSpec {
  if ((w.type as string) === 'cue-sheet') return { ...w, type: 'sequence-sheet', settings: { panels: 'all', ...w.settings } };
  // Forms moved into the Shapes pool (28 Dec 2026).
  if ((w.type as string) === 'phaser-forms') return { ...w, type: 'shapes' };
  if (w.type === 'sequence-sheet' && w.settings?.panels === undefined) return { ...w, settings: { ...w.settings, panels: 'list', tap: 'goto' } };
  return w;
}
/** Settings a newly added window starts with. */
export const NEW_WINDOW_SETTINGS: Partial<Record<WindowType, WindowSettings>> = { 'sequence-sheet': { panels: 'all' }, playbacks: { surface: '' } };

export interface WindowSpec extends Rect {
  id: string;
  type: WindowType;
  settings?: WindowSettings;
}

/** What a pool needs to draw its title tile: the window's size in cells and its move / settings handler. */
export interface PoolHead { title: string; mark?: string; w: number; h: number; move: (e: PointerEvent) => void; /** Window setting Display = List: one object per row (Pult addition, MA3 pools are tiles only). */ list?: boolean;
  /** MA3 pool setting First Index: the window starts at this object number (default 1). */
  first?: number;
  /** MA3 Pool Action: what a tap does here, when it isn't the pool's default (lib/poolAction.ts). */
  action?: PoolAction }

export interface View {
  id: number;
  name: string;
  grid: Grid;
  windows: WindowSpec[];
  /** MA3 Appearance (pool number). */
  appearance?: number;
  /** MA3 Lock: a locked view can't be deleted, overwritten or moved
   * (Lock View n / Unlock View n, or the view's settings). */
  lock?: boolean;
}

export interface Bars {
  viewBar: boolean; commandLine: boolean; encoderBar: boolean; playbackBar: boolean;
  /** The status header along the top (MA3 Show Control Bar). Off: the view bar, or a small corner key, opens the Menu. */
  header?: boolean;
  /** The window area. Off: the playback bar (else the encoder bar) takes the free height, e.g. an encoder-only screen. */
  windows?: boolean;
  /** Grand master section (encoder bar Grand Master fader, playback bar B.O.). Off: hidden, so B.O. can't be hit by accident. */
  grandMaster?: boolean;
  /** Auto panel: encoder bar and playback bar share one slot; a command line key switches, a new selection shows the encoders. */
  autoPanel?: boolean;
  /** Auto panel height in rows of 64 px (3-5, default 3): the same for both bars, so switching never moves the windows. */
  panelRows?: number;
  /** The surface the playback bar shows (Menu > Surfaces id); unset = the first touch fader surface, else the first. */
  playbackSurface?: string;
  /** auto: controls when they fit, else labels. */
  playbackDisplay?: 'auto' | 'labels' | 'controls' | 'info';
  /** Height in rows of 64 px (1-4). */
  playbackRows?: number;
  /** Encoder bar height in rows of 64 px (3-8); unset = 200 px. Without windows: the divide, the playback bar takes the rest. */
  encoderRows?: number;
  /** Playback bar over the encoder bar (default: encoder bar on top). */
  playbackFirst?: boolean;
  /** Setup + page selector of the playback bar: unset = column at its left, top = strip over it,
   *  off = none (holding any executor turns on Setup mode). */
  pageKeys?: 'top' | 'off';
  /** Pop-ups this screen opens (dialogs, editors, Store/Copy/Delete questions) show on
   *  that screen instead; unset = here. Lists and the calculator stay by the tap. */
  popups?: number;
  /** Size of everything on this screen in percent (SCALES); unset = 100. */
  scale?: number;
}

/** Menu > Configure display > Scale: the steps on offer, in percent. */
export const SCALES = [50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150];

export interface ScreenState {
  /** The grid `windows` are stored on; fitScreen turns both into the grid this device shows. */
  grid: Grid;
  /** Square cells across the window area (Configure display > Grid); unset = Auto (autoAcross). */
  across?: number;
  windows: WindowSpec[];
  /** View last recalled or stored here; null after Clear screen. */
  view: number | null;
  /** True once the windows were changed since that view was recalled. */
  changed?: boolean;
  /** View id per view button (index 0 = button N.1). */
  buttons: (number | null)[];
  bars: Bars;
  locked: boolean;
}

/** A view command from the command line. */
export type ViewAction =
  | { op: 'recall'; id: number }
  | { op: 'store'; id?: number; name?: string }
  | { op: 'delete'; ids: number[] }
  | { op: 'label'; id: number; name: string }
  | { op: 'assign'; id: number; screen?: number; button: number }
  | { op: 'copy' | 'move'; id: number; to: number; overwrite?: boolean }
  | { op: 'lock'; ids: number[]; lock: boolean }
  /** Move / Copy ViewButton 1.3 At 1.5: the view goes to another button (the view's number stays). */
  | { op: 'moveButton' | 'copyButton'; from: { screen?: number; button: number }; to: { screen?: number; button: number } }
  | { op: 'edit'; id: number };

export const DEFAULT_GRID: Grid = { cols: 20, rows: 11 };
/** Auto grid: cells wide enough for a pool name, and at most this many across a big screen. */
export const AUTO_CELL_PX = 60;
export const AUTO_ACROSS = 27;
/** Cells never get narrower than this many px, so a finger can hit them. */
export const MIN_CELL_PX = 32;
export const VIEW_BUTTONS = 10;
export const MAX_GRID = 40;

// ------------------------------------------------------------- geometry ----

export const overlaps = (a: Rect, b: Rect) =>
  a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

export const inside = (r: Rect, g: Grid) => r.x >= 0 && r.y >= 0 && r.w >= 1 && r.h >= 1 && r.x + r.w <= g.cols && r.y + r.h <= g.rows;

export const fits = (r: Rect, g: Grid, others: Rect[]) => inside(r, g) && !others.some((o) => overlaps(r, o));

export const cellFree = (x: number, y: number, others: Rect[]) => !others.some((o) => overlaps({ x, y, w: 1, h: 1 }, o));

/** Clamps a rectangle into the grid (keeps at least one cell). */
export function clampRect(r: Rect, g: Grid): Rect {
  const w = Math.max(1, Math.min(r.w, g.cols));
  const h = Math.max(1, Math.min(r.h, g.rows));
  return { x: Math.max(0, Math.min(r.x, g.cols - w)), y: Math.max(0, Math.min(r.y, g.rows - h)), w, h };
}

/**
 * The largest free rectangle that has its top-left corner at (x, y), as MA3
 * does when a window is added from a tapped cell. Prefers area, then width.
 * Null when the cell is taken.
 */
export function growFrom(x: number, y: number, g: Grid, others: Rect[]): Rect | null {
  if (x < 0 || y < 0 || x >= g.cols || y >= g.rows || !cellFree(x, y, others)) return null;
  let best: Rect | null = null;
  let maxW = g.cols - x;
  for (let h = 1; y + h <= g.rows; h++) {
    // Widest free run in row y+h-1, limited by the rows above.
    let w = 0;
    while (w < maxW && cellFree(x + w, y + h - 1, others)) w++;
    if (w === 0) break;
    maxW = w;
    const r = { x, y, w, h };
    if (!best || w * h > best.w * best.h || (w * h === best.w * best.h && w > best.w)) best = r;
  }
  return best;
}

/** Grows a window as large as possible from where it is (double tap on the title). */
export function maximize(win: Rect, g: Grid, others: Rect[]): Rect {
  // Try the biggest free rectangle that still contains the window.
  let best: Rect = win;
  for (let x0 = 0; x0 <= win.x; x0++) {
    for (let y0 = 0; y0 <= win.y; y0++) {
      for (let x1 = win.x + win.w; x1 <= g.cols; x1++) {
        for (let y1 = win.y + win.h; y1 <= g.rows; y1++) {
          const r = { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
          if (r.w * r.h <= best.w * best.h) continue;
          if (fits(r, g, others)) best = r;
        }
      }
    }
  }
  return best;
}

/**
 * Where a moved window lands. It keeps its size if that fits; else it shrinks
 * to the free space at the drop point (MA3: a window pushed against another
 * resizes to fit). Null when there is no room at all.
 */
export function placeMoved(r: Rect, g: Grid, others: Rect[]): Rect | null {
  const c = clampRect(r, g);
  if (fits(c, g, others)) return c;
  const room = growFrom(c.x, c.y, g, others);
  if (!room) return null;
  return { x: c.x, y: c.y, w: Math.min(c.w, room.w), h: Math.min(c.h, room.h) };
}

/** A resize from the bottom-right corner, stopped by the grid and other windows. */
export function placeResized(win: Rect, w: number, h: number, g: Grid, others: Rect[], min: { w: number; h: number; cells?: number } = { w: 1, h: 1 }): Rect {
  const r = { x: win.x, y: win.y, w: Math.max(min.w, Math.min(w, g.cols - win.x)), h: Math.max(min.h, Math.min(h, g.rows - win.y)) };
  const cells = min.cells ?? 1;
  // Too small an area (a 1 x 1 pool is only its title): grow down, or right when the grid ends.
  if (r.w * r.h < cells) {
    if (r.y + Math.ceil(cells / r.w) <= g.rows) r.h = Math.ceil(cells / r.w);
    else r.w = Math.min(g.cols - r.x, Math.ceil(cells / r.h));
  }
  if (fits(r, g, others)) return r;
  // The fitting size closest to the one asked for; the old size if none.
  let best: Rect = { ...win }, cost = Infinity;
  for (let ww = Math.min(min.w, r.w); ww <= r.w; ww++) {
    for (let hh = Math.min(min.h, r.h); hh <= r.h; hh++) {
      const t = { ...r, w: ww, h: hh };
      if (ww * hh < cells) continue;
      const c = (r.w - ww) + (r.h - hh);
      if (c < cost && fits(t, g, others)) { best = t; cost = c; }
    }
  }
  return best;
}

/** The cell lines windows start or end on along one axis, with the grid's own two ends. */
const edgesOf = (ws: Rect[], axis: 'x' | 'y', len: number): number[] =>
  [...new Set([0, len, ...ws.flatMap((w) => (axis === 'x' ? [w.x, w.x + w.w] : [w.y, w.y + w.h]))])].sort((a, b) => a - b);

/** Moves the lines onto `to` cells, in order and at least one cell apart. Null when there are too few cells. */
function mapEdges(edges: number[], to: number): Map<number, number> | null {
  const n = edges.length - 1;
  if (n > to) return null;
  const len = edges[n];
  const out = edges.map((e) => Math.round((e * to) / len));
  for (let i = 1; i <= n; i++) out[i] = Math.max(out[i], out[i - 1] + 1);
  out[n] = to;
  for (let i = n - 1; i >= 0; i--) out[i] = Math.min(out[i], out[i + 1] - 1);
  return new Map(edges.map((e, i) => [e, out[i]]));
}

/**
 * Fits windows stored on one grid onto another: scales positions and sizes
 * and snaps to cells. Windows that touch still touch, and none is lost while
 * the new grid has a cell for every line they need (fitGrid sees to that).
 * On a smaller grid they shrink, and only a window with no room is dropped.
 */
export function scaleWindows(ws: WindowSpec[], from: Grid, to: Grid): WindowSpec[] {
  if (from.cols === to.cols && from.rows === to.rows) return ws.map((w) => ({ ...w }));
  const mx = mapEdges(edgesOf(ws, 'x', from.cols), to.cols), my = mapEdges(edgesOf(ws, 'y', from.rows), to.rows);
  const px = (v: number) => mx?.get(v) ?? Math.round((v * to.cols) / from.cols);
  const py = (v: number) => my?.get(v) ?? Math.round((v * to.rows) / from.rows);
  const out: WindowSpec[] = [];
  for (const w of ws) {
    const x = px(w.x), y = py(w.y);
    const r = placeMoved({ x, y, w: Math.max(1, px(w.x + w.w) - x), h: Math.max(1, py(w.y + w.h) - y) }, to, out);
    if (r) out.push({ ...w, ...r });
  }
  return out;
}

export interface Area { w: number; h: number }

/** The most cells across an area can have (MIN_CELL_PX). */
export const maxAcross = (area: Area) => Math.max(2, Math.min(MAX_GRID, Math.floor(area.w / MIN_CELL_PX)));

/** Cells across an area while the screen has no number of its own. */
export const autoAcross = (area: Area) => Math.max(2, Math.min(AUTO_ACROSS, Math.floor(area.w / AUTO_CELL_PX)));

/** How far the cells of a grid in an area are from square: 0 = square, 0.05 = one side about 5 % longer. */
export const offSquare = (g: Grid, area: Area) => Math.abs(Math.log((area.w / g.cols) / (area.h / g.rows)));

/**
 * The grid for an area: `across` columns and the rows that make its cells
 * the most square. The grid fills the area, so cells stay a few percent off
 * square (as in MA3) instead of leaving a black strip beside them. Auto may
 * take up to two columns fewer when that is closer to square. `need` = cells
 * the windows can't do without (then the cells get smaller instead).
 */
export function fitGrid(across: number | undefined, area: Area, need: Grid = { cols: 1, rows: 1 }): Grid {
  const most = Math.max(need.cols, Math.min(across ?? autoAcross(area), maxAcross(area)));
  const least = across === undefined ? Math.max(need.cols, 2, most - 2) : most;
  let best: Grid | null = null;
  for (let cols = most; cols >= least; cols--) {
    const exact = area.h / (area.w / cols);
    for (const rows of [Math.floor(exact), Math.ceil(exact)]) {
      if (rows < Math.max(1, need.rows)) continue;
      const g = { cols, rows };
      if (!best || offSquare(g, area) < offSquare(best, area)) best = g;
    }
  }
  return best ?? { cols: Math.max(most, Math.round(area.w / (area.h / need.rows))), rows: need.rows };
}

/** A stored screen as an area of this size shows it: square cells, the windows moved onto them. */
export function fitScreen(s: ScreenState, area: Area | null): ScreenState {
  if (!area || area.w < 1 || area.h < 1) return s;
  const need = { cols: edgesOf(s.windows, 'x', s.grid.cols).length - 1, rows: edgesOf(s.windows, 'y', s.grid.rows).length - 1 };
  const grid = fitGrid(s.across, area, need);
  return { ...s, grid, windows: scaleWindows(s.windows, s.grid, grid) };
}

/** Removes overlaps and out-of-grid windows, keeping the first one placed. */
export function sanitize(ws: WindowSpec[], g: Grid): WindowSpec[] {
  const out: WindowSpec[] = [];
  for (const w of ws) {
    const r = placeMoved(w, g, out);
    if (r) out.push({ ...w, ...r });
  }
  return out;
}

export function newWindowId(ws: { id: string }[]): string {
  let n = ws.length + 1;
  while (ws.some((w) => w.id === `w${n}`)) n++;
  return `w${n}`;
}

// ------------------------------------------------------------- defaults ----

/** Today's two fixed layouts, as the views a new show starts with. */
export const DEFAULT_VIEWS: View[] = [
  {
    id: 1, name: 'Program', grid: DEFAULT_GRID, windows: [
      { id: 'w1', type: 'fixture-sheet', x: 0, y: 0, w: 10, h: 6 },
      { id: 'w2', type: 'groups', x: 10, y: 0, w: 6, h: 6 },
      { id: 'w3', type: 'presets', x: 0, y: 6, w: 10, h: 5, settings: { pool: 'dynamic' } },
      { id: 'w4', type: 'sequences', x: 10, y: 6, w: 6, h: 5 },
      { id: 'w5', type: 'command-keys', x: 16, y: 0, w: 4, h: 11 },
    ],
  },
  {
    id: 2, name: 'Playback', grid: DEFAULT_GRID, windows: [
      // Board 13: running playbacks, sequence sheet (cue list only), pages pool, playbacks.
      { id: 'w1', type: 'running-playbacks', x: 0, y: 0, w: 7, h: 5 },
      { id: 'w2', type: 'sequence-sheet', x: 7, y: 0, w: 7, h: 5, settings: { panels: 'list', tap: 'goto' } },
      { id: 'w3', type: 'pages', x: 14, y: 0, w: 6, h: 5 },
      { id: 'w4', type: 'playbacks', x: 0, y: 5, w: 20, h: 6 },
    ],
  },
  {
    id: 3, name: 'Phaser', grid: DEFAULT_GRID, windows: [
      // Board 19A: fixture sheet, Shapes, 2D editor, groups, phaser presets.
      { id: 'w1', type: 'fixture-sheet', x: 0, y: 0, w: 8, h: 5 },
      { id: 'w2', type: 'shapes', x: 0, y: 5, w: 8, h: 3 },
      { id: 'w3', type: 'phaser-editor', x: 8, y: 0, w: 12, h: 8, settings: { pool: false } },
      { id: 'w5', type: 'groups', x: 0, y: 8, w: 8, h: 3 },
      { id: 'w4', type: 'presets', x: 8, y: 8, w: 12, h: 3, settings: { pool: 'all' } },
    ],
  },
  {
    // v4 "Cue sheet" board, now the Sequence sheet: cue list, lines, cue settings, edit in Blind.
    // Groups and Presets below (board 17A) give recipe lines their ingredients.
    id: 4, name: 'Cues', grid: DEFAULT_GRID, windows: [
      { id: 'w1', type: 'sequence-sheet', x: 0, y: 0, w: 16, h: 7, settings: { panels: 'all' } },
      { id: 'w2', type: 'command-keys', x: 16, y: 0, w: 4, h: 11 },
      { id: 'w3', type: 'groups', x: 0, y: 7, w: 6, h: 4 },
      { id: 'w4', type: 'presets', x: 6, y: 7, w: 10, h: 4, settings: { pool: 'dynamic' } },
    ],
  },
  {
    // MA3 Tracking sheet (no mockup board): where each cue's values come from.
    id: 5, name: 'Tracking', grid: DEFAULT_GRID, windows: [
      { id: 'w1', type: 'track-sheet', x: 0, y: 0, w: 12, h: 11, settings: { attributes: 'all' } },
      { id: 'w2', type: 'sequence-sheet', x: 12, y: 0, w: 4, h: 11, settings: { panels: 'list', tap: 'goto' } },
      { id: 'w3', type: 'command-keys', x: 16, y: 0, w: 4, h: 11 },
    ],
  },
  {
    // Board 20A: shapes (MA3 2.4) beside the phaser editor.
    id: 6, name: 'Shapes', grid: DEFAULT_GRID, windows: [
      { id: 'w1', type: 'fixture-sheet', x: 0, y: 0, w: 8, h: 5 },
      { id: 'w2', type: 'shapes', x: 0, y: 5, w: 8, h: 6 },
      { id: 'w3', type: 'phaser-editor', x: 8, y: 0, w: 12, h: 5, settings: { pool: false } },
      { id: 'w4', type: 'shape-editor', x: 8, y: 5, w: 12, h: 6 },
    ],
  },
];

export function defaultScreen(n: number, views: View[]): ScreenState {
  const first = views[0];
  const buttons: (number | null)[] = Array(VIEW_BUTTONS).fill(null);
  views.slice(0, VIEW_BUTTONS).forEach((v, i) => (buttons[i] = v.id));
  return {
    grid: { ...DEFAULT_GRID },
    windows: n === 1 && first ? scaleWindows(first.windows, first.grid, DEFAULT_GRID) : [],
    view: n === 1 && first ? first.id : null,
    buttons,
    bars: { viewBar: true, commandLine: true, encoderBar: n === 1, playbackBar: true },
    locked: false,
  };
}

// --------------------------------------------------------- show storage ----

const isObj = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);
const num = (v: unknown, d: number) => (typeof v === 'number' && Number.isFinite(v) ? v : d);

function readGrid(v: unknown): Grid {
  if (!isObj(v)) return { ...DEFAULT_GRID };
  const c = Math.round(num(v.cols, DEFAULT_GRID.cols)), r = Math.round(num(v.rows, DEFAULT_GRID.rows));
  return { cols: Math.max(1, Math.min(MAX_GRID, c)), rows: Math.max(1, Math.min(MAX_GRID, r)) };
}

function readWindows(v: unknown, g: Grid): WindowSpec[] {
  if (!Array.isArray(v)) return [];
  const ws = v.filter(isObj).map((w, i) => ({
    id: typeof w.id === 'string' ? w.id : `w${i + 1}`,
    type: String(w.type) as WindowType,
    x: Math.round(num(w.x, 0)), y: Math.round(num(w.y, 0)), w: Math.round(num(w.w, 1)), h: Math.round(num(w.h, 1)),
    ...(isObj(w.settings) ? { settings: w.settings as WindowSettings } : {}),
  })).map(migrateWindow);
  return sanitize(ws, g);
}

/** The View pool of a show; the defaults while the show has none. */
export function readViews(ui: Record<string, unknown> | undefined): View[] {
  const v = ui?.views;
  if (!Array.isArray(v)) return DEFAULT_VIEWS;
  return v.filter(isObj).map((x) => {
    const grid = readGrid(x.grid);
    return { id: Math.round(num(x.id, 0)), name: typeof x.name === 'string' ? x.name : '', grid, windows: readWindows(x.windows, grid), ...(typeof x.appearance === 'number' ? { appearance: x.appearance } : {}), ...(x.lock === true ? { lock: true } : {}) };
  }).filter((x) => x.id > 0).sort((a, b) => a.id - b.id);
}

export const ENCODER_ROWS = { min: 3, max: 8 };
export const clampEncoderRows = (n: number) => Math.max(ENCODER_ROWS.min, Math.min(ENCODER_ROWS.max, Math.round(n)));
/** Encoder bar height in px: rows of 64 px, unset = the old fixed 200 px. */
export const encoderBarPx = (b: Bars) => (b.encoderRows ? b.encoderRows * 64 : 200);

export const screenKey = (n: number) => `screen.${n}`;

export function readScreen(ui: Record<string, unknown> | undefined, n: number, views: View[]): ScreenState {
  const d = defaultScreen(n, views);
  const s = ui?.[screenKey(n)];
  if (!isObj(s)) return d;
  const grid = readGrid(s.grid);
  const bars = isObj(s.bars) ? s.bars : {};
  const buttons = Array.isArray(s.buttons) ? s.buttons.map((b) => (typeof b === 'number' ? b : null)) : d.buttons;
  while (buttons.length < VIEW_BUTTONS) buttons.push(null);
  return {
    grid,
    ...(typeof s.across === 'number' ? { across: Math.max(2, Math.min(MAX_GRID, Math.round(s.across))) } : {}),
    windows: readWindows(s.windows, grid),
    view: typeof s.view === 'number' ? s.view : null,
    changed: s.changed === true,
    buttons,
    bars: {
      viewBar: bars.viewBar !== false, commandLine: bars.commandLine !== false,
      encoderBar: typeof bars.encoderBar === 'boolean' ? bars.encoderBar : d.bars.encoderBar,
      playbackBar: bars.playbackBar !== false,
      ...(bars.header === false ? { header: false } : {}),
      ...(bars.windows === false ? { windows: false } : {}),
      ...(bars.grandMaster === false ? { grandMaster: false } : {}),
      ...(bars.autoPanel === true ? { autoPanel: true } : {}),
      ...(typeof bars.panelRows === 'number' ? { panelRows: Math.max(3, Math.min(5, Math.round(bars.panelRows))) } : {}),
      ...(typeof bars.playbackSurface === 'string' ? { playbackSurface: bars.playbackSurface } : {}),
      ...(bars.playbackDisplay === 'labels' || bars.playbackDisplay === 'controls' || bars.playbackDisplay === 'info' ? { playbackDisplay: bars.playbackDisplay } : {}),
      ...(typeof bars.playbackRows === 'number' ? { playbackRows: Math.max(1, Math.min(4, Math.round(bars.playbackRows))) } : {}),
      ...(typeof bars.encoderRows === 'number' ? { encoderRows: clampEncoderRows(bars.encoderRows) } : {}),
      ...(bars.playbackFirst === true ? { playbackFirst: true } : {}),
      ...(bars.pageKeys === 'top' || bars.pageKeys === 'off' ? { pageKeys: bars.pageKeys } : {}),
      ...(typeof bars.scale === 'number' && bars.scale !== 100 && SCALES.includes(bars.scale) ? { scale: bars.scale } : {}),
      ...(typeof bars.popups === 'number' && bars.popups !== n && bars.popups >= 1 && bars.popups <= 99 ? { popups: Math.round(bars.popups) } : {}),
    },
    locked: s.locked === true,
  };
}

/** Stores the screen's windows as a view (new or overwriting), keeping the pool sorted. */
export function storeView(views: View[], id: number, name: string | undefined, s: ScreenState): View[] {
  const old = views.find((v) => v.id === id);
  const v: View = { id, name: name ?? old?.name ?? `View ${id}`, grid: { ...s.grid }, windows: s.windows.map((w) => ({ ...w })), ...(old?.appearance != null ? { appearance: old.appearance } : {}), ...(old?.lock ? { lock: true } : {}) };
  return [...views.filter((x) => x.id !== id), v].sort((a, b) => a.id - b.id);
}

export const firstFreeView = (views: View[]) => {
  let n = 1;
  while (views.some((v) => v.id === n)) n++;
  return n;
};

/** Parses a screen number from `?screen=2`. */
export function screenFromQuery(search: string): number | null {
  const m = /[?&]screen=(\d+)/.exec(search);
  const n = m ? parseInt(m[1]) : NaN;
  return n >= 1 && n <= 99 ? n : null;
}
