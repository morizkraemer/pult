import { describe, expect, it } from 'vitest';
import { menuMarks, menuOrder, menuSortable, menuSteps, nextEntry, menuStays } from './layoutMenu';
import type { ElemAction, ElemObjKind, LayoutItem } from './layouts';
import type { StoredMatricks } from './matricksState.svelte';
import { NO_MATRICKS, type Show } from './types';

const preset = (id: number, kind: string, values: Record<string, number>, to?: Record<string, number>) =>
  ({ id, number: id, name: '', kind, content: { id: 0, name: '', steps: [{ values }, ...(to ? [{ values: to }] : [])], bpm: 60, timing: 2 } });
const show = {
  presets: [preset(1, 'color', { ColorR: 1 }), preset(2, 'color', { ColorWheel: 0.2 }), preset(3, 'dimmer', { Dimmer: 1 }),
    preset(4, 'dimmer', { Dimmer: 0 }, { Dimmer: 1 }), preset(5, 'color', { ColorR: 0 }, { ColorR: 1 }), preset(6, 'all', { Dimmer: 1, ColorR: 1 })],
  sequences: [{ id: 1, exclusive_group: 1 }, { id: 2, exclusive_group: 1 }, { id: 3 }],
} as unknown as Show;
const mx = (id: number, x: object): StoredMatricks => ({ id, name: '', matricks: { ...NO_MATRICKS, x: { ...NO_MATRICKS.x, ...x } } });
const pool = [mx(1, { fade: [0, 1] }), mx(2, { fade: [0, 2] }), mx(3, { wings: 2 }), mx(4, {})];
const stays = (kind: ElemObjKind, menu: (number | string)[], action?: ElemAction, more: Partial<LayoutItem> = {}) =>
  menuStays({ e: 1, x: 0, y: 0, obj: { kind, id: menu[0] }, menu, action, ...(action === 'into' ? { into: '20' } : {}), ...more }, show, pool);

