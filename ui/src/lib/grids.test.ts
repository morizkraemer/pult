import { describe, expect, it } from 'vitest';
import { buildGrid, emptyRecipe, putGrid, rowIds, thruIds, whatText, wordsObj, type PoolLists } from './grids';
import { readLayouts, sizeOf, type Layout } from './layouts';

const lists: PoolLists = (w) =>
  w.kind === 'group' ? [1, 2, 3].map((id) => ({ id, name: `G${id}` }))
  : w.kind === 'preset' ? [1, 2, 3, 4].map((n) => ({ id: `${w.pool}.${n}`, name: `P${n}` }))
  : w.kind === 'cue' ? [1, 2].map((n) => ({ id: `${w.seq}.${n}`, name: '' })) : [];

describe('grid of elements', () => {
  const l: Layout = { id: 1, name: 'L', items: [{ e: 3, x: 0, y: 0 }] };
  const r = { ...emptyRecipe(1, 0, 2), rows: [
    { label: 'WHO', what: { kind: 'group' as const, ids: [3, 1] }, action: 'into' as const, into: '20' },
    { label: 'COLOUR', what: { kind: 'preset' as const, pool: 4, all: true, ids: [] }, shape: 'round' as const },
  ] };
  it('makes a label then one element per object, rows going down', () => {
    const g = buildGrid(l, r, lists);
    expect(g.map((i) => i.text ?? i.obj?.id)).toEqual(['WHO', 3, 1, 'COLOUR', '4.1', '4.2', '4.3', '4.4']);
    expect(g[0].e).toBe(4);
    expect(g[1]).toMatchObject({ action: 'into', into: '20', shape: 'square', grid: { id: 1, row: 0 } });
    expect(g[4]).toMatchObject({ shape: 'round' });
    expect(g[4].y).toBeGreaterThan(g[1].y);
    expect(g[2].x).toBeGreaterThan(g[1].x);
    expect(g[1].x - 1).toBeGreaterThanOrEqual(2); // after the label
  });
  it('keeps element numbers and own looks on Update grid, adds new objects', () => {
    const a = putGrid(l, r, lists).layout;
    const tweaked = { ...a, items: a.items.map((i) => (i.obj?.id === 1 ? { ...i, appearance: 7 } : i)) };
    const more: PoolLists = (w) => (w.kind === 'preset' ? [...lists(w), { id: '4.5', name: 'P5' }] : lists(w));
    const b = putGrid(tweaked, r, more, false).layout;
    const one = (lay: Layout, id: number | string) => lay.items.find((i) => i.obj?.id === id)!;
    expect(one(b, 1).e).toBe(one(a, 1).e);
    expect(one(b, 1).appearance).toBe(7);
    expect(one(b, '4.5')).toBeTruthy();
    expect(b.items.filter((i) => i.grid).length).toBe(a.items.filter((i) => i.grid).length + 1);
    expect(b.grids).toHaveLength(1);
    expect(readLayouts({ layouts: [b] })[0].grids).toHaveLength(1);
  });
  it('preset rows call on a group', () => {
    const g = buildGrid(l, { ...r, labels: false, rows: [{ what: { kind: 'preset', pool: 4, ids: ['4.2'] }, onGroup: 5 }] }, lists);
    expect(g).toEqual([expect.objectContaining({ obj: { kind: 'preset', id: '4.2', group: 5 } })]);
  });
  it('reads ticks, ranges and taps', () => {
    expect(rowIds({ kind: 'group', ids: [3, 9, 1] }, lists)).toEqual([3, 1]);
    const off = ['4.1', '4.2', '4.3', '4.4'];
    expect(thruIds('4.2 Thru 4.3', off)).toEqual(['4.2', '4.3']);
    expect(thruIds('1 thru 2 + 4', off)).toEqual(['4.1', '4.2', '4.4']);
    expect(thruIds('red', off)).toBeNull();
    expect(whatText({ kind: 'preset', ids: [] }, 'Color presets', ['4.1', '4.2', '4.3'])).toBe('Color presets · 4.1 – 4.3');
    expect(wordsObj('Preset 4.2')).toEqual({ kind: 'preset', id: '4.2', pool: 4 });
    expect(wordsObj('Sequence 3 Cue 2')).toEqual({ kind: 'cue', id: '3.2', seq: 3 });
    expect(wordsObj('MAtricks 2')).toEqual({ kind: 'matricks', id: 2 });
  });
});

describe('grid of elements on the snap grid', () => {
  it('puts every element\'s left and top edge on the snap grid, whatever the tile size', () => {
    const l: Layout = { id: 1, name: 'L', items: [] };
    const r = { ...emptyRecipe(1, 0.3, 1.1), tile: 's' as const, rows: [
      { label: 'A', what: { kind: 'group' as const, ids: [1, 2, 3] } },
      { what: { kind: 'preset' as const, pool: 4, all: true, ids: [] }, shape: 'round' as const, tile: 'l' as const },
    ] };
    for (const i of buildGrid(l, r, lists)) {
      const s = sizeOf(i);
      expect(((i.x - s.w / 2) / 0.5) % 1).toBeCloseTo(0);
    }
    const tops = buildGrid(l, r, lists).filter((i) => !i.text).map((i) => i.y - sizeOf(i).h / 2);
    for (const t of tops) expect(Math.abs(t * 2 - Math.round(t * 2))).toBeLessThan(1e-9);
  });
});
