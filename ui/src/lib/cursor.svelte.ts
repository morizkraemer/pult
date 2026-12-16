// List cursor (Moriz, 12 Dec): every list (list pools, sheets) has a cursor; tile pools scroll normally
// item. The mouse wheel over a list moves its cursor one item per notch
// instead of scrolling pixels, and the list scrolls to keep the cursor in
// view. A controller encoder bound to "List cursor" moves the cursor of
// the list used last; the "Cursor tap" key taps the item under it.
// Tapping an item puts the cursor there. Only the list used last shows its
// cursor (a white frame: yellow, green and red already mean selected,
// running and programmer). Touch swipes still scroll freely.
//
// Not MA3: MA3's manual documents no list cursor; this is Pult's way to
// browse long lists with one knob (the F1 browse encoder) or a mouse.

import { listKey, uiMemory } from './uiMemory.svelte';

/** Input mapping encoder index of the "List cursor" target (1-6 are the encoder bar, 0 the focused value). */
export const LIST_CURSOR = 9;

/** Wheel distance (px) that counts as one notch; a mouse notch is ~100 px, trackpads send many small deltas. */
const NOTCH = 50;

/** Next cursor index after `steps` from `i` in a list of `n` items (clamped, no wrap). Pure, for tests. */
export function stepIndex(i: number, steps: number, n: number): number {
  if (n <= 0) return -1;
  if (i < 0) return steps >= 0 ? 0 : n - 1;
  return Math.max(0, Math.min(n - 1, i + steps));
}

/** A wheel event after this pause (ms) starts a new gesture. */
const GAP = 120;

/** Whole notches in an accumulated wheel distance, and what is left over. Pure, for tests.
 *  `gap` = ms since the previous wheel event; `click` = the event is one mouse wheel click. */
export function notches(acc: number, dy: number, gap = 0, click = false): { steps: number; rest: number } {
  // A mouse wheel click is one step whatever its size: macOS sends a slow click as only a few px
  // (its scroll acceleration), so adding those up needed two or three clicks per row.
  // The first event after a pause is a click or the start of a trackpad swipe: one step at once.
  if (click || gap >= GAP) return { steps: Math.sign(dy) * Math.max(1, Math.round(Math.abs(dy) / 100)), rest: 0 };
  // One event of a notch or more (Windows / Linux wheel) is one step per notch, at least one.
  if (Math.abs(dy) >= NOTCH) return { steps: Math.sign(dy) * Math.max(1, Math.round(Math.abs(dy) / 100)), rest: 0 };
  const t = acc + dy;
  const steps = Math.trunc(t / NOTCH);
  return { steps, rest: t - steps * NOTCH };
}

interface Ctl { move: (steps: number) => void; press: () => void; show: (on: boolean) => void; key?: string }

class Cursor {
  active: Ctl | null = null;
  /** An open Dropdown's list: while it is open the browse encoder moves its
   *  cursor and the encoder push (Calc) / Please / Cursor tap picks. */
  modal: Ctl | null = null;
  /** The executor the open pop-up list came from (its key opened it, by
   *  hand or on screen). While the list is open that executor's controller
   *  controls work it: turn = cursor, key = pick (pultd input_grab; see
   *  lib/controller.svelte.ts). Generic: call `openedBy` before opening any
   *  pop-up list from an executor. */
  owner = $state<number | null>(null);
  /** A pop-up list is open (reactive twin of `modal`). */
  modalOpen = $state(false);
  /** Set by `openedBy`, taken by the next pop-up list that opens. */
  next: number | null = null;
  openedBy(executor: number | null) { this.next = executor; }
  activate(c: Ctl) {
    if (this.active === c) return;
    this.active?.show(false);
    this.active = c;
    c.show(true);
    if (c.key) uiMemory.setActiveCursor(c.key);
  }
  /** A controller encoder (List cursor): one step per tick, whatever the encoder's delta size. */
  turn(delta: number): boolean {
    if (!this.active) return false;
    this.active.move(delta > 0 ? 1 : -1);
    return true;
  }
  press(): boolean {
    if (!this.active) return false;
    this.active.press();
    return true;
  }
}
export const cursor = new Cursor();

export interface ListCursorOptions {
  /** Items in order, inside the node. */
  items: string;
  /** The item's key (survives re-renders). */
  key: (el: HTMLElement) => string | undefined;
  /** What a press does on the item (default: click it). */
  press?: (el: HTMLElement) => void;
  /** Gets the list's cursor, for a search field's arrow keys and Enter. */
  ref?: (c: ListCursorRef) => void;
  /** A pop-up list (Dropdown): takes the cursor and the browse encoder while
   *  it is open, starting on its `.on` item, and gives them back on close. */
  modal?: boolean;
}
export interface ListCursorRef { move: (steps: number) => void; press: () => void; first: () => void; activate: () => void }

function scroller(node: HTMLElement): HTMLElement {
  for (let p: HTMLElement | null = node; p; p = p.parentElement) {
    const o = getComputedStyle(p).overflowY;
    if (o === 'auto' || o === 'scroll') return p;
  }
  return node;
}

