import { describe, expect, it } from 'vitest';
import type { ChannelDef, ChannelRange } from '../types';
import { disc } from './gobo';
import { Rig, spinAt, type RigFixture } from './rig';

const ranges = (...r: [number, number, string, string?][]): ChannelRange[] => r.map(([a, b, name, image]) => ({ from: a / 255, to: b / 255, name, image }));
const ch = (attribute: string, offset: number, r?: ChannelRange[]) => ({ attribute, offset, default: 0, ranges: r }) as unknown as ChannelDef;
const turn = ranges([0, 127, 'Index'], [128, 189, 'Rotate CW'], [190, 193, 'Stop'], [194, 255, 'Rotate CCW']);
const spot: RigFixture = { id: 1, body: 'x', pos: [0, 0, 4], look: { body: [0.3, 0.3, 0.3], lens: 0.06, beam: 16, lumens: 7000 }, universe: 1, address: 1, channels: [
  ch('Dimmer', 0), ch('Gobo', 1, ranges([0, 7, 'Open'], [8, 15, 'Gobo 1', 'a'], [16, 23, 'Gobo 2', 'b'], [128, 189, 'Spin CW'], [190, 193, 'Stop'])),
  ch('GoboRotation', 2, turn), ch('Prism', 3, ranges([0, 127, 'Out'], [128, 255, '3-facet'])), ch('Frost', 4, ranges([0, 199, 'Off'], [200, 255, 'On'])), ch('Pan', 5)] };
const frame = (...dmx: number[]) => { const r = new Rig(); r.setFixtures([spot]); r.setDmx([[1, Uint8Array.from([255, ...dmx, 0, 0, 0, 0, 0].slice(0, 8))]]); return { r, f: r.frame(0, 0.02) }; };

describe('gobos, prism and frost in 3D', () => {
  it('shows the picked gobo, indexed', () => {
    expect(frame(0).f.beams[0].gobo).toBeUndefined();
    const { r, f } = frame(20, 64);
    expect(f.beams[0].gobo!.slots[0].key).toBe('b');
    expect(f.beams[0].gobo!.slots[0].turn).toBeCloseTo(Math.PI, 1);
    expect(f.lights[0].gobo).toEqual(f.beams[0].gobo);
    expect(r.moving).toBe(false);
  });
  it('keeps turning while the gobo rotates', () => {
    const { r } = frame(20, 128), a = r.frame(0.1, 0.05).beams[0].gobo!.slots[0].turn, b = r.frame(0.15, 0.05).beams[0].gobo!.slots[0].turn;
    expect(b).toBeGreaterThan(a);
    expect(r.moving).toBe(true);
  });
  it('turns slowly next to Stop, and the other way past it', () => {
    const c = ch('GoboRotation', 0, turn), at = (v: number) => spinAt(c, v / 255) as number;
    expect(at(128)).toBeGreaterThan(at(180));
    expect(at(191)).toBe(0);
    expect(at(255)).toBeLessThan(0);
    const deg = ch('Gobo2Pos', 0, ranges([0, 0, '0 Deg'], [21, 21, '90 Deg'], [128, 147, '>>>']));
    expect(spinAt(deg, 10.5 / 255)).toEqual({ angle: expect.closeTo(0.125, 3) });
  });
  it('splits the beam with the prism and softens it with frost', () => {
    const { f } = frame(20, 0, 200);
    expect([f.beams.length, f.lights.length]).toEqual([3, 3]);
    const soft = frame(20, 0, 0, 255).f.beams[0];
    expect(soft.gobo!.blur).toBe(1);
    expect(soft.tan).toBeGreaterThan(frame(20).f.beams[0].tan);
  });
  it('lets no light past the rim of the gobo', () => {
    const n = 64, mask = new Uint8Array(n * n).map((_, i) => { const r = Math.hypot((i % n) - 31.5, Math.floor(i / n) - 31.5); return r > 28 || r < 8 ? 255 : 0; });
    const out = disc(mask);
    expect(out[0]).toBe(0);
    expect(out[32 * n + 1]).toBe(0);
    expect(out[32 * n + 32]).toBe(255);
  });
  it('shows where a dark fixture points, for the asked ones', () => {
    const r = new Rig();
    r.setFixtures([spot]); r.setDmx([[1, new Uint8Array(8)]]);
    expect(r.frame(0, 0.02).aims).toEqual([]);
    r.lines = 'selected';
    expect(r.frame(0, 0.02).aims).toEqual([]);
    r.selected.add(1);
    const { aims, beams } = r.frame(0, 0.02);
    expect(beams).toEqual([]);
    expect(aims[0].selected).toBe(true);
    expect(aims[0].dir[1]).toBeCloseTo(-1);
  });
});
