// One selection behaviour for every list and sheet (MA3 style), so the
// Fixture sheet, Patch, Sequence sheet … all answer the same
// gestures:
//
//   tap                  select that row only (Fixture sheet: toggles it)
//   drag across rows     select the range, in drag order (first row first)
//   Ctrl/Cmd + click     add or remove one row
//   Shift + click        range from the last tapped row
//   tap a selected row   edit it (all selected rows when several are)
//   right-click          edit (MA3: right-click = Edit + tap)
//
// On touch one finger selects; two fingers scroll the list (MA3's 2-finger
// scroll), and the scrollbar rail still works. Rows carry `data-sel="key"`.
// Two fingers never land at the same instant: a finger's swipe selects only
// once HOLD ms have passed without a second finger, and the second finger
// counts anywhere over the list (header, empty space, rail), not only on a row.
//
// The pure functions are tested in listSelect.test.ts; the Svelte action
// below only turns pointer events into calls to them.

import { startDrag, type Drag } from './drag';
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

/** Rows newly passed on the way from `from` to `to` (skipped rows filled in), not yet in `seen`. */
export function passed(order: readonly string[], from: string, to: string, seen: ReadonlySet<string>): string[] {
  return rangeOf(order, from, to).filter((k) => !seen.has(k));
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
  /** During a drag: `range` = start..current in drag order, `added` = rows passed since the last call. */
  drag?: (range: string[], added: string[], start: string) => void;
  /** A drag ended (not cancelled): from the start row to the row it ended on. */
  dragEnd?: (start: string, last: string) => void;
  /** Right-click on a row. */
  edit?: (key: string, target: Element, e: MouseEvent) => void;
  /** Off: the list ignores pointers (e.g. while a pop-up edits it). */
  disabled?: boolean;
}

const SKIP = 'input, button, select, textarea, a, [contenteditable]';

/** How long (ms) a touch swipe waits for a second finger before it selects. */
export const HOLD = 150;

/** The list that has a finger down right now: a finger landing on another list joins that gesture instead of selecting. */
let owner: object | null = null;

function rowAt(node: HTMLElement, x: number, y: number): HTMLElement | null {
  const el = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-sel]') ?? null;
  return el && node.contains(el) ? el : null;
}

function scroller(node: HTMLElement): HTMLElement | null {
  for (let p = node.parentElement; p; p = p.parentElement) {
    const o = getComputedStyle(p).overflowY;
    if ((o === 'auto' || o === 'scroll') && p.scrollHeight > p.clientHeight) return p;
  }
  return null;
}

