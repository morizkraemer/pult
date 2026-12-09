import { describe, expect, it } from 'vitest';
import { NO_MODS, passed, prune, rangeOf, tapSel } from './listSelect';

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
  it('a fast drag fills in skipped rows, once each', () => {
    const seen = new Set(['1']);
    expect(passed(order, '1', '4', seen)).toEqual(['2', '3', '4']);
    expect(passed(order, '4', '2', new Set(['1', '2', '3', '4']))).toEqual([]);
  });
  it('prune drops rows that are gone', () => {
    expect(prune({ keys: ['2', '9'], anchor: '9' }, order)).toEqual({ keys: ['2'], anchor: null });
    const s = { keys: ['2'], anchor: '2' };
    expect(prune(s, order)).toBe(s);
  });
});
