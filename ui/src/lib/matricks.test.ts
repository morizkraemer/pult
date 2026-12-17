import { describe, expect, it } from 'vitest';
import { active, activeOf, isNeutral, layer, places, positions, positionsOf, shuffled, stepCount, transformCells, units, weight, row, type Cell } from './matricks';
import { NO_MATRICKS, toMatricks, type Matricks, type MatricksAxis } from './types';

const x = (a: Partial<MatricksAxis>): Matricks => ({ ...NO_MATRICKS, x: { ...NO_MATRICKS.x, ...a } });

describe('matricks (same cases as matricks.rs)', () => {
  it('off is a plain ramp', () => {
    expect(positions(NO_MATRICKS, 5)).toEqual([0, 0.25, 0.5, 0.75, 1]);
    expect(stepCount(NO_MATRICKS, 5)).toBe(5);
    expect(active(NO_MATRICKS, 5, 2)).toEqual([2]);
  });
  it('blocks and wings', () => {
    const m = x({ block: 2, wings: 2 });
    expect(positions(m, 10)).toEqual([0, 0, 0.5, 0.5, 1, 1, 0.5, 0.5, 0, 0]);
    expect(stepCount(m, 10)).toBe(5);
    expect(active(m, 10, 1)).toEqual([2, 3]);
  });
  it('width steps columns like interleave', () => {
    const m = x({ width: 2 });
    expect(stepCount(m, 10)).toBe(2);
    expect(active(m, 10, 0)).toEqual([0, 2, 4, 6, 8]);
    expect(active(m, 10, 1)).toEqual([1, 3, 5, 7, 9]);
  });
  it('old interleave reads as X width', () => {
    const m = toMatricks({ blocks: 0, groups: 3, wings: 0, interleave: 2, shuffle: 0, align: 'rise', axis: 'x' });
    expect(m.x.width).toBe(2);
    expect(m.x.group).toBe(3);
    expect(m.align).toBe('rise');
    expect(toMatricks({ wings: 2, axis: 'y' }).y.wings).toBe(2);
  });
  it('groups restart', () => {
    expect(positions(x({ group: 3 }), 6)).toEqual([0, 0.5, 1, 0, 0.5, 1]);
  });
  it('shuffle is a stable permutation', () => {
    const a = shuffled(42, 12);
    expect([...a].sort((p, q) => p - q)).toEqual([...Array(12).keys()]);
    expect(a).toEqual([3, 6, 5, 0, 8, 1, 7, 2, 9, 11, 4, 10]); // as matricks.rs
  });
  it('grid columns act as one and Y steps', () => {
    const cells: Cell[] = [[0, 0, 0], [1, 0, 0], [2, 0, 0], [0, 1, 0], [1, 1, 0], [2, 1, 0]];
    const u = units(NO_MATRICKS, cells);
    expect(u).toEqual([0, 1, 2, 0, 1, 2]);
    expect(positionsOf(NO_MATRICKS, u)).toEqual([0, 0.5, 1, 0, 0.5, 1]);
    const p = places(NO_MATRICKS, cells);
    expect(activeOf(NO_MATRICKS, p, 1)).toEqual([1, 4]);
    const m = { ...NO_MATRICKS, y: { ...NO_MATRICKS.y, step: 1 } };
    expect(activeOf(m, p, null)).toEqual([3, 4, 5]);
    expect(activeOf(m, p, 2)).toEqual([5]);
  });
  it('layers add up over axes', () => {
    const m: Matricks = { ...NO_MATRICKS, x: { ...NO_MATRICKS.x, width: 5, wings: 2, phase: [0, 360] }, y: { ...NO_MATRICKS.y, delay: [0, 0.5] } };
    const p = places(m, row(10));
    expect(p.map((q) => layer(m, q, 'phase'))).toEqual([0, 120, 240, 120, 0, 0, 120, 240, 120, 0]);
    expect(p.map((q) => layer(m, q, 'delay'))).toEqual([0, 0, 0, 0, 0, 0.5, 0.5, 0.5, 0.5, 0.5]);
    expect(layer(m, p[0], 'fade')).toBe(null);
    expect(layer({ ...m, active: false }, p[1], 'phase')).toBe(null);
  });
  it('shift rotates', () => {
    expect(units(x({ shift: 1 }), row(4))).toEqual([1, 2, 3, 0]);
  });
  it('align', () => {
    expect(weight('edges', 0.5)).toBe(0);
    expect(weight('centre', 0.5)).toBe(1);
  });
});

describe('MAtricks transformation (selection grid view)', () => {
  it('wings mirror the second half under the first', () => {
    const m = x({ wings: 2 });
    expect(transformCells(m, places(m, row(8)))).toEqual([0, 1, 2, 3, 3, 2, 1, 0].map((v, i) => ({ x: v, y: i < 4 ? 0 : 1 })));
  });
  it('blocks share a box, groups get rows', () => {
    const b = x({ block: 2 });
    expect(transformCells(b, places(b, row(4))).map((c) => c.x)).toEqual([0, 0, 1, 1]);
    const g = x({ group: 3 });
    expect(transformCells(g, places(g, row(6)))).toEqual([0, 1, 2, 0, 1, 2].map((v, i) => ({ x: v, y: Math.floor(i / 3) })));
  });
});

describe('isNeutral (off pool objects in layout menus)', () => {
  it('off objects are neutral', () => {
    for (const m of [x({ wings: 1 }), x({ group: 1 }), x({ block: 1 }), { ...NO_MATRICKS, shuffle_mode: 'unlinked' as const },
      x({ phase: [0, 0] }), x({ fade: [0, 0] }), x({ delay: [0, 0] }), NO_MATRICKS]) expect(isNeutral(m)).toBe(true);
  });
  it('anything that splits or spreads is not', () => {
    for (const m of [x({ wings: 2 }), x({ group: 4 }), x({ block: 2 }), x({ shuffle: 31522 }), x({ phase: [0, 360] }), x({ fade: [1, 1] }), x({ delay: [0, 0.5] })])
      expect(isNeutral(m)).toBe(false);
  });
});
