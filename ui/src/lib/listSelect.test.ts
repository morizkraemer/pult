import { describe, expect, it } from 'vitest';
import { lassoRows, NO_MODS, prune, rangeChange, rangeOf, tapSel } from './listSelect';

const order = ['1', '2', '3', '4', '5'];

describe('list selection', () => {
  it('range follows the drag direction', () => {
    expect(rangeOf(order, '2', '4')).toEqual(['2', '3', '4']);
    expect(rangeOf(order, '4', '2')).toEqual(['4', '3', '2']);
    expect(rangeOf(order, '3', '3')).toEqual(['3']);
  });
  it('a tap selects that row only; tapping it again edits', () => {
    let r = tapSel(order, { keys: ['1', '2'], anchor: '2' }, '4', NO_MODS);
    expect(r).toEqual({ sel: { keys: ['4'], anchor: '4' }, edit: false });
    r = tapSel(order, { keys: ['1', '2'], anchor: '2' }, '2', NO_MODS);
    expect(r.edit).toBe(true);
    expect(r.sel.keys).toEqual(['1', '2']);
  });
  it('Ctrl toggles one row, Shift takes the range from the anchor', () => {
    expect(tapSel(order, { keys: ['1'], anchor: '1' }, '3', { toggle: true, range: false }).sel.keys).toEqual(['1', '3']);
    expect(tapSel(order, { keys: ['1', '3'], anchor: '3' }, '1', { toggle: true, range: false }).sel.keys).toEqual(['3']);
    expect(tapSel(order, { keys: ['2'], anchor: '2' }, '5', { toggle: false, range: true }).sel.keys).toEqual(['2', '3', '4', '5']);
  });
  it('a lasso takes rows in and lets them go again', () => {
    expect(rangeChange(['1'], ['1', '2', '3'])).toEqual({ added: ['2', '3'], removed: [] });
    expect(rangeChange(['3', '4', '5'], ['3', '2'])).toEqual({ added: ['2'], removed: ['4', '5'] });
  });
  it('a lasso may begin below or above the rows', () => {
    const tops = order.map((key, i) => ({ key, top: i * 10, bottom: i * 10 + 10 }));
    expect(lassoRows(tops, 90, 60)).toBe(null);
    expect(lassoRows(tops, 90, 35)).toEqual({ start: '5', end: '4' });
    expect(lassoRows(tops, 12, 99)).toEqual({ start: '2', end: '5' });
    expect(lassoRows(tops, 25, 3)).toEqual({ start: '3', end: '1' });
    expect(lassoRows([], 0, 5)).toBe(null);
  });
  it('prune drops rows that are gone', () => {
    expect(prune({ keys: ['2', '9'], anchor: '9' }, order)).toEqual({ keys: ['2'], anchor: null });
    const s = { keys: ['2'], anchor: '2' };
    expect(prune(s, order)).toBe(s);
  });
});
