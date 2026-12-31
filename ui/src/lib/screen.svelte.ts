// This browser window's screen: its number, its windows and view buttons,
// and the View pool. Everything is kept in the show (set_ui), so it is saved
// with the show and shared: two devices on the same screen number mirror.

import { withLook } from './appearance';
import { shiftMoves } from './commandline';
import { copyPairs, multiMoves, netMoves } from './pools';
import { engine } from './engine.svelte';
import { readSaved, savedKey, windowScope, type Saved } from './saved';
import {
  firstFreeView, fitScreen, placeResized, readScreen, readViews, screenFromQuery, screenKey, storeView, newWindowId, NEW_WINDOW_SETTINGS,
  type Area, type Bars, type ViewAction, type Rect, type ScreenState, type View, type WindowSettings, type WindowSpec, type WindowType,
} from './layout';

const STORAGE_KEY = 'pult.screen';

/** The screen number in the address (?screen=), so a reload, the Pult app
 *  and an iPad's "Add to Home Screen" keep it: a web app on the home screen
 *  starts from the address it was added from, with storage of its own. */
function showNumber(n: number) {
  if (typeof location === 'undefined' || screenFromQuery(location.search) === n) return;
  const u = new URL(location.href);
  u.searchParams.set('screen', String(n));
  history.replaceState(history.state, '', u);
}

function initialNumber(): number {
  const q = typeof location === 'undefined' ? null : screenFromQuery(location.search);
  if (q) return q;
  const s = typeof localStorage === 'undefined' ? null : parseInt(localStorage.getItem(STORAGE_KEY) ?? '');
  return s && s >= 1 && s <= 99 ? s : 1;
}

/** What the operator is doing on top of the grid. */
export type Popup =
  | { kind: 'add'; rect: Rect }
  | { kind: 'settings'; window: string }
  | { kind: 'store'; id: number; button?: number }
  | { kind: 'macro'; id: number }
  /** MA3 Appearance editor (Edit Appearance n). */
  | { kind: 'appearance'; id: number }
  /** Settings of the selected executor (ExecutorConfig). */
  | { kind: 'executor' }
  /** The phaser editor at large size (from a small editor window, board 19B). */
  | { kind: 'phaser' }
  /** MAtricks from the encoder bar (MA3 opens its MAtricks toolbar there). */
  | { kind: 'matricks' }
  /** MAtricks editor of a pool object (Edit MAtricks n). */
  | { kind: 'matricks-edit'; id: number }
  /** Group editor (Edit Group n). */
  | { kind: 'group'; id: number }
  /** The Pages pool as a pop-up (MA3: tap the middle of the page selector). */
  | { kind: 'pages' }
  /** The Color picker from the encoder bar Picker key (Color feature group). */
  | { kind: 'color' }
  /** Where the engine is and how fast it answers (the header's engine dot). */
  | { kind: 'engine' }
  /** The manual (MA3 Help pop-up: Help Please, Help Store). */
  | { kind: 'help' }
  /** Sequence settings (MA3: Settings in the Sequence sheet's title bar, or Edit Sequence n). */
  | { kind: 'sequence'; id: number; /** Open on its settings instead of the cues. */ settings?: boolean }
  /** A view's settings: name, Lock (Edit View n, Settings swipe on the Views pool). */
  | { kind: 'view'; id: number }
  | null;
/** A pop-up on its way to another screen, with what it needs from this one. */
export type Routed = {
  popup?: Popup;
  /** Executor settings: the executor picked here. */
  exec?: number | null;
  /** Phaser editor: the phaser picked here, and whether it edits the preset directly. */
  phaser?: { ref: unknown; edit: boolean } | null;
  /** Help: the search typed with it (Help Store). */
  help?: string;
  storeAsk?: unknown;
  copyAsk?: unknown;
  deleteAsk?: unknown;
  poolSettings?: PoolSettings;
};
/** A preset (by id) or shape whose own settings are open. */
export type PoolSettings = { pool: 'preset' | 'shape'; id: number };
export type Menu = 'backup' | 'psr' | 'patch' | 'output' | 'controllers' | 'shortcuts' | 'devices' | 'display' | 'help' | null;

/** A write sent to the engine but not yet seen back in the show. */
type Pending = { json: string; value: unknown; until: number };

