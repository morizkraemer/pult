import { describe, expect, it } from 'vitest';
import { spreadOver, valuesAt } from './presetMagic';
import { NO_MATRICKS } from './types';

describe('MAgic points', () => {
  const pts = [{ Tilt: 0.25 }, { Tilt: 0.75 }];
  it('runs from the first to the last point over any number of fixtures', () => {
    expect(spreadOver(pts, NO_MATRICKS, 3).map((v) => v.Tilt)).toEqual([0.25, 0.5, 0.75]);
    expect(spreadOver(pts, NO_MATRICKS, 5).map((v) => v.Tilt)).toEqual([0.25, 0.375, 0.5, 0.625, 0.75]);
  });
  it('X Wings 2 mirrors it', () => {
    const m = structuredClone(NO_MATRICKS); m.x.wings = 2;
    expect(spreadOver(pts, m, 4).map((v) => v.Tilt)).toEqual([0.25, 0.75, 0.75, 0.25]);
  });
  it('passes the middle points, and skips points without the attribute', () => {
    expect(valuesAt([{ Pan: 0 }, { Pan: 1 }, { Pan: 0 }], 0.75).Pan).toBe(0.5);
    expect(valuesAt([{ Pan: 0 }, { Tilt: 1 }, { Pan: 1 }], 0.5)).toEqual({ Pan: 0.5, Tilt: 1 });
  });
});
