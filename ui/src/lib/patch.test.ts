import { describe, expect, it } from 'vitest';
import { addressEntry, backToBack, blockOf, changeCount, clampMove, conflicts, firstFree, freeIds, parseAddress, patchEdits, toDraft, typeInUse } from './patch';
import type { Fixture, FixtureType } from './types';

const types: FixtureType[] = [
  { id: 'dim', manufacturer: '', name: 'Dim', modes: [{ name: '1ch', footprint: 1, channels: [] }] },
  { id: 'rgb', manufacturer: '', name: 'RGB', modes: [{ name: '3ch', footprint: 3, channels: [] }] },
];
const fx = (id: number, type: string, mode: string, address?: number, universe = 1): Fixture =>
  ({ id, name: `F${id}`, fixture_type: type, mode, patch: address ? { universe, address } : null });

describe('conflicts', () => {
  it('finds overlaps both ways', () => {
    const c = conflicts(types, [fx(1, 'rgb', '3ch', 10), fx(2, 'dim', '1ch', 12)]);
    expect(c.get(2)).toMatch(/overlaps fixture 1/);
    expect(c.get(1)).toMatch(/overlaps fixture 2/);
  });
  it('allows the same address in another universe', () => {
    expect(conflicts(types, [fx(1, 'rgb', '3ch', 10), fx(2, 'rgb', '3ch', 10, 2)]).size).toBe(0);
  });
  it('flags fixtures that pass channel 512 and unknown modes', () => {
    expect(conflicts(types, [fx(1, 'rgb', '3ch', 511)]).get(1)).toMatch(/passes 512/);
    expect(conflicts(types, [fx(1, 'rgb', '9ch', 1)]).get(1)).toMatch(/no mode/);
  });
});

describe('typeInUse', () => {
  const live = [fx(1, 'rgb', '3ch', 1)];
  it('is free when no fixture uses the type', () => {
    expect(typeInUse(live, toDraft(live), 'dim')).toBeNull();
  });
  it('counts fixtures in the draft, staged ones too', () => {
    expect(typeInUse(live, toDraft(live), 'rgb')).toMatch(/^1 fixture uses it/);
    expect(typeInUse(live, [...toDraft(live), fx(2, 'dim', '1ch'), fx(3, 'dim', '1ch')], 'dim')).toMatch(/^2 fixtures use it/);
  });
  it('waits for Apply when the delete is only staged', () => {
    expect(typeInUse(live, [], 'rgb')).toMatch(/Apply/);
  });
});

describe('free space', () => {
  it('finds the first gap that fits a block', () => {
    const f = [fx(1, 'dim', '1ch', 1), fx(2, 'rgb', '3ch', 4)];
    expect(firstFree(types, f, 1, 3, 1)).toBe(7);
    expect(firstFree(types, f, 1, 1, 2)).toBe(2);
    expect(firstFree(types, f, 2, 3, 4)).toBe(1);
  });
  it('ignores the fixtures being moved', () => {
    expect(firstFree(types, [fx(1, 'rgb', '3ch', 1)], 1, 3, 1, 1, [1])).toBe(1);
  });
  it('finds consecutive free ids', () => {
    expect(freeIds([fx(101, 'dim', '1ch'), fx(103, 'dim', '1ch')], 101, 2)).toBe(104);
  });
});

