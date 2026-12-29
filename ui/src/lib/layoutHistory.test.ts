import { describe, expect, it } from 'vitest';
import { LayoutHistory } from './layoutHistory.svelte';
import type { Layout, LayoutItem } from './layouts';

const el = (e: number, x: number, more = {}): LayoutItem => ({ e, x, y: 0, ...more });
const lay = (...items: LayoutItem[]): Layout => ({ id: 1, name: 'A', items });

describe('layout history', () => {
  it('goes back and forth, and an edit clears Redo', () => {
    const h = new LayoutHistory(), a = lay(el(1, 0)), b = lay(el(1, 1)), c = lay(el(1, 1), el(2, 5));
    expect(h.undo(a)).toBeUndefined();
    h.track([a], [b], 0); h.track([b], [c], 5000);
    expect(h.undo(c)).toEqual(b);
    expect(h.undo(b)).toEqual(a);
    expect(h.canUndo(1)).toBe(false);
    expect(h.redo(a)).toEqual(b);
    expect(h.canRedo(1)).toBe(true);
    h.track([b], [a], 9000);
    expect(h.canRedo(1)).toBe(false);
  });
  it('one encoder turn is one step, other edits are not', () => {
    const h = new LayoutHistory(), at = (x: number) => lay(el(1, x));
    for (let k = 0; k < 10; k++) h.track([at(k)], [at(k + 1)], k * 100);
    expect(h.undo(at(10))).toEqual(at(0));
    expect(h.canUndo(1)).toBe(false);
    h.track([at(0)], [at(1)], 3000); h.track([at(1)], [lay(el(1, 1, { rot: 15 }))], 3100);
    expect(h.undo(lay(el(1, 1, { rot: 15 })))).toEqual(at(1));
  });
  it('leaves what others changed since', () => {
    const h = new LayoutHistory();
    h.track([lay(el(1, 0), el(2, 0), el(3, 0))], [lay(el(1, 4), el(2, 0))], 0);
    // Element 2 moved and the layout was renamed elsewhere; keys come back in another order.
    const cur: Layout = { items: [{ y: 0, x: 4, e: 1 }, el(2, 9)], id: 1, name: 'B' };
    const back = h.undo(cur)!;
    expect(back.name).toBe('B');
    expect(back.items).toEqual([el(1, 0), el(2, 9), el(3, 0)]);
  });
  it('keeps layouts apart, forgets a deleted one, skips no-changes', () => {
    const h = new LayoutHistory(), a = lay(el(1, 0)), b = lay(el(1, 1)), two = { ...a, id: 2 };
    h.track([a, two], [b, two]);
    expect([h.canUndo(1), h.canUndo(2)]).toEqual([true, false]);
    h.track([b, two], [b, { ...two, items: [{ y: 0, x: 0, e: 1 }] }]);
    expect(h.canUndo(2)).toBe(false);
    h.track([b, two], [two]);
    expect(h.canUndo(1)).toBe(false);
  });
});
