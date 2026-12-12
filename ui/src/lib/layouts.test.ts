import { describe, expect, it } from 'vitest';
import { arrange, gridAfterLasso, lasso, lassoCells, layoutTitle, look, place, readLayouts } from './layouts';
import { buskingGrid, cueRef, cueRow, objWords } from './layouts';

describe('layouts', () => {
  it('reads only well-formed layouts', () => {
    expect(readLayouts({ layouts: [{ id: 2, name: 'B', items: [{ fixture: 1, x: 0, y: 0 }, { x: 1 }] }, { name: 'bad' }] }))
      .toEqual([{ id: 2, name: 'B', items: [{ fixture: 1, x: 0, y: 0 }] }]);
    expect(readLayouts({})).toEqual([]);
  });
  it('lasso keeps drag order', () => {
    const items = [1, 2, 3, 4].map((f) => ({ fixture: f, x: f, y: 1 }));
    expect(lasso(items, 0, 0, 5, 2)).toEqual([1, 2, 3, 4]);
    expect(lasso(items, 5, 2, 0, 0)).toEqual([4, 3, 2, 1]);
    expect(lasso(items, 1.5, 0, 3.5, 2)).toEqual([2, 3]);
  });
  it('arrange and place', () => {
    expect(arrange('row', [5, 6], 1, 2)).toEqual([{ fixture: 5, x: 1, y: 2 }, { fixture: 6, x: 2.5, y: 2 }]);
    expect(arrange('grid', [1, 2, 3, 4]).map((i) => [i.x, i.y])).toEqual([[1, 1], [2.5, 1], [1, 2.5], [2.5, 2.5]]);
    const l = place({ id: 1, name: '', items: [{ fixture: 1, x: 0, y: 0 }, { fixture: 2, x: 0, y: 0 }] }, [{ fixture: 1, x: 3, y: 3 }]);
    expect(l.items).toEqual([{ fixture: 2, x: 0, y: 0 }, { fixture: 1, x: 3, y: 3 }]);
  });
  it('look from RGB and CMY', () => {
    expect(look({ Dimmer: 0.5, ColorR: 1, ColorG: 0, ColorB: 0 }, true)).toEqual({ rgb: 'rgb(255,0,0)', level: 0.5 });
    expect(look({ Dimmer: 1, ColorSub_C: 1, ColorSub_M: 0, ColorSub_Y: 0 }, true).rgb).toBe('rgb(0,255,255)');
  });
  it('lasso over two rows reads row by row in drag direction (BUGS 92)', () => {
    // 1 2 3 4 on top, 5 6 7 8 below
    const items = [1, 2, 3, 4, 5, 6, 7, 8].map((f) => ({ fixture: f, x: ((f - 1) % 4) * 1.5, y: f > 4 ? 1.5 : 0 }));
    expect(lasso(items, -1, -1, 6, 2.5)).toEqual([1, 2, 3, 4, 5, 6, 7, 8]);
    expect(lasso(items, 6, -1, -1, 2.5)).toEqual([4, 3, 2, 1, 8, 7, 6, 5]);
    expect(lasso(items, -1, 2.5, 6, -1)).toEqual([5, 6, 7, 8, 1, 2, 3, 4]);
    // mostly vertical: column by column
    expect(lasso(items, -1, -1, 1, 3)).toEqual([1, 5]);
    expect(lasso(items, -1, -1, 5, 9)).toEqual([1, 5, 2, 6, 3, 7, 4, 8]);
    // slightly uneven heights still count as one row
    const wobbly = [{ fixture: 11, x: 0, y: 0.2 }, { fixture: 12, x: 1.5, y: 0 }, { fixture: 13, x: 3, y: 0.4 }];
    expect(lasso(wobbly, -1, -1, 4, 1)).toEqual([11, 12, 13]);
  });
  it('2D lasso cells and grid', () => {
    const items = [1, 2, 3, 4].map((f) => ({ fixture: f, x: ((f - 1) % 2) * 1.5, y: f > 2 ? 1.5 : 0 }));
    expect(lassoCells(items, -1, -1, 3, 2)).toEqual([{ fixture: 1, x: 0, y: 0 }, { fixture: 2, x: 1, y: 0 }, { fixture: 3, x: 0, y: 1 }, { fixture: 4, x: 1, y: 1 }]);
    // dragged right to left: mirrored, first picked is column 0
    expect(lassoCells(items, 3, -1, -1, 2)[0]).toEqual({ fixture: 2, x: 0, y: 0 });
    expect(gridAfterLasso([], lassoCells(items, -1, -1, 3, 2))).toEqual([[1, 0, 0], [2, 1, 0], [3, 0, 1], [4, 1, 1]]);
    // one row stays the engine's plain grid
    expect(gridAfterLasso([], lassoCells(items, -1, -1, 3, 0.5))).toBeNull();
    // added below what is selected
    expect(gridAfterLasso([[9, 0, 0]], lassoCells(items, -1, -1, 3, 0.5))).toEqual([[9, 0, 0], [1, 0, 1], [2, 1, 1]]);
  });
  it('title skips the default name', () => {
    expect(layoutTitle({ id: 1, name: 'Layout 1', items: [] })).toBe('Layout 1');
    expect(layoutTitle({ id: 2, name: 'Stage', items: [] })).toBe('Layout 2 Stage');
  });
});

