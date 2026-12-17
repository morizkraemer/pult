import { describe, expect, it } from 'vitest';
import { presetPicture } from './presetPicture';
import { circle, wave } from './phaser';
import type { Phaser, Preset, Show } from './types';
import { staticContent } from './presetSteps';

const show = { fixtures: [], fixture_types: [], presets: [] } as unknown as Show;
const preset = (p: { global?: Record<string, number>; phaser?: Phaser }): Preset => ({ id: 1, name: 'x', kind: 'all', content: p.phaser ?? staticContent(p.global) });

describe('presetPicture', () => {
  it('fills a static dimmer to its level', () => {
    const pic = presetPicture(show, preset({ global: { Dimmer: 0.5 } }));
    expect(pic).toEqual({ kind: 'dimmer', fill: 'M0 50 H100 V100 H0 Z', level: 0.5 });
  });
  it('draws a dimmer phaser as its curve, full at the start', () => {
    const pic = presetPicture(show, preset({ phaser: wave(0, 'w', 'Dimmer', 1, 0) }));
    expect(pic?.kind).toBe('dimmer');
    if (pic?.kind === 'dimmer') { expect(pic.fill.startsWith('M0 100 L0 0')).toBe(true); expect(pic.level).toBe(1); }
  });
  it('gives a colour preset one band and a colour chase several', () => {
    expect(presetPicture(show, preset({ global: { ColorR: 1, ColorG: 0, ColorB: 0 } }))).toEqual({ kind: 'color', bands: ['rgb(255,0,0)'] });
    const ph = { ...wave(0, 'c', 'ColorR', 1, 0), transition: 0 };
    const pic = presetPicture(show, preset({ phaser: ph }));
    expect(pic?.kind === 'color' && pic.bands.length).toBe(48);
  });
  it('draws a position circle as a path inside the disc, starting at the top', () => {
    const pic = presetPicture(show, preset({ phaser: circle(0, 'c') }));
    expect(pic?.kind).toBe('path');
    if (pic?.kind === 'path') { expect(pic.start[0]).toBeCloseTo(50, 0); expect(pic.start[1]).toBeCloseTo(21, 0); }
  });
  it('has no picture for a preset without colour, dimmer or phaser', () => {
    expect(presetPicture(show, preset({ global: { Zoom: 0.3 } }))).toBeUndefined();
  });
});
