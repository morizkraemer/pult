import { describe, expect, it } from 'vitest';
import { POOLS, POOL_KINDS, copyInList, copyManyInList, copyPairs, expandSlots, multiMoves, spacedTargets, deleteInList, followInLayouts, followLooks, labelInList, netMoves, shiftMoves } from './pools';
import { parse, plan, type Context } from './commandline';
import type { Show } from './types';

describe('pool table', () => {
  it('has every pool, each with a word and Copy options', () => {
    expect(POOL_KINDS.sort()).toEqual(['appearance', 'group', 'layout', 'macro', 'matricks', 'preset', 'sequence', 'shape', 'view']);
    for (const k of POOL_KINDS) { expect(POOLS[k].word).toBeTruthy(); expect(POOLS[k].copyOver.length).toBeGreaterThan(0); }
  });
});

describe('list pools (views, macros, layouts)', () => {
  const l = [{ id: 1, name: 'a' }, { id: 2, name: 'b' }, { id: 3, name: 'c' }];
  it('copies onto an empty slot, asks for Overwrite on a taken one', () => {
    expect(copyInList(l, 'Macro', 1, 5, false).list.map((x) => x.id)).toEqual([1, 2, 3, 5]);
    expect(() => copyInList(l, 'Macro', 1, 2, false)).toThrow(/not empty/);
    expect(copyInList(l, 'Macro', 1, 2, false, true).list.find((x) => x.id === 2)?.name).toBe('a');
    expect(() => copyInList(l, 'Macro', 9, 2, false)).toThrow(/no Macro 9/);
  });
  it('moves, shifting what is there (MA3)', () => {
    const r = copyInList(l, 'Layout', 3, 1, true);
    expect(r.list.map((x) => `${x.id}${x.name}`)).toEqual(['1c', '2a', '3b']);
    expect(new Map(r.moves)).toEqual(new Map([[3, 1], [1, 2], [2, 3]]));
    expect(copyInList(l, 'Layout', 1, 7, true).moves).toEqual([[1, 7]]);
  });
  it('deletes and labels', () => {
    expect(deleteInList(l, 'Macro', [1, 3]).map((x) => x.id)).toEqual([2]);
    expect(() => deleteInList(l, 'Macro', [8])).toThrow(/no Macro 8/);
    expect(labelInList(l, 'Macro', 2, 'x')[1].name).toBe('x');
  });
  it('netMoves collapses a chain through the spare slot', () => {
    expect(new Map(netMoves(shiftMoves([1, 2, 3], 3, 1, 4)))).toEqual(new Map([[3, 1], [1, 2], [2, 3]]));
  });
});

describe('references follow a Move', () => {
  const ls = [{ id: 1, name: 'L', appearance: 4, items: [
    { e: 1, x: 0, y: 0, obj: { kind: 'group' as const, id: 3 } },
    { e: 2, x: 0, y: 0, obj: { kind: 'cue' as const, id: '2.5' } },
    { e: 3, x: 0, y: 0, obj: { kind: 'preset' as const, id: '4.1', group: 3 }, appearance: 4 },
    { e: 4, x: 0, y: 0, obj: { kind: 'matricks' as const, id: 2 }, action: 'into' as const, into: '3' },
  ] }];
  it('layout elements follow groups, sequences, presets, MAtricks', () => {
    const g = followInLayouts(ls, { kind: 'group', moves: [['3', '9']] })[0].items;
    expect(g[0].obj).toEqual({ kind: 'group', id: 9 });
    expect(g[2].obj?.group).toBe(9);
    expect(followInLayouts(ls, { kind: 'sequence', moves: [['2', '6']] })[0].items[1].obj?.id).toBe('6.5');
    expect(followInLayouts(ls, { kind: 'preset', moves: [['4.1', '4.7']] })[0].items[2].obj?.id).toBe('4.7');
    expect(followInLayouts(ls, { kind: 'matricks', moves: [['2', '5'], ['3', '8']] })[0].items[3]).toMatchObject({ obj: { id: 5 }, into: '8' });
    expect(followInLayouts(ls, { kind: 'macro', moves: [['3', '9']] })[0]).toBe(ls[0]);
  });
  it('looks follow an appearance', () => {
    const a = followInLayouts(ls, { kind: 'appearance', moves: [['4', '2']] })[0];
    expect(a.appearance).toBe(2);
    expect(a.items[2].appearance).toBe(2);
    expect(followLooks([{ id: 1, appearance: 4 }, { id: 2 }], { kind: 'appearance', moves: [['4', '2']] })).toEqual([{ id: 1, appearance: 2 }, { id: 2 }]);
  });
});