describe('layout menu: a pick closes the list only when the entries replace each other', () => {
  it('groups add up, unless Overwrite', () => {
    expect(stays('group', [1, 2], 'into')).toBe(true);
    expect(stays('group', [1, 2])).toBe(true);
    expect(stays('group', [1, 2], 'into', { intoMode: 'overwrite' })).toBe(false);
  });
  it('presets: same feature closes, different features stay', () => {
    expect(stays('preset', ['4.1', '4.2'], 'into')).toBe(false);
    expect(stays('preset', ['4.1', '4.2'])).toBe(false);
    expect(stays('preset', ['4.1', '4.2', '1.3'], 'into')).toBe(true);
    expect(stays('preset', ['1.4', '4.5'])).toBe(true);
    expect(stays('preset', ['1.4', '4.5'], 'into')).toBe(false); // the target holds one phaser
  });
  it('MAtricks: fades close, Fade with Wings stays, plain ones do not count', () => {
    expect(stays('matricks', [1, 2], 'into')).toBe(false);
    expect(stays('matricks', [1, 2, 4], 'into')).toBe(false);
    expect(stays('matricks', [1, 3], 'into')).toBe(true);
    expect(stays('matricks', [1, 3])).toBe(false);
  });
  it('marks name what replaces each other, only in mixed menus', () => {
    const sec = (kind: ElemObjKind, menu: (number | string)[], action?: ElemAction) => {
      const m = menuMarks({ e: 1, x: 0, y: 0, obj: { kind, id: menu[0] }, menu, action, into: '20' }, show, pool);
      return [...m.values()].map((x) => x.names.join(' + '));
    };
    expect(sec('preset', ['4.1', '1.3', '4.2'])).toEqual(['Color', '', 'Color']);
    expect(sec('preset', ['4.1', '4.2'])).toEqual([]);
    expect(sec('preset', ['4.1', '1.3'])).toEqual(['', '']); // one of each: nothing to tell apart
    expect(sec('matricks', [1, 2, 3], 'into')).toEqual(['Fade', 'Fade', '']);
    expect(sec('group', [1, 2], 'into')).toEqual(['', '']);
    expect(sec('sequence', [1, 2, 3], 'toggle')).toEqual(['Exclusive group 1', 'Exclusive group 1', '']);
  });
  it('order by category: own order inside each, several categories later, empty last', () => {
    const of = (kind: ElemObjKind, menu: (number | string)[], more: Partial<LayoutItem> = {}): LayoutItem =>
      ({ e: 1, x: 0, y: 0, obj: { kind, id: menu[0] }, menu, action: 'into', into: '20', ...more });
    const by = { menuSort: 'category' as const };
    const menu = ['21.6', '4.2', '1.4', '4.1', '1.3'];
    expect(menuOrder(of('preset', menu), show, pool)).toEqual(menu);
    expect(menuOrder(of('preset', menu, by), show, pool)).toEqual(['1.4', '1.3', '4.2', '4.1', '21.6']);
    expect(menuOrder(of('matricks', [4, 1, 3, 2], by), show, pool)).toEqual([1, 2, 3, 4]);
    expect(menuSortable(of('preset', menu), show, pool)).toBe(true);
    expect(menuSortable(of('preset', ['4.1', '4.2']), show, pool)).toBe(false);
    expect(menuSortable(of('group', [1, 2]), show, pool)).toBe(false);
  });
  it('Next entry: only one-at-a-time menus that show what is on', () => {
    const steps = (kind: ElemObjKind, menu: (number | string)[], action?: ElemAction) => menuSteps({ e: 1, x: 0, y: 0, obj: { kind, id: menu[0] }, menu, action, into: '20' }, show, pool);
    expect(steps('preset', ['4.1', '4.2'], 'into')).toBe(true);
    expect(steps('preset', ['4.1', '1.3'], 'into')).toBe(false);
    expect(steps('preset', ['4.1', '4.2'])).toBe(false);
    expect(steps('matricks', [1, 2], 'into')).toBe(true);
    expect(steps('cue', ['1.1', '1.2'])).toBe(true);
    expect(steps('cue', ['1.1', '1.2'], 'load')).toBe(false);
    expect(steps('sequence', [1, 2], 'toggle')).toBe(true);
    expect(steps('sequence', [1, 2], 'off')).toBe(false);
    expect(steps('sequence', [1], 'goto')).toBe(true);
    expect(steps('view', [1, 2])).toBe(false);
  });
  it('Next entry: after the lit one, around, past lit ones, on from a step still on its way', () => {
    const l = (...on: string[]) => ['a', 'b', 'c'].map((words) => ({ words, on: on.includes(words) }));
    expect(nextEntry(l())).toBe('a');
    expect(nextEntry(l('a'))).toBe('b');
    expect(nextEntry(l('c'))).toBe('a');
    expect(nextEntry(l('a', 'b'))).toBe('c');
    expect(nextEntry(l('a', 'b', 'c'))).toBeUndefined();
    expect(nextEntry(l('a'), 'b')).toBe('c');
    expect(nextEntry([])).toBeUndefined();
    // Copy into menus: Off (no words) is the last step.
    const off = (on?: string) => [...l(...(on ? [on] : [])), { words: '', on: !on }];
    expect(nextEntry(off('b'))).toBe('c');
    expect(nextEntry(off('c'))).toBe('');
    expect(nextEntry(off())).toBe('a');
    expect(nextEntry(off('b'), 'c')).toBe('');
    expect(nextEntry(off('c'), '')).toBe('a');
    // Backwards: the same list the other way round.
    expect(nextEntry(off('b').reverse())).toBe('a');
    expect(nextEntry(off('a').reverse())).toBe('');
    expect(nextEntry(off().reverse())).toBe('c');
  });
  it('cues, sequences, views, macros', () => {
    expect(stays('cue', ['1.1', '1.2'])).toBe(false);
    expect(stays('cue', ['1.1', '2.1'])).toBe(true);
    expect(stays('sequence', [1, 3], 'toggle')).toBe(true);
    expect(stays('sequence', [1, 2], 'toggle')).toBe(false);
    expect(stays('sequence', [1, 3])).toBe(false);
    expect(stays('view', [1, 2])).toBe(false);
    expect(stays('macro', [1, 2])).toBe(false);
  });
});