import { sameLayouts, containsBox } from './layouts';
describe('sameLayouts / containsBox', () => {
  it('ignores item order', () => {
    const a = [{ id: 1, name: 'A', items: [{ fixture: 1, x: 0, y: 0 }, { fixture: 2, x: 1, y: 0 }] }];
    const b = [{ id: 1, name: 'A', items: [{ fixture: 2, x: 1, y: 0 }, { fixture: 1, x: 0, y: 0 }] }];
    expect(sameLayouts(a, b)).toBe(true);
    expect(sameLayouts(a, [{ ...b[0], items: [{ fixture: 1, x: 0.5, y: 0 }, b[0].items[0]] }])).toBe(false);
  });
  it('contains', () => {
    expect(containsBox({ x: 0, y: 0, w: 8, h: 5 }, { x: 0, y: 0, w: 8, h: 5 })).toBe(true);
    expect(containsBox({ x: 0, y: 0, w: 8, h: 5 }, { x: 0, y: 0, w: 9, h: 5 })).toBe(false);
  });
});

describe('circle', () => {
  it('keeps every fixture on the circle (no grid snap)', () => {
    const c = arrange('circle', [11, 12, 13, 14, 15, 16, 17, 18, 19], 1, 1);
    const cx = c.reduce((s, i) => s + i.x, 0) / 9, cy = c.reduce((s, i) => s + i.y, 0) / 9;
    const rs = c.map((i) => Math.hypot(i.x - cx, i.y - cy));
    expect(Math.max(...rs) - Math.min(...rs)).toBeLessThan(0.05);
    expect(c[0].y).toBeLessThan(c[1].y); // first one at the top
  });
});

describe('buskingGrid', () => {
  it('makes a row per group: name, round preset elements, release', () => {
    const l = { id: 1, name: 'B', items: [{ e: 4, x: 0, y: 0 }] };
    const g = buskingGrid(l, [2, 3], ['4.1', '4.2'], 'color');
    expect(g).toHaveLength(8);
    expect(g[0]).toMatchObject({ e: 5, obj: { kind: 'group', id: 2 } });
    expect(g[1]).toMatchObject({ obj: { kind: 'preset', id: '4.1', group: 2 }, shape: 'round' });
    expect(g[3]).toMatchObject({ obj: { kind: 'group', id: 2 }, action: 'release', release: 'color' });
    expect(g[5].y).toBeGreaterThan(g[1].y);
    expect(objWords(g[1].obj!)).toBe('Group 2 At Preset 4.1');
    expect(buskingGrid(l, [2], ['4.1'], null)).toHaveLength(2);
  });
});

describe('cueRow', () => {
  it('puts the sequence then one element per cue', () => {
    const r = cueRow({ id: 1, name: 'x', items: [] }, 5, [1, 2, 2.5]);
    expect(r.map((i) => i.obj)).toEqual([{ kind: 'sequence', id: 5 }, { kind: 'cue', id: '5.1' }, { kind: 'cue', id: '5.2' }, { kind: 'cue', id: '5.2.5' }]);
    expect(cueRef('5.2.5')).toEqual({ seq: 5, cue: 2.5 });
    expect(objWords({ kind: 'cue', id: '5.2.5' })).toBe('Sequence 5 Cue 2.5');
  });
});
