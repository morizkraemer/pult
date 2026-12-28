// Swipey commands (MA3, Pool Windows): hold a pool tile, or drag out of it,
// and eight keyword keys open around it; slide onto one and let go. The
// tile is the object, the key is the keyword, and it all runs through the
// command line, so it does exactly what typing it would. Boards 16A/16B.
//
// Reusable: any element can take `use:swipeTile={() => target}`. A pool
// object gives `words` and gets the eight pool keywords; anything else
// (an encoder, a sheet row …) passes its own `keys` instead, up to eight,
// in compass order. Executor-style "hold = open something" is `holdAction`.

import type { IconName } from './icons';
import { ui } from './ui.svelte';
import { rights } from './rights.svelte';

export type SwipeKey = 'assign' | 'store' | 'edit' | 'copy' | 'label' | 'move' | 'delete' | 'settings';

/** The 3 × 3 block, row by row; the middle is the held tile. Each keyword
 * keeps its compass direction, so the hand learns it. */
export const LAYOUT: (SwipeKey | null)[] = ['assign', 'store', 'edit', 'copy', null, 'label', 'move', 'delete', 'settings'];
export const KEY_LABEL: Record<SwipeKey, string> = {
  assign: 'Assign', store: 'Store', edit: 'Edit', copy: 'Copy', label: 'Label', move: 'Move', delete: 'Delete', settings: 'Settings',
};
/** Key size in px; the overlay draws with the same numbers. */
export const CELL = { w: 88, h: 58, gap: 2 };
/** Hold time before the keys open on touch (a drag out opens them at once with a mouse). */
export const HOLD_MS = 400;

export interface SwipeTarget {
  /** Command line words for the object: "Group 9", "Preset 4.3". */
  words: string;
  /** Its name, shown on the middle key. */
  name: string;
  empty: boolean;
  /** Assign takes a target (Sequence / Group → executor, View → view button). */
  assignable?: boolean;
  /** Why the object can't be moved now (running, in the programmer), if so. */
  noMove?: string;
  /** What Edit and Settings do for this object, where they mean something. */
  edit?: () => void;
  settings?: () => void;
  /** Own keys instead of the pool keywords: 8 slots in compass order
   * NW, N, NE, W, E, SW, S, SE; null leaves a slot empty. */
  keys?: (SwipeKeyDef | null)[];
}

/** A key a caller defines (SwipeTarget.keys). */
export interface SwipeKeyDef {
  label: string;
  run: () => void;
  /** Greyed out, does nothing. */
  off?: boolean;
  /** Red text, for destructive keys. */
  danger?: boolean;
}

/** One key of the 3 × 3 block as drawn and run. */
const KEY_ICON: Partial<Record<SwipeKey, IconName>> = { assign: 'link', store: 'save', edit: 'edit', move: 'move', label: 'rename', copy: 'copy', delete: 'trash', settings: 'settings' };
export interface SwipeCell { label: string; icon?: IconName; enabled: boolean; danger: boolean; run: () => void }

/** The 9 cells for a target, row by row; index 4 (the middle) is null. */
export function cells(t: SwipeTarget): (SwipeCell | null)[] {
  if (t.keys) {
    const k = [...t.keys.slice(0, 8), ...Array(Math.max(0, 8 - t.keys.length)).fill(null)];
    k.splice(4, 0, null);
    return k.map((d: SwipeKeyDef | null) => d && { label: d.label, enabled: !d.off, danger: !!d.danger, run: d.run });
  }
  return LAYOUT.map((k) => k && { label: KEY_LABEL[k], icon: KEY_ICON[k], enabled: enabled(t, k), danger: k === 'delete', run: () => void swipey.run(t, k) });
}

/** Whether a keyword applies to the object. */
export function enabled(t: SwipeTarget, k: SwipeKey): boolean {
  if (t.empty) return k === 'store';
  switch (k) {
    case 'assign': return !!t.assignable;
    case 'edit': return !!t.edit;
    case 'settings': return !!t.settings;
    case 'move': return !t.noMove;
    default: return true;
  }
}

/** Which cell a point picks, relative to the block's centre: the 3 × 3 grid
 * extended outward, so sliding past a key still picks it. 4 = the middle. */
export function cellAt(dx: number, dy: number): number {
  const hw = CELL.w / 2 + CELL.gap / 2, hh = CELL.h / 2 + CELL.gap / 2;
  const col = dx < -hw ? 0 : dx > hw ? 2 : 1;
  const row = dy < -hh ? 0 : dy > hh ? 2 : 1;
  return row * 3 + col;
}
/** The pool keyword at a point (null in the middle). */
export const keyAt = (dx: number, dy: number): SwipeKey | null => LAYOUT[cellAt(dx, dy)];

