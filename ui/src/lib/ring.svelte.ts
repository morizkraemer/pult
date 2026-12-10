// Controller rings (like Ableton's session ring): per device, the box of
// button executors its pads play. Kept in show.input (rings, button_grid);
// the engine maps pads to slots, this draws and moves the boxes.
import type { Binding, InputConfig, Ring, Show } from './types';

export const RING_FIRST = 101;
export const BUTTON_GRID = 8;
/** Ring colours by order, when a ring has none set. Never yellow/green (selected/running). */
export const RING_COLORS = ['#ff4a3d', '#3da5ff', '#c46bff', '#ff9f1a'];

export const gridWidth = (input: InputConfig | undefined) => Math.max(1, Math.min(32, input?.button_grid ?? BUTTON_GRID));

/** Short tag drawn on a ring: initials of the device name, F1-style names kept. */
export function ringTag(device: string): string {
  const d = device.toLowerCase();
  if (d.includes('kontrol f1')) return 'F1';
  if (d.includes('apc')) return 'APC';
  const words = device.split(/[\s\-_]+/).filter(Boolean);
  const m = words.find((w) => /\d/.test(w) && w.length <= 4);
  if (m) return m.toUpperCase();
  return words.slice(0, 2).map((w) => w[0]).join('').toUpperCase() || '?';
}

export interface ShownRing extends Ring { tag: string; color: string }

/** Rings to draw: set-up rings plus devices with ring pad bindings (a 4 x 4 at 101 until moved). */
export function rings(show: Show | null | undefined): ShownRing[] {
  const input = show?.input;
  const list: Ring[] = [...(input?.rings ?? [])];
  for (const b of input?.bindings ?? []) {
    if (b.target.kind === 'ring_pad' && !list.some((r) => r.device === b.device)) list.push({ device: b.device, origin: RING_FIRST, cols: 4, rows: 4 });
  }
  return list.map((r, i) => ({ ...r, tag: ringTag(r.device), color: r.color ?? RING_COLORS[i % RING_COLORS.length] }));
}

/** Slot pad `index` plays. */
export const padSlot = (r: Ring, index: number, grid: number) => r.origin + Math.floor(index / r.cols) * grid + (index % r.cols);

/** Origin for 0-based grid row and column, kept on the grid. */
export function place(row: number, col: number, cols: number, grid: number): number {
  const c = Math.max(0, Math.min(col, Math.max(0, grid - Math.min(cols, grid))));
  const maxRow = Math.floor((9999 - RING_FIRST) / grid);
  return RING_FIRST + Math.max(0, Math.min(row, maxRow)) * grid + c;
}

export const ringRow = (r: Ring, grid: number) => Math.floor((r.origin - RING_FIRST) / grid);
export const ringCol = (r: Ring, grid: number) => (r.origin - RING_FIRST) % grid;

/** Ring pads bound on a device (how many pads it has in the ring). */
export const ringPads = (bindings: Binding[], device: string) => bindings.filter((b) => b.device === device && b.target.kind === 'ring_pad').length;
