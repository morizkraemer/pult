// One selection behaviour for every list and sheet (MA3 style), so the
// Fixture sheet, Patch, Sequence sheet … all answer the same
// gestures:
//
//   tap                  select that row only (Fixture sheet: toggles it)
//   drag                 lasso: a box from where the drag began; the rows it
//                        touches are selected in drag order, rows it leaves
//                        again are not. May begin in the empty space beside
//                        or below the rows. (Lists whose rows move by
//                        dragging have no lasso: `dragEnd`.)
//   Ctrl/Cmd + click     add or remove one row
//   Shift + click        range from the last tapped row
//   tap a selected row   edit it (all selected rows when several are)
//   right-click          edit (MA3: right-click = Edit + tap)
//
// On touch one finger selects; two fingers scroll the list (MA3's 2-finger
// scroll), and the scrollbar rail still works. Rows carry `data-sel="key"`.
// Two fingers never land at the same instant: a finger's swipe selects only
// once HOLD ms have passed without a second finger. Either finger may be
// anywhere in the list's window (header, title bar, empty space, rail). A
// second finger that comes later still takes back what the first one selected,
// and a scroll goes on when the touchscreen loses a finger (see `fingers`).
//
// The pure functions are tested in listSelect.test.ts; the Svelte action
// below only turns pointer events into calls to them.

import { startDrag, TAP_SLOP, type Drag } from './drag';
import { listCursor } from './cursor.svelte';

export interface Sel { keys: string[]; anchor: string | null }
export interface Mods { toggle: boolean; range: boolean }
export const NO_MODS: Mods = { toggle: false, range: false };

/** Rows from a to b (both included), in the order the drag went: a first. */
export function rangeOf(order: readonly string[], a: string, b: string): string[] {
  const i = order.indexOf(a), j = order.indexOf(b);
  if (i < 0 || j < 0) return j >= 0 ? [b] : i >= 0 ? [a] : [];
  const out = order.slice(Math.min(i, j), Math.max(i, j) + 1);
  return i <= j ? out : out.reverse();
}

/** A tap (no drag). `edit` = the tap landed on a row that was already selected. */
export function tapSel(order: readonly string[], s: Sel, key: string, m: Mods): { sel: Sel; edit: boolean } {
  if (m.range && s.anchor !== null && order.includes(s.anchor)) return { sel: { keys: rangeOf(order, s.anchor, key), anchor: s.anchor }, edit: false };
  if (m.toggle) {
    const on = s.keys.includes(key);
    return { sel: { keys: on ? s.keys.filter((k) => k !== key) : [...s.keys, key], anchor: key }, edit: false };
  }
  if (s.keys.includes(key)) return { sel: s, edit: true };
  return { sel: { keys: [key], anchor: key }, edit: false };
}

/** What a lasso's new range adds to and takes out of the one before (drag order kept). */
export function rangeChange(was: readonly string[], now: readonly string[]): { added: string[]; removed: string[] } {
  return { added: now.filter((k) => !was.includes(k)), removed: was.filter((k) => !now.includes(k)) };
}

/** The rows a lasso from y0 to y touches: null while it touches none. `tops` =
 * the drawn rows top to bottom; a box beyond the first or last row ends there. */
export function lassoRows(tops: readonly { key: string; top: number; bottom: number }[], y0: number, y: number): { start: string; end: string } | null {
  if (!tops.length) return null;
  const first = tops[0], last = tops[tops.length - 1];
  if (Math.max(y0, y) < first.top || Math.min(y0, y) >= last.bottom) return null;
  const at = (v: number) => (tops.find((t) => v < t.bottom) ?? last).key;
  return { start: at(y0), end: at(y) };
}

/** Keeps only keys still in the list (rows deleted, renumbered …), in their selection order. */
export function prune(s: Sel, order: readonly string[]): Sel {
  const have = new Set(order);
  const keys = s.keys.filter((k) => have.has(k));
  return keys.length === s.keys.length && (s.anchor === null || have.has(s.anchor)) ? s : { keys, anchor: s.anchor !== null && have.has(s.anchor) ? s.anchor : null };
}

