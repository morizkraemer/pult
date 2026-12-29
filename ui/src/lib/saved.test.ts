import { describe, expect, it } from 'vitest';
import { findSaved, readSaved, sameSettings, savedKey, windowScope, withSaved, withoutSaved } from './saved';

describe('saved settings', () => {
  const list = withSaved(withSaved([], 'Numbers', { mode: 'own', keys: '1,2' }), 'Full', { mode: 'full' });

  it('saves new ones at the end and over the same name', () => {
    expect(list.map((s) => s.name)).toEqual(['Numbers', 'Full']);
    const over = withSaved(list, ' numbers ', { mode: 'own', keys: '3' });
    expect(over).toEqual([{ name: 'numbers', settings: { mode: 'own', keys: '3' } }, list[1]]);
  });
  it('keeps a copy, not the live settings', () => {
    const live = { mode: 'own' };
    const l = withSaved([], 'A', live);
    live.mode = 'full';
    expect(findSaved(l, 'a')?.settings).toEqual({ mode: 'own' });
  });
  it('deletes by name', () => expect(withoutSaved(list, 'full').map((s) => s.name)).toEqual(['Numbers']));
  it('reads one list per window type and skips broken entries', () => {
    const ui = { [savedKey(windowScope('clock'))]: [list[0], null, { name: 'x' }, 3], [savedKey(windowScope('stage-3d'))]: 'no' };
    expect(readSaved(ui, windowScope('clock'))).toEqual([list[0]]);
    expect(readSaved(ui, windowScope('stage-3d'))).toEqual([]);
    expect(readSaved(undefined, windowScope('clock'))).toEqual([]);
  });
  it('compares settings with defaults filled in', () => {
    expect(sameSettings({ beam: 100 }, {}, { beam: 100 })).toBe(true);
    expect(sameSettings({ beam: 60 }, {}, { beam: 100 })).toBe(false);
    expect(sameSettings({ cam: '1' }, { cam: '2' })).toBe(false);
  });
});