describe('command line: every pool the same', () => {
  const show = {
    fixtures: [], executors: [], presets: [], sequences: [{ id: 1, cues: [] }], groups: [{ id: 1, name: 'A', fixtures: [] }, { id: 2, name: 'B', fixtures: [] }],
    shapes: [], matricks: [], appearances: [{ id: 1, name: 'Red' }, { id: 2, name: 'Blue' }], ui: { layouts: [{ id: 1, name: 'Stage', items: [] }] },
  } as unknown as Show;
  const ctx = { show, selection: [], page: 1, selectedExecutor: null, presetKind: 'color' } as unknown as Context;
  const run = (t: string) => plan(parse(t), ctx);
  it('Copy / Move Appearance like the other show pools', () => {
    expect(run('Copy Appearance 1 At 5').commands).toEqual([{ cmd: 'edit', op: 'copy_pool_item', pool: 'appearance', from: 1, to: 5 }]);
    expect(run('Copy Appearance 1 At 2').copyAsk).toEqual({ target: 'Appearance 2', options: ['overwrite'] });
    expect(run('Move Appearance 2 At 7')).toMatchObject({ follow: { kind: 'appearance', moves: [['2', '7']] } });
  });
  it('Copy / Move Layout goes to the screen', () => {
    expect(run('Copy Layout 1 At 3').pool).toEqual({ kind: 'layout', op: 'copy', id: 1, to: 3 });
    expect(run('Move Layout 1 At 3').pool).toEqual({ kind: 'layout', op: 'move', id: 1, to: 3 });
  });
  it('Move Group onto a taken slot shifts and says what moved', () => {
    const p = run('Move Group 2 At 1');
    expect(p.commands[0]).toMatchObject({ cmd: 'edit_batch' });
    expect(new Map(p.follow!.moves)).toEqual(new Map([['2', '1'], ['1', '2']]));
  });
  it('Label checks the object exists in show pools', () => {
    expect(run('Label Appearance 2 "Hot"').commands[0]).toMatchObject({ op: 'rename', pool: 'appearance' });
    expect(() => run('Label Appearance 9 "Hot"')).toThrow(/no Appearance 9/);
  });
});

describe('several objects at once (MA3 Thru / +)', () => {
  // Plays single moves on a slot map, checking each lands in an empty slot.
  const play = (slots: Record<number, string>, moves: [number, number][]) => {
    const m = new Map(Object.entries(slots).map(([k, v]) => [Number(k), v]));
    for (const [a, b] of moves) {
      expect(m.has(a)).toBe(true);
      expect(m.has(b)).toBe(false);
      m.set(b, m.get(a)!); m.delete(a);
    }
    return Object.fromEntries([...m].sort((x, y) => x[0] - y[0]));
  };
  it('keeps spacing into empty slots', () => {
    expect(spacedTargets([1, 3], 10)).toEqual([10, 12]);
    expect(play({ 1: 'a', 2: 'b', 3: 'c' }, multiMoves([1, 2, 3], [1, 3], 10))).toEqual({ 2: 'b', 10: 'a', 12: 'c' });
  });
  it('shifts what is in the way on', () => {
    // 4 and 5 sit where 1..2 go; they shift to the next free slots.
    expect(play({ 1: 'a', 2: 'b', 4: 'x', 5: 'y', 7: 'z' }, multiMoves([1, 2, 4, 5, 7], [1, 2], 4))).toEqual({ 4: 'a', 5: 'b', 6: 'x', 7: 'y', 8: 'z' });
    // Movers' old slots count as free; overlapping ranges work.
    expect(play({ 1: 'a', 2: 'b', 3: 'c' }, multiMoves([1, 2, 3], [1, 2, 3], 2))).toEqual({ 2: 'a', 3: 'b', 4: 'c' });
    expect(play({ 3: 'a', 4: 'b', 5: 'c' }, multiMoves([3, 4, 5], [4, 5], 3))).toEqual({ 3: 'b', 4: 'c', 5: 'a' });
    expect(netMoves(multiMoves([1, 2], [1, 2], 2))).toEqual([[2, 3], [1, 2]]);
    expect(() => multiMoves([3, 5], [3, 5], 0)).toThrow(/start at 1/);
  });
  it('copies so no source is overwritten before it is read', () => {
    expect(copyPairs([1, 2, 3], 2)).toEqual([[3, 4], [2, 3], [1, 2]]);
    expect(copyPairs([5, 7], 1)).toEqual([[5, 1], [7, 3]]);
  });
  it('expands Thru, open Thru, + and - against what exists', () => {
    const used = [1, 2, 4, 7, 9];
    expect(expandSlots([{ from: '1', to: '7', sign: 1 }], used, 'Group')).toEqual([1, 2, 4, 7]);
    expect(expandSlots([{ from: '4', to: 'Infinity', sign: 1 }], used, 'Group')).toEqual([4, 7, 9]);
    expect(expandSlots([{ from: '1', sign: 1 }, { from: '9', sign: 1 }], used, 'Group')).toEqual([1, 9]);
    expect(expandSlots([{ from: '1', to: '9', sign: 1 }, { from: '4', sign: -1 }], used, 'Group')).toEqual([1, 2, 7, 9]);
    expect(() => expandSlots([{ from: '3', sign: 1 }, { from: '4', sign: 1 }], used, 'Group')).toThrow(/no Group 3/);
  });
  it('copies and moves several in a ui list', () => {
    const l = [{ id: 1, name: 'a' }, { id: 2, name: 'b' }, { id: 5, name: 'c' }];
    expect(copyManyInList(l, 'Macro', [1, 2], 5, true).list.map((x) => `${x.id}${x.name}`)).toEqual(['5a', '6b', '7c']);
    expect(copyManyInList(l, 'Macro', [1, 2], 10, false).list.map((x) => x.id)).toEqual([1, 2, 5, 10, 11]);
    expect(() => copyManyInList(l, 'Macro', [1, 2], 4, false)).toThrow(/not empty/);
    expect(copyManyInList(l, 'Macro', [1, 2], 4, false, true).list.map((x) => `${x.id}${x.name}`)).toEqual(['1a', '2b', '4a', '5b']);
  });
});
