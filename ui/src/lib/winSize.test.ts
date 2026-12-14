import { describe, expect, it } from 'vitest';
import { REF_CELL, fitColumns, layoutPx, sizeClass } from './winSize';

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
  const at = (cw: number, ch: number) => ({ w: 8, h: 4, cw, ch, zoom: 1 });
  it('gives the reference size on every screen from 1024 x 768 up', () => {
    // 8 x 4 window body: 8 cells minus 6 px gutter, 4 cells minus gutter and 24 px title bar.
    for (const [cw, ch] of [[46.9, 41.8], [59.7, 41.1], [67.7, 50.2], [91.7, 66.5], [123.7, 99.3]]) {
      const l = layoutPx(at(cw, ch), 8 * cw - 6, 4 * ch - 30);
      expect(l.w).toBe(Math.round(8 * REF_CELL.w - 6));
      expect(l.h).toBe(Math.round(4 * REF_CELL.h - 30));
    }
  });
  it('steps down only on cells smaller than the minimum', () => {
    const l = layoutPx(at(46.9, 26.5), 8 * 46.9 - 6, 4 * 26.5 - 30);
    expect(l.w).toBe(Math.round(8 * REF_CELL.w - 6));
    expect(l.h).toBeLessThan(4 * REF_CELL.h - 30);
  });
  it('leaves sizes outside the grid alone', () => {
    expect(layoutPx(undefined, 500, 300)).toEqual({ w: 500, h: 300 });
  });
});
