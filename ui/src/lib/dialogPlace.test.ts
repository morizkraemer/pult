import { describe, expect, it } from 'vitest';
import { placeDialog, settingsAt, settingsSide, type Box } from './dialogPlace';

const screen = { w: 1440, h: 900 }, want = { w: 720, h: 560 }, min = { w: 600, h: 480 };
const place = (x: number, y: number, w: number, h: number, s = screen) => placeDialog({ x, y, w, h }, s, want, min);
const covers = (a: Box, b: Box) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

describe('placeDialog', () => {
  it('opens in the middle of an area it fits in', () => {
    expect(place(600, 40, 800, 700)).toEqual({ x: 640, y: 110, w: 720, h: 560 });
  });
  it('shrinks a little to stay inside', () => {
    expect(place(700, 40, 660, 500)).toEqual({ x: 708, y: 48, w: 644, h: 484 });
  });
  it('small area: beside it, on the roomier side, not over it', () => {
    expect(place(100, 100, 200, 150)).toMatchObject({ x: 308, w: 720, h: 560 });
    expect(place(1100, 600, 300, 100)).toMatchObject({ x: 372, y: 332 });
  });
  it('wide low area: below or above it', () => {
    expect(place(0, 40, 1400, 100)).toMatchObject({ x: 340, y: 148 });
    expect(place(0, 700, 1400, 150)).toMatchObject({ x: 340, y: 132 });
  });
  it('no room anywhere: over its middle', () => {
    expect(place(500, 300, 400, 200)).toMatchObject({ x: 340, y: 120 });
  });
  it('is always whole on the screen, and never over the area when there is room beside it', () => {
    for (const s of [screen, { w: 1024, h: 600 }, { w: 800, h: 480 }, { w: 2400, h: 1100 }])
      for (let x = 0; x < s.w; x += 97) for (let y = 0; y < s.h; y += 83) for (const [w, h] of [[60, 50], [300, 200], [640, 430], [900, 700]]) {
        const area = { x, y, w: Math.min(w, s.w - x), h: Math.min(h, s.h - y) };
        const b = placeDialog(area, s, want, min);
        expect(b.x >= 0 && b.y >= 0 && b.x + b.w <= s.w && b.y + b.h <= s.h).toBe(true);
        const inside = b.x >= area.x && b.y >= area.y && b.x + b.w <= area.x + area.w && b.y + b.h <= area.y + area.h;
        if (!inside && Math.max(area.x, s.w - area.x - area.w) >= b.w + 16) expect(covers(b, area)).toBe(false);
      }
  });
});

describe('window settings', () => {
  const area = { x: 0, y: 40, w: 1440, h: 700 }, size = { w: 560, h: 300 };
  const open = (win: Box, seen = false, s = size) => { const side = settingsSide(win, area, s, seen); return { side, ...settingsAt(side, win, area, s, 50) }; };
  it('a wide low pool on the left: right under its title', () => {
    expect(open({ x: 0, y: 140, w: 900, h: 50 })).toEqual({ side: 'below', x: 8, y: 198 });
  });
  it('low on the screen: above it', () => {
    expect(open({ x: 0, y: 600, w: 900, h: 50 })).toEqual({ side: 'above', x: 8, y: 292 });
  });
  it('a narrow high window: beside it', () => {
    expect(open({ x: 0, y: 40, w: 300, h: 700 })).toEqual({ side: 'right', x: 308, y: 48 });
    expect(open({ x: 1140, y: 40, w: 300, h: 700 })).toEqual({ side: 'left', x: 572, y: 48 });
  });
  it('a wide high window: under its title, beside it only when it must be seen', () => {
    const win = { x: 0, y: 40, w: 800, h: 700 };
    expect(open(win)).toEqual({ side: 'over', x: 8, y: 98 });
    expect(open(win, true)).toEqual({ side: 'right', x: 808, y: 48 });
  });
  it('is always whole inside the area', () => {
    for (let x = 0; x < 1400; x += 90) for (let y = 40; y < 700; y += 50) for (const h of [120, 300, 650]) {
      const b = open({ x, y, w: 1440 - x, h: 40 }, false, { w: 560, h });
      expect(b.x >= area.x && b.y >= area.y && b.x + 560 <= 1440 && b.y + h <= 740).toBe(true);
    }
  });
});