export interface ListSelectOptions {
  /** Rows the list cursor also visits that aren't selectable (Off cue, + Add cue); a press clicks them. Their key is data-cur. */
  cursorExtra?: string;
  /** Keys of the rows in display order. */
  order: () => string[];
  /** A tap without drag. `target` is the element hit (a cell), for column-aware edits. */
  tap: (key: string, m: Mods, target: Element, e: PointerEvent) => void;
  /** During a lasso: `range` = start..current in drag order, `added` / `removed` = what changed since the last call. */
  drag?: (range: string[], added: string[], start: string, removed: string[]) => void;
  /** A lasso was let go (not cancelled): the rows it holds. */
  done?: (range: string[]) => void;
  /** A drag ended (not cancelled): from the start row to the row it ended on. */
  dragEnd?: (start: string, last: string) => void;
  /** Called before a drag's first `drag`: returns how to take the drag back (a second
   * finger made it a scroll). `passed` = the rows it went over. */
  mark?: () => (passed: string[]) => void;
  /** Right-click on a row. */
  edit?: (key: string, target: Element, e: MouseEvent) => void;
  /** Off: the list ignores pointers (e.g. while a pop-up edits it). */
  disabled?: boolean;
}

const SKIP = 'input, button, select, textarea, a, [contenteditable]';

/** How long (ms) a touch swipe waits for a second finger before it selects. */
export const HOLD = 150;

function scroller(node: HTMLElement): HTMLElement | null {
  for (let p = node.parentElement; p; p = p.parentElement) {
    const o = getComputedStyle(p).overflowY;
    if ((o === 'auto' || o === 'scroll') && p.scrollHeight > p.clientHeight) return p;
  }
  return null;
}

/** A second finger this soon after a drag began takes the drag's selection back. */
export const LATE = 500;
/** A finger back this soon after a two-finger scroll (the touchscreen lost it) scrolls on instead of selecting. */
export const LOST = 250;

// ---- Fingers on lists: one record for all lists, so every finger counts
// once, whichever list or header it lands on.
interface List { node: HTMLElement; /** A scroll starts: drop the selection gesture. */ drop: () => void }
interface Finger { x: number; y: number; target: Element; list?: List }
const lists = new Set<List>();
const fingers = new Map<number, Finger>();
let pan: { list: List; el: HTMLElement | null; ids: Set<number>; x: number; y: number } | null = null;
/** The last scroll, and a finger that came back right after it. */
let lastPan: { list: List; at: number } | null = null;
let back: number | null = null;

const bodyOf = (l: List) => scroller(l.node) ?? l.node;
/** Where the other finger may be: the list's whole window. */
const areaOf = (l: List) => l.node.closest('.win') ?? bodyOf(l);

