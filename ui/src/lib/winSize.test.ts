import { describe, expect, it } from 'vitest';
import { REF_WIDTH, fitColumns, layoutPx, sizeClass } from './winSize';

describe('sizeClass', () => {
  it('matches the phaser editor breakpoints', () => {
    expect(sizeClass(812, 524)).toBe('large');
    expect(sizeClass(800, 300)).toBe('medium');
    expect(sizeClass(610, 460)).toBe('medium');
    expect(sizeClass(406, 260)).toBe('small');
    expect(sizeClass(600, 200)).toBe('small');
    expect(sizeClass(600, 300, 340)).toBe('small');
  });
});

describe('fitColumns', () => {
  const cols = [{ k: 'a', need: 50 }, { k: 'b', need: 100 }, { k: 'c', need: 60 }];
  it('drops lower-priority columns that do not fit', () => {
    expect(fitColumns(cols, 170).map((c) => c.k)).toEqual(['a', 'b']);
    expect(fitColumns(cols, 1000).map((c) => c.k)).toEqual(['a', 'b', 'c']);
  });
  it('keeps the minimum even when nothing fits', () => {
    expect(fitColumns(cols, 10, 2).map((c) => c.k)).toEqual(['a', 'b']);
  });
});

describe('layoutPx', () => {
  const at = (cell: number, cols = 27) => ({ w: 8, h: 4, cols, cw: cell, ch: cell, zoom: 1 });
  const ref = REF_WIDTH / 27;
  it('gives the reference size on every screen from about 1024 x 768 up', () => {
    // 8 x 4 window body: 8 cells minus 6 px gutter, 4 cells minus gutter and 24 px title bar.
    for (const cell of [36.2, 44, 50.1, 68, 92]) {
      const l = layoutPx(at(cell), 8 * cell - 6, 4 * cell - 30);
      expect(l.w).toBe(Math.round(8 * ref - 6));
      expect(l.h).toBe(Math.round(4 * ref - 30));
    }
  });
  it('steps down only on much smaller cells', () => {
    const l = layoutPx(at(34), 8 * 34 - 6, 4 * 34 - 30);
    expect(l.w).toBe(Math.round(8 * ref - 6));
    expect(l.h).toBeLessThan(4 * ref - 30);
  });
  it('counts a window on bigger cells as bigger', () => {
    expect(layoutPx(at(67.7, 20), 8 * 67.7 - 6, 4 * 67.7 - 30).w).toBe(Math.round(8 * 67.7 - 6));
  });
  it('leaves sizes outside the grid alone', () => {
    expect(layoutPx(undefined, 500, 300)).toEqual({ w: 500, h: 300 });
  });
});