/** Keeps `el` in view in `box`, below sticky headers / pool title blocks that would cover it. */
function reveal(box: HTMLElement, el: HTMLElement) {
  const b = box.getBoundingClientRect();
  let r = el.getBoundingClientRect();
  if (r.bottom > b.bottom) box.scrollTop += r.bottom - b.bottom;
  else if (r.top < b.top) box.scrollTop -= b.top - r.top;
  r = el.getBoundingClientRect();
  for (const s of box.querySelectorAll<HTMLElement>('thead th, .tile.title, .lhead')) {
    const q = s.getBoundingClientRect();
    if (q.bottom > r.top && q.top < r.bottom && q.right > r.left && q.left < r.right) box.scrollTop -= q.bottom - r.top;
  }
}

/** `use:listCursor={{ items, key }}` on a list. */
export function listCursor(node: HTMLElement, opts: ListCursorOptions) {
  let o = opts;
  let cur: string | undefined;
  let shown = false;
  let acc = 0;
  let lastWheel = 0;
  const box = () => scroller(node);
  const all = () => [...node.querySelectorAll<HTMLElement>(o.items)];
  const find = () => all().find((e) => o.key(e) === cur);
  // Kept across reloads (lib/uiMemory): where the cursor was, and whether this list had it.
  if (!opts.modal) node.dataset.listCursor = '';
  const memKey = opts.modal ? undefined : listKey(node);
  if (memKey) cur = uiMemory.cursor(memKey);
  const remember = () => { if (memKey) uiMemory.setCursor(memKey, cur); };

  function paint() {
    for (const e of node.querySelectorAll<HTMLElement>('[data-cursor]')) if (!shown || o.key(e) !== cur) delete e.dataset.cursor;
    const el = shown && cur !== undefined ? find() : undefined;
    if (el) el.dataset.cursor = '';
  }
  const ctl: Ctl = {
    move(steps) {
      const items = all();
      const i = items.findIndex((e) => o.key(e) === cur);
      // The first move starts at the first item in view.
      const start = i >= 0 ? i : firstInView(items);
      const j = i >= 0 ? stepIndex(i, steps, items.length) : start;
      if (j < 0) return;
      cur = o.key(items[j]);
      remember();
      paint();
      reveal(box(), items[j]);
    },
    press() {
      const el = find();
      if (el) (o.press ?? ((e: HTMLElement) => e.click()))(el);
    },
    show(on) { shown = on; paint(); },
    key: memKey,
  };
  o.ref?.({ move: (n) => { cursor.activate(ctl); ctl.move(n); }, press: () => ctl.press(),
    first: () => { const it = all()[0]; cur = it ? o.key(it) : undefined; remember(); cursor.activate(ctl); paint(); if (it) reveal(box(), it); else box().scrollTop = 0; },
    activate: () => cursor.activate(ctl) });
  function firstInView(items: HTMLElement[]) {
    const b = box().getBoundingClientRect();
    const i = items.findIndex((e) => e.getBoundingClientRect().bottom > b.top + 4);
    return i >= 0 ? i : items.length ? 0 : -1;
  }

  function wheel(e: WheelEvent) {
    if (e.ctrlKey) return; // pinch zoom stays the browser's
    const dy = e.deltaMode === 1 ? e.deltaY * 33 : e.deltaY;
    if (!dy) return;
    e.preventDefault();
    cursor.activate(ctl);
    const now = performance.now();
    // Chrome / Safari: a mouse wheel click reports wheelDeltaY in steps of 120; a trackpad does not.
    const wd = (e as WheelEvent & { wheelDeltaY?: number }).wheelDeltaY ?? 0;
    const click = wd !== 0 && wd % 120 === 0;
    const n = notches(acc, dy, now - lastWheel, click);
    lastWheel = now;
    acc = n.rest;
    if (n.steps) ctl.move(e.shiftKey ? n.steps * 10 : n.steps);
  }
  function down(e: PointerEvent) {
    cursor.activate(ctl);
    const it = (e.target as Element).closest<HTMLElement>(o.items);
    if (it && node.contains(it)) { cur = o.key(it); remember(); paint(); }
  }
  // Rows re-render (a pool grows, a sheet refreshes): put the frame back on the same key.
  const mo = new MutationObserver(() => { if (shown) { mo.disconnect(); paint(); mo.observe(node, { childList: true, subtree: true }); } });
  mo.observe(node, { childList: true, subtree: true });
  const host = box();
  let before: Ctl | null = null;
  if (o.modal) {
    before = cursor.active;
    const items = all();
    const on = items.find((e) => e.classList.contains('on')) ?? items[0];
    cur = on ? o.key(on) : undefined;
    cursor.modal = ctl;
    cursor.modalOpen = true;
    cursor.owner = cursor.next;
    cursor.next = null;
    cursor.activate(ctl);
    if (on) queueMicrotask(() => reveal(box(), on));
  }
  // This list had the cursor before the reload: give it back (frame shows once the items are there).
  else if (memKey && uiMemory.activeCursor === memKey && !cursor.active) cursor.activate(ctl);
  host.addEventListener('wheel', wheel, { passive: false });
  node.addEventListener('pointerdown', down, true);
  return {
    update(n: ListCursorOptions) { o = n; },
    destroy() {
      mo.disconnect();
      host.removeEventListener('wheel', wheel);
      node.removeEventListener('pointerdown', down, true);
      if (cursor.modal === ctl) { cursor.modal = null; cursor.modalOpen = false; cursor.owner = null; }
      if (cursor.active === ctl) { cursor.active = null; if (before) cursor.activate(before); }
    },
  };
}
