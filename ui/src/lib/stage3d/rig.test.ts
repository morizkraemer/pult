import { describe, expect, it } from 'vitest';
import type { ChannelDef, ChannelRange } from '../types';
import type { TypeBody } from './body';
import { disc } from './gobo';
import { Rig, shutterAt, spinAt, type RigFixture } from './rig';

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

describe('a lamp with a ring', () => {
  const own = (a: string, offset: number, cell: number, r?: ChannelRange[]) => ({ ...ch(a, offset, r), cell }) as ChannelDef;
  const wash: RigFixture = { ...spot, look: { body: [0.2, 0.2, 0.2], lens: 0.02, beam: 26, zoom: [55, 4], lumens: 1000 }, channels: [
    own('Dimmer', 0, 1), own('ColorR', 1, 1), own('Zoom', 2, 1), own('Shutter', 3, 1, ranges([0, 3, 'Closed'], [4, 255, 'Open'])), own('Dimmer', 4, 2), own('ColorB', 5, 2), own('ColorR', 6, 2)] };
  const lens = (x: number, more: object) => ({ part: 2, at: [x, 0, 0], dir: [0, -1, 0], side: [1, 0, 0], radius: 0.02, ...more });
  const body = { pan: null, tilt: null, corners: [3, 3, 3, 6], lenses: [lens(-0.1, { cell: 1 }), lens(0, { cell: 1 }), lens(0.1, { cell: 1 }), lens(0, { cell: 2, glow: true, mesh: 3 })] } as unknown as TypeBody;
  const light = (dmx: number[], real = true) => { const r = new Rig(); if (real) r.bodies.set('x', body); r.setFixtures([wash]); r.setDmx([[1, Uint8Array.from([...dmx, 0, 0])]]); return r.frame(0, 0.02); };
  const deg = (tan: number) => (Math.atan(tan) * 360) / Math.PI;

  it('zooms with the zoom of its cell', () => {
    for (const real of [true, false]) {
      expect(deg(light([255, 255, 0, 255, 0, 0, 0], real).beams[0].tan)).toBeCloseTo(55);
      expect(deg(light([255, 255, 255, 255, 0, 0, 0], real).beams[0].tan)).toBeCloseTo(4);
    }
  });
  it('gives the ring its own colour, without a beam', () => {
    const f = light([0, 0, 0, 255, 255, 255, 0]), ring = f.meshes.find((m) => m.part === 3)!;
    expect(f.beams).toEqual([]);
    expect(f.lights).toEqual([]);
    expect(ring.glow[2]).toBeGreaterThan(1);
    // The housing stays three parts, and all main LEDs stay dark.
    expect(f.meshes.map((m) => m.part).sort()).toEqual([0, 1, 2, 3]);
    expect(f.bodies.every((b) => b.glow.every((v) => v === 0))).toBe(true);
  });
  it('closes the shutter of the main light only', () => {
    const f = light([255, 255, 0, 0, 255, 255, 0]);
    expect(f.beams).toEqual([]);
    expect(f.meshes.find((m) => m.part === 3)!.glow[2]).toBeGreaterThan(1);
  });
  it('dims pixels with the cell over them, which has no lens itself', () => {
    const px: RigFixture = { ...wash, channels: [own('Dimmer', 0, 1), own('ColorAdd_GY', 1, 1), own('ColorR', 2, 1), own('Dimmer', 3, 2), own('ColorR', 4, 3), own('ColorR', 5, 4)] };
    const r = new Rig();
    r.bodies.set('x', { ...body, corners: [3, 3, 3], lenses: [lens(0, { cell: 1 }), lens(0.1, { cell: 3, glow: true, masters: [2] }), lens(0.2, { cell: 4, glow: true, masters: [2] })] } as unknown as TypeBody);
    r.setFixtures([px]);
    const at = (dmx: number[]) => { r.setDmx([[1, Uint8Array.from([...dmx, 0, 0])]]); const f = r.frame(0, 0.02); return { lit: f.bodies.map((b) => +b.glow[0].toFixed(2)), beams: f.beams }; };
    expect(at([0, 0, 0, 0, 255, 255]).lit).toEqual([0, 0, 0]);
    expect(at([0, 0, 0, 255, 255, 0]).lit).toEqual([0, 2, 0]);
    // The ring's dimmer leaves the main light alone, which shows its lime.
    const lime = at([255, 255, 0, 0, 255, 255]);
    expect(lime.beams).toHaveLength(1);
    expect(lime.beams[0].color[1]).toBeGreaterThan(lime.beams[0].color[0]);
    expect(lime.lit.slice(1)).toEqual([0, 0]);
  });
});

