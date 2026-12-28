// Moriz, 15 Dec: Dimmer steps first, then a form on Tilt made a second
// programmer phaser. MA3 has one phaser in the programmer: a shape goes
// into the phaser already running on the selection, where that leaves the
// other attributes as they were.
import { describe, expect, it, vi } from 'vitest';
import { flushSync } from 'svelte';
import { engine } from './engine.svelte';
import { phaserEdit as pe } from './phaserEdit.svelte';
import { FEATURE_GROUPS } from './attributes';
import { CIRCLE, SINE, SNAP } from './shapeFixtures';
import type { Phaser } from './types';

const dim: Phaser = { id: 4, name: '', bpm: 60, timing: 2, width: 1, steps: [{ values: { Dimmer: 0 }, accel: 0, decel: 0 }, { values: { Dimmer: 1 }, accel: 0, decel: 0 }] } as unknown as Phaser;

describe('a shape with a programmer phaser on the selection', () => {
  it('joins that phaser instead of starting a second one', async () => {
    engine.show = { presets: [], fixtures: [], groups: [], sequences: [], shapes: [] } as never;
    engine.snap = { time: 0, state: { programmer: { lines: [{ target: { fixtures: [1, 2] }, content: { phaser: dim } }], values: {}, selection: [1, 2], inactive_lines: [], phaser_step: 0, all_steps: false } } } as never;
    pe.featureGroup = FEATURE_GROUPS.find((g) => g.name === 'Position')!;
    flushSync();
    const sent: { cmd: string; [k: string]: unknown }[] = [];
    vi.spyOn(engine, 'send').mockImplementation((c) => { sent.push(c as never); return Promise.resolve({ id: 9 }); });
    vi.spyOn(engine, 'fire').mockImplementation(() => {});
    await pe.callShape(SINE);
    expect(sent.map((c) => c.cmd)).toEqual(['edit_programmer_phaser']);
    const q = sent[0].phaser as Phaser;
    const attrs = new Set(q.steps.flatMap((s) => [...Object.keys(s.values), ...Object.keys(s.relative ?? {})]));
    expect(attrs.has('Dimmer')).toBe(true);
    expect(attrs.has('Pan')).toBe(true);
    // Pan is relative (around where the heads point), the dimmer stays absolute.
    expect(q.steps.some((s) => s.relative?.Pan !== undefined)).toBe(true);
    expect(q.steps.every((s) => s.values.Pan === undefined)).toBe(true);
  });
  it('starts its own phaser where the shared steps would bend the other one', async () => {
    const pan: Phaser = { id: 6, name: '', bpm: 20, timing: 2, mode: 'relative', width: 1, steps: [0, 1, 2, 3].map((i) => ({ values: { Pan: i / 10, Tilt: 0 }, accel: -1, decel: -1 })) } as unknown as Phaser;
    for (const [run, sh, group] of [[pan, SINE, 'Dimmer'], [dim, SNAP, 'Position']] as const) {
      engine.snap = { time: 0, state: { programmer: { lines: [{ target: { fixtures: [1, 2] }, content: { phaser: run } }], values: {}, selection: [1, 2], inactive_lines: [], phaser_step: 0, all_steps: false } } } as never;
      pe.featureGroup = FEATURE_GROUPS.find((g) => g.name === group)!;
      pe.chosen = null;
      flushSync();
      const sent: { cmd: string }[] = [];
      vi.spyOn(engine, 'send').mockImplementation((c) => { sent.push(c as never); return Promise.resolve({ id: 9 }); });
      await pe.callShape(sh);
      expect(sent.map((c) => c.cmd)).toEqual(['apply_phaser']);
    }
  });
});

import { layerValue } from './phaser';
describe('the dimmer curve after the join', () => {
  it('stays the same (its Accel / Decel are kept)', async () => {
    const d5 = { ...dim, id: 5 };
    engine.show = { presets: [], fixtures: [], groups: [], sequences: [], shapes: [] } as never;
    engine.snap = { time: 0, state: { programmer: { lines: [{ target: { fixtures: [1, 2] }, content: { phaser: d5 } }], values: {}, selection: [1, 2], inactive_lines: [], phaser_step: 0, all_steps: false } } } as never;
    pe.featureGroup = FEATURE_GROUPS.find((g) => g.name === 'Position')!;
    pe.chosen = null;
    flushSync();
    const sent: { cmd: string; [k: string]: unknown }[] = [];
    vi.spyOn(engine, 'send').mockImplementation((c) => { sent.push(c as never); return Promise.resolve({ id: 9 }); });
    await pe.callShape(CIRCLE);
    const q = sent[0].phaser as Phaser;
    expect(q.steps.length).toBe(4);
    for (const t of [0.1, 0.25, 0.4, 0.6, 0.8, 0.95]) {
      expect(layerValue({ ...q, size: 1 } as Phaser, 'Dimmer', t, false)).toBeCloseTo(layerValue({ ...d5, size: 1 } as Phaser, 'Dimmer', t, false)!, 4);
    }
  });
});
