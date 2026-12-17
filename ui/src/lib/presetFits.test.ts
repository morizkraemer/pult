import { describe, expect, it } from 'vitest';
import { presetFits } from './presetFits';
import type { Preset, Show } from './types';

const ty = (id: string, attrs: string[]) => ({ id, manufacturer: 'T', name: id, modes: [{ name: 'm', footprint: attrs.length, virtual_dimmer: false, channels: attrs.map((attribute, offset) => ({ attribute, offset, ranges: [] })) }] });
const fx = (id: number, t: string) => ({ id, name: `F${id}`, fixture_type: t, mode: 'm', patch: null, position: null });
const show = { fixture_types: [ty('dim', ['Dimmer']), ty('rgb', ['Dimmer', 'ColorR', 'ColorG', 'ColorB'])], fixtures: [fx(1, 'dim'), fx(2, 'dim'), fx(3, 'rgb')], presets: [], groups: [] } as unknown as Show;
type Levels = { global?: Record<string, number>; per_type?: Record<string, Record<string, number>>; per_fixture?: Record<string, Record<string, number>> };
// A static preset: one step with these levels.
const preset = (l: Levels) => ({ id: 1, name: 'p', kind: 'dimmer', content: { id: 0, name: '', bpm: 60, steps: [{ values: l.global ?? {}, types: l.per_type, fixtures: l.per_fixture }] } }) as Preset;

describe('presetFits', () => {
  it('selective fits only its stored fixtures', () => {
    const p = preset({ per_fixture: { '1': { Dimmer: 0.7 } } });
    expect(presetFits(show, p, [1])).toBe(true);
    expect(presetFits(show, p, [2])).toBe(false);
    expect(presetFits(show, p, [3])).toBe(false);
    expect(presetFits(show, p, [2, 1])).toBe(true);
  });
  it('global fits its fixture type, universal any fixture with the attribute', () => {
    expect(presetFits(show, preset({ per_type: { dim: { Dimmer: 1 } } }), [2])).toBe(true);
    expect(presetFits(show, preset({ per_type: { dim: { Dimmer: 1 } } }), [3])).toBe(false);
    expect(presetFits(show, preset({ global: { Dimmer: 1 } }), [3])).toBe(true);
    expect(presetFits(show, preset({ global: { ColorR: 1 } }), [1])).toBe(false);
  });
  it('no selection: everything fits', () => {
    expect(presetFits(show, preset({ per_fixture: { '1': { Dimmer: 0.7 } } }), [])).toBe(true);
  });
});
