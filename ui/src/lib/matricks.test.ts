import { describe, expect, it } from 'vitest';
import { activeOf, order, positions, positionsOf, stepCount, stepOfUnit, units, weight } from './matricks';
import { NO_MATRICKS } from './types';

describe('matricks (same cases as matricks.rs)', () => {
  it('off is a plain ramp', () => {
    expect(positions(NO_MATRICKS, 5)).toEqual([0, 0.25, 0.5, 0.75, 1]);
    expect(stepCount(NO_MATRICKS, 5)).toBe(5);
  });
  it('blocks and wings', () => {
    const m = { ...NO_MATRICKS, blocks: 2, wings: 2 };
    expect(positions(m, 10)).toEqual([0, 0, 0.5, 0.5, 1, 1, 0.5, 0.5, 0, 0]);
    expect(stepCount(m, 10)).toBe(5);
  });
  it('interleave', () => {
    const m = { ...NO_MATRICKS, interleave: 2 };
    expect(stepCount(m, 10)).toBe(2);
    expect([0, 1, 2, 3].map((k) => stepOfUnit(m, k))).toEqual([0, 1, 0, 1]);
  });
  it('groups restart', () => {
    expect(positions({ ...NO_MATRICKS, groups: 3 }, 6)).toEqual([0, 0.5, 1, 0, 0.5, 1]);
  });
  it('shuffle is a stable permutation', () => {
    const a = order({ ...NO_MATRICKS, shuffle: 42 }, 12);
    expect([...a].sort((x, y) => x - y)).toEqual([...Array(12).keys()]);
    expect(a).toEqual([3, 6, 5, 0, 8, 1, 7, 2, 9, 11, 4, 10]); // as matricks.rs
  });
  it('grid columns act as one', () => {
    const cells: [number, number][] = [[0, 0], [1, 0], [2, 0], [0, 1], [1, 1], [2, 1]];
    const u = units(NO_MATRICKS, cells);
    expect(u).toEqual([0, 1, 2, 0, 1, 2]);
    expect(positionsOf(NO_MATRICKS, u)).toEqual([0, 0.5, 1, 0, 0.5, 1]);
    expect(activeOf(NO_MATRICKS, u, 1)).toEqual([1, 4]);
    expect(units({ ...NO_MATRICKS, axis: 'y' }, cells)).toEqual([0, 0, 0, 1, 1, 1]);
  });
  it('align', () => {
    expect(weight('edges', 0.5)).toBe(0);
    expect(weight('centre', 0.5)).toBe(1);
  });
});
