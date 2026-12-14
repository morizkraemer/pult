// Window size classes, shared by every window (v4 boards 15A-C).
// Same breakpoints as the phaser editor (boards 5A-C).
//
// Layouts follow grid cells, not the screen (Moriz, 14 Dec): the grid has
// the same cells on every screen and only stretches, so a window decides its
// layout from what its body would measure on a reference screen (1440 x 900,
// cells 67.7 x 50.2 px), via layoutPx(). The same 8 x 4 window then looks
// the same on a laptop, a 1920 touchscreen and a 2560 monitor. Only cells
// smaller than MIN_CELL (screens below about 1024 x 768) step layouts down,
// so a tiny screen is not forced into a layout it has no room for.
import { getContext } from 'svelte';

export type SizeClass = 'large' | 'medium' | 'small';

export function sizeClass(w: number, h: number, mediumH = 250): SizeClass {
  if (w >= 760 && h >= 400) return 'large';
  if (w >= 470 && h >= mediumH) return 'medium';
  return 'small';
}

/**
 * A window whose medium layout needs more height passes its own `mediumH`.
 *
 * Columns that fit a table: `cols` in priority order (most important first),
 * each with the width it needs. Keeps at least `min` columns.
 */
export function fitColumns<T extends { need: number }>(cols: T[], width: number, min = 1): T[] {
  let used = 0;
  const out: T[] = [];
  for (const c of cols) {
    if (out.length >= min && used + c.need > width) break;
    used += c.need;
    out.push(c);
  }
  return out;
}

/** Cell size of the reference screen (1440 x 900 with all bars, measured). */
export const REF_CELL = { w: 67.7, h: 50.2 };
/** Cells smaller than this (1024 x 768 has about 47 x 42) get smaller layouts. */
export const MIN_CELL = { w: 44, h: 36 };

/** The window a body is drawn in, in grid cells, and the screen's cell size in px. */
export interface Cells { w: number; h: number; cw: number; ch: number; zoom: number }
export const CELLS_KEY = Symbol('pult.cells');
/** The window's cells, set by ScreenGrid; undefined outside the grid (pop-ups, Menu, bars). Call during component init. */
export const cellsContext = (): Cells | undefined => getContext<Cells | undefined>(CELLS_KEY);

/**
 * Turns a measured size (an element spanning the window's width or height)
 * into the size it would have on the reference screen. Use it for every
 * layout choice; keep real px for drawing. Outside the grid: unchanged.
 */
export function layoutPx(c: Cells | undefined, W: number, H: number): { w: number; h: number } {
  if (!c || !(c.cw > 0) || !(c.ch > 0)) return { w: W, h: H };
  // The part of the window that is not this element (gutters, title bar, padding) is whole px on
  // every screen, so it is rounded: then the same window gets the same size everywhere, to the px.
  const z = c.zoom || 1;
  const one = (v: number, n: number, cell: number, ref: number, min: number) => {
    if (!(v > 0)) return v;
    const chrome = Math.round(n * cell - v * z);
    return Math.max(1, Math.round((n * ref * Math.min(1, cell / min) - chrome) / z));
  };
  return { w: one(W, c.w, c.cw, REF_CELL.w, MIN_CELL.w), h: one(H, c.h, c.ch, REF_CELL.h, MIN_CELL.h) };
}

