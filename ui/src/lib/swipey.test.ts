import { describe, expect, it } from 'vitest';
import { enabled, keyAt, place, CELL, type SwipeTarget } from './swipey.svelte';

const t = (o: Partial<SwipeTarget> = {}): SwipeTarget => ({ words: 'Group 9', name: 'Front wash', empty: false, ...o });

describe('Swipey keys', () => {
  it('pick by compass direction; the middle picks nothing', () => {
    expect(keyAt(0, 0)).toBe(null);
    expect(keyAt(0, -CELL.h)).toBe('store');
    expect(keyAt(0, 400)).toBe('delete');
    expect(keyAt(CELL.w, 0)).toBe('label');
    expect(keyAt(-500, -500)).toBe('assign');
    expect(keyAt(CELL.w, CELL.h)).toBe('settings');
  });
  it('an empty slot only stores; the rest depends on the object', () => {
    expect(enabled(t({ empty: true }), 'store')).toBe(true);
    expect(enabled(t({ empty: true }), 'label')).toBe(false);
    expect(enabled(t(), 'delete')).toBe(true);
    expect(enabled(t(), 'assign')).toBe(false);
    expect(enabled(t({ assignable: true }), 'assign')).toBe(true);
    expect(enabled(t(), 'edit')).toBe(false);
    expect(enabled(t({ edit: () => {} }), 'edit')).toBe(true);
    expect(enabled(t({ noMove: 'running' }), 'move')).toBe(false);
  });
  it('the block stays on screen', () => {
    const p = place(10, 10, 1280, 800);
    expect(p.x).toBeGreaterThan(CELL.w);
    expect(p.y).toBeGreaterThan(CELL.h);
    expect(place(640, 400, 1280, 800)).toEqual({ x: 640, y: 400 });
  });
});