class Screens {
  number = $state(initialNumber());
  constructor() { showNumber(this.number); }
  #popup = $state<Popup>(null);
  /** The pop-up on this screen. Setting one may send it to the screen this
   *  one's pop-ups go to (Configure display > Pop-ups, lib/popupRoute). */
  get popup(): Popup { return this.#popup; }
  set popup(p: Popup) { if (p && this.sendAway?.({ popup: p })) return; this.#popup = p; }
  /** Opens a pop-up here, whatever the Pop-ups setting says. */
  showHere(p: Popup) { this.#popup = p; }
  /** Set by lib/popupRoute: sends a pop-up to another screen; true when it went there. */
  sendAway: ((what: Routed) => boolean) | null = null;
  /** MA3 selected layout (Layouts pool tap, `Layout n`): Layout view windows set to "Selected" show it. Per station. */
  selLayout = $state<number | null>((() => { try { const n = parseInt(localStorage.getItem('pult.selLayout') ?? ''); return Number.isFinite(n) ? n : null; } catch { return null; } })());
  selectLayout(n: number) { this.selLayout = n; try { localStorage.setItem('pult.selLayout', String(n)); } catch { /* private mode */ } }
  menu = $state<Menu>(null);
  /** Auto panel: which bars show on this browser window (both = stacked, double height). */
  panel = $state<{ encoder: boolean; playback: boolean }>({ encoder: false, playback: true });
  /** Auto panel key: tap turns that bar on or off; at least one stays on. */
  togglePanel(k: 'encoder' | 'playback') {
    const p = { ...this.panel, [k]: !this.panel[k] };
    if (p.encoder || p.playback) this.panel = p;
  }
  private pending = $state<Record<string, Pending>>({});

  /** The show's ui map with our own unconfirmed writes on top. */
  private get uiMap(): Record<string, unknown> {
    const base = (engine.show?.ui ?? {}) as Record<string, unknown>;
    const now = Date.now();
    const out = { ...base };
    for (const [k, p] of Object.entries(this.pending)) {
      if (p.until > now && JSON.stringify(base[k] ?? null) !== p.json) out[k] = p.value;
    }
    return out;
  }

  readonly views: View[] = $derived(readViews(this.uiMap));
  /** Size of the window area in px (ScreenGrid measures it). */
  area = $state<Area | null>(null);
  /** Where the window grid is on the page (set by ScreenGrid), measured when asked. */
  areaBox: (() => DOMRect) | null = null;
  /** This screen as the show has it. Its windows are on the grid they were last placed on. */
  readonly stored: ScreenState = $derived(readScreen(this.uiMap, this.number, this.views));
  /** This screen as shown here: the same windows on this device's square cells.
   *  Only placing a window writes that grid back, so showing or hiding a bar changes nothing in the show. */
  readonly screen: ScreenState = $derived(fitScreen(this.stored, this.area));
  screenOf(n: number): ScreenState { return readScreen(this.uiMap, n, this.views); }
  get currentView(): View | undefined { const id = this.screen.view; return id == null ? undefined : this.views.find((v) => v.id === id); }

  setNumber(n: number) {
    this.number = Math.max(1, Math.min(99, Math.round(n)));
    try { localStorage.setItem(STORAGE_KEY, String(this.number)); } catch { /* private mode */ }
    showNumber(this.number);
    this.popup = null;
  }

  private write(key: string, value: unknown) {
    const json = JSON.stringify(value);
    this.pending = { ...this.pending, [key]: { json, value: JSON.parse(json), until: Date.now() + 3000 } };
    engine.send({ cmd: 'set_ui', key, value }).catch((e) => console.warn('set_ui', key, e.message));
    // Re-check once the pending entry expires, so a refused write does not stick.
    setTimeout(() => { const { [key]: _, ...rest } = this.pending; if (this.pending[key]?.json === json) this.pending = rest; }, 3100);
  }

  saveScreen(s: ScreenState, n = this.number) { this.write(screenKey(n), s); }
  private saveViews(v: View[]) { this.write('views', v); }

  /** `s` holds the windows on the shown grid when they are placed (layoutChange), else as stored. */
  private edit(f: (s: ScreenState) => Partial<ScreenState>, layoutChange = true) {
    const s = layoutChange ? this.screen : this.stored;
    this.saveScreen({ ...s, ...f(s), ...(layoutChange && s.view != null ? { changed: true } : {}) });
  }

  // ---------------------------------------------------------- windows ----

  addWindow(type: WindowType, rect: Rect, settings?: WindowSettings) {
    const st = settings ?? NEW_WINDOW_SETTINGS[type];
    this.edit((s) => ({ windows: [...s.windows, { id: newWindowId(s.windows), type, ...rect, ...(st ? { settings: { ...st } } : {}) }] }));
    this.popup = null;
  }
  moveWindow(id: string, rect: Rect) {
    this.edit((s) => ({ windows: s.windows.map((w) => (w.id === id ? { ...w, ...rect } : w)) }));
  }
  setWindowSettings(id: string, patch: WindowSettings) {
    this.edit((s) => ({ windows: s.windows.map((w) => (w.id === id ? { ...w, settings: { ...w.settings, ...patch } } : w)) }));
  }
  /** Loads saved settings (lib/saved): the window becomes exactly that, nothing of its old settings stays. */
  loadWindowSettings(id: string, settings: WindowSettings) {
    this.edit((s) => ({ windows: s.windows.map((w) => (w.id === id ? { ...w, settings: { ...settings } } : w)) }));
  }
  /** Grows a window that is smaller than its settings now need, where there is room. */
  growWindow(id: string, min: { w: number; h: number; cells?: number }) {
    const s = this.screen, win = this.window(id);
    if (!win || (win.w >= min.w && win.h >= min.h)) return;
    this.moveWindow(id, placeResized(win, Math.max(win.w, min.w), Math.max(win.h, min.h), s.grid, s.windows.filter((w) => w.id !== id), { w: win.w, h: win.h }));
  }
  /** Saved settings of one scope, and writing them back. */
  saved(scope: string): Saved[] { return readSaved(this.uiMap, scope); }
  setSaved(scope: string, list: Saved[]) { this.write(savedKey(scope), list.length ? list : null); }
  deleteWindow(id: string) {
    this.edit((s) => ({ windows: s.windows.filter((w) => w.id !== id) }));
    this.popup = null;
  }
  window(id: string): WindowSpec | undefined { return this.screen.windows.find((w) => w.id === id); }

  // ---------------------------------------------------------- display ----

  /** Square cells across the screen; the rows follow. Undefined = Auto. */
  setAcross(n?: number) { this.edit(() => ({ across: n }), false); }
  setBars(b: Partial<Bars>) { this.edit((s) => ({ bars: { ...s.bars, ...b } }), false); }
  setLocked(locked: boolean) { this.edit(() => ({ locked }), false); }

  clearScreen() {
    this.saveScreen({ ...this.stored, windows: [], view: null, changed: false });
    this.popup = null;
  }

  // ------------------------------------------------------------ views ----

  recall(id: number) {
    const v = this.views.find((x) => x.id === id);
    if (!v) throw new Error(`no view ${id}`);
    this.saveScreen({ ...this.stored, grid: v.grid, windows: v.windows, view: id, changed: false });
    this.popup = null;
    this.menu = null;
  }

  /** MA3 Lock: a locked view refuses Delete, Store over it and Move. */
  isLocked(id: number | null | undefined) { return id != null && this.views.some((v) => v.id === id && v.lock); }
  private refuseLocked(ids: number[], what: string) {
    const l = ids.filter((id) => this.isLocked(id));
    if (l.length) throw new Error(`View ${l.join(', ')} is locked: Unlock View ${l.join(' + ')} to ${what} it`);
  }

  lockViews(ids: number[], lock: boolean) {
    if (!ids.some((id) => this.views.some((v) => v.id === id))) throw new Error(`no view ${ids.join(', ')}`);
    this.saveViews(this.views.map((v) => (ids.includes(v.id) ? (lock ? { ...v, lock: true } : (({ lock: _, ...r }) => r)(v)) : v)));
  }

  /** Stores this screen as view `id`; puts it on a view button when given (0-based). */
  store(id: number, name?: string, button?: number) {
    this.refuseLocked([id], 'store over');
    this.saveViews(storeView(this.views, id, name?.trim() || undefined, this.stored));
    const s = this.stored;
    const buttons = [...s.buttons];
    if (button !== undefined) buttons[button] = id;
    this.saveScreen({ ...s, view: id, changed: false, buttons });
    this.popup = null;
  }

  firstFree() { return firstFreeView(this.views); }

  /** MA3 Assign Appearance n At View m; `gone`: deleted appearances come off. */
  setLooks(ids: number[], look: number | null, gone?: number[]) {
    const lost = gone?.length ? this.views.filter((v) => v.appearance != null && gone.includes(v.appearance)).map((v) => v.id) : [];
    if (!ids.length && !lost.length) return;
    this.saveViews(withLook(withLook(this.views, lost, null), ids, look));
  }

  deleteViews(ids: number[]) {
    const missing = ids.filter((id) => !this.views.some((v) => v.id === id));
    if (missing.length === ids.length) throw new Error(`no view ${missing.join(', ')}`);
    this.refuseLocked(ids, 'delete');
    this.saveViews(this.views.filter((v) => !ids.includes(v.id)));
    // Every screen's buttons, not just this one's: another screen's button
    // on a deleted view would show it and fail on tap.
    for (const n of this.screenNumbers()) {
      const s = this.screenOf(n);
      if (!s.buttons.some((b) => b != null && ids.includes(b)) && !(s.view != null && ids.includes(s.view))) continue;
      this.saveScreen({ ...s, buttons: s.buttons.map((b) => (b != null && ids.includes(b) ? null : b)), view: s.view != null && ids.includes(s.view) ? null : s.view }, n);
    }
  }

  label(id: number, name: string) {
    if (!this.views.some((v) => v.id === id)) throw new Error(`no view ${id}`);
    this.saveViews(this.views.map((v) => (v.id === id ? { ...v, name } : v)));
  }

  /** Copy View 2 At 5 / Move View 2 At 5. A move takes every screen's
   * view buttons with it; onto a taken slot it shifts the views there on
   * (MA3). Copy onto a taken slot needs `overwrite`. */
  copyView(id: number, to: number, moving: boolean, overwrite = false) {
    const v = this.views.find((x) => x.id === id);
    if (!v) throw new Error(`no view ${id}`);
    if (id === to) return;
    if (moving) this.refuseLocked([id], 'move');
    if (this.views.some((x) => x.id === to)) {
      if (moving) {
        const ids = this.views.map((x) => x.id);
        const moves = shiftMoves(ids, id, to, Math.max(...ids) + 1);
        this.refuseLocked(moves.map(([a]) => a), 'move'); // all or nothing
        for (const [a, b] of moves) this.copyView(a, b, true);
        return;
      }
      if (!overwrite) throw new Error(`view ${to} is not empty: Copy View ${id} At ${to} /Overwrite`);
      this.refuseLocked([to], 'overwrite');
      const { lock: _, ...copy } = v; // a copy starts unlocked
      this.saveViews(this.views.map((x) => (x.id === to ? { ...copy, id: to } : x)));
      return;
    }
    const rest = moving ? this.views.filter((x) => x.id !== id) : this.views;
    const { lock: _, ...copy } = v;
    this.saveViews([...rest, moving ? { ...v, id: to } : { ...copy, id: to }].sort((a, b) => a.id - b.id));
    if (!moving) return;
    for (const n of this.screenNumbers()) {
      const s = this.screenOf(n);
      if (!s.buttons.includes(id) && s.view !== id) continue;
      this.saveScreen({ ...s, buttons: s.buttons.map((b) => (b === id ? to : b)), view: s.view === id ? to : s.view }, n);
    }
  }

  /** Copy / Move several views (MA3 Thru, +): spaced from `to`; a Move
   * shifts what is in the way on. Returns the Move's renumbering. */
  copyViews(ids: number[], to: number, moving: boolean, overwrite = false): [number, number][] {
    for (const id of ids) if (!this.views.some((v) => v.id === id)) throw new Error(`no view ${id}`);
    if (moving) {
      const moves = multiMoves(this.views.map((v) => v.id), ids, to);
      this.refuseLocked(moves.map(([a]) => a).filter((a) => this.views.some((v) => v.id === a)), 'move'); // all or nothing
      for (const [a, b] of moves) this.copyView(a, b, true);
      return netMoves(moves);
    }
    const pairs = copyPairs(ids, to);
    const taken = pairs.filter(([, b]) => this.views.some((v) => v.id === b)).map(([, b]) => b);
    if (taken.length && !overwrite) throw new Error(`view ${taken.join(', ')} not empty: add /Overwrite`);
    this.refuseLocked(taken, 'overwrite');
    for (const [a, b] of pairs) this.copyView(a, b, false, true);
    return [];
  }

  /** A Move renumbered layouts: Layout windows set to one follow, in every view, on every screen and in saved settings. */
  followLayouts(m: Map<number, number>) {
    const fix = (ws: WindowSpec[]) => {
      let ch = false;
      const out = ws.map((w) => { const n = typeof w.settings?.layout === 'number' ? m.get(w.settings.layout) : undefined; if (n === undefined) return w; ch = true; return { ...w, settings: { ...w.settings, layout: n } }; });
      return ch ? out : null;
    };
    const views = this.views.map((v) => { const w = fix(v.windows); return w ? { ...v, windows: w } : v; });
    if (views.some((v, i) => v !== this.views[i])) this.saveViews(views);
    for (const n of this.screenNumbers()) { const s = this.screenOf(n); const w = fix(s.windows); if (w) this.saveScreen({ ...s, windows: w }, n); }
    const scope = windowScope('layout'), saved = this.saved(scope);
    const moved = saved.map((x) => { const n = typeof x.settings.layout === 'number' ? m.get(x.settings.layout) : undefined; return n === undefined ? x : { ...x, settings: { ...x.settings, layout: n } }; });
    if (moved.some((x, i) => x !== saved[i])) this.setSaved(scope, moved);
    const sel = this.selLayout != null ? m.get(this.selLayout) : undefined;
    if (sel !== undefined) this.selectLayout(sel);
  }

  /** A Move renumbered appearances: views wearing one keep it. */
  followLooks(m: Map<number, number>) {
    if (!this.views.some((v) => v.appearance != null && m.has(v.appearance))) return;
    this.saveViews(this.views.map((v) => (v.appearance != null && m.has(v.appearance) ? { ...v, appearance: m.get(v.appearance)! } : v)));
  }

  /** This screen and every screen the show has stored. */
  private screenNumbers() {
    return new Set([this.number, ...Object.keys(engine.show?.ui ?? {}).flatMap((k) => /^screen\.(\d+)$/.exec(k)?.[1] ?? []).map(Number)]);
  }

  assignButton(id: number | null, button: number, screen = this.number) {
    if (id != null && !this.views.some((v) => v.id === id)) throw new Error(`no view ${id}`);
    const s = this.screenOf(screen);
    if (button < 0 || button >= s.buttons.length) throw new Error(`no view button ${screen}.${button + 1}`);
    const buttons = [...s.buttons];
    buttons[button] = id;
    this.saveScreen({ ...s, buttons }, screen);
  }

  /** Move / Copy ViewButton: the view on one button goes to another (any
   * screen). Move onto a full button swaps the two; Copy puts the same view
   * there too (the view on it before stays in the Views pool). The views
   * themselves keep their numbers. Returns the echo. */
  moveButton(from: { screen?: number; button: number }, to: { screen?: number; button: number }, copy = false): string {
    const fs = from.screen ?? this.number, ts = to.screen ?? this.number;
    const a = this.screenOf(fs), name = (n: number, b: number) => `ViewButton ${n}.${b}`;
    if (from.button > a.buttons.length) throw new Error(`no view button ${fs}.${from.button}`);
    const id = a.buttons[from.button - 1];
    if (id == null) throw new Error(`${name(fs, from.button)} is empty: nothing to ${copy ? 'copy' : 'move'}`);
    if (fs === ts && from.button === to.button) throw new Error(`that is the same view button`);
    const b = fs === ts ? a : this.screenOf(ts);
    if (to.button > b.buttons.length) throw new Error(`no view button ${ts}.${to.button}`);
    const there = b.buttons[to.button - 1];
    if (fs === ts) {
      const buttons = [...a.buttons];
      buttons[to.button - 1] = id;
      if (!copy) buttons[from.button - 1] = there ?? null;
      this.saveScreen({ ...a, buttons }, fs);
    } else {
      const tb = [...b.buttons];
      tb[to.button - 1] = id;
      this.saveScreen({ ...b, buttons: tb }, ts);
      if (!copy) { const fb = [...a.buttons]; fb[from.button - 1] = there ?? null; this.saveScreen({ ...a, buttons: fb }, fs); }
    }
    const v = `View ${id}`;
    if (copy) return `${v} is on ${name(ts, to.button)} too`;
    return there != null && there !== id ? `${v} on ${name(ts, to.button)}, View ${there} on ${name(fs, from.button)} (swapped)` : `${v} moved to ${name(ts, to.button)}`;
  }

  /** Runs a view command from the command line. */
  act(a: ViewAction): string | void {
    switch (a.op) {
      case 'recall': return this.recall(a.id);
      case 'store': {
        const id = a.id ?? this.firstFree();
        if (a.name !== undefined) return this.store(id, a.name);
        this.popup = { kind: 'store', id };
        return;
      }
      case 'delete': return this.deleteViews(a.ids);
      case 'label': return this.label(a.id, a.name);
      case 'assign': return this.assignButton(a.id, a.button - 1, a.screen ?? this.number);
      case 'copy': case 'move': return this.copyView(a.id, a.to, a.op === 'move', a.overwrite);
      case 'lock': return this.lockViews(a.ids, a.lock);
      case 'moveButton': case 'copyButton': return this.moveButton(a.from, a.to, a.op === 'copyButton');
      case 'edit':
        // MA3: Edit on an empty slot makes the view, with no windows; the screen stays as it is.
        if (!this.views.some((v) => v.id === a.id)) this.saveViews(storeView(this.views, a.id, undefined, { ...this.stored, windows: [] }));
        this.popup = { kind: 'view', id: a.id };
        return;
    }
  }
}

export const screens = new Screens();