function recentre() {
  if (!pan) return;
  let x = 0, y = 0;
  for (const id of pan.ids) { const f = fingers.get(id)!; x += f.x; y += f.y; }
  pan.x = x / pan.ids.size; pan.y = y / pan.ids.size;
}
function startPan(list: List, ids: number[]) {
  list.drop();
  back = null;
  pan = { list, el: scroller(list.node), ids: new Set(ids), x: 0, y: 0 };
  recentre();
}
// Capture: before any list or control sees the finger.
function fingerDown(e: PointerEvent) {
  if (e.pointerType !== 'touch') return;
  if (e.isPrimary) { fingers.clear(); pan = null; back = null; } // the first finger on the glass: forget any missed release
  const target = e.target as Element;
  const f: Finger = { x: e.clientX, y: e.clientY, target, list: [...lists].find((l) => bodyOf(l).contains(target)) };
  fingers.set(e.pointerId, f);
  if (pan) {
    if (areaOf(pan.list).contains(target)) { pan.ids.add(e.pointerId); recentre(); }
    return;
  }
  for (const [id, o] of fingers) {
    if (id === e.pointerId) continue;
    const list = [o.list, f.list].find((l) => l && areaOf(l).contains(o.target) && areaOf(l).contains(target));
    if (list) { startPan(list, [id, e.pointerId]); return; }
  }
  if (f.list && lastPan?.list === f.list && performance.now() - lastPan.at < LOST) back = e.pointerId;
}
function fingerMove(e: PointerEvent) {
  const f = fingers.get(e.pointerId);
  if (!f) return;
  if (back === e.pointerId && f.list) {
    if (Math.hypot(e.clientX - f.x, e.clientY - f.y) <= 8) return; // maybe a tap
    startPan(f.list, [e.pointerId]);
  }
  f.x = e.clientX; f.y = e.clientY;
  if (!pan?.ids.has(e.pointerId)) return;
  const { x, y } = pan;
  recentre();
  if (pan.el) { pan.el.scrollTop -= pan.y - y; pan.el.scrollLeft -= pan.x - x; }
}
function fingerUp(e: PointerEvent) {
  if (!fingers.delete(e.pointerId)) return;
  if (back === e.pointerId) back = null;
  if (!pan?.ids.delete(e.pointerId)) return;
  if (pan.ids.size) { recentre(); return; } // the other finger scrolls on
  lastPan = { list: pan.list, at: performance.now() };
  pan = null;
}
const FINGER_EVENTS: [string, (e: PointerEvent) => void][] = [['pointerdown', fingerDown], ['pointermove', fingerMove], ['pointerup', fingerUp], ['pointercancel', fingerUp]];
function addList(l: List) {
  if (!lists.size) for (const [t, f] of FINGER_EVENTS) window.addEventListener(t, f as EventListener, true);
  lists.add(l);
}
function removeList(l: List) {
  lists.delete(l);
  if (pan?.list === l) pan = null;
  if (lastPan?.list === l) lastPan = null;
  if (!lists.size) { for (const [t, f] of FINGER_EVENTS) window.removeEventListener(t, f as EventListener, true); fingers.clear(); }
}

