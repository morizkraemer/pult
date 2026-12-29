// Phaser editor bug hunt, 15 Dec.
import { describe, expect, it, vi, beforeEach } from 'vitest';
import { flushSync } from 'svelte';
import { engine } from './engine.svelte';
import { phaserEdit as pe } from './phaserEdit.svelte';
import { FEATURE_GROUPS } from './attributes';
import { circle, layerValue } from './phaser';
import { SINE } from './shapeFixtures';
import type { Phaser } from './types';

let sent: { cmd: string; [k: string]: unknown }[] = [];
function load(p: Phaser, group: string) {
  engine.show = { presets: [], fixtures: [], groups: [], sequences: [], shapes: [] } as never;
  engine.snap = { time: 0, state: { programmer: { lines: [{ target: { fixtures: [1, 2] }, content: { phaser: p } }], values: {}, selection: [1, 2], inactive_lines: [], phaser_step: 0, all_steps: false } } } as never;
  pe.featureGroup = FEATURE_GROUPS.find((g) => g.name === group)!;
  pe.chosen = null; pe.chosenAttr = null;
  flushSync();
}
const last = () => sent[sent.length - 1].phaser as Phaser;
const at = (p: Phaser, a: string, t: number, rel: boolean) => layerValue({ ...p, size: 1 } as Phaser, a, t, rel)!;

describe('phaser editor', () => {
  beforeEach(() => {
    sent = [];
    vi.spyOn(engine, 'send').mockImplementation((c) => { sent.push(c as never); return Promise.resolve({}); });
    vi.spyOn(engine, 'fire').mockImplementation(() => {});
  });

  it('a shape called on Position leaves the Dimmer steps alone', async () => {
    const p: Phaser = { id: 11, name: '', bpm: 60, timing: 2, width: 1, steps: [
      { values: { Dimmer: 0 }, relative: { Pan: -0.1 }, accel: 0, decel: 0 },
      { values: { Dimmer: 1 }, relative: { Pan: 0.1 }, accel: 0, decel: 0 }] } as unknown as Phaser;
    load(p, 'Position');
    pe.view = 'curve';
    await pe.callShape(SINE);
    const q = last();
    expect(q.steps.every((s) => s.relative?.Dimmer === undefined)).toBe(true);
    for (const t of [0.1, 0.3, 0.5, 0.7, 0.9]) expect(at(q, 'Dimmer', t, false)).toBeCloseTo(at(p, 'Dimmer', t, false), 3);
    pe.view = '2d';
  });

  it('adding a point keeps a circle round', () => {
    const p = { ...circle(12, ''), id: 12 } as Phaser;
    load(p, 'Position');
    pe.step = 0;
    pe.addStep();
    pe.flush();
    const q = last();
    expect(q.steps.length).toBe(p.steps.length + 1);
    // The new point is on the old curve.
    const t = 0.125;
    for (const a of ['Pan', 'Tilt']) {
      const k = q.mode === 'relative' ? q.steps[1].values[a] : q.steps[1].relative?.[a];
      expect(k).toBeCloseTo(at(p, a, t, true), 2);
    }
  });
});

import { setStarts, stepStarts } from './phaser';
describe('Width per attribute', () => {
  it('moving Tilt in time alone leaves the dimmer curve', () => {
    const p = { id: 1, name: '', bpm: 60, timing: 2, width: 1, steps: [
      { values: { Dimmer: 0 }, relative: { Tilt: 0 }, accel: 0, decel: 0 },
      { values: { Dimmer: 1 }, relative: { Tilt: -0.23 }, accel: 0, decel: 0 }] } as unknown as Phaser;
    const dim = [0.1, 0.3, 0.5, 0.7, 0.9].map((t) => at(p, 'Dimmer', t, false));
    const st = stepStarts(p, 'Tilt');
    st[1] = 0.8;
    setStarts(p, st, ['Tilt']);
    expect([0.1, 0.3, 0.5, 0.7, 0.9].map((t) => at(p, 'Dimmer', t, false))).toEqual(dim);
    expect(stepStarts(p, 'Tilt')[1]).toBeCloseTo(0.8, 5);
    expect(at(p, 'Tilt', 0.8, true)).toBeCloseTo(-0.23, 4);
    // All ticked again: one timing for every attribute.
    setStarts(p, stepStarts(p, 'Tilt'));
    expect(stepStarts(p, 'Dimmer')[1]).toBeCloseTo(0.8, 5);
    expect(p.steps.every((s) => s.widths === undefined)).toBe(true);
  });
});
