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
