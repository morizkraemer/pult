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

describe('wheel colours on the tile', () => {
  const slots = (c2: string) => [{ from: 0, to: 0.1, name: 'Open', color: '#ffffff' }, { from: 0.2, to: 0.3, name: 'Slot', color: c2 }];
  const wheelShow = {
    fixtures: [{ id: 1, fixture_type: 'rush', mode: 'm' }],
    fixture_types: [{ id: 'rush', manufacturer: 'M', name: 'Rush', modes: [{ name: 'm', footprint: 2, channels: [
      { attribute: 'ColorWheel', offset: 0, default: 0, ranges: slots('#00ff00') },
      { attribute: 'Color2', offset: 1, default: 0, ranges: slots('#ff0000') },
    ] }] }],
    presets: [],
  } as unknown as Show;
  it('shows the colour of wheel 2 when wheel 1 is open', () => {
    expect(presetPicture(wheelShow, preset({ global: { ColorWheel: 0, Color2: 0.25 } }))).toEqual({ kind: 'color', bands: ['rgb(255,0,0)'] });
  });
  it('multiplies both wheels and reads type-level values', () => {
    const p: Preset = { id: 2, name: 'y', kind: 'all', content: { id: 0, name: '', steps: [{ values: {}, types: { rush: { ColorWheel: 0.25, Color2: 0 } } }], bpm: 60, timing: 2 } as unknown as Phaser };
    expect(presetPicture(wheelShow, p)).toEqual({ kind: 'color', bands: ['rgb(0,255,0)'] });
  });
});

describe('gobo pictures on the tile', () => {
  const gobos = [{ from: 0, to: 0.1, name: 'Open' }, { from: 0.1, to: 0.2, name: 'Stars', image: 'data:stars' }];
  const goboShow = {
    fixtures: [{ id: 1, fixture_type: 'spot', mode: 'm' }],
    fixture_types: [{ id: 'spot', manufacturer: 'M', name: 'Spot', modes: [{ name: 'm', footprint: 4, channels: [
      { attribute: 'Gobo', offset: 0, default: 0, ranges: gobos },
      { attribute: 'ColorR', offset: 1, default: 0 }, { attribute: 'ColorG', offset: 2, default: 0 }, { attribute: 'ColorB', offset: 3, default: 0 },
    ] }] }],
    presets: [],
  } as unknown as Show;
  it('shows the slot picture, white without a colour', () => {
    expect(presetPicture(goboShow, preset({ global: { Gobo: 0.15 } }))).toEqual({ kind: 'gobo', src: 'data:stars', tint: '#ffffff' });
  });
  it('lights the gobo in the preset colour', () => {
    const pic = presetPicture(goboShow, preset({ global: { Gobo: 0.15, ColorR: 1, ColorG: 0, ColorB: 0 } }));
    expect(pic).toEqual({ kind: 'gobo', src: 'data:stars', tint: 'rgb(255,0,0)' });
  });
  it('falls back when the slot has no picture (Open)', () => {
    expect(presetPicture(goboShow, preset({ global: { Gobo: 0.05, Dimmer: 1 } }))?.kind).toBe('dimmer');
  });
});
