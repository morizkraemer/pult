import { describe, expect, it } from 'vitest';
import { fillOf, lightsOf } from './cellFill';
import type { Show } from './types';

const ch = (attribute: string, offset: number, cell = 0) => ({ attribute, offset, cell, default: 0 });
const show = {
  fixtures: [{ id: 1, fixture_type: 'led', mode: 'm' }, { id: 2, fixture_type: 'strip', mode: 'm' }, { id: 3, fixture_type: 'rgb', mode: 'm' }, { id: 4, fixture_type: 'hazer', mode: 'm' }],
  fixture_types: [
    { id: 'led', modes: [{ name: 'm', channels: [ch('Dimmer', 0), ch('ColorR', 1), ch('ColorG', 2), ch('ColorB', 3)] }] },
    { id: 'strip', modes: [{ name: 'm', channels: [ch('Dimmer', 0, 1), ch('Dimmer', 1, 2)] }] },
    { id: 'rgb', modes: [{ name: 'm', channels: [ch('ColorR', 0), ch('ColorG', 1), ch('ColorB', 2)] }] },
    { id: 'hazer', modes: [{ name: 'm', channels: [ch('Fog', 0)] }] },
  ],
} as unknown as Show;

describe('Selection grid fill', () => {
  it('is colour times dimmer', () => {
    expect(lightsOf(show, 1, { 1: { Dimmer: 0.5, ColorR: 1, ColorG: 0, ColorB: 0 } })).toEqual([[0.5, 0, 0]]);
    expect(lightsOf(show, 1, { 1: { Dimmer: 1 } })).toEqual([[0, 0, 0]]);
    expect(lightsOf(show, 3, { 3: { ColorR: 0.2, ColorB: 1 } })).toEqual([[0.2, 0, 1]]);
    expect(lightsOf(show, 4, { 4: { Fog: 1 } })).toEqual([[0, 0, 0]]);
    expect(lightsOf(show, 1, null)).toEqual([[0, 0, 0]]);
  });
  it('shows a fixture with cells lamp by lamp', () => {
    expect(lightsOf(show, 2, { '2.1': { Dimmer: 1 }, '2.2': { Dimmer: 0 } })).toEqual([[1, 1, 1], [0, 0, 0]]);
    expect(lightsOf(show, '2.1', { '2.1': { Dimmer: 1 } })).toEqual([[1, 1, 1]]);
  });
  it('keeps the numbers readable', () => {
    expect(fillOf([[0, 0, 0]])).toEqual({ background: '', text: '' });
    expect(fillOf([[1, 1, 1]])).toEqual({ background: 'rgb(255,255,255)', text: 'lit' });
    expect(fillOf([[0, 0, 1]]).text).toBe('mid');
    expect(fillOf([[1, 1, 1], [0, 0, 0]])).toEqual({ background: 'linear-gradient(90deg,rgb(255,255,255) 0% 50%,rgb(22,22,22) 50% 100%)', text: 'mid' });
  });
});
