import { describe, expect, it } from 'vitest';
import { isOpen, readOpen, summary, toggle, writeOpen } from './fold';

describe('fold', () => {
  it('reads and writes the window setting', () => {
    expect(readOpen(undefined)).toEqual(new Set());
    expect(readOpen('all')).toBe('all');
    expect(readOpen('302,301')).toEqual(new Set([301, 302]));
    expect(readOpen(301)).toEqual(new Set([301]));
    expect(writeOpen(new Set([302, 301]))).toBe('301,302');
    expect(writeOpen('all')).toBe('all');
  });
  it('toggles one fixture, also out of "all"', () => {
    const one = toggle(new Set(), 301, [301, 302]);
    expect(isOpen(one, 301)).toBe(true);
    expect(isOpen(one, 302)).toBe(false);
    expect(toggle(one, 302, [301, 302])).toBe('all');
    expect(toggle('all', 301, [301, 302])).toEqual(new Set([302]));
    expect(toggle(one, 301, [301, 302])).toEqual(new Set());
  });
  it('sums up cell values', () => {
    const t = (v: number) => String(Math.round(v * 100));
    expect(summary([0.5, 0.5, undefined], t)).toBe('50');
    expect(summary([0, 1, 0.5], t)).toBe('0–100');
    expect(summary([undefined], t)).toBe('');
  });
});
