import { describe, expect, it } from 'vitest';
import { cellAt, cellBounds, fit, moveCell, PH, PW, zoomAt } from './selGrid';

describe('selection grid geometry', () => {
  it('fit shows all cells and cellAt finds them back', () => {
    const b = cellBounds([{ x: 0, y: 0 }, { x: 3, y: 1 }]);
    expect(b).toEqual({ x0: 0, y0: 0, x1: 4, y1: 2 });
    const v = fit(b, 600, 300);
    expect(v.z).toBeLessThanOrEqual(1.25);
    expect(cellAt(v, v.x + 3.5 * PW * v.z, v.y + 1.5 * PH * v.z)).toEqual({ x: 3, y: 1 });
  });
  it('zoom keeps the point under the pointer', () => {
    const v = { z: 1, x: 10, y: 20 };
    const before = cellAt(v, 200, 100);
    expect(cellAt(zoomAt(v, 1.7, 200, 100), 200, 100)).toEqual(before);
  });
  it('Setup move swaps with the fixture already there', () => {
    expect(moveCell([[1, 0, 0], [2, 1, 0]], 1, { x: 1, y: 0 })).toEqual([[1, 1, 0], [2, 0, 0]]);
    expect(moveCell([[1, 0, 0]], 1, { x: -2, y: 3 })).toEqual([[1, -2, 3]]);
  });
});
