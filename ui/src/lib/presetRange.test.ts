import { describe, expect, it } from 'vitest';
import { rangePicture, rangeUnit, unitValues, partValues, pointValues, setPart, spreadOver, valuesAt } from './presetRange';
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
  it('shows wheel slots as their colours', () => {
    const wheel = (colors: string[]) => ({ attribute: 'ColorWheel', offset: 0, default: 0, ranges: colors.map((color, i) => ({ from: i * 0.5, to: i * 0.5 + 0.49, name: color, color })) });
    const type = (id: string, colors: string[]) => ({ id, manufacturer: '', name: id, modes: [{ name: 'm', footprint: 1, channels: [wheel(colors)] }] });
    const show = { fixtures: [{ id: 1, fixture_type: 'a', mode: 'm' }, { id: 2, fixture_type: 'b', mode: 'm' }], fixture_types: [type('a', ['#0000ff', '#ffffff']), type('b', ['#00ff00', '#ff0000'])] } as never;
    // Shared: the first fixture with the wheel. Stored for fixture 2: its own wheel.
    const shared = [0, 0.9].map((v) => ({ step: { values: { ColorWheel: v } } }));
    const own = [0, 0.9].map((v) => ({ step: { values: {}, fixtures: { '2': { ColorWheel: v } } } }));
    const ends = (points: typeof own | typeof shared) => { const p = rangePicture(show, { range: { on: true, points } } as never); return p?.kind === 'color' ? [p.bands[0], p.bands[23]] : p?.kind; };
    expect(ends(shared)).toEqual(['rgb(0,0,255)', 'rgb(255,255,255)']);
    expect(ends(own)).toEqual(['rgb(0,255,0)', 'rgb(255,0,0)']);
    expect(unitValues(show, own[1], rangeUnit(show, own))).toEqual({ ColorWheel: 0.9 });
  });
});
