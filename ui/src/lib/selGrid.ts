// Selection grid window geometry (boards 22A/22B): cells on a zoomable,
// pannable plan. Pure functions, tested.

/** Cell pitch in plan pixels (box 64 × 52 plus a 4 px gap). */
export const PW = 68, PH = 56;

export interface View { z: number; x: number; y: number }
export interface Bounds { x0: number; y0: number; x1: number; y1: number }

/** Bounds in cells (x1/y1 exclusive) of these cells; at least one cell. */
export function cellBounds(cells: { x: number; y: number }[]): Bounds {
  if (!cells.length) return { x0: 0, y0: 0, x1: 1, y1: 1 };
  const xs = cells.map((c) => c.x), ys = cells.map((c) => c.y);
  return { x0: Math.min(...xs), y0: Math.min(...ys), x1: Math.max(...xs) + 1, y1: Math.max(...ys) + 1 };
}

/** Zoom and pan that show these bounds in a w × h viewport (never above 1.25 ×). */
export function fit(b: Bounds, w: number, h: number, pad = 12, top = 0): View {
  const cw = (b.x1 - b.x0) * PW, ch = (b.y1 - b.y0) * PH;
  const z = Math.max(0.04, Math.min(1.25, (w - 2 * pad) / cw, (h - 2 * pad - top) / ch));
  return { z, x: (w - cw * z) / 2 - b.x0 * PW * z, y: top + (h - top - ch * z) / 2 - b.y0 * PH * z };
}

/** The cell under a viewport point. */
export const cellAt = (v: View, px: number, py: number) => ({ x: Math.floor((px - v.x) / v.z / PW), y: Math.floor((py - v.y) / v.z / PH) });

/** Zooms by `f` keeping the viewport point (px, py) where it is. */
export function zoomAt(v: View, f: number, px: number, py: number): View {
  const z = Math.max(0.04, Math.min(3, v.z * f));
  const k = z / v.z;
  return { z, x: px - (px - v.x) * k, y: py - (py - v.y) * k };
}

/**
 * Moves one fixture's cell to `to` in Setup; a fixture already there swaps
 * into the moved one's old cell (MA3 Setup drag).
 */
export function moveCell<T>(cells: [T, number, number][], f: T, to: { x: number; y: number }): [T, number, number][] {
  const from = cells.find((c) => c[0] === f);
  if (!from) return cells;
  return cells.map(([g, x, y]): [T, number, number] => {
    if (g === f) return [g, to.x, to.y];
    if (x === to.x && y === to.y) return [g, from[1], from[2]];
    return [g, x, y];
  });
}