describe('edits', () => {
  it('deletes first, then puts changed and new fixtures', () => {
    const before = [fx(1, 'dim', '1ch', 1), fx(2, 'dim', '1ch', 2), fx(3, 'dim', '1ch', 3)];
    const d = toDraft(before);
    const after = [d[0], { ...d[1], patch: { universe: 1, address: 9 }, name: 'Moved' }, fx(4, 'rgb', '3ch', 20)];
    const e = patchEdits(before, after);
    expect(e.map((x) => x.op)).toEqual(['delete_fixtures', 'put_fixture', 'put_fixture']);
    expect(e[0]).toEqual({ op: 'delete_fixtures', ids: [3] });
    expect(changeCount(before, after)).toEqual({ added: 1, changed: 1, deleted: 1 });
  });
  it('renumbers kept fixtures and strips the draft marker', () => {
    const before = [fx(1, 'dim', '1ch', 1), fx(2, 'dim', '1ch', 2)];
    const d = toDraft(before);
    d[0].id = 2; d[1].id = 1; // swap
    const e = patchEdits(before, d);
    expect(e).toEqual([{ op: 'renumber_fixtures', map: [[1, 2], [2, 1]] }]);
    expect(changeCount(before, d)).toEqual({ added: 0, changed: 2, deleted: 0 });
    d[0].name = 'X';
    const e2 = patchEdits(before, d);
    expect(e2[1]).toEqual({ op: 'put_fixture', fixture: { ...fx(1, 'dim', '1ch', 1), id: 2, name: 'X' } });
  });
  it('treats a new fixture on a deleted id as delete plus add', () => {
    const before = [fx(1, 'dim', '1ch', 1)];
    const e = patchEdits(before, [fx(1, 'rgb', '3ch', 5)]);
    expect(e.map((x) => x.op)).toEqual(['delete_fixtures', 'put_fixture']);
  });
  it('parses addresses', () => {
    expect(parseAddress('2.15', 1)).toEqual({ universe: 2, address: 15 });
    expect(parseAddress('15', 3)).toEqual({ universe: 3, address: 15 });
    expect(parseAddress('-', 1)).toBeNull();
    expect(parseAddress('x', 1)).toBeUndefined();
  });
});

describe('backToBack', () => {
  it('continues on the next universe when a fixture does not fit', () => {
    const at = backToBack({ universe: 1, address: 500 }, [10, 10, 10]);
    expect(at).toEqual([{ universe: 1, address: 500 }, { universe: 2, address: 1 }, { universe: 2, address: 11 }]);
  });
  it('fills a universe exactly, then moves on', () => {
    const at = backToBack({ universe: 3, address: 1 }, Array(52).fill(10));
    expect(at[50]).toEqual({ universe: 3, address: 501 });
    expect(at[51]).toEqual({ universe: 4, address: 1 });
  });
});

describe('clampMove', () => {
  const block = [{ address: 11, size: 10 }, { address: 31, size: 10 }];
  it('moves the block as one, keeping the gaps', () => { expect(clampMove(block, 5)).toBe(5); });
  it('stops at channel 1 and at 512', () => {
    expect(clampMove(block, -50)).toBe(-10);
    expect(clampMove(block, 900)).toBe(472);
  });
  it('a block that passes 512 already can only move back', () => {
    expect(clampMove([{ address: 510, size: 10 }], 5)).toBe(-7);
  });
});

describe('blockOf', () => {
  const rig = [fx(1, 'rgb', '3ch', 1), fx(3, 'rgb', '3ch', 4), fx(2, 'rgb', '3ch', 7), fx(4, 'dim', '1ch', 10), fx(5, 'rgb', '3ch', 20), fx(6, 'rgb', '3ch', 4, 2), fx(7, 'rgb', '3ch')];
  it('takes neighbours of the same type, in address order', () => { expect(blockOf(types, rig, 3)).toEqual([1, 3, 2]); });
  it('stops at a gap, another type and another universe', () => {
    expect(blockOf(types, rig, 4)).toEqual([4]);
    expect(blockOf(types, rig, 5)).toEqual([5]);
    expect(blockOf(types, rig, 6)).toEqual([6]);
  });
  it('an unpatched fixture is its own block', () => { expect(blockOf(types, rig, 7)).toEqual([7]); });
});

describe('addressEntry', () => {
  it('takes an address as text, so 1.250 stays channel 250', () => {
    for (const t of ['1.250', '2.1', '101', '']) expect(addressEntry.check(t)).toBeNull();
    for (const t of ['1.', '1.2.3', '1.0', '1.513', '0.5', '% 50', '1 Thru 5']) expect(addressEntry.check(t)).not.toBeNull();
  });
  it('steps the address inside its universe', () => {
    expect(addressEntry.step('1.250', 1)).toBe('1.251');
    expect(addressEntry.step('2.512', 3)).toBe('2.512');
    expect(addressEntry.step('9', -20)).toBe('1');
    expect(addressEntry.step('', 1)).toBe('1');
  });
});
