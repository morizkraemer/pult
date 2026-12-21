import { describe, expect, it } from 'vitest';
import { along, landings, leftBehind, readEdit, type Scan } from './psr';
import type { Show } from './types';

const scan: Scan = {
  name: 'Other', fixtures: 2, matched: 2, other_type: [], missing: [],
  objects: [
    { pool: 'group', id: 1, slot: 1, name: 'Spots', uses: [], same: false },
    { pool: 'group', id: 2, slot: 2, name: 'Washes', uses: [], same: true },
    { pool: 'preset', id: 7, slot: 3, preset_pool: 4, name: 'Red', uses: [], same: false },
    { pool: 'sequence', id: 1, slot: 1, name: 'Main', uses: [{ pool: 'group', id: 1 }, { pool: 'group', id: 2 }, { pool: 'preset', id: 7 }], same: false },
  ],
};
const show = { groups: [{ id: 1, name: 'Mine', fixtures: [] }], presets: [{ id: 3, kind: 'color', number: 3, name: 'Blue' }], sequences: [], shapes: [], matricks: [], appearances: [] } as unknown as Show;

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
});
