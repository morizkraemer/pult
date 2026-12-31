import { describe, expect, it } from 'vitest';
import { holds, putIn, takeOut, tapUnit } from './groupCells';
import type { FixtureId, Show } from './types';

// 301 and 302 have three cells, 1 has none.
const ch = (cell: number) => ({ attribute: 'Dimmer', offset: cell, cell });
const show = {
  fixture_types: [{ id: 'bar', modes: [{ name: 'm', channels: [ch(1), ch(2), ch(3)] }] }, { id: 'par', modes: [{ name: 'm', channels: [ch(0)] }] }],
  fixtures: [{ id: 1, fixture_type: 'par', mode: 'm' }, { id: 301, fixture_type: 'bar', mode: 'm' }, { id: 302, fixture_type: 'bar', mode: 'm' }],
} as unknown as Show;
const g = (fixtures: FixtureId[], grid: [number, number][] = []) => ({ fixtures, grid });

describe('groupCells', () => {
  it('a cell counts as in when its fixture is', () => {
    expect(holds(new Set<FixtureId>([301]), '301.2')).toBe(true);
    expect(holds(new Set<FixtureId>(['301.2']), 301)).toBe(false);
  });
  it('adds and takes out a single cell', () => {
    const a = tapUnit(show, g([1]), '301.2');
    expect(a.fixtures).toEqual([1, '301.2']);
    expect(tapUnit(show, a, '301.2').fixtures).toEqual([1]);
  });
  it('taking a cell out of a whole fixture leaves the others in its place', () => {
    expect(tapUnit(show, g([301, 1]), '301.2').fixtures).toEqual(['301.1', '301.3', 1]);
  });
  it('they keep the fixture\'s place in the grid', () => {
    expect(takeOut(show, g([301, 1], [[2, 1], [0, 0]]), ['301.2'])).toEqual({ fixtures: ['301.1', '301.3', 1], grid: [[2, 1], [2, 1], [0, 0]] });
  });
  it('all cells taken out takes the fixture out', () => {
    expect(takeOut(show, g([301, 1]), ['301.1', '301.2', '301.3']).fixtures).toEqual([1]);
  });
  it('a whole fixture replaces its single cells', () => {
    expect(tapUnit(show, g(['301.1', 1, '302.1']), 301).fixtures).toEqual([1, '302.1', 301]);
  });
  it('adds only what is missing, at the end of the first row', () => {
    expect(putIn(g([1], [[4, 2]]), [1, 301, 302])).toEqual({ fixtures: [1, 301, 302], grid: [[4, 2], [5, 0], [6, 0]] });
  });
});
