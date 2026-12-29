import { describe, expect, it } from 'vitest';
import { arrange, gridAfterLasso, lasso, lassoCells, layoutTitle, look, place, readLayouts } from './layouts';
import { behindFirst, hollow, nearest, onGrid, resize, sizeOf, cueRef, duplicate, fitName, fromStage, objWords, type LayoutItem } from './layouts';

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

describe('cue ids', () => {
  it('splits Sequence.Cue', () => {
    expect(cueRef('5.2.5')).toEqual({ seq: 5, cue: 2.5 });
    expect(objWords({ kind: 'cue', id: '5.2.5' })).toBe('Sequence 5 Cue 2.5');
  });
});

describe('duplicate', () => {
  it('copies elements (not fixtures) right of the originals with new numbers', () => {
    const l = { id: 1, name: 'x', items: [{ fixture: 1, x: 0, y: 0 }, { e: 2, x: 1, y: 0, obj: { kind: 'group' as const, id: 3 }, grid: { id: 1, row: 0 } }, { e: 5, x: 3, y: 0, text: 'T' }] };
    const d = duplicate(l, l.items);
    expect(d.map((i) => i.e)).toEqual([6, 7]);
    expect(d[0]).toMatchObject({ obj: { kind: 'group', id: 3 } });
    expect(d[0].grid).toBeUndefined();
    expect(d[0].x).toBeGreaterThan(4);
    expect(d[1].x - d[0].x).toBe(2);
  });
});

describe('fitName', () => {
  it('keeps, shrinks, wraps, then cuts', () => {
    expect(fitName('RGB', 2, 0.3)).toEqual({ lines: ['RGB'], size: 0.3 });
    expect(fitName('Dimmers1234', 1.7, 0.3).lines).toEqual(['Dimmers1234']);
    expect(fitName('Dimmer wave fast', 1.7, 0.3).lines).toEqual(['Dimmer wave', 'fast']);
    // A small square: shrink before breaking a word.
    expect(fitName('Magic', 0.7, 0.3).lines).toEqual(['Magic']);
    expect(fitName('Red + Half', 0.7, 0.3).lines).toEqual(['Red +', 'Half']);
    const l = fitName('A very long name that never fits here', 1.7, 0.3).lines;
    expect(l).toHaveLength(2);
    expect(l[1].endsWith('…')).toBe(true);
  });
});

import { snapMove } from './layouts';
describe('snapMove', () => {
  const f = (x: number, y: number) => ({ fixture: x * 100 + y, x, y });
  it('lines up an edge with another element of a different size (guide drawn)', () => {
    // A 1.5 square at y 4 (top 3.25) and a 1 x 1 fixture dragged near its top edge.
    const sq = { e: 1, obj: { kind: 'group' as const, id: 1 }, shape: 'square' as const, x: 5, y: 4 };
    const r = snapMove([f(1, 1)], [sq], 2, 2.8, 0.5, 0.2);
    expect(1 + r.dy - 0.5).toBeCloseTo(3.25); // top edges meet
    expect(r.guides).toEqual([expect.objectContaining({ axis: 'y', at: 3.25 })]);
  });
  it('snaps to the grid when nothing is close', () => {
    const r = snapMove([f(1, 1)], [], 1.13, 0.9, 0.5, 0.1);
    expect(r).toEqual({ dx: 1, dy: 1, guides: [] });
  });
  it('a small tile can put its edge on the grid, not only its centre', () => {
    const s = { fixture: 1, tile: 's' as const, x: 0, y: 0, w: 0.75, h: 0.75 };
    const r = snapMove([s], [], 1.36, 0, 0.5, 0.05);
    expect(r.dx).toBeCloseTo(1.375); // left edge 1.0
  });
  it('moves a block as one: offsets inside it stay', () => {
    const r = snapMove([f(1, 1), { fixture: 9, x: 2.3, y: 1.2 }], [], 0.6, 0, 0.5, 0.05);
    expect(r.dx).toBeCloseTo(0.5);
  });
});

describe('copyElements (Copy Layout 1.3 Thru 1.8 At Layout 2)', () => {
  const g = { kind: 'group' as const, id: 1 };
  it('numbers copies after the target, keeps spots and drops grid places', async () => {
    const { copyElements } = await import('./layouts');
    const to = { id: 2, name: '', items: [{ e: 4, obj: g, x: 20, y: 20 }] };
    const r = copyElements(to, [{ e: 1, obj: g, x: 1, y: 1, into: '9', grid: { id: 1, row: 0 } }, { e: 2, obj: g, x: 4, y: 1 }]);
    expect(r.layout.items.slice(1)).toEqual([{ e: 5, obj: g, x: 1, y: 1, into: '9' }, { e: 6, obj: g, x: 4, y: 1 }]);
    expect(r.keys).toEqual(['e5', 'e6']);
  });
  it('moves the block below when it would cover elements, and skips fixtures already there', async () => {
    const { copyElements } = await import('./layouts');
    const to = { id: 2, name: '', items: [{ e: 1, obj: g, x: 1, y: 1 }, { fixture: 7, x: 5, y: 5 }] };
    const r = copyElements(to, [{ e: 1, obj: g, x: 1, y: 1 }, { e: 2, obj: g, x: 1, y: 3 }, { fixture: 7, x: 0, y: 0 }]);
    const made = r.layout.items.slice(2);
    expect(made.map((i) => i.e)).toEqual([2, 3]);
    expect(made[1].y - made[0].y).toBe(2);
    expect(made[0].y).toBeGreaterThan(5);
  });
});

