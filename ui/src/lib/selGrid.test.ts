import { describe, expect, it } from 'vitest';
import { cellAt, cellBounds, cellTiles, fit, gridLines, PH, PW, zoomAt } from './selGrid';

describe('selection grid geometry', () => {
  it('fit shows all cells and cellAt finds them back', () => {
    const b = cellBounds([{ x: 0, y: 0 }, { x: 3, y: 1 }]);
    expect(b).toEqual({ x0: 0, y0: 0, x1: 4, y1: 2 });
    const v = fit(b, 600, 300);
    expect(v.z).toBeLessThanOrEqual(1.25);
    expect(cellAt(v, v.x + 3.5 * PW * v.z, v.y + 1.5 * PH * v.z)).toEqual({ x: 3, y: 1 });
  });
  it('fit starts at the top left, or in the middle when there is no room', () => {
    const v = fit({ x0: 0, y0: 0, x1: 4, y1: 2 }, 1000, 800);
    expect([v.x, v.y]).toEqual([1.25 * PW * v.z, 1.25 * PH * v.z]);
    const t = fit({ x0: 0, y0: 0, x1: 20, y1: 1 }, 600, 300);
    expect(t.x).toBeCloseTo(12);
  });
  it('zoom keeps the point under the pointer', () => {
    const v = { z: 1, x: 10, y: 20 };
    const before = cellAt(v, 200, 100);
    expect(cellAt(zoomAt(v, 1.7, 200, 100), 200, 100)).toEqual(before);
  });
  it('draws the lines between cells that are in view', () => {
    expect(gridLines({ z: 1, x: 2, y: 2 }, 2 * PW, PH)).toBe(`M0.5 0V${PH}M${PW}.5 0V${PH}M${2 * PW}.5 0V${PH}M0 0.5H${2 * PW}M0 ${PH}.5H${2 * PW}`);
    expect(gridLines({ z: 0.05, x: 0, y: 0 }, 500, 300)).toBe('');
  });
  it('lists the fixtures of a shared cell', () => {
    const text = (n: number) => cellTiles(Array.from({ length: n }, (_, k) => 401 + k)).map((r) => r.map((t) => t.text.join('/')).join(' '));
    expect(text(2)).toEqual(['401', '402']);
    expect(text(8)).toEqual(['401 402', '403 404', '405 406', '407 408']);
    expect(text(40)).toEqual(['401 402/…/440/40 fixtures']);
  });
});
