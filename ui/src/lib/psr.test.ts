import { describe, expect, it } from 'vitest';
import { along, fixtureLandings, lacking, landings, leftBehind, readEdit, type Scan } from './psr';
import type { Show } from './types';

const scan: Scan = {
  name: 'Other', fixtures: 3, matched: 1, other_type: [], missing: ['5', '6'],
  fixture_list: [
    { id: 1, name: 'Spot 1', fixture_type: 'X Spot', mode: 'a', footprint: 10, patch: { universe: 1, address: 1 } },
    { id: 5, name: 'Spot 5', fixture_type: 'X Spot', mode: 'a', footprint: 10, patch: { universe: 1, address: 21 } },
    { id: 6, name: 'Spot 6', fixture_type: 'X Spot', mode: 'a', footprint: 10, patch: { universe: 1, address: 25 } },
  ],
  objects: [
    { pool: 'group', id: 1, slot: 1, name: 'Spots', uses: [], same: false },
    { pool: 'group', id: 2, slot: 2, name: 'Washes', uses: [], same: true },
    { pool: 'preset', id: 7, slot: 3, preset_pool: 4, name: 'Red', uses: [], same: false },
    { pool: 'sequence', id: 1, slot: 1, name: 'Main', uses: [{ pool: 'group', id: 1 }, { pool: 'group', id: 2 }, { pool: 'preset', id: 7 }], same: false },
  ],
};
const show = { fixtures: [{ id: 1, name: 'Mine', fixture_type: 't', mode: 'a', patch: { universe: 1, address: 1 } }], fixture_types: [{ id: 't', modes: [{ name: 'a', footprint: 10 }] }], groups: [{ id: 1, name: 'Mine', fixtures: [] }], presets: [{ id: 3, kind: 'color', number: 3, name: 'Blue' }], sequences: [], shapes: [], matricks: [], appearances: [] } as unknown as Show;

describe('partial show read', () => {
  it('brings what a pick uses, except what is the same here or left behind', () => {
    const picked = new Set(['sequence:1']);
    expect([...along(scan, picked, new Set())].sort()).toEqual(['group:1', 'preset:7']);
    const left = new Set(['preset:7']);
    expect([...along(scan, picked, left)]).toEqual(['group:1']);
    expect([...leftBehind(scan, picked, left)]).toEqual(['preset:7']);
  });

  it('keeps free numbers, and Next free walks past taken and planned slots', () => {
    const keys = new Set(['sequence:1', 'group:1', 'preset:7']);
    const l = landings(scan, show, keys, new Set(), 'next', {});
    const at = Object.fromEntries(l.map((x) => [`${x.obj.pool}:${x.obj.id}`, [x.to, x.taken, x.mode]]));
    expect(at['sequence:1']).toEqual([1, undefined, undefined]);
    expect(at['group:1']).toEqual([2, 'Mine', 'next']);
    expect(at['preset:7']).toEqual([4, 'Blue', 'next']);
    const o = landings(scan, show, keys, new Set(), 'overwrite', { 'group:1': 'merge' });
    expect(o.find((x) => x.obj.pool === 'group')).toMatchObject({ to: 1, mode: 'merge' });
    expect(readEdit('f', o).picks).toContainEqual({ pool: 'preset', from: 7, to: 3, mode: 'overwrite' });
  });

  it('counts the fixtures whose values a read would leave out', () => {
    const o = { pool: 'preset' as const, id: 9, slot: 9, preset_pool: 4, name: 'Red', uses: [], same: false, fixtures: [1, 5, 6] };
    expect(lacking(o, show, [])).toEqual({ missing: 2, total: 3 });
    expect(lacking(o, show, fixtureLandings(scan, show, new Set(['fixture:5', 'fixture:6'])))).toEqual({ missing: 0, total: 3 });
  });

  it('fixtures keep a free ID and address, else next free ID or unpatched', () => {
    const l = fixtureLandings(scan, show, new Set(['fixture:1', 'fixture:5', 'fixture:6']));
    expect(l.map((x) => [x.fx.id, x.to, x.taken, x.patched])).toEqual([[1, 2, 'Mine', false], [5, 5, undefined, true], [6, 6, undefined, false]]);
    expect(readEdit('f', [], l).fixtures).toEqual([{ from: 1, to: 2 }, { from: 5, to: 5 }, { from: 6, to: 6 }]);
  });
});