/** Where the block goes: centred on the tile, kept inside the screen. */
export function place(cx: number, cy: number, vw: number, vh: number, margin = 6) {
  const w = CELL.w * 3 + CELL.gap * 2 + 8, h = CELL.h * 3 + CELL.gap * 2 + 8;
  const x = Math.min(Math.max(cx, margin + w / 2), vw - margin - w / 2);
  const y = Math.min(Math.max(cy, margin + h / 2), vh - margin - h / 2);
  return { x, y };
}

type Open = { target: SwipeTarget; cells: (SwipeCell | null)[]; x: number; y: number; hot: number | null };

class Swipey {
  open = $state<Open | null>(null);
  /** Delete waits for a yes. */
  confirm = $state<SwipeTarget | null>(null);
  /** Label asks for the name. */
  labelling = $state<{ target: SwipeTarget; name: string } | null>(null);

  show(target: SwipeTarget, rect: DOMRect) {
    const p = place(rect.left + rect.width / 2, rect.top + rect.height / 2, innerWidth, innerHeight);
    this.open = { target, cells: cells(target), ...p, hot: null };
  }
  point(px: number, py: number) {
    const o = this.open;
    if (!o) return;
    const i = cellAt(px - o.x, py - o.y);
    const hot = o.cells[i]?.enabled ? i : null;
    if (hot === o.hot) return;
    o.hot = hot;
    // The command line's echo previews what letting go will do.
    ui.echo = { text: hot != null ? `${o.cells[hot]!.label} ${o.target.words} · let go to run` : o.target.words, error: false };
  }
  close() { this.open = null; }
  /** Let go: runs the key under the finger, if any. */
  release() {
    const o = this.open;
    this.open = null;
    if (o?.hot == null) return;
    // The "let go to run" preview is done; a key that needs a target sets its own hint.
    ui.echo = { text: '', error: false };
    o.cells[o.hot]?.run();
  }

  async run(t: SwipeTarget, k: SwipeKey) {
    if (!enabled(t, k)) return;
    switch (k) {
      case 'store': ui.line = ''; await ui.run(`Store ${t.words}`); return;
      case 'edit': t.edit?.(); return;
      case 'settings': t.settings?.(); return;
      case 'label': this.labelling = { target: t, name: t.name }; return;
      case 'delete': this.confirm = t; return;
      // These need a target: type the first half, the next tap completes it.
      case 'copy': case 'move': case 'assign':
        // Assign takes the next object as its target (an executor, a view
        // button) without At, as the executor and view bar taps expect.
        ui.line = `${KEY_LABEL[k]} ${t.words}${k === 'assign' ? '' : ' At'}`;
        ui.echo = { text: k === 'assign' ? 'tap the executor to assign it to' : 'tap the slot where it goes', error: false };
        return;
    }
  }

  async doDelete() {
    const t = this.confirm;
    this.confirm = null;
    if (t) { ui.line = ''; await ui.run(`Delete ${t.words}`); }
  }
  async doLabel() {
    const l = this.labelling;
    this.labelling = null;
    const name = l?.name.replaceAll('"', '').trim();
    if (l && name) { ui.line = ''; await ui.run(`Label ${l.target.words} "${name}"`); }
  }
}

export const swipey = new Swipey();
// Label key, then a tap on any object: the same name pop-up as Swipey's Label.
ui.askLabel = (words, name) => { swipey.labelling = { target: { words, name, empty: false }, name }; };

if (typeof window !== 'undefined') {
  // While the keys are open the finger slides on them, not the pool: stop
  // the pool scrolling (the hold left it still, so no scroll had started).
  window.addEventListener('touchmove', (e) => { if (swipey.open) e.preventDefault(); }, { passive: false });
  window.addEventListener('keydown', (e) => { if (e.key === 'Escape' && swipey.open) swipey.close(); });
}

/**
 * Svelte action for a pool tile. `get` returns the tile's object, or null
 * where it has no Swipey. A quick tap stays a normal click.
 */
