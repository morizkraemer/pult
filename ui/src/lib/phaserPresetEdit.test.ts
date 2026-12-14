// MA3: the Phaser editor changes a called phaser preset in the programmer
// (cooked by the first change); only Edit Preset writes the preset itself.
import { describe, expect, it, vi, beforeEach } from 'vitest';
import { flushSync } from 'svelte';
import { engine } from './engine.svelte';
import { phaserEdit as pe } from './phaserEdit.svelte';
import type { Phaser } from './types';

const wave: Phaser = { id: 0, name: 'Pulse', bpm: 60, timing: 2, steps: [{ values: { Dimmer: 1 } }, { values: { Dimmer: 0 } }] } as unknown as Phaser;
const preset = { id: 7, name: 'Pulse', kind: 'dimmer', number: 20, global: {}, per_type: {}, per_fixture: {}, phaser: wave };

function state(lines: unknown[]) {
  engine.show = { presets: [preset], fixtures: [], groups: [], sequences: [], shapes: [] } as never;
  engine.snap = { time: 0, state: { programmer: { lines, values: {}, selection: [1, 2], inactive_lines: [], phaser_step: 0, all_steps: false } } } as never;
  flushSync();
}

describe('phaser editor on a phaser preset', () => {
  let sent: { cmd: string; [k: string]: unknown }[];
  beforeEach(() => {
    sent = [];
    vi.spyOn(engine, 'send').mockImplementation((c) => { sent.push(c as never); return Promise.resolve({ id: 3 }); });
    vi.spyOn(engine, 'fire').mockImplementation(() => {});
  });

  it('cooks a called preset into the programmer instead of changing it', async () => {
    state([{ target: { fixtures: [1, 2] }, content: { preset: 7 } }]);
    pe.choose({ preset: 7 });
    expect(pe.readOnly).toBe(false);
    pe.update((q) => { q.bpm = 120; });
    pe.flush();
    expect(sent.map((c) => c.cmd)).toEqual(['edit_preset_phaser']);
    expect(sent[0].preset).toBe(7);
    expect((sent[0].phaser as Phaser).bpm).toBe(120);
    await Promise.resolve(); await Promise.resolve();
    // The engine answered with programmer phaser 3: later edits go there.
    state([{ target: { fixtures: [1, 2] }, content: { phaser: { ...wave, id: 3, bpm: 120, from_preset: 7 } } }]);
    expect(pe.ref).toEqual({ prog: 3 });
    expect(pe.label).toBe('Prog · 1.20');
    sent = [];
    pe.update((q) => { q.bpm = 90; });
    pe.flush();
    expect(sent.map((c) => c.cmd)).toEqual(['edit_programmer_phaser']);
    expect((sent[0].phaser as Phaser).from_preset).toBe(7);
  });

  it('changes the preset itself only in Edit Preset', () => {
    state([]);
    pe.choose({ preset: 7 }, true);
    expect(pe.editing).toBe(true);
    pe.update((q) => { q.bpm = 30; });
    pe.flush();
    expect(sent.map((c) => [c.cmd, c.op])).toEqual([['edit', 'put_preset']]);
  });

  it('a preset picked in the pool but not called cannot be changed', () => {
    state([]);
    pe.choose({ preset: 7 });
    expect(pe.readOnly).toBe(true);
    pe.update((q) => { q.bpm = 30; });
    pe.flush();
    expect(sent).toEqual([]);
  });
});
