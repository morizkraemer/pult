import { describe, expect, it } from 'vitest';
import { lineFan, matricksText, isOff } from './recipe';
import type { CueLine, Show } from './types';

const show = { groups: [{ id: 1, name: 'RGB', fixtures: [11, 12, 13, 14] }] } as unknown as Show;
const line = (m: CueLine['matricks'], timing?: CueLine['timing']): CueLine =>
  ({ target: { group: 1 }, content: { preset: 2 }, matricks: m, timing });

describe('recipe lines', () => {
  it('fans delay over the group (same as Rust CueLine::live)', () => {
    expect(lineFan(show, line({ delay: [0, 3] })).map((r) => r.delay)).toEqual([0, 1, 2, 3]);
    expect(lineFan(show, line({ wings: 2, delay: [0, 2] } as never)).map((r) => r.delay)).toEqual([0, 2, 2, 0]);
  });
  it('counts along the grid the group was stored with, as cooked', () => {
    const grid: [number, number][] = [[0, 0], [1, 0], [0, 1], [1, 1]];
    const square = { groups: [{ id: 1, name: 'RGB', fixtures: [11, 12, 13, 14], grid }] } as unknown as Show;
    const l = line({ delay: [0, 3] });
    expect(lineFan(square, l).map((r) => r.delay)).toEqual([0, 3, 0, 3]);
    expect(lineFan(square, { ...l, cooked: { from: { target: l.target }, fixtures: [11, 12, 13, 14] } }).map((r) => r.delay)).toEqual([0, 1, 2, 3]);
  });
  it('own fixture timing wins', () => {
    expect(lineFan(show, line({ fade: [0, 3] }, { '14': { fade: 9 } })).map((r) => r.fade)).toEqual([0, 1, 2, 9]);
  });
  it('text and off', () => {
    expect(matricksText({ wings: 2, delay: [0, 2] } as never)).toBe('Wings 2 · Delay 0 → 2');
    expect(isOff({ wings: 1 } as never)).toBe(true);
    expect(isOff({ blocks: 2 } as never)).toBe(false);
    expect(matricksText({ x: { block: 2, group: 0, wings: 3, width: 0, shuffle: 0, shift: 0, invert: false } })).toBe('Blocks 2 · Wings 3');
    expect(lineFan(show, line({ x: { block: 0, group: 0, wings: 2, width: 0, shuffle: 0, shift: 0, invert: false }, delay: [0, 2] })).map((r) => r.delay)).toEqual([0, 2, 2, 0]);
  });
});
