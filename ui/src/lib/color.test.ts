import { describe, expect, it } from 'vitest';
import { convertTargets, presetColor, rgbOf } from './color';
import { programmerAttributes } from './attributes';
import type { Show } from './types';
import { staticContent } from './presetSteps';

const ty = (id: string, attrs: string[]) => ({
  id, manufacturer: 'T', name: id,
  modes: [{ name: 'm', footprint: attrs.length, channels: attrs.map((attribute, offset) => ({ attribute, offset, default: 0 })) }],
});
const show = {
  fixture_types: [ty('rgb', ['ColorR', 'ColorG', 'ColorB']), ty('cmy', ['ColorSub_C', 'ColorSub_M', 'ColorSub_Y'])],
  fixtures: [
    { id: 1, name: 'A', fixture_type: 'rgb', mode: 'm', patch: null },
    { id: 2, name: 'B', fixture_type: 'cmy', mode: 'm', patch: null },
  ],
  presets: [{ id: 1, name: 'Red', kind: 'color', content: staticContent({ ColorR: 1, ColorG: 0, ColorB: 0 }) }],
  groups: [], phasers: [], sequences: [], executors: [],
} as unknown as Show;

describe('colour conversion', () => {
  it('reads RGB and CMY', () => {
    expect(rgbOf({ ColorSub_C: 1 })).toEqual([0, 1, 1]);
    expect(rgbOf({ ColorR: 1, ColorW: 0.5 })).toEqual([1, 0.5, 0.5]);
    expect(presetColor(show, show.presets[0])).toBe('rgb(255,0,0)');
  });
  it('an RGB preset touches CMY on a CMY fixture', () => {
    expect(convertTargets(show, 2)).toEqual(['ColorSub_C', 'ColorSub_M', 'ColorSub_Y']);
    const m = programmerAttributes(show, [{ target: { fixtures: [1, 2] }, content: { preset: 1 } }] as never, {});
    expect([...m.get(1)!]).toEqual(['ColorR', 'ColorG', 'ColorB']);
    expect([...m.get(2)!]).toEqual(['ColorSub_C', 'ColorSub_M', 'ColorSub_Y']);
  });
});
