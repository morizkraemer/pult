import { describe, expect, it } from 'vitest';
import { cells, enabled, keyAt, place, CELL, type SwipeTarget } from './swipey.svelte';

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
  it('an empty slot takes Store and Edit (MA3); the rest depends on the object', () => {
    expect(enabled(t({ empty: true }), 'store')).toBe(true);
    expect(enabled(t({ empty: true }), 'edit')).toBe(true);
    expect(enabled(t({ empty: true }), 'label')).toBe(false);
    expect(enabled(t(), 'delete')).toBe(true);
    expect(enabled(t(), 'assign')).toBe(false);
    expect(enabled(t({ assignable: true }), 'assign')).toBe(true);
    expect(enabled(t(), 'edit')).toBe(false);
    expect(enabled(t({ edit: true }), 'edit')).toBe(true);
    expect(enabled(t({ noMove: 'running' }), 'move')).toBe(false);
  });
  it('the block stays on screen', () => {
    const p = place(10, 10, 1280, 800);
    expect(p.x).toBeGreaterThan(CELL.w);
    expect(p.y).toBeGreaterThan(CELL.h);
    expect(place(640, 400, 1280, 800)).toEqual({ x: 640, y: 400 });
  });
  it('a caller can bring its own keys, in compass order', () => {
    let ran = '';
    const c = cells(t({ keys: [null, { label: 'Fine', run: () => (ran = 'fine') }, null, { label: 'Off', run: () => {}, danger: true }, { label: 'Calc', run: () => {}, off: true }] }));
    expect(c.length).toBe(9);
    expect(c[4]).toBe(null);
    expect(c[1]?.label).toBe('Fine');
    expect(c[3]?.danger).toBe(true);
    expect(c[5]?.enabled).toBe(false);
    expect(c[8]).toBe(null);
    c[1]!.run();
    expect(ran).toBe('fine');
    expect(cells(t()).filter(Boolean).length).toBe(8);
  });
});
