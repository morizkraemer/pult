import { describe, expect, it } from 'vitest';
import { bands, dragScroll, nearestTick, thumbGeom } from './scrollbar';

describe('scrollbar geometry', () => {
  it('fills the track when nothing overflows', () => {
    expect(thumbGeom(300, 400, 400, 0, 24)).toEqual({ len: 300, off: 0 });
  });
  it('sizes the thumb by the visible share and keeps the minimum', () => {
    expect(thumbGeom(300, 300, 1200, 0, 24).len).toBe(75);
    expect(thumbGeom(300, 300, 30000, 0, 48).len).toBe(48);
  });
  it('puts the thumb at the end when scrolled to the end', () => {
    const g = thumbGeom(300, 300, 1200, 900, 24);
    expect(g.off + g.len).toBe(300);
  });
  it('drags 1:1 over the free track and clamps', () => {
    expect(dragScroll(0, 225, 300, 75, 300, 1200)).toBe(900);
    expect(dragScroll(0, 1000, 300, 75, 300, 1200)).toBe(900);
    expect(dragScroll(450, -1000, 300, 75, 300, 1200)).toBe(0);
  });
  it('finds the nearest tick within reach', () => {
    expect(nearestTick([10, 50, 58], 55, 12)).toBe(58);
    expect(nearestTick([10], 40, 12)).toBeNull();
  });
  it('merges touching rows into one band', () => {
    expect(bands([{ top: 26, bot: 52 }, { top: 0, bot: 26 }, { top: 104, bot: 130 }])).toEqual([{ top: 0, bot: 52 }, { top: 104, bot: 130 }]);
  });
});