describe('strobes', () => {
  // The TMH-X4's ranges are only called Min and Max; its file says what they are.
  const shutter = ch('Shutter', 1, ranges([0, 3, 'Open'], [4, 12, 'Min'], [95, 95, 'Max'], [96, 96, 'Min'], [176, 176, 'Max'], [177, 177, 'Min'], [255, 255, 'Max']));
  const part = (from: number, to: number, flash: string, random = false) => ({ from: from / 255, to: to / 255, flash, random, hz: [1, 20] });
  const body = { pan: null, tilt: null, corners: [], lenses: [], shutters: [{ offset: 1, strobes: [part(4, 95, 'strobe'), part(96, 176, 'strobe', true), part(177, 255, 'pulse')] }] } as unknown as TypeBody;
  const lamp: RigFixture = { ...spot, channels: [ch('Dimmer', 0), shutter] };
  const light = (r: Rig, t: number) => r.frame(t, 1 / 60).beams[0]?.color[0] ?? 0;
  const run = (v: number | ((t: number) => number), seconds: number, fps = 60) => {
    const r = new Rig(); r.bodies.set('x', body); r.setFixtures([lamp]);
    return Array.from({ length: Math.round(seconds * fps) }, (_, i) => { const t = 1000 + i / fps; r.setDmx([[1, Uint8Array.from([255, typeof v === 'number' ? v : v(t - 1000), 0, 0])]]); return light(r, t); });
  };
  const flashes = (ls: number[]) => ls.filter((l, i) => l > 0 && !(ls[i - 1] > 0)).length;

  it('runs at the speeds of the file, whatever the ranges are called', () => {
    expect(flashes(run(4, 10))).toBe(10);
    expect(flashes(run(95, 10))).toBeGreaterThanOrEqual(199);
    expect(run(0, 1).every((l) => l === 1)).toBe(true);
  });
  it('shows every flash in 30 pictures a second, up to one flash in two pictures', () => {
    // 14.6 a second: a flash is shorter than a picture.
    const v = 4 + Math.round((91 * 13.6) / 19), hz = 1 + (19 * (v - 4)) / 91;
    expect(Math.abs(flashes(run(v, 10, 30)) - hz * 10)).toBeLessThanOrEqual(1);
  });
  it('runs on evenly while the speed changes', () => {
    // From 1 to 20 a second in 10 s: 105 flashes, never two at once.
    const n = flashes(run((t) => 4 + Math.round(9.1 * t), 10));
    expect(Math.abs(n - 105)).toBeLessThanOrEqual(3);
  });
  it('pulses fade, and random ones come unevenly', () => {
    const pulse = run(177, 2);
    expect(new Set(pulse.map((l) => l.toFixed(2))).size).toBeGreaterThan(20);
    const random = run(120, 10), starts = random.flatMap((l, i) => (l > 0 && !(random[i - 1] > 0) ? [i] : [])), gaps = starts.slice(1).map((s, i) => s - starts[i]);
    expect(Math.max(...gaps)).toBeGreaterThan(Math.min(...gaps) * 1.5);
  });
  it('knows strobes by their names when no file tells', () => {
    const c = ch('Shutter', 0, ranges([0, 5, 'LED ON'], [6, 10, 'LED OFF'], [11, 33, 'RND Pulse'], [34, 56, 'RND Inc'], [128, 250, 'Strobe'], [251, 255, 'Closed'])), at = (v: number) => shutterAt(c, v / 255);
    expect([at(0), at(8), at(253)]).toEqual([1, 0, 0]);
    expect(at(20)).toMatchObject({ flash: 'pulse', random: true });
    expect(at(40)).toMatchObject({ flash: 'open', random: true });
    expect(at(200)).toMatchObject({ flash: 'strobe', random: false });
  });
  it('takes a shutter nothing is known about for a strobe above 0', () => {
    const c = ch('Shutter', 0);
    expect(shutterAt(c, 0)).toBe(1);
    expect(shutterAt(c, 0.5)).toMatchObject({ flash: 'strobe' });
    expect(shutterAt({ ...c, default: 1 }, 0.5)).toBe(1);
    expect(shutterAt(c, 0.5, { ...body, shutters: [] })).toBe(1);
  });
});
