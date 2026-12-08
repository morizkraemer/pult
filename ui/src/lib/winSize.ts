// Window size classes, shared by every window (v4 boards 15A-C): a window
// picks its layout from its body size in pixels, not grid cells, so the same
// 6 x 4 window is small on a tablet and may be medium on a big monitor.
// Same breakpoints as the phaser editor (boards 5A-C).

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
