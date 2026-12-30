import { describe, expect, it } from 'vitest';
import { partValues, pointValues, setPart, spreadOver, valuesAt } from './presetRange';
import { NO_MATRICKS } from './types';

describe('Range points', () => {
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
  it('a wheel takes the nearest point', () => {
    expect([0.2, 0.5, 0.6].map((t) => valuesAt([{ Gobo: 0.1 }, { Gobo: 0.9 }], t).Gobo)).toEqual([0.1, 0.1, 0.9]);
  });
  it('sets one feature group of a point and leaves the rest', () => {
    const q = { from: { color: 7 }, step: { values: { Dimmer: 1 }, types: { spot: { ColorR: 0.4 } } } };
    expect(partValues(q, 'color')).toEqual({ ColorR: 0.4 });
    expect(partValues(q, 'position')).toBeUndefined();
    const own = setPart(q, 'color', { ColorG: 1 });
    expect(own.from).toEqual({});
    expect(pointValues(own)).toEqual({ Dimmer: 1, ColorG: 1 });
    expect(setPart(own, 'dimmer', 3).from).toEqual({ dimmer: 3 });
    expect(partValues(setPart(q, 'dimmer', null), 'dimmer')).toBeUndefined();
  });
});