/** `use:listSelect={{ order, tap, drag, edit }}` on the tbody (or list container). */
export function listSelect(node: HTMLElement, opts: ListSelectOptions) {
  let o = opts;
  // One finger must not scroll the list: it selects. Two fingers scroll (below).
  // touch-action does nothing on tbody/tr, so app.css also sets it on the
  // cells of [data-sel] rows.
  node.style.touchAction = 'none';
  node.style.userSelect = 'none';
  const touches = new Map<number, { x: number; y: number }>();
  const me = {};
  let cur: { drag: Drag; start: string; last: string; seen: Set<string>; moved: boolean; target: Element; mods: Mods; wait?: ReturnType<typeof setTimeout> } | null = null;
  let pan: { el: HTMLElement | null; x: number; y: number } | null = null;
  let timer: ReturnType<typeof setInterval> | undefined;
  let lastPt = { x: 0, y: 0 };

  const stopAuto = () => { if (timer) clearInterval(timer); timer = undefined; };
  const centre = () => { let x = 0, y = 0; for (const p of touches.values()) { x += p.x; y += p.y; } return { x: x / touches.size, y: y / touches.size }; };

  function step(x: number, y: number) {
    if (!cur) return;
    const row = rowAt(node, x, y);
    const key = row?.dataset.sel;
    if (!key || key === cur.last) return;
    const order = o.order();
    if (!cur.moved) { cur.moved = true; cur.seen.add(cur.start); o.drag?.(rangeOf(order, cur.start, cur.start), [cur.start], cur.start); }
    const added = passed(order, cur.last, key, cur.seen);
    for (const k of added) cur.seen.add(k);
    cur.last = key;
    o.drag?.(rangeOf(order, cur.start, key), added, cur.start);
  }

  // Dragging past the top or bottom edge scrolls the list on and keeps selecting.
  function autoScroll() {
    const sc = cur && scroller(node);
    if (!sc) { stopAuto(); return; }
    const r = sc.getBoundingClientRect(), edge = 28;
    const d = lastPt.y < r.top + edge ? -1 : lastPt.y > r.bottom - edge ? 1 : 0;
    if (!d) { stopAuto(); return; }
    sc.scrollTop += d * 14;
    step(lastPt.x, Math.min(Math.max(lastPt.y, r.top + edge + 1), r.bottom - edge - 1));
  }

  // Window-level, capture: a second finger anywhere over the list (its
  // header, empty space below the rows, the rail) turns the gesture into a
  // scroll, even where this node never hears its pointerdown.
  function anyDown(e: PointerEvent) {
    if (e.pointerType !== 'touch' || owner !== me || touches.has(e.pointerId)) return;
    if (!(scroller(node) ?? node).contains(e.target as Node)) return;
    touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (touches.size < 2) return;
    // Second finger: no selection, scroll instead.
    if (cur?.wait) clearTimeout(cur.wait);
    cur?.drag.stop(); cur = null; stopAuto();
    const c = centre();
    pan = { el: scroller(node), x: c.x, y: c.y };
  }

  function down(e: PointerEvent) {
    if (o.disabled || e.button !== 0) return;
    if (e.pointerType === 'touch') {
      if (owner && owner !== me) return; // a finger of another list's gesture
      if (touches.has(e.pointerId)) return; // anyDown took it as a second finger
      owner = me;
      touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
    }
    const t = e.target as Element;
    if (t.closest(SKIP)) return;
    const row = t.closest<HTMLElement>('[data-sel]');
    const key = row?.dataset.sel;
    if (!row || !key || !node.contains(row)) return;
    const mods = { toggle: e.ctrlKey || e.metaKey, range: e.shiftKey };
    lastPt = { x: e.clientX, y: e.clientY };
    const drag = startDrag(node, e, {
      move: (m) => {
        lastPt = { x: m.clientX, y: m.clientY };
        if (mods.toggle || mods.range || cur?.wait) return;
        step(m.clientX, m.clientY);
        if (cur?.moved && !timer) timer = setInterval(autoScroll, 40);
      },
      end: (u, cancelled) => {
        // Let go before HOLD ran out: a quick swipe still selects what it passed.
        if (cur?.wait) { clearTimeout(cur.wait); cur.wait = undefined; if (!cancelled) step(lastPt.x, lastPt.y); }
        const c = cur; cur = null; stopAuto();
        if (c && !cancelled && c.moved) { o.dragEnd?.(c.start, c.last); return; }
        if (!c || cancelled || c.moved || !u) return;
        o.tap(c.start, c.mods, c.target, u);
      },
    });
    cur = { drag, start: key, last: key, seen: new Set(), moved: false, target: t, mods };
    if (e.pointerType === 'touch') {
      const c = cur;
      c.wait = setTimeout(() => {
        c.wait = undefined;
        if (cur !== c) return;
        step(lastPt.x, lastPt.y);
        if (c.moved && !timer) timer = setInterval(autoScroll, 40);
      }, HOLD);
    }
  }

  function move(e: PointerEvent) {
    if (e.pointerType !== 'touch' || !touches.has(e.pointerId)) return;
    touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (!pan || touches.size < 2) return;
    const c = centre();
    if (pan.el) { pan.el.scrollTop -= c.y - pan.y; pan.el.scrollLeft -= c.x - pan.x; }
    pan.x = c.x; pan.y = c.y;
  }
  function up(e: PointerEvent) {
    touches.delete(e.pointerId);
    if (touches.size < 2) pan = null;
    if (!touches.size && owner === me) owner = null;
  }
  function menu(e: MouseEvent) {
    const row = (e.target as Element).closest<HTMLElement>('[data-sel]');
    if (!o.edit || o.disabled || !row?.dataset.sel || !node.contains(row)) return;
    e.preventDefault();
    o.edit(row.dataset.sel, e.target as Element, e);
  }

  node.addEventListener('pointerdown', down);
  window.addEventListener('pointerdown', anyDown, true);
  // Window-level so a lifted finger outside the list is still seen.
  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', up);
  window.addEventListener('pointercancel', up);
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
      cur?.drag.stop(); stopAuto();
      if (owner === me) owner = null;
      node.removeEventListener('pointerdown', down);
      window.removeEventListener('pointerdown', anyDown, true);
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('pointercancel', up);
      node.removeEventListener('contextmenu', menu);
    },
  };
}
