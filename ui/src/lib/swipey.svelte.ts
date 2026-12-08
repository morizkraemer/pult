// Swipey commands (MA3, Pool Windows): hold a pool tile, or drag out of it,
// and eight keyword keys open around it; slide onto one and let go. The
// tile is the object, the key is the keyword, and it all runs through the
// command line, so it does exactly what typing it would. Boards 16A/16B.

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

/** Which key a point picks, relative to the block's centre: the 3 × 3 grid
 * extended outward, so sliding past a key still picks it. Null in the middle. */
export function keyAt(dx: number, dy: number): SwipeKey | null {
  const hw = CELL.w / 2 + CELL.gap / 2, hh = CELL.h / 2 + CELL.gap / 2;
  const col = dx < -hw ? 0 : dx > hw ? 2 : 1;
  const row = dy < -hh ? 0 : dy > hh ? 2 : 1;
  return LAYOUT[row * 3 + col];
}

/** Where the block goes: centred on the tile, kept inside the screen. */
export function place(cx: number, cy: number, vw: number, vh: number, margin = 6) {
  const w = CELL.w * 3 + CELL.gap * 2 + 8, h = CELL.h * 3 + CELL.gap * 2 + 8;
  const x = Math.min(Math.max(cx, margin + w / 2), vw - margin - w / 2);
  const y = Math.min(Math.max(cy, margin + h / 2), vh - margin - h / 2);
  return { x, y };
}

type Open = { target: SwipeTarget; x: number; y: number; hot: SwipeKey | null };

class Swipey {
  open = $state<Open | null>(null);
  /** Delete waits for a yes. */
  confirm = $state<SwipeTarget | null>(null);
  /** Label asks for the name. */
  labelling = $state<{ target: SwipeTarget; name: string } | null>(null);

  show(target: SwipeTarget, rect: DOMRect) {
    const p = place(rect.left + rect.width / 2, rect.top + rect.height / 2, innerWidth, innerHeight);
    this.open = { target, ...p, hot: null };
  }
  point(px: number, py: number) {
    const o = this.open;
    if (!o) return;
    const k = keyAt(px - o.x, py - o.y);
    const hot = k && enabled(o.target, k) ? k : null;
    if (hot === o.hot) return;
    o.hot = hot;
    // The command line's echo previews what letting go will do.
    ui.echo = { text: hot ? `${KEY_LABEL[hot]} ${o.target.words} · let go to run` : o.target.words, error: false };
  }
  close() { this.open = null; }
  /** Let go: runs the key under the finger, if any. */
  release() {
    const o = this.open;
    this.open = null;
    // The "let go to run" preview is done; keys that open a pop-up leave no echo.
    if (o?.hot && ['label', 'delete', 'edit', 'settings'].includes(o.hot)) ui.echo = { text: '', error: false };
    if (o?.hot) void this.run(o.target, o.hot);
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
        ui.echo = { text: k === 'assign' ? 'tap the executor to assign it to' : 'tap the empty slot where it goes', error: false };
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
    timer = setTimeout(() => { start = null; swallow = true; f?.(); }, 500);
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
