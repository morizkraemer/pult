// Controller rings (like Ableton's session ring): per device, the box of
// executors its pads play, on the button grid or on the fader executors.
// Kept in show.input (rings, button_grid); the engine maps pads to
// executors, this draws and drags the boxes (Button executors and
// Playbacks windows).
import { engine } from './engine.svelte';
import { startDrag } from './drag';
import type { Binding, InputConfig, Ring, Show } from './types';

/** Default first executor of the ring surface (the Buttons surface sets show.input.ring_first). */
export const RING_FIRST = 101;
/** First executor of the surface the rings move on. */
export const ringFirst = (input: InputConfig | undefined) => input?.ring_first ?? RING_FIRST;
const FADER_LAST = 99;
export const BUTTON_GRID = 8;
/** Ring colours by order, when a ring has none set. Never yellow/green (selected/running). */
export const RING_COLORS = ['#ff4a3d', '#3da5ff', '#c46bff', '#ff9f1a'];

export const gridWidth = (input: InputConfig | undefined) => Math.max(1, Math.min(32, input?.button_grid ?? BUTTON_GRID));

/** Short tag drawn on a ring: F1, APC, else initials. */
export function ringTag(device: string): string {
  const d = device.toLowerCase();
  if (d.includes('kontrol f1')) return 'F1';
  if (d.includes('apc')) return 'APC';
  const words = device.split(/[\s\-_]+/).filter(Boolean);
  const m = words.find((w) => /\d/.test(w) && w.length <= 4);
  if (m) return m.toUpperCase();
  return words.slice(0, 2).map((w) => w[0]).join('').toUpperCase() || '?';
}

export interface ShownRing extends Ring { area: 'buttons' | 'faders'; tag: string; color: string }

/** A ring being dragged: drawn where the pointer put it until the engine catches up. */
export const ringDrag = $state<{ device: string | null; area: 'buttons' | 'faders'; origin: number; active: boolean }>({ device: null, area: 'buttons', origin: RING_FIRST, active: false });

/** Rings to draw: set-up rings plus devices with ring pad bindings (a 4 x 4 at 101 until moved). */
export function rings(show: Show | null | undefined): ShownRing[] {
  const input = show?.input;
  if (input?.rings_off) return [];
  const list: Ring[] = [...(input?.rings ?? [])];
  for (const b of input?.bindings ?? []) {
    if (b.target.kind === 'ring_pad' && !list.some((r) => r.device === b.device)) list.push({ device: b.device, origin: ringFirst(input), cols: 4, rows: 4 });
  }
  return list.map((r, i) => {
    const d = ringDrag.device === r.device ? { area: ringDrag.area, origin: ringDrag.origin } : {};
    return { ...r, area: r.area ?? 'buttons', ...d, tag: ringTag(r.device), color: r.color ?? RING_COLORS[i % RING_COLORS.length] };
  });
}

/** Slot pad `index` plays on the button grid. */
export const padSlot = (r: Ring, index: number, grid: number) =>
  r.area === 'faders' ? r.origin + (index % r.cols) : r.origin + Math.floor(index / r.cols) * grid + (index % r.cols);
/** What pad `index` plays, in words ("109", "5 key 2"). */
export function padText(r: Ring, index: number, grid: number): string {
  if (r.area !== 'faders') return String(padSlot(r, index, grid));
  const key = Math.floor(index / r.cols);
  return key < 4 ? `${r.origin + (index % r.cols)} key ${key + 1}` : '–';
}

/** Origin for 0-based grid row and column, kept on the grid. */
export function place(row: number, col: number, cols: number, grid: number, first = RING_FIRST): number {
  const c = Math.max(0, Math.min(col, Math.max(0, grid - Math.min(cols, grid))));
  const maxRow = Math.floor((9999 - first) / grid);
  return first + Math.max(0, Math.min(row, maxRow)) * grid + c;
}
export const placeFaders = (slot: number, cols: number) => Math.max(1, Math.min(slot, Math.max(1, FADER_LAST - cols + 1)));

export const ringRow = (r: Ring, grid: number, first = RING_FIRST) => Math.floor((r.origin - first) / grid);
export const ringCol = (r: Ring, grid: number, first = RING_FIRST) => (r.origin - first) % grid;

/** Ring pads bound on a device (how many pads it has in the ring). */
export const ringPads = (bindings: Binding[], device: string) => bindings.filter((b) => b.device === device && b.target.kind === 'ring_pad').length;

/** Where the pointer puts a ring held by its tag (its top right corner):
 *  over a button executor cell (data-bslot) or a fader executor strip
 *  (data-fslot), in any window. */
export function dropAt(x: number, y: number, r: Ring, grid: number): { area: 'buttons' | 'faders'; origin: number } | null {
  for (const el of document.elementsFromPoint(x, y)) {
    const b = (el as HTMLElement).dataset?.bslot;
    if (b) {
      const first = ringFirst(engine.show?.input);
      const i = Number(b) - first;
      return { area: 'buttons', origin: place(Math.floor(i / grid), (i % grid) - (r.cols - 1), r.cols, grid, first) };
    }
    const f = (el as HTMLElement).dataset?.fslot;
    if (f) return { area: 'faders', origin: placeFaders(Number(f) - (r.cols - 1), r.cols) };
  }
  return null;
}

/** Drags a ring by its tag; it moves to wherever the pointer is over executors. */
export function dragRing(e: PointerEvent, r: ShownRing, grid: number) {
  e.preventDefault(); e.stopPropagation();
  Object.assign(ringDrag, { device: r.device, area: r.area, origin: r.origin, active: true });
  let sent = `${r.area}:${r.origin}`;
  // Captured on the page, not the tag: the tag goes away when the ring
  // moves to another window mid-drag.
  startDrag(document.body, e, {
    move: (ev) => {
      const at = dropAt(ev.clientX, ev.clientY, r, grid);
      if (!at) return;
      ringDrag.area = at.area; ringDrag.origin = at.origin;
      const k = `${at.area}:${at.origin}`;
      if (k !== sent) { sent = k; sendRing(r, at.area, at.origin); }
    },
    end: () => {
      ringDrag.active = false;
      setTimeout(() => { if (!ringDrag.active) ringDrag.device = null; }, 400);
    },
  });
}

function sendRing(r: ShownRing, area: 'buttons' | 'faders', origin: number) {
  const own = engine.show?.input?.rings?.find((x) => x.device === r.device);
  const ring: Ring = { device: r.device, area, origin, cols: r.cols, rows: r.rows, ...(own?.faders ? { faders: own.faders } : {}), ...(own?.color ? { color: own.color } : {}) };
  engine.send({ cmd: 'input_ring', ring }).catch((err) => console.warn('input_ring', err.message));
}
