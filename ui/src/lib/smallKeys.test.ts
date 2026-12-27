import { describe, expect, it, vi } from 'vitest';
vi.mock('./engine.svelte', () => ({ engine: { fire: () => {}, snap: null } }));
import { COMMAND_KEYS } from './commandKeys';
import { DIGITS, pickedKeys, placeKeys, toggleKeys, type Placement } from './smallKeys';

const ok = (p: Placement | null, keys: string[]) => {
  expect(p).not.toBeNull();
  expect(p!.keys.map((k) => k.l).sort()).toEqual([...keys].sort());
  const used = new Set<string>();
  for (const k of p!.keys) for (let i = 0; i < k.w; i++) {
    expect(k.x + i).toBeLessThan(p!.cols);
    expect(k.y).toBeLessThan(p!.rows);
    expect(used.has(`${k.x + i},${k.y}`)).toBe(false);
    used.add(`${k.x + i},${k.y}`);
  }
};

describe('keys of a Command keys window', () => {
  it('reads and switches the picked keys in keypad order', () => {
    expect(pickedKeys({ keys: 'Clear,Store,Nope' })).toEqual(['Store', 'Clear']);
    expect(pickedKeys(undefined)).toEqual([]);
    expect(toggleKeys(['Store', 'Clear'], ['Store'])).toBe('Clear');
    expect(toggleKeys(['7'], ['7', '8'])).toBe('7,8');
  });
  it('places every picked key once, without overlaps, at any shape', () => {
    const picks = [['Clear'], ['Store', 'Clear', 'Please'], [...DIGITS, 'Please'], ['Store', 'Update', 'Clear', 'Thru', 'At', 'Please', ...DIGITS]];
    for (const p of picks) for (const [w, h] of [[190, 170], [260, 260], [530, 170], [600, 360]]) ok(placeKeys(p, w, h), p);
  });
  it('keeps the number pad shape', () => {
    const p = placeKeys([...DIGITS, 'Please'], 190, 220)!;
    const at = (l: string) => p.keys.find((k) => k.l === l)!;
    expect([p.cols, p.rows]).toEqual([3, 5]);
    expect(at('0')).toMatchObject({ x: 0, w: 2 });
    expect(at('.')).toMatchObject({ x: 2, y: at('0').y });
  });
  it('puts everything in one row when the window is one row high', () => {
    for (const p of [['Store', 'Update', 'Clear', 'Please'], ['Store', 'Please', ...DIGITS]]) {
      const r = placeKeys(p, 770, 36)!;
      ok(r, p);
      expect(r.rows).toBe(1);
    }
  });
  it('still places every key when they get tiny', () => {
    const all = COMMAND_KEYS.map((k) => k.l);
    ok(placeKeys(all, 260, 160), all);
    expect(placeKeys([], 260, 160)).toBeNull();
  });
});