describe('From stage (3D)', () => {
  it('lays fixtures out as seen from above, upstage on top, without overlap', () => {
    const at: Record<number, [number, number, number]> = { 1: [-0.5, 0, 4], 2: [0.5, 0, 4], 3: [0, 2, 5] };
    const items = [1, 2, 3, 4].map((f) => ({ fixture: f, x: f, y: 1 })) as LayoutItem[];
    const r = fromStage(items, (f) => at[Number(f)]);
    expect(r.map((i) => i.fixture)).toEqual([1, 2, 3]);
    expect(r[1].x - r[0].x).toBeGreaterThanOrEqual(1.5);
    expect(r[2].y).toBeLessThan(r[0].y);
  });
});

describe('boxes and resizing', () => {
  const box: LayoutItem = { e: 1, x: 5, y: 5, w: 6, h: 4 };
  const g: LayoutItem = { e: 2, obj: { kind: 'group', id: 1 }, x: 5, y: 5 };
  it('a box goes behind what it holds, a small label stays in front', () => {
    const label: LayoutItem = { e: 3, x: 5, y: 5, w: 0.5, h: 0.5, color: '#000' };
    expect(behindFirst([g, label, box]).map((i) => i.e)).toEqual([1, 2, 3]);
  });
  it('a see-through box is pressed by its line only; live not at all', () => {
    expect(hollow(box)).toBe(true);
    expect(hollow({ ...box, color: '#111' })).toBe(false);
    expect(nearest([box], { x: 5, y: 5 }, 0.4)).toBe(-1);
    expect(nearest([box], { x: 2.1, y: 5 }, 0.4)).toBe(0);
    expect(nearest([box], { x: 2.1, y: 5 }, 0.4, true)).toBe(-1);
    expect(nearest([box, g], { x: 5, y: 5 }, 0.4)).toBe(1);
    expect(nearest([{ ...box, rot: 90 }], { x: 5, y: 8 }, 0.4)).toBe(0);
  });
  it('resize keeps the opposite side and lands on the grid', () => {
    const { item } = resize(box, 1, 1, 1.1, -0.9, [], 0.5, 0.1);
    expect(item).toMatchObject({ x: 5.5, y: 4.5, w: 7, h: 3 });
    expect(resize(box, -1, 0, 100, 0, [], 0.5, 0.1).item.w).toBe(0.25);
  });
  it('resize meets another edge, and keeps squares square', () => {
    const s = resize(box, 1, 0, 1.2, 0, [{ e: 9, x: 10.3, y: 5, w: 2, h: 1 }], 0.5, 0.2);
    expect(s.item.x + s.item.w! / 2).toBeCloseTo(9.3);
    expect(s.guides).toHaveLength(1);
    expect(resize({ e: 4, x: 0, y: 0, shape: 'square', w: 2 }, 1, 1, 1, 0.2, [], 0.5, 0.1).item).toMatchObject({ w: 3, h: 3, x: 0.5, y: 0.5 });
  });
  it('a turned element grows along its own side', () => {
    expect(resize({ ...box, rot: 90 }, 1, 0, 0, 2, [], 0.5, 0.1).item).toMatchObject({ x: 5, y: 6, w: 8, h: 4 });
  });
});

describe('grid fit', () => {
  const sq = (tile: 's' | 'm' | 'l', x: number, y: number) => ({ e: 1, obj: { kind: 'group' as const, id: 1 }, shape: 'square' as const, tile, x, y });
  it('squares of every size fit the default snap grid', () => {
    for (const t of ['s', 'm', 'l'] as const) { const { w, h } = sizeOf(sq(t, 0, 0)); expect(w).toBe(h); expect(w % 0.5).toBe(0); }
  });
  it('onGrid puts both edges on the grid, and leaves an element there alone', () => {
    const a = onGrid(sq('l', 1.13, 2.4));
    expect(a).toMatchObject({ x: 1, y: 2.5 });
    expect(onGrid(a)).toEqual(a);
    expect(onGrid(sq('s', 0.7, 0.7), 1)).toMatchObject({ x: 0.5, y: 0.5 });
  });
});
