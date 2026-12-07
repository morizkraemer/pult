import { describe, expect, it } from 'vitest';
import { arrange, lasso, look, place, readLayouts } from './layouts';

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
});
