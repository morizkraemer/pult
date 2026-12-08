import { describe, expect, it } from 'vitest';
import { fitColumns, sizeClass } from './winSize';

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
