import { describe, expect, it } from 'vitest';
import { changedAction, poolActions } from './poolAction';
import { presetFixtures } from './presetFits';
import type { Preset, Show } from './types';

describe('Pool action', () => {
  it('is only passed on when it changes what the pool does', () => {
    expect(changedAction('sequences', undefined)).toBeUndefined();
    expect(changedAction('sequences', 'select')).toBeUndefined();
    expect(changedAction('sequences', 'flash')).toBe('flash');
    // Not one this pool has (a setting loaded from elsewhere): the pool's default.
    expect(changedAction('groups', 'flash')).toBeUndefined();
    expect(poolActions('fixture-sheet')).toEqual([]);
  });
});

describe('SelFix', () => {
  const ch = (attribute: string) => ({ attribute, offset: 0 });
  const mode = (name: string, attrs: string[]) => ({ name, channels: attrs.map(ch), footprint: attrs.length });
  const show = {
    fixture_types: [{ id: 'dim', name: 'dim', modes: [mode('m', ['Dimmer'])] }, { id: 'spot', name: 'spot', modes: [mode('m', ['Dimmer', 'Pan'])] }],
    fixtures: [3, 1, 2].map((id) => ({ id, name: '', fixture_type: id === 1 ? 'dim' : 'spot', mode: 'm', patch: null })),
  } as unknown as Show;
  const preset = (step: object) => ({ id: 1, name: '', kind: 'all', content: { id: 0, name: '', bpm: 60, steps: [{ values: {}, ...step }] } }) as unknown as Preset;
  it('takes the fixtures a selective preset holds', () => expect(presetFixtures(show, preset({ fixtures: { 3: { Pan: 0.5 }, 9: { Pan: 1 } } }))).toEqual([3]));
  it('takes every fixture with the attribute of a universal one', () => expect(presetFixtures(show, preset({ values: { Pan: 0.5 } }))).toEqual([2, 3]));
});