export function swipeTile(node: HTMLElement, get: () => SwipeTarget | null) {
  let getT = get;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let start: { x: number; y: number; id: number; type: string } | null = null;
  let swallow = false;

  const openNow = () => {
    clearTimeout(timer);
    const t = getT();
    if (t && start) swipey.show(t, node.getBoundingClientRect());
  };
  const down = (e: PointerEvent) => {
    swallow = false;
    if (e.button !== 0 || !rights.canProgram || !getT()) return;
    start = { x: e.clientX, y: e.clientY, id: e.pointerId, type: e.pointerType };
    try { node.setPointerCapture(e.pointerId); } catch { /* not supported */ }
    timer = setTimeout(openNow, HOLD_MS);
  };
  const move = (e: PointerEvent) => {
    if (!start || e.pointerId !== start.id) return;
    if (swipey.open) { swipey.point(e.clientX, e.clientY); return; }
    if (Math.hypot(e.clientX - start.x, e.clientY - start.y) < 8) return;
    if (start.type === 'touch') { clearTimeout(timer); start = null; return; } // a scroll, not a swipe
    const r = node.getBoundingClientRect();
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) { openNow(); swipey.point(e.clientX, e.clientY); }
  };
  const up = (e: PointerEvent) => {
    if (!start || e.pointerId !== start.id) return;
    clearTimeout(timer);
    start = null;
    if (swipey.open) { swallow = true; swipey.release(); }
  };
  const cancel = () => { clearTimeout(timer); start = null; if (swipey.open) swipey.close(); };
  // After a swipe the browser still sends a click; it isn't a tap.
  const click = (e: MouseEvent) => { if (swallow) { swallow = false; e.stopImmediatePropagation(); e.preventDefault(); } };
  // Right-click = Edit, as on MA3 onPC (its two-finger edit).
  const context = (e: MouseEvent) => {
    e.preventDefault();
    const t = getT();
    if (t && rights.canProgram && enabled(t, 'edit')) void swipey.run(t, 'edit');
  };
  node.addEventListener('pointerdown', down);
  node.addEventListener('pointermove', move);
  node.addEventListener('pointerup', up);
  node.addEventListener('pointercancel', cancel);
  node.addEventListener('click', click, true);
  node.addEventListener('contextmenu', context);
  return {
    update(g: () => SwipeTarget | null) { getT = g; },
    destroy() {
      clearTimeout(timer);
      node.removeEventListener('pointerdown', down);
      node.removeEventListener('pointermove', move);
      node.removeEventListener('pointerup', up);
      node.removeEventListener('pointercancel', cancel);
      node.removeEventListener('click', click, true);
      node.removeEventListener('contextmenu', context);
    },
  };
}

/** After a hold opened something (a pop-up with a veil), the finger is
 * still down: its release must not click whatever now lies under it (the
 * veil would close the pop-up at once). Eats clicks until just after the
 * next pointer-up. */
function eatNextClick() {
  const eat = (e: MouseEvent) => { e.stopImmediatePropagation(); e.preventDefault(); };
  const done = () => { window.removeEventListener('pointerup', done, true); window.removeEventListener('pointercancel', done, true); setTimeout(() => window.removeEventListener('click', eat, true), 0); };
  window.addEventListener('click', eat, true);
  window.addEventListener('pointerup', done, true);
  window.addEventListener('pointercancel', done, true);
}

/** Svelte action: press and hold (or right-click) runs `fn` instead of a click. For executor labels. */
export function holdAction(node: HTMLElement, fn: (() => void) | null) {
  let f = fn;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let start: { x: number; y: number } | null = null;
  let swallow = false;
  const down = (e: PointerEvent) => {
    swallow = false;
    if (e.button !== 0 || !f) return;
    start = { x: e.clientX, y: e.clientY };
    timer = setTimeout(() => { start = null; swallow = true; eatNextClick(); f?.(); }, 500);
  };
  const move = (e: PointerEvent) => { if (start && Math.hypot(e.clientX - start.x, e.clientY - start.y) > 8) { clearTimeout(timer); start = null; } };
  const stop = () => { clearTimeout(timer); start = null; };
  const click = (e: MouseEvent) => { if (swallow) { swallow = false; e.stopImmediatePropagation(); e.preventDefault(); } };
  const context = (e: MouseEvent) => { e.preventDefault(); f?.(); };
  node.addEventListener('pointerdown', down);
  node.addEventListener('pointermove', move);
  node.addEventListener('pointerup', stop);
  node.addEventListener('pointercancel', stop);
  node.addEventListener('click', click, true);
  node.addEventListener('contextmenu', context);
  return {
    update(g: (() => void) | null) { f = g; },
    destroy() {
      clearTimeout(timer);
      node.removeEventListener('pointerdown', down);
      node.removeEventListener('pointermove', move);
      node.removeEventListener('pointerup', stop);
      node.removeEventListener('pointercancel', stop);
      node.removeEventListener('click', click, true);
      node.removeEventListener('contextmenu', context);
    },
  };
}
