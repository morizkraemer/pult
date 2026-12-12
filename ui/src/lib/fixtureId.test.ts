import { describe, expect, it } from 'vitest';
import { cmpFid, expandSlots, expandUnits, parseFid, rangeText, reachableAttributes, withCells } from './fixtureId';
import type { Show } from './types';

const show = {
  format_version: 1, name: 'T', groups: [], presets: [], phasers: [], sequences: [], executors: [], output: { artnet: [] },
  fixture_types: [{ id: 'bar', manufacturer: 'A', name: 'Bar', modes: [{ name: 'm', footprint: 7, virtual_dimmer: false, channels: [
    { attribute: 'Shutter', offset: 0, default: 1 },
    { attribute: 'Dimmer', offset: 1, default: 0, cell: 1 }, { attribute: 'ColorR', offset: 2, default: 0, cell: 1 },
    { attribute: 'Dimmer', offset: 3, default: 0, cell: 2 }, { attribute: 'ColorR', offset: 4, default: 0, cell: 2 },
    { attribute: 'Dimmer', offset: 5, default: 0, cell: 3 }, { attribute: 'ColorR', offset: 6, default: 0, cell: 3 },
  ] }] }],
  fixtures: [{ id: 5, name: 'Bar', fixture_type: 'bar', mode: 'm', patch: null }],
} as Show;

describe('fixture ids', () => {
  it('parses and sorts', () => {
    expect(parseFid('5')).toBe(5);
    expect(parseFid('5.2')).toBe('5.2');
    expect(parseFid('x')).toBeUndefined();
    expect(['5.10', 6, '5.2', 5].sort(cmpFid)).toEqual([5, '5.2', '5.10', 6]);
    expect(rangeText(['5.1', '5.2', '5.3'])).toBe('5.1 thru 5.3');
    expect(rangeText([1, 2, 3])).toBe('1 thru 3');
  });
  it('expands like the engine', () => {
    expect(withCells(show, 5)).toEqual([5, '5.1', '5.2', '5.3']);
    expect(expandUnits(show, [5], 'Dimmer')).toEqual(['5.1', '5.2', '5.3']);
    expect(expandUnits(show, [5], 'Shutter')).toEqual([5]);
    expect(expandUnits(show, ['5.2', 5], 'Dimmer')).toEqual(['5.2', '5.1', '5.3']);
    expect(expandUnits(show, ['5.2'], 'Shutter')).toEqual([]);
    expect(reachableAttributes(show, 5).sort()).toEqual(['ColorR', 'Dimmer', 'Shutter']);
  });
  it('cells share their fixture\'s place in a phase spread (MA3)', () => {
    expect(expandSlots(show, [5], 'Dimmer')).toEqual({ units: [['5.1', 0], ['5.2', 0], ['5.3', 0]], count: 1 });
    expect(expandSlots(show, ['5.1', '5.2', '5.3'], 'Dimmer')).toEqual({ units: [['5.1', 0], ['5.2', 1], ['5.3', 2]], count: 3 });
  });
});
