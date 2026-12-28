// Selection grid window geometry (boards 22A/22B): cells on a zoomable,
// pannable plan. Pure functions, tested.

/** Cell pitch in plan pixels; a cell's lines run 2 px before its corner. */
export const PW = 68, PH = 56;

export interface View { z: number; x: number; y: number }
export interface Bounds { x0: number; y0: number; x1: number; y1: number }

/** Bounds in cells (x1/y1 exclusive) of these cells; at least one cell. */
export function cellBounds(cells: { x: number; y: number }[]): Bounds {
  if (!cells.length) return { x0: 0, y0: 0, x1: 1, y1: 1 };
  const xs = cells.map((c) => c.x), ys = cells.map((c) => c.y);
  return { x0: Math.min(...xs), y0: Math.min(...ys), x1: Math.max(...xs) + 1, y1: Math.max(...ys) + 1 };
}

/** Zoom and pan that show these bounds in a w × h viewport (never above 1.2 ×): at the top left, a good cell in; centred when there is less room. */
export function fit(b: Bounds, w: number, h: number, pad = 12, top = 0): View {
  const cw = (b.x1 - b.x0) * PW, ch = (b.y1 - b.y0) * PH;
  const z = Math.max(0.04, Math.min(1.2, (w - 2 * pad) / cw, (h - 2 * pad - top) / ch));
  return { z, x: Math.min(1.25 * PW * z, (w - cw * z) / 2) - b.x0 * PW * z, y: top + Math.min(1.25 * PH * z, (h - top - ch * z) / 2) - b.y0 * PH * z };
}

/** The cell under a viewport point. */
export const cellAt = (v: View, px: number, py: number) => ({ x: Math.floor((px - v.x) / v.z / PW), y: Math.floor((py - v.y) / v.z / PH) });

/** Zooms by `f` keeping the viewport point (px, py) where it is. */
export function zoomAt(v: View, f: number, px: number, py: number): View {
  const z = Math.max(0.04, Math.min(3, v.z * f));
  const k = z / v.z;
  return { z, x: px - (px - v.x) * k, y: py - (py - v.y) * k };
}

/** One part of a box: the fixtures it stands for and its text. */
export interface CellTile<T> { ids: T[]; text: string[] }
/** The box of a cell in rows of tiles, one per fixture; too many to fit = one tile with the first, the last and how many. */
export function cellTiles<T extends string | number>(ids: T[]): CellTile<T>[][] {
  const row = ids.length === 2 ? 1 : Math.max(1, Math.floor(11 / (Math.max(...ids.map((f) => String(f).length)) + 1)));
  const n = Math.ceil(ids.length / row);
  if (n > 4) return [[{ ids, text: [ids.slice(0, row).join(' '), '…', String(ids[ids.length - 1]), `${ids.length} fixtures`] }]];
  return Array.from({ length: n }, (_, i) => ids.slice(i * row, (i + 1) * row).map((f) => ({ ids: [f], text: [String(f)] })));
}

/** SVG path of the lines between all cells in a w × h viewport; none once the cells get too small to tell apart. */
export function gridLines(v: View, w: number, h: number): string {
  if (Math.min(PW, PH) * v.z < 6) return '';
  const along = (from: number, pitch: number, size: number) => {
    const out: number[] = [];
    for (let k = Math.ceil((-from / v.z + 2) / pitch); ; k++) { const p = from + (k * pitch - 2) * v.z; if (p > size) return out; out.push(Math.round(p) + 0.5); }
  };
  return along(v.x, PW, w).map((x) => `M${x} 0V${h}`).join('') + along(v.y, PH, h).map((y) => `M0 ${y}H${w}`).join('');
}