/** `use:listSelect={{ order, tap, drag, edit }}` on the tbody (or list container). */
export function listSelect(node: HTMLElement, opts: ListSelectOptions) {
  let o = opts;
  // One finger must not scroll the list: it selects. Two fingers scroll (below).
  // touch-action does nothing on tbody/tr, so app.css also sets it on the
  // cells of [data-sel] rows.
  node.style.touchAction = 'none';
  node.style.userSelect = 'none';
  /** The gesture: `start` is the pressed row (null = empty space), x0 / y0 where it began in the list's own scroll coordinates. */
  let cur: { drag: Drag; start: string | null; range: string[]; moved: boolean; target: Element; mods: Mods; wait?: ReturnType<typeof setTimeout>; at: number; undo?: (passed: string[]) => void; x0: number; y0: number; slop: number } | null = null;
  let timer: ReturnType<typeof setInterval> | undefined;
  let lastPt = { x: 0, y: 0 };
  let box: HTMLElement | null = null;

  const stopAuto = () => { if (timer) clearInterval(timer); timer = undefined; };
  /** Where rows are visible: the scrolling body without the table header. */
  const view = () => {
    const r = (scroller(node) ?? around ?? node).getBoundingClientRect();
    const head = node.closest('table')?.tHead?.getBoundingClientRect();
    return { left: r.left, right: r.right, top: Math.min(r.bottom, Math.max(r.top, head?.bottom ?? r.top)), bottom: r.bottom };
  };
  const origin = () => { const sc = bodyOf(list); return { x: cur!.x0 - sc.scrollLeft, y: cur!.y0 - sc.scrollTop }; };
  const hideBox = () => { box?.remove(); box = null; };
  function drawBox() {
    if (!cur?.moved || o.dragEnd) return;
    if (!box) { box = document.createElement('div'); box.className = 'list-lasso'; document.body.append(box); }
    const v = view(), a = origin();
    const cx = (x: number) => Math.min(v.right, Math.max(v.left, x)), cy = (y: number) => Math.min(v.bottom, Math.max(v.top, y));
    const [l, r] = [cx(Math.min(a.x, lastPt.x)), cx(Math.max(a.x, lastPt.x))], [t, b] = [cy(Math.min(a.y, lastPt.y)), cy(Math.max(a.y, lastPt.y))];
    Object.assign(box.style, { left: `${l}px`, top: `${t}px`, width: `${r - l}px`, height: `${b - t}px` });
  }

  function step(x: number, y: number) {
    if (!cur) return;
    const v = view(), a = origin();
    const far = cur.moved || Math.hypot(x - a.x, y - a.y) > cur.slop;
    const tops = [...node.querySelectorAll<HTMLElement>('[data-sel]')].map((el) => { const q = el.getBoundingClientRect(); return { key: el.dataset.sel!, top: q.top, bottom: q.bottom }; });
    const hit = lassoRows(tops, a.y, Math.min(v.bottom - 1, Math.max(v.top, y)));
    // The pressed row may have scrolled out of a list that only draws what shows.
    const start = cur.start ?? hit?.start ?? null;
    if (!cur.moved) {
      // Rows that move by dragging: the drag begins on the next row. A lasso: past a finger's wobble, or on the next row.
      if (!(cur.start && hit && hit.end !== cur.start) && (!far || o.dragEnd)) return;
      cur.moved = true;
      cur.undo = o.mark?.();
    }
    const now = hit && start ? rangeOf(o.order(), start, hit.end) : [];
    const { added, removed } = rangeChange(cur.range, now);
    if (added.length || removed.length) { cur.range = now; o.drag?.(now, added, start ?? '', removed); }
    drawBox();
  }

  // Dragging past the top or bottom edge scrolls the list on and keeps selecting.
  function autoScroll() {
    const sc = cur && scroller(node);
    if (!sc) { stopAuto(); return; }
    const r = sc.getBoundingClientRect(), edge = 28;
    const d = lastPt.y < r.top + edge ? -1 : lastPt.y > r.bottom - edge ? 1 : 0;
    if (!d) { stopAuto(); return; }
    sc.scrollTop += d * 14;
    step(lastPt.x, lastPt.y);
  }

  // Two fingers: this is a scroll. What the first finger selected just before
  // goes back; a long drag keeps its selection (but a row move never lands).
  const list: List = { node, drop() {
    const c = cur;
    if (!c) return;
    if (c.wait) clearTimeout(c.wait);
    c.drag.stop(); cur = null; stopAuto(); hideBox();
    if (c.moved && (o.dragEnd || performance.now() - c.at < LATE)) c.undo?.(c.range);
  } };

  function down(e: PointerEvent) {
    if (o.disabled || e.button !== 0) return;
    if (e.pointerType === 'touch') {
      if (pan) return; // scrolling
      for (const [id, f] of fingers) if (id !== e.pointerId && f.list) return; // a finger of another list's gesture
    }
    const t = e.target as Element;
    if (t.closest(SKIP)) return;
    const row = t.closest<HTMLElement>('[data-sel]');
    const key = (row && node.contains(row) && row.dataset.sel) || null;
    const empty = t === around;
    if (!key && (!empty || o.dragEnd)) return;
    const mods = { toggle: e.ctrlKey || e.metaKey, range: e.shiftKey };
    lastPt = { x: e.clientX, y: e.clientY };
    const drag = startDrag(empty ? around! : node, e, {
      move: (m) => {
        lastPt = { x: m.clientX, y: m.clientY };
        if (mods.toggle || mods.range || cur?.wait) return;
        step(m.clientX, m.clientY);
        if (cur?.moved && !timer) timer = setInterval(autoScroll, 40);
      },
      end: (u, cancelled) => {
        // Let go before HOLD ran out: a quick swipe still selects what it passed.
        if (cur?.wait) { clearTimeout(cur.wait); cur.wait = undefined; if (!cancelled) step(lastPt.x, lastPt.y); }
        const c = cur; cur = null; stopAuto(); hideBox();
        if (c?.moved && !c.start) eatClick(); // the empty space's own click
        if (c && !cancelled && c.moved) { o.done?.(c.range); if (c.start) o.dragEnd?.(c.start, c.range.at(-1) ?? c.start); return; }
        if (c?.moved) { c.undo?.(c.range); return; } // taken away (another app, a pop-up): as before
        if (!c || cancelled || c.moved || !u || !c.start) return;
        o.tap(c.start, c.mods, c.target, u);
      },
    });
    const sc = bodyOf(list);
    cur = { drag, start: key, range: [], moved: false, target: t, mods, at: performance.now(), x0: e.clientX + sc.scrollLeft, y0: e.clientY + sc.scrollTop, slop: e.pointerType === 'touch' ? TAP_SLOP : 6 };
    if (e.pointerType === 'touch') {
      const c = cur;
      if (back === e.pointerId) return; // right after a scroll: a tap still selects, a move scrolls on
      c.wait = setTimeout(() => {
        c.wait = undefined;
        if (cur !== c) return;
        step(lastPt.x, lastPt.y);
        if (c.moved && !timer) timer = setInterval(autoScroll, 40);
      }, HOLD);
    }
  }

  function menu(e: MouseEvent) {
    const row = (e.target as Element).closest<HTMLElement>('[data-sel]');
    if (!o.edit || o.disabled || !row?.dataset.sel || !node.contains(row)) return;
    e.preventDefault();
    o.edit(row.dataset.sel, e.target as Element, e);
  }

  // The empty space around the rows belongs to the lasso too. A finger there
  // must not start the browser's own scroll (two fingers scroll, as on rows).
  const around = node.closest('table')?.parentElement ?? null;
  const aroundDown = (e: PointerEvent) => { if (e.target === around) down(e); };
  const aroundMove = (e: TouchEvent) => { if (e.target === around && !o.dragEnd && e.cancelable) e.preventDefault(); };
  const eatClick = () => {
    const eat = (e: Event) => { e.stopImmediatePropagation(); e.preventDefault(); };
    window.addEventListener('click', eat, true);
    setTimeout(() => window.removeEventListener('click', eat, true), 50);
  };
  around?.addEventListener('pointerdown', aroundDown);
  around?.addEventListener('touchmove', aroundMove, { passive: false });
  node.addEventListener('pointerdown', down);
  addList(list);
  node.addEventListener('contextmenu', menu);
  // The list cursor (wheel / List cursor encoder); a press taps the row like a finger would.
  const lc = listCursor(node, { items: o.cursorExtra ? `[data-sel], ${o.cursorExtra}` : '[data-sel]',
    key: (el) => el.dataset.sel ?? (el.dataset.cur ? `~${el.dataset.cur}` : undefined),
    press: (el) => {
      if (o.disabled) return;
      if (el.dataset.sel) o.tap(el.dataset.sel, NO_MODS, el.firstElementChild ?? el, new PointerEvent('pointerup'));
      else el.click();
    } });
  return {
    update(n: ListSelectOptions) { o = n; },
    destroy() {
      lc.destroy();
      if (cur?.wait) clearTimeout(cur.wait);
      cur?.drag.stop(); stopAuto(); hideBox();
      around?.removeEventListener('pointerdown', aroundDown);
      around?.removeEventListener('touchmove', aroundMove);
      removeList(list);
      node.removeEventListener('pointerdown', down);
      node.removeEventListener('contextmenu', menu);
    },
  };
}
