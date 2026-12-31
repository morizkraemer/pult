// Where a dialog about a rectangle on the screen opens (Add window and the
// area drawn for it). Pure, tested in dialogPlace.test.ts.

export interface Box { x: number; y: number; w: number; h: number }
type Size = { w: number; h: number };

/** Space kept to the area's edge, and to the screen's edge. */
const GAP = 8;
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(v, Math.max(lo, hi)));

/**
 * 1. Inside the area, in its middle; it may shrink from `want` to `min` for that.
 * 2. Area too small: right beside it, on the side with more room, so the area stays visible.
 * 3. No room beside it: below or above it.
 * 4. No room anywhere: over its middle.
 * Always whole on the screen.
 */
export function placeDialog(area: Box, screen: Size, want: Size, min: Size): Box {
  const inW = area.w - 2 * GAP, inH = area.h - 2 * GAP;
  const w = Math.min(want.w, screen.w - 2 * GAP), h = Math.min(want.h, screen.h - 2 * GAP);
  const at = (x: number, y: number, s: Size): Box =>
    ({ x: Math.round(clamp(x, GAP, screen.w - GAP - s.w)), y: Math.round(clamp(y, GAP, screen.h - GAP - s.h)), w: s.w, h: s.h });
  const midX = (s: Size) => area.x + (area.w - s.w) / 2, midY = (s: Size) => area.y + (area.h - s.h) / 2;

  if (inW >= Math.min(min.w, w) && inH >= Math.min(min.h, h)) {
    const s = { w: Math.min(w, inW), h: Math.min(h, inH) };
    return at(midX(s), midY(s), s);
  }
  const s = { w, h };
  const right = screen.w - area.x - area.w, left = area.x, below = screen.h - area.y - area.h, above = area.y;
  if (Math.max(left, right) >= w + 2 * GAP) return at(right >= left ? area.x + area.w + GAP : area.x - GAP - w, midY(s), s);
  if (Math.max(above, below) >= h + 2 * GAP) return at(midX(s), below >= above ? area.y + area.h + GAP : area.y - GAP - h, s);
  return at(midX(s), midY(s), s);
}

export type SettingsSide = 'below' | 'above' | 'left' | 'right' | 'over';

/**
 * Where a window's settings open: by its ≡ (top left), with the window itself
 * still in sight. Below or above it; else beside it, on the right only when that
 * is still near the ≡, or when the window must be `seen` changing (sliders);
 * else over it, under its title.
 */
export function settingsSide(win: Box, area: Box, size: Size, seen: boolean): SettingsSide {
  const fitsH = (room: number) => room >= size.h + 2 * GAP, fitsW = (room: number) => room >= size.w + 2 * GAP;
  const right = fitsW(area.x + area.w - win.x - win.w);
  if (fitsH(area.y + area.h - win.y - win.h)) return 'below';
  if (fitsH(win.y - area.y)) return 'above';
  if (right && win.w <= size.w) return 'right';
  if (fitsW(win.x - area.x)) return 'left';
  return right && seen ? 'right' : 'over';
}

/** Its top left corner on that side, whole inside the area. `title` is the height of the window's title. */
export function settingsAt(side: SettingsSide, win: Box, area: Box, size: Size, title: number): { x: number; y: number } {
  const x = side === 'left' ? win.x - GAP - size.w : side === 'right' ? win.x + win.w + GAP : win.x;
  const y = side === 'below' ? win.y + win.h + GAP : side === 'above' ? win.y - GAP - size.h : side === 'over' ? win.y + title + GAP : win.y;
  return { x: Math.round(clamp(x, area.x + GAP, area.x + area.w - GAP - size.w)), y: Math.round(clamp(y, area.y + GAP, area.y + area.h - GAP - size.h)) };
}
